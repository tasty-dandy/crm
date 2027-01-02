//! What all services have, whoever proposes them: a name, the fields to fill in, a way to
//! execute it, and whether it can be undone. The CRM proposes some, that work on its
//! records (`native`), and each module those that it describes ([`Service`]).
//!
//! Whatever calls a service only knows this: [`find`] it, ask for its [`Offer::fields`],
//! then [`Offer::prepare`] the call, which refuses anything wrong before it acts. What
//! can be undone is then [run](Call::run) in the transaction of whoever calls. What
//! leaves the CRM cannot: it is [sent](Call::send) with no transaction open.

use std::collections::BTreeMap;

use crm_kernel::culture::Labels;
pub use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::services::Caller;
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx};
use crm_schemas::{Norm, Reason as Values, date};
use serde::Serialize;
use serde_json::{Number, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::addresses;
use crate::call::{self, Answer, Inputs};
use crate::lasting::{Asks, Lasting};
use crate::model::{Found, InputType, Service};
use crate::native::{self, Act, Native};
use crate::rust::{self, RustService};
use crate::sending::{self, Departure};
use crate::{Reason, categories, store};

impl From<InputType> for Kind {
    fn from(input: InputType) -> Self {
        match input {
            InputType::Text => Self::Text,
            InputType::Number => Self::Number,
            InputType::Boolean => Self::Boolean,
            InputType::Date => Self::Date,
        }
    }
}

/// Something that a service has to know before it can tell its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ServiceContext")]
pub enum Expected {
    /// A type of record: `account`, `m_support:ticket`.
    Object,
    /// Key of a field of these records: `name`, `extended.priority`.
    Field,
    /// Name of an event of the tenant, as its schema has it:
    /// `m_installation.event:installation_done`.
    Event,
    /// Full name of an automation: `m_support.automation:welcome`.
    Automation,
}

impl Expected {
    pub fn key(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Field => "field",
            Self::Event => "event",
            Self::Automation => "automation",
        }
    }
}

/// What is told of a context, by [`Expected::key`].
pub type Given = BTreeMap<String, String>;

/// A service that something can call.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "ServiceOffer")]
pub struct Offer {
    /// `crm:create_record`, `m_postal:find_address`. Never changes.
    pub name: String,
    pub key: String,
    pub labels: Labels,
    /// Key of the module that proposes it. None for the CRM.
    pub module: Option<String>,
    /// What it is for, such as « Validation d'adresse »: the names of its category.
    pub category: Option<Labels>,
    /// All of it is needed.
    pub context: Vec<Expected>,
    /// Goes away with the rest if what called it fails.
    pub undoable: bool,
    /// It ends later: only an automation can call it, that stops there and goes on then.
    pub lasts: bool,
    /// What it gives to what comes after, in the same transaction.
    pub results: Vec<Field>,
    #[serde(skip)]
    #[ts(skip)]
    what: What,
}

#[derive(Clone, Debug)]
enum What {
    Native(Native),
    Sending,
    Lasting(Lasting),
    Addresses,
    Outside(Box<Service>),
    Rust(Box<RustService>),
}

impl From<Native> for Offer {
    fn from(native: Native) -> Self {
        Self {
            name: native.name(),
            key: native.key().to_owned(),
            labels: native.names().into(),
            module: None,
            category: None,
            context: native.context().to_vec(),
            undoable: true,
            lasts: false,
            results: Vec::new(),
            what: What::Native(native),
        }
    }
}

impl From<Lasting> for Offer {
    fn from(lasting: Lasting) -> Self {
        Self {
            name: lasting.name(),
            key: lasting.key().to_owned(),
            labels: lasting.names().into(),
            module: None,
            category: None,
            context: lasting.context().to_vec(),
            undoable: true,
            lasts: lasting == Lasting::Wait,
            results: Vec::new(),
            what: What::Lasting(lasting),
        }
    }
}

impl Offer {
    /// The one that sends an event of the tenant.
    fn sending() -> Self {
        Self {
            name: sending::name(),
            key: sending::KEY.to_owned(),
            labels: sending::NAMES.into(),
            module: None,
            category: None,
            context: sending::CONTEXT.to_vec(),
            undoable: true,
            lasts: false,
            results: Vec::new(),
            what: What::Sending,
        }
    }

    /// The one that finds addresses. It leaves the CRM, as those of the modules do.
    fn addresses() -> Self {
        Self {
            name: addresses::name(),
            key: addresses::KEY.to_owned(),
            labels: addresses::NAMES.into(),
            module: None,
            category: Some(addresses::CATEGORY.into()),
            context: Vec::new(),
            undoable: false,
            lasts: false,
            results: Vec::new(),
            what: What::Addresses,
        }
    }
}

