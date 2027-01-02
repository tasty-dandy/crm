//! The accounts, the contacts and what goes with them. They belong to the program, and have
//! rules of their own: each is written by the functions that the screens use.
//!
//! A step and an import give their values side by side, as for the objects of the tenant: no
//! property can have the name of a field that every record has.

use std::collections::HashMap;

use crm_contacts::{EMAILS, PHONES};
use crm_kernel::events::{ObjectType, StepFailure};
use crm_kernel::records::{self, EXTENDED, Values};
use crm_kernel::text::normalized_email;
use crm_kernel::{Error, Reason as Common, Result, TenantTx};
use crm_schemas::formats::{Kind, Written};
use crm_schemas::{Definition, Heirs, Reason as Schemas, Table};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

/// What a step or an import writes in, among what the program has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    Account,
    Contact,
    /// The rows of the two above.
    Address,
    Email,
    Phone,
    /// Of a contact with an account.
    Link,
}

/// A record or a row as it is in the database.
pub struct State {
    pub archived: bool,
    /// Without its empty fields.
    pub values: Map<String, Value>,
}

/// Its id, whether it is archived, and its own fields.
type Found = (Uuid, bool, Json<Map<String, Value>>);

/// A row that goes with a record: one that is there, or one to add.
#[derive(Debug)]
pub struct Along {
    pub of: Base,
    pub id: Option<Uuid>,
    pub values: Map<String, Value>,
}

impl Along {
    async fn add(self, tx: &mut TenantTx, record: Uuid) -> Result<()> {
        let at = (record, Uuid::now_v7());
        let added = self.of.add(tx, at, &self.values).await;
        added.map_err(|error| self.told(error))
    }

    /// Writes it in a record that is there.
    pub(crate) async fn write(self, tx: &mut TenantTx, record: Uuid) -> Result<()> {
        let Some(id) = self.id else {
            return self.add(tx, record).await;
        };
        let changed = self.of.change(tx, (record, id), &self.values).await;
        changed.map(|_| ()).map_err(|error| self.told(error))
    }

    /// The field is told with its row: `addresses.city`, or `emails.work` for an e-mail,
    /// whose type says which one it is.
    fn told(&self, error: Error) -> Error {
        let Some(field) = error.field().map(str::to_owned) else {
            return error;
        };
        let table = self.of.table().target;
        let group = table.rsplit('.').next().unwrap_or(table);
        let kind = self.values.get("kind").and_then(Value::as_str);
        match (self.of, kind) {
            (Base::Email | Base::Phone, Some(kind)) => error.on(format!("{group}.{kind}")),
            (Base::Link, _) => error.on(format!("accounts.{field}")),
            _ => error.on(format!("{group}.{field}")),
        }
    }
}

impl Base {
    /// Each record comes before its rows.
    pub const ALL: [Self; 6] = [
        Self::Account,
        Self::Address,
        Self::Contact,
        Self::Email,
        Self::Phone,
        Self::Link,
    ];

    /// By its name in the schemas.
    pub fn of(target: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|one| one.table().target == target)
    }

    pub fn table(self) -> &'static Table {
        match self {
            Self::Account => &crm_accounts::TABLE,
            Self::Contact => &crm_contacts::TABLE,
            Self::Address => &crm_accounts::ADDRESSES,
            Self::Email => &crm_contacts::EMAIL_TABLE,
            Self::Phone => &crm_contacts::PHONE_TABLE,
            Self::Link => &crm_contacts::LINKS,
        }
    }

    /// The record that has its rows. `None` for a record.
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::Account | Self::Contact => None,
            Self::Address => Some(Self::Account),
            Self::Email | Self::Phone | Self::Link => Some(Self::Contact),
        }
    }

    /// The type of the record, or of the one that has its rows.
    pub fn object(self) -> &'static ObjectType {
        match self.parent().unwrap_or(self) {
            Self::Account => crm_accounts::object(),
            _ => crm_contacts::object(),
        }
    }

    /// Those of its own fields that are in its table.
    pub fn columns(self) -> &'static [&'static str] {
        match self {
            Self::Account => &[
                "name",
                "status",
                "country",
                "registration_number",
                "vat_number",
                "website",
                "industry",
                "parent_id",
                "assigned_user_id",
            ],
            Self::Contact => &["first_name", "last_name", "assigned_user_id"],
            Self::Address => &[
                "kind",
                "line1",
                "line2",
                "postal_code",
                "city",
                "country",
                "is_primary",
                "latitude",
                "longitude",
            ],
            Self::Email | Self::Phone => &["kind", "value"],
            Self::Link => &["account_id", "job_title"],
        }
    }

    /// Those that can tell a record from the others. There is one link with each account.
    pub fn is_key(self, field: &str) -> bool {
        let keys: &[&str] = match self {
            Self::Account => &["name", "registration_number", "vat_number", "website"],
            Self::Contact => &["last_name", "first_name"],
            Self::Address => &["kind", "line1", "postal_code", "city", "country"],
            Self::Email | Self::Phone => &["value", "kind"],
            Self::Link => &["account_id"],
        };
        keys.contains(&field)
    }

    /// The fields without which nothing is saved.
    fn required(self) -> &'static [&'static str] {
        match self {
            Self::Account => &["name"],
            Self::Contact => &["last_name"],
            Self::Address => &["kind", "line1", "city", "country"],
            Self::Email | Self::Phone => &["kind", "value"],
            Self::Link => &["account_id"],
        }
    }

    pub fn requires(self, field: &str) -> bool {
        self.required().contains(&field)
    }

    pub fn is_own(self, field: &str) -> bool {
        self.columns().contains(&field)
    }

    /// The first field that is still to be filled in.
    pub fn lacks(self, values: &Map<String, Value>) -> Option<&'static str> {
        let is_empty = |field: &&&str| match values.get(**field) {
            None | Some(Value::Null) => true,
            Some(Value::String(text)) => text.trim().is_empty(),
            Some(_) => false,
        };
        self.required().iter().find(is_empty).copied()
    }

    /// Refuses what is not of the type of its field. The rest is checked when it is written.
    pub fn check(self, values: &Map<String, Value>) -> Result<()> {
        for (field, value) in values.iter().filter(|(field, _)| self.is_own(field)) {
            let refused = |why| Err(Error::invalid(why).on(field));
            match (field.as_str(), value) {
                (field, Value::Null) if self.required().contains(&field) => {
                    return Err(Error::invalid(Common::Required).on(field));
                }
                (_, Value::Null) => {}
                ("is_primary", Value::Bool(_)) => {}
                ("is_primary", _) => return refused(Schemas::BooleanExpected),
                ("latitude" | "longitude", Value::Number(_)) => {}
                ("latitude" | "longitude", _) => return refused(Schemas::NumberExpected),
                (name, value) if name.ends_with("_id") => {
                    let id = value.as_str().map(Uuid::parse_str);
                    if !matches!(id, Some(Ok(_))) {
                        return refused(Schemas::UnknownRecord);
                    }
                }
                ("status", value) => {
                    let known = serde_json::from_value::<crm_accounts::Status>(value.clone());
                    if known.is_err() {
                        return refused(Schemas::UnknownValue);
                    }
                }
                (_, Value::String(_)) => {}
                _ => return refused(Schemas::TextExpected),
            }
        }
        Ok(())
    }

    /// Its own fields among these, as the database has them once they are saved: the same
    /// value is always written the same way. Without the empty ones.
    pub fn kept(self, values: &Map<String, Value>) -> Result<Map<String, Value>> {
        self.check(values)?;
        let text = |field: &str| {
            let text = values.get(field).and_then(Value::as_str);
            text.map(str::trim).filter(|text| !text.is_empty())
        };
        let country = text("country").map(str::to_ascii_uppercase);
        let mut kept = Map::new();
        for field in self.columns() {
            if let Some(value @ (Value::Bool(_) | Value::Number(_))) = values.get(*field) {
                kept.insert((*field).to_owned(), value.clone());
            }
            let Some(value) = text(field) else {
                continue;
            };
            let number = [Kind::RegistrationNumber, Kind::VatNumber, Kind::PostalCode];
            let number = number.into_iter().find(|kind| kind.column() == *field);
            let value = match (number, *field) {
                (Some(kind), _) => {
                    let written = Written {
                        value: Some(value),
                        country: country.as_deref(),
                    };
                    let written = written.check(kind, None);
                    let written = written.map_err(|why| Error::invalid(why).on(*field))?;
                    written.unwrap_or_default()
                }
                (None, "country") => value.to_ascii_uppercase(),
                (None, "value") if self == Self::Email => {
                    normalized_email(value).map_err(|error| error.on("value"))?
                }
                (None, name) if name.ends_with("_id") => value.to_ascii_lowercase(),
                _ => value.to_owned(),
            };
            kept.insert((*field).to_owned(), value.into());
        }
        Ok(kept)
    }

    /// The fields of a tenant go under [`EXTENDED`], as the screens send them.
    fn sent(self, values: &Map<String, Value>) -> Values {
        let mut all = Values::new();
        let mut extended = Map::new();
        for (key, value) in values {
            let to = match self.is_own(key) {
                true => &mut all,
                false => &mut extended,
            };
            to.insert(key.clone(), value.clone());
        }
        all.insert(EXTENDED.to_owned(), extended.into());
        all
    }

    /// What a new one is made of: an empty field is one that is not there.
    fn input<T: DeserializeOwned>(self, values: &Map<String, Value>) -> Result<T> {
        if let Some(field) = self.lacks(values) {
            return Err(Error::invalid(Common::Required).on(field));
        }
        let mut sent = self.sent(values);
        sent.retain(|_, value| !value.is_null());
        records::input(&sent)
    }

    /// Those that are there among these, whoever sees them, by id.
    pub async fn read(
        self,
        tx: &mut TenantTx,
        definition: Option<&Definition>,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, State>> {
        let table = self.table();
        let mut extended = table.read_all(tx, ids, definition).await?;
        let columns = self.columns().iter();
        let columns: Vec<_> = columns.map(|name| format!("'{name}', {name}")).collect();
        let archived = match self.parent() {
            None => "archived_at IS NOT NULL",
            Some(_) => "false",
        };
        // The names are those of the code, never what someone typed.
        let rows: Vec<Found> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, {archived}, jsonb_strip_nulls(jsonb_build_object({}))
                 FROM {} WHERE id = ANY ($1)",
            columns.join(", "),
            table.name
        )))
        .bind(ids)
        .fetch_all(tx.conn())
        .await?;
        let states = rows.into_iter().map(|(id, archived, Json(mut values))| {
            values.extend(extended.remove(&id).unwrap_or_default());
            (id, State { archived, values })
        });
        Ok(states.collect())
    }

    /// The ids of the rows of a record, the oldest first.
    pub async fn rows(self, tx: &mut TenantTx, parent: Uuid) -> Result<Vec<Uuid>> {
        let Some(owner) = &self.table().owner else {
            return Ok(Vec::new());
        };
        let (table, owner) = (self.table().name, owner.key);
        Ok(sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT id FROM {table} WHERE {owner} = $1 ORDER BY id"
        )))
        .bind(parent)
        .fetch_all(tx.conn())
        .await?)
    }

    /// Makes a record with these rows, which the rules of the tenant see with it.
    pub async fn create(
        self,
        tx: &mut TenantTx,
        id: Uuid,
        values: &Map<String, Value>,
        along: Vec<Along>,
    ) -> Result<()> {
        match self {
            Self::Account => {
                let mut values = values.clone();
                let status = values.entry("status").or_insert(Value::Null);
                if status.is_null() {
                    // As in the form of the screens.
                    *status = "prospect".into();
                }
                crm_accounts::create_as(tx, id, self.input(&values)?).await?;
                for one in along {
                    one.add(tx, id).await?;
                }
            }
            Self::Contact => {
                let mut new = crm_contacts::NewContact {
                    contact: self.input(values)?,
                    emails: Vec::new(),
                    phones: Vec::new(),
                    account: None,
                };
                let mut others = Vec::new();
                // By the name that an error gives to each: `emails[0]`, `account`.
                let mut given = HashMap::new();
                for one in along {
                    let input = |error| one.told(error);
                    let name = match one.of {
                        Self::Email => {
                            new.emails.push(one.of.input(&one.values).map_err(input)?);
                            format!("emails[{}]", new.emails.len() - 1)
                        }
                        Self::Phone => {
                            new.phones.push(one.of.input(&one.values).map_err(input)?);
                            format!("phones[{}]", new.phones.len() - 1)
                        }
                        Self::Link if new.account.is_none() => {
                            new.account = Some(one.of.input(&one.values).map_err(input)?);
                            "account".to_owned()
                        }
                        _ => {
                            others.push(one);
                            continue;
                        }
                    };
                    given.insert(name, one);
                }
                let created = crm_contacts::create_as(tx, id, new).await;
                created.map_err(|error| {
                    let field = error.field().unwrap_or_default().to_owned();
                    let (row, field) = field.split_once('.').unwrap_or((&field, ""));
                    match given.get(row) {
                        Some(one) => one.told(error.on(field)),
                        None => error,
                    }
                })?;
                for one in others {
                    one.add(tx, id).await?;
                }
            }
            _ => return Err(not_a_record(self)),
        }
        Ok(())
    }

    /// Changes these fields of a record. Nothing is said if they already have these values.
    pub async fn update(
        self,
        tx: &mut TenantTx,
        id: Uuid,
        values: &Map<String, Value>,
    ) -> Result<()> {
        self.check(values)?;
        let sent = self.sent(values);
        match self {
            Self::Account => crm_accounts::write(tx, Some(id), &sent).await?,
            Self::Contact => crm_contacts::write(tx, Some(id), &sent).await?,
            _ => return Err(not_a_record(self)),
        };
        Ok(())
    }

    pub async fn archive(self, tx: &mut TenantTx, id: Uuid) -> Result<()> {
        match self {
            Self::Account => drop(crm_accounts::set_archived(tx, id, true).await?),
            Self::Contact => drop(crm_contacts::set_archived(tx, id, true).await?),
            _ => return Err(not_a_record(self)),
        }
        Ok(())
    }

    /// Adds a row to a record.
    pub async fn add(
        self,
        tx: &mut TenantTx,
        at: (Uuid, Uuid),
        values: &Map<String, Value>,
    ) -> Result<()> {
        self.check(values)?;
        match self {
            Self::Address => {
                crm_accounts::add_address_as(tx, at, self.input(values)?).await?;
            }
            Self::Email => drop(EMAILS.add_as(tx, at, self.input(values)?).await?),
            Self::Phone => drop(PHONES.add_as(tx, at, self.input(values)?).await?),
            Self::Link => crm_contacts::link_as(tx, at, self.input(values)?).await?,
            _ => return Err(not_a_row(self)),
        }
        Ok(())
    }

    /// Changes these fields of a row. Returns whether anything did.
    pub async fn change(
        self,
        tx: &mut TenantTx,
        (parent, id): (Uuid, Uuid),
        values: &Map<String, Value>,
    ) -> Result<bool> {
        self.check(values)?;
        let definition = self.table().definition(tx).await?;
        let mut there = self.read(tx, definition.as_ref(), &[id]).await?;
        let current = there.remove(&id).ok_or(Error::NotFound)?.values;
        let mut whole = current.clone();
        whole.extend(values.clone());
        whole.retain(|_, value| !value.is_null());
        // A field that waits for someone to approve it is not told from here.
        if whole == current {
            return Ok(false);
        }
        match self {
            Self::Address => {
                let input = self.input(&whole)?;
                crm_accounts::update_address(tx, (parent, id), input, None).await?;
            }
            Self::Email => drop(
                EMAILS
                    .change(tx, (parent, id), self.input(&whole)?, None)
                    .await?,
            ),
            Self::Phone => drop(
                PHONES
                    .change(tx, (parent, id), self.input(&whole)?, None)
                    .await?,
            ),
            Self::Link => {
                // It leads to the same account: another one is another link.
                let account = current.get("account_id").and_then(Value::as_str);
                let account = account.and_then(|id| id.parse().ok());
                let account = account.ok_or(Error::NotFound)?;
                whole.remove("account_id");
                let mut sent = self.sent(&whole);
                sent.retain(|_, value| !value.is_null());
                let input = records::input(&sent)?;
                crm_contacts::update_link(tx, (parent, account), input, None).await?;
            }
            _ => return Err(not_a_row(self)),
        }
        Ok(true)
    }

    /// Nobody is there to say which row takes what this one alone had: the oldest does.
    pub async fn remove(self, tx: &mut TenantTx, (parent, id): (Uuid, Uuid)) -> Result<()> {
        match self {
            Self::Address => crm_accounts::remove_address(tx, parent, id, &Heirs::Oldest).await,
            Self::Email => EMAILS.remove(tx, (parent, id), &Heirs::Oldest).await,
            Self::Phone => PHONES.remove(tx, (parent, id), &Heirs::Oldest).await,
            Self::Link => {
                let mut there = self.read(tx, None, &[id]).await?;
                let account = there.remove(&id).ok_or(Error::NotFound)?;
                let account = account.values.get("account_id").and_then(Value::as_str);
                let account = account.and_then(|id| id.parse().ok());
                crm_contacts::unlink(tx, parent, account.ok_or(Error::NotFound)?, &Heirs::Oldest)
                    .await
            }
            _ => Err(not_a_row(self)),
        }
    }

    /// One that is archived is never changed by a message, and that one is told.
    pub fn archived(self, id: Uuid) -> StepFailure {
        StepFailure::Archived {
            object: self.object().name.to_owned(),
            id,
        }
    }
}