impl From<Service> for Offer {
    fn from(service: Service) -> Self {
        Self {
            name: service.name(),
            key: service.key.clone(),
            labels: service.labels.clone(),
            module: Some(service.module.clone()),
            category: None,
            context: Vec::new(),
            undoable: false,
            lasts: false,
            results: Vec::new(),
            what: What::Outside(Box::new(service)),
        }
    }
}

impl From<RustService> for Offer {
    fn from(service: RustService) -> Self {
        Self {
            name: service.name(),
            key: service.key.clone(),
            labels: service.labels.clone(),
            module: Some(service.module.clone()),
            category: None,
            context: Vec::new(),
            undoable: true,
            lasts: false,
            results: service.definition.content.results(),
            what: What::Rust(Box::new(service)),
        }
    }
}

/// Those of the CRM, then those of the modules. `by`: only those that something of this
/// module can call, its own and those of the modules that it needs.
pub async fn offers(tx: &mut TenantTx, by: Option<&str>) -> Result<Vec<Offer>> {
    let mut services = store::all(tx).await?;
    let mut in_rust = rust::store::all(tx).await?;
    if let Some(by) = by {
        crm_schemas::check_module(tx, by).await?;
        let needs = crm_schemas::needs_of(tx, by).await?;
        services.retain(|service| service.module == by || needs.contains(&service.module));
        in_rust.retain(|service| service.module == by || needs.contains(&service.module));
    }
    let categories = categories::of_contracts(tx).await?;
    let outside = services.into_iter().map(|service| Offer {
        category: categories.get(&service.definition.contract).cloned(),
        ..service.into()
    });
    let native = Native::ALL.into_iter().map(Offer::from);
    Ok(native
        .chain([Offer::addresses(), Offer::sending()])
        .chain(Lasting::ALL.into_iter().map(Offer::from))
        .chain(outside)
        .chain(in_rust.into_iter().map(Offer::from))
        .collect())
}

/// The one with this full name.
pub async fn find(tx: &mut TenantTx, name: &str) -> Result<Offer> {
    if let Some(native) = Native::ALL.into_iter().find(|one| one.name() == name) {
        return Ok(native.into());
    }
    if name == addresses::name() {
        return Ok(Offer::addresses());
    }
    if name == sending::name() {
        return Ok(Offer::sending());
    }
    if let Some(lasting) = Lasting::ALL.into_iter().find(|one| one.name() == name) {
        return Ok(lasting.into());
    }
    let service = match rust::is_rust(name) {
        true => rust::store::named(tx, name).await?.map(Offer::from),
        false => store::named(tx, name).await?.map(Offer::from),
    };
    service.ok_or_else(|| Error::invalid(Reason::UnknownService).on("service"))
}

impl Offer {
    /// What it found, each value as the fields of the CRM have it.
    pub fn given(&self, found: Found) -> Inputs {
        let values = found.into_iter().filter_map(|(key, text)| {
            let field = self.results.iter().find(|field| field.key == key)?;
            let value = match field.kind {
                Kind::Number => Value::Number(serde_json::from_str(&text).ok()?),
                Kind::Boolean => Value::Bool(text == "true"),
                _ => Value::String(text),
            };
            Some((key, value))
        });
        values.collect()
    }

    /// What to give it in this context. Without any expected, always the same.
    pub async fn fields(&self, tx: &mut TenantTx, given: &Given) -> Result<Vec<Field>> {
        match &self.what {
            What::Native(native) => Ok(native.within(tx, given).await?.fields()),
            What::Sending => Ok(sending::within(tx, given).await?.fields()),
            What::Lasting(lasting) => Ok(lasting.within(tx, given).await?.fields()),
            What::Addresses => Ok(addresses::fields()),
            What::Outside(service) => call::fields(tx, &service.definition).await,
            What::Rust(service) => Ok(service.definition.content.fields()),
        }
    }