fn not_a_record(base: Base) -> Error {
    Error::Internal(format!("{base:?} is a row of a record"))
}

fn not_a_row(base: Base) -> Error {
    Error::Internal(format!("{base:?} is a record"))
}

#[cfg(test)]
mod tests {
    use crm_kernel::IN_CHARGE;
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn each_table_is_found_by_its_name_and_its_rows_go_to_a_record() {
        for one in Base::ALL {
            assert_eq!(Base::of(one.table().target), Some(one));
            assert_eq!(one.table().owner.is_some(), one.parent().is_some());
            // What it reads is among what every record has.
            let known = |name: &&str| one.table().columns.iter().any(|own| own.key == *name);
            assert!(one.columns().iter().all(known), "{one:?}");
            assert!(one.required().iter().all(|name| one.is_own(name)));
        }
        assert_eq!(Base::of("m_sales.order"), None);
        assert_eq!(Base::Contact.object().name, "contact");
        assert_eq!(Base::Address.object().name, "account");
        assert!(Base::Account.is_own(IN_CHARGE.key));
    }

    #[test]
    fn a_number_is_looked_for_as_it_is_saved() {
        let given = json!({ "name": " Acme ", "country": "fr", "website": "",
                            "registration_number": "732 829 320", "size": 3 });
        let kept = json!({ "name": "Acme", "country": "FR", "registration_number": "732829320" });
        assert_eq!(
            Value::Object(Base::Account.kept(&object(given)).unwrap()),
            kept
        );
        let wrong = object(json!({ "country": "FR", "registration_number": "732 829 321" }));
        let error = Base::Account.kept(&wrong).unwrap_err();
        assert_eq!(error.field(), Some("registration_number"));
        let email = object(json!({ "kind": "work", "value": " Ada@Example.COM " }));
        assert_eq!(
            Base::Email.kept(&email).unwrap()["value"],
            "ada@example.com"
        );
    }