    /// Refuses a context that is not there and values that do not suit, and names the
    /// field. Nothing is done yet.
    pub async fn prepare(&self, tx: &mut TenantTx, given: &Given, values: &Inputs) -> Result<Call> {
        Ok(Call(match &self.what {
            What::Native(native) => {
                let within = native.within(tx, given).await?;
                let values = check(&within.fields(), &[], values)?;
                Ready::Here(within.act(&values)?)
            }
            What::Sending => {
                let chosen = sending::within(tx, given).await?;
                let values = check(&chosen.fields(), &[], values)?;
                Ready::Sending(chosen.depart(&values)?)
            }
            What::Lasting(lasting) => {
                let within = lasting.within(tx, given).await?;
                let values = check(&within.fields(), &[], values)?;
                Ready::Asking(within.asks(&values)?)
            }
            What::Addresses => {
                let values = call::check_inputs(&addresses::fields(), &[], values)?;
                let text = values.get(addresses::TEXT).and_then(Value::as_str);
                Ready::Addresses(text.unwrap_or_default().to_owned())
            }
            What::Outside(service) => {
                let values = call::prepared(tx, &service.definition, values).await?;
                Ready::Outside(service.clone(), values)
            }
            What::Rust(service) => {
                let values = check(&service.definition.content.fields(), &[], values)?;
                Ready::Rust(service.clone(), values)
            }
        }))
    }
}

/// A call whose context and values are right.
pub struct Call(Ready);

enum Ready {
    Here(Act),
    Sending(Departure),
    Asking(Asks),
    /// Looks for this text.
    Addresses(String),
    Outside(Box<Service>, Inputs),
    /// Computes, and changes nothing by itself.
    Rust(Box<RustService>, Inputs),
}

impl Call {
    pub fn undoable(&self) -> bool {
        !matches!(self.0, Ready::Addresses(_) | Ready::Outside(..))
    }

    /// What whoever calls has to do itself, instead of [running](Call::run) it.
    pub fn asks(&self) -> Option<&Asks> {
        match &self.0 {
            Ready::Asking(asks) => Some(asks),
            _ => None,
        }
    }

    /// The service written in Rust that this calls: what it finds is for what comes after.
    pub fn computes(&self) -> Option<&RustService> {
        match &self.0 {
            Ready::Rust(service, _) => Some(service),
            _ => None,
        }
    }

    /// Key of the module on whose behalf this is done: an event only leaves for a module
    /// that needs its own, and keeps who sent it. Without it, that of the event.
    pub fn by(mut self, module: &str) -> Self {
        if let Ready::Sending(departure) = &mut self.0 {
            departure.by = module.to_owned();
        }
        self
    }

    /// The permission that a person needs to do the same by hand. Whoever calls says
    /// whether it matters: nothing here checks it.
    pub fn needs(&self) -> Option<Permission> {
        match &self.0 {
            Ready::Here(act) => act.needs(),
            Ready::Sending(departure) => departure.needs(),
            Ready::Asking(_) | Ready::Addresses(_) | Ready::Outside(..) | Ready::Rust(..) => None,
        }
    }

    /// Executes what can be undone, in this transaction. If it fails, nothing of it stays
    /// there, whatever whoever calls does next.
    pub async fn run(self, tx: &mut TenantTx) -> Result<Vec<Found>> {
        point(tx, "SAVEPOINT service").await?;
        let done = match self.0 {
            Ready::Here(act) => native::run(tx, act).await,
            Ready::Sending(departure) => sending::run(tx, departure).await,
            Ready::Rust(service, values) => rust::compute(tx, &service.definition, &values).await,
            Ready::Asking(_) => Err(Error::Internal(
                "whoever calls does what this service asks".to_owned(),
            )),
            Ready::Addresses(_) | Ready::Outside(..) => Err(Error::Internal(
                "a service that leaves the CRM is not called in a transaction".to_owned(),
            )),
        };
        if done.is_err() {
            point(tx, "ROLLBACK TO SAVEPOINT service").await?;
        }
        point(tx, "RELEASE SAVEPOINT service").await?;
        Ok(vec![done?])
    }

    /// Executes what cannot. Whoever calls has no transaction open.
    pub async fn send(self, db: &Db, caller: &Caller, ctx: &Context) -> Result<Vec<Found>> {
        Ok(self.sent(db, caller, ctx, None).await?.found)
    }

    /// The same for whoever may send again what went through without knowing it. `id` is
    /// always the same for a call: the site receives it, and can tell that it is no other
    /// one.
    pub async fn send_once(
        self,
        db: &Db,
        caller: &Caller,
        ctx: &Context,
        id: Uuid,
    ) -> Result<Answer> {
        self.sent(db, caller, ctx, Some(id)).await
    }

    async fn sent(
        self,
        db: &Db,
        caller: &Caller,
        ctx: &Context,
        same: Option<Uuid>,
    ) -> Result<Answer> {
        match self.0 {
            Ready::Outside(service, values) => {
                call::call_checked(db, caller, ctx, &service, &values, same).await
            }
            Ready::Addresses(text) => Ok(Answer {
                found: addresses::search(caller, ctx, &text).await?,
                example: false,
            }),
            _ => Err(Error::Internal(
                "a service that works on the records is called in a transaction".to_owned(),
            )),
        }
    }
}

async fn point(tx: &mut TenantTx, sql: &'static str) -> Result<()> {
    sqlx::query(sql).execute(tx.conn()).await?;
    Ok(())
}

/// The values that suit these fields, without the empty ones. A number or a yes or no
/// can come as a text: not everything that calls has more than that.
pub fn check(fields: &[Field], norms: &[Norm], values: &Inputs) -> Result<Inputs> {
    let on = |error: Error, key: &str| error.on(format!("inputs.{key}"));
    if let Some(key) = values
        .keys()
        .find(|key| !fields.iter().any(|field| field.key == **key))
    {
        let error = Error::invalid(Reason::UnknownInput { key: key.clone() });
        return Err(on(error, key));
    }
    let mut checked = Inputs::new();
    for field in fields {
        let value = match values.get(&field.key) {
            None | Some(Value::Null) => None,
            Some(Value::Array(items)) if field.multiple => {
                let mut kept = Vec::with_capacity(items.len());
                for (i, item) in items.iter().enumerate() {
                    let item = one(field, norms, item);
                    let at = format!("{}[{i}]", field.key);
                    kept.extend(item.map_err(|error| on(error, &at))?);
                }
                (!kept.is_empty()).then_some(Value::Array(kept))
            }
            Some(Value::String(text)) if field.multiple && text.trim().is_empty() => None,
            Some(_) if field.multiple => {
                return Err(on(Error::invalid(Values::ListExpected), &field.key));
            }
            Some(value) => one(field, norms, value).map_err(|error| on(error, &field.key))?,
        };
        match value {
            Some(value) => {
                checked.insert(field.key.clone(), value);
            }
            None if field.required => {
                return Err(on(Error::invalid(Common::Required), &field.key));
            }
            None => {}
        }
    }
    Ok(checked)
}

/// A single value. What only the database knows is checked by whoever writes there.
fn one(field: &Field, norms: &[Norm], value: &Value) -> Result<Option<Value>> {
    let text = value.as_str().map(str::trim);
    if value.is_null() || text == Some("") {
        return Ok(None);
    }
    let kept = match field.kind {
        Kind::Text | Kind::Country | Kind::List => match value.as_str() {
            Some(text) => {
                let norm = field.norm.as_ref();
                match norm.and_then(|key| norms.iter().find(|norm| norm.key == *key)) {
                    Some(norm) => match norm.check(text) {
                        Some(kept) => Ok(kept.into_owned().into()),
                        None => Err(norm.refusal()),
                    },
                    None => Ok(value.clone()),
                }
            }
            None => Err(Values::TextExpected),
        },
        Kind::Number => match (value, text.map(serde_json::from_str::<Number>)) {
            (Value::Number(_), _) => Ok(value.clone()),
            (_, Some(Ok(number))) => Ok(number.into()),
            _ => Err(Values::NumberExpected),
        },
        Kind::Boolean => match (value, text) {
            (Value::Bool(_), _) => Ok(value.clone()),
            (_, Some("true")) => Ok(true.into()),
            (_, Some("false")) => Ok(false.into()),
            _ => Err(Values::BooleanExpected),
        },
        Kind::Date => match date(value) {
            Some(date) => Ok(date.to_string().into()),
            None => Err(Values::DateExpected),
        },
        Kind::Choice => match text {
            Some(text) if field.choices.iter().any(|choice| choice.key == text) => Ok(text.into()),
            _ => Err(Values::UnknownValue),
        },
        // Programs can name someone by their e-mail, where the field takes it.
        Kind::Member if text.is_some_and(|text| text.contains('@')) => Ok(value.clone()),
        Kind::Record | Kind::Member | Kind::Team => match text.map(Uuid::parse_str) {
            Some(Ok(id)) => Ok(id.to_string().into()),
            _ if field.kind == Kind::Member => return Err(Error::invalid(Common::UnknownMember)),
            _ if field.kind == Kind::Team => return Err(Error::invalid(Common::UnknownTeam)),
            _ => Err(Values::UnknownRecord),
        },
        Kind::File => match text.map(Uuid::parse_str) {
            Some(Ok(id)) => Ok(id.to_string().into()),
            _ => Err(Values::FileExpected),
        },
        Kind::Group if value.is_object() => Ok(value.clone()),
        Kind::Group => Err(Values::GroupExpected),
        Kind::Any => Ok(value.clone()),
    };
    kept.map(Some).map_err(Error::invalid)
}