    #[test]
    fn what_is_not_of_its_type_is_refused_with_its_field() {
        let refused = |one: Base, value| {
            let error = one.check(&object(value)).unwrap_err();
            (
                error.field().unwrap().to_owned(),
                error.reason().unwrap()["reason"].clone(),
            )
        };
        let status = refused(Base::Account, json!({ "status": "friend" }));
        assert_eq!(status, ("status".to_owned(), json!("unknown_value")));
        let name = refused(Base::Account, json!({ "name": null }));
        assert_eq!(name, ("name".to_owned(), json!("required")));
        let main = refused(Base::Address, json!({ "is_primary": "yes" }));
        assert_eq!(main, ("is_primary".to_owned(), json!("boolean_expected")));
        let parent = refused(Base::Account, json!({ "parent_id": "Acme" }));
        assert_eq!(parent, ("parent_id".to_owned(), json!("unknown_record")));
        // What the tenant added is checked with the rest of its fields.
        let own = object(json!({ "website": null, "size": [] }));
        assert!(Base::Account.check(&own).is_ok());
    }

    #[test]
    fn the_fields_of_the_tenant_go_apart() {
        let values = object(json!({ "last_name": "Byron", "badge": "A-1" }));
        assert_eq!(
            Value::Object(Base::Contact.sent(&values)),
            json!({ "last_name": "Byron", "extended": { "badge": "A-1" } })
        );
        assert_eq!(Base::Contact.lacks(&values), None);
        assert_eq!(Base::Contact.lacks(&Map::new()), Some("last_name"));
    }
}
