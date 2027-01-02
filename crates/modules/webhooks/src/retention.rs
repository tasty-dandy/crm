//! How long the messages of each service are kept as they came, and what is done then with
//! what they have about people: see [`crm_kernel::events::Judged`] for the rest.
//!
//! - Each service has its own duration, 90 days unless someone says otherwise, and never
//!   « for ever ». The tenant can set the longest one that it allows.
//! - What is about people is told by the marks of the version of the contract that a message
//!   follows, and by what this contract does not describe.
//! - Once any of it changes, the messages already received are judged again, by small parts:
//!   see [`keep_messages`]. Whoever makes the change is told first how many there are.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::State;
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::events::{
    self, FIELDS, Judged, Keeping, MarksChange, MessageEnd, MessagesTouched, Methods, Personal,
    Touched,
};
use crm_kernel::http::Json;
use crm_kernel::{
    Context, Db, Error, Permission, Result, SettingsLock, SettingsState, TenantTx, uses,
};
use crm_openapi::personal::{marks_of, personal};
use crm_openapi::reading::{self, File};
use crm_openapi::{compare, document};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use ts_rs::TS;
use uuid::Uuid;

use crate::store::{self, Marks, MethodSource, Service};
use crate::{Contract, LIMITS, Reason, SERVICES, VERSIONS, objects};

/// Of a service that nobody gave one.
pub const USUAL_DAYS: i32 = 90;
/// Nobody types more: the dates of the database have an end too.
const MAX_DAYS: i32 = 36_500;
/// The only row of its table, everywhere.
pub const LIMIT: Uuid = Uuid::from_u128(0x019f_0000_0000_7000_8000_0000_0000_0011);
/// How long a part of the work takes, about.
const TURN: Duration = Duration::from_millis(500);
const FIELD: &str = "retention";

pub fn usual(max: Option<i32>) -> Keeping {
    Keeping {
        days: max.map_or(USUAL_DAYS, |max| max.min(USUAL_DAYS)),
        action: MessageEnd::Anonymise,
    }
}

/// For how many days other modules keep what they received, as the messages are.
pub async fn usual_days(tx: &mut TenantTx) -> Result<i32> {
    Ok(usual(store::max_days(tx).await?).days)
}

/// A duration that someone typed.
fn checked_days(field: &'static str, days: Option<i32>) -> Result<i32> {
    let days = days.ok_or_else(|| Error::invalid(crm_kernel::Reason::Required).on(field))?;
    if !(1..=MAX_DAYS).contains(&days) {
        let refused = Reason::RetentionDays {
            min: 1,
            max: MAX_DAYS,
        };
        return Err(Error::invalid(refused).on(field));
    }
    Ok(days)
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookRetentionInput")]
pub struct RetentionInput {
    /// Always one: nothing is kept for ever.
    days: Option<i32>,
    action: MessageEnd,
}

impl RetentionInput {
    pub fn checked(self) -> Result<Keeping> {
        Ok(Keeping {
            days: checked_days(FIELD, self.days)?,
            action: self.action,
        })
    }
}

/// Refuses more than what the tenant allows.
pub fn within(keeping: Keeping, max: Option<i32>) -> Result<Keeping> {
    match max {
        Some(max) if keeping.days > max => {
            Err(Error::invalid(Reason::RetentionTooLong { max }).on(FIELD))
        }
        _ => Ok(keeping),
    }
}

/// What a service has that tells what becomes of its messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judging {
    service: Uuid,
    /// Of its contract, in the messages.
    key: String,
    keeping: Keeping,
    /// Names at the top of its messages that tell the CRM what they are.
    own: Vec<String>,
    versions: Vec<JudgingVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct JudgingVersion {
    name: String,
    contract: Uuid,
    marks: Marks,
}

/// The fields that say what a message is.
pub fn own_fields(
    (method, method_name): (MethodSource, &str),
    version: Option<(MethodSource, &str)>,
) -> Vec<String> {
    let all = std::iter::once((method, method_name)).chain(version);
    all.filter(|(source, _)| *source == MethodSource::Field)
        .map(|(_, name)| name.to_owned())
        .collect()
}

pub fn own_of(service: &Service) -> Vec<String> {
    let version = service.version_source.zip(service.version_name.as_deref());
    own_fields((service.method_source, &service.method_name), version)
}

impl Judging {
    pub fn of(id: Uuid, service: &Service) -> Self {
        let versions = service.taken().map(|version| JudgingVersion {
            name: version.name.clone(),
            contract: version.contract_id,
            marks: version.personal.0.clone(),
        });
        Self {
            service: id,
            key: service.contract_key.clone(),
            keeping: service.keeping(),
            own: own_of(service),
            versions: versions.collect(),
        }
    }

    /// What is about people in the messages of this version.
    pub fn marks(&self, version: &str) -> Option<&Marks> {
        Some(&self.version(Some(version))?.marks)
    }

    pub fn own(&self) -> &[String] {
        &self.own
    }

    fn version(&self, name: Option<&str>) -> Option<&JudgingVersion> {
        let name = name?;
        self.versions.iter().find(|version| version.name == name)
    }

    /// In short, what the messages of this version are judged with. `None`: nothing is
    /// known of them any more but how long they are kept.
    fn rule(&self, version: Option<&JudgingVersion>) -> String {
        let Keeping { days, action } = self.keeping;
        let told = match version {
            Some(JudgingVersion {
                contract, marks, ..
            }) => serde_json::json!([days, action, contract, marks, self.own]),
            None => serde_json::json!([days, action]),
        };
        hex::encode(&Sha256::digest(told.to_string())[..16])
    }

    /// What becomes of a message of this version. `found`: what is about people in it.
    pub fn judged(&self, version: Option<&str>, found: Option<Personal>) -> Judged {
        let version = self.version(version);
        Judged {
            rule: self.rule(version),
            keeping: self.keeping,
            personal: match version {
                Some(_) => found,
                None => Some(Personal::whole()),
            },
        }
    }
}

/// What is about people in a message. It takes a while for a big one.
pub fn found(
    contract: &Contract,
    method: &str,
    marks: &Marks,
    own: &[String],
    message: &document::Node,
) -> Option<Personal> {
    let own = own.iter().map(String::as_str);
    let known: Vec<&str> = FIELDS.into_iter().chain(own).collect();
    personal(contract, method, marks, message, &known)
}

/// The same in a message that was kept, from its text.
pub async fn look(
    contract: Arc<Contract>,
    method: String,
    marks: Marks,
    own: Vec<String>,
    text: Option<String>,
) -> Result<Option<Personal>> {
    // Too big to be read again.
    let Some(text) = text else {
        return Ok(Some(Personal::whole()));
    };
    // Apart: everyone else would wait.
    let walk = move || match document::message(&text) {
        Some(message) => found(&contract, &method, &marks, &own, &message),
        None => Some(Personal::whole()),
    };
    let walked = tokio::task::spawn_blocking(walk).await;
    walked.map_err(|error| Error::Internal(error.to_string()))
}

/// Does a part of what there is to do with the messages received, and says whether there
/// was any.
pub async fn keep_messages(tx: &mut TenantTx) -> Result<bool> {
    if !events::take_care(tx).await? {
        // Someone else does it.
        return Ok(false);
    }
    // In a copy, what is being changed is not what there will be.
    let is_changing = crm_kernel::settings_lock(tx).await?.in_batch.is_none();
    if !is_changing && judge(tx).await? {
        return Ok(true);
    }
    events::handle_due(tx).await
}

/// Those that were judged with other settings than now.
async fn judge(tx: &mut TenantTx) -> Result<bool> {
    let services = store::kept(tx).await?;
    for service in &services {
        for name in events::versions_known(tx, &service.key).await? {
            let version = service.version(name.as_deref());
            let rule = service.rule(version);
            let Some(version) = version else {
                let (id, name) = (service.service, name.as_deref());
                if events::judge_dates(tx, id, name, &rule, service.keeping).await? {
                    return Ok(true);
                }
                continue;
            };
            let left = events::to_judge(tx, service.service, name.as_deref(), &rule).await?;
            if !left.is_empty() {
                judge_these(tx, service, version, left).await?;
                return Ok(true);
            }
        }
    }
    // Those of the services that are gone.
    let ids: Vec<Uuid> = services.iter().map(|service| service.service).collect();
    events::judge_left(tx, &ids, usual(None)).await
}

async fn judge_these(
    tx: &mut TenantTx,
    service: &Judging,
    version: &JudgingVersion,
    messages: Vec<events::ToJudge>,
) -> Result<()> {
    let start = Instant::now();
    let files = store::contract(tx, version.contract).await?.files.0;
    let (_, contract) = reading::again::<Contract>(files).await?;
    let contract = Arc::new(contract);
    let identifiers = store::identifiers(tx, service.service, &version.name).await?;
    for message in messages {
        let personal = match &message.method {
            _ if message.erased => None,
            None => Some(Personal::whole()),
            Some(method) => {
                let text = events::message_sent(tx, message.event).await?;
                let (contract, method) = (contract.clone(), method.clone());
                let (marks, own) = (version.marks.clone(), service.own.clone());
                look(contract, method, marks, own, text).await?
            }
        };
        // What was worked out with another script than now may come from anything.
        let identifying = message.identifying.as_ref().map(|then| {
            let method = message.method.as_deref().unwrap_or_default();
            match identifiers.get(method) {
                Some(now) if now.expression == then.expression => now.personal,
                _ => then.personal || !marks_of(&contract, method, &version.marks).is_empty(),
            }
        });
        let judged = service.judged(Some(&version.name), personal);
        events::judge(tx, message.event, &judged, identifying).await?;
        if start.elapsed() > TURN {
            break;
        }
    }
    Ok(())
}

/// The contracts that are asked for, each one read once.
type Contracts = HashMap<Uuid, Contract>;

/// The messages received that such a change concerns.
async fn touched(
    tx: &mut TenantTx,
    before: &[Judging],
    after: &[Judging],
    contracts: &Contracts,
) -> Result<MessagesTouched> {
    let mut all = Vec::new();
    for service in after {
        // One that comes back is a new one: nothing came to it.
        let Some(former) = before.iter().find(|one| one.service == service.service) else {
            continue;
        };
        if former == service {
            continue;
        }
        for name in events::versions_known(tx, &service.key).await? {
            all.extend(changes(former, service, name.as_deref(), contracts));
        }
    }
    events::touched(tx, &all).await
}

/// What changes for the messages of a version.
fn changes(
    before: &Judging,
    after: &Judging,
    version: Option<&str>,
    contracts: &Contracts,
) -> Vec<Touched> {
    let mut methods: BTreeMap<(bool, bool), Vec<String>> = BTreeMap::new();
    if let (Some(former), Some(now)) = (before.version(version), after.version(version)) {
        let own = before.own.iter().any(|name| !after.own.contains(name));
        if former != now || own {
            let (old, new) = (&contracts[&former.contract], &contracts[&now.contract]);
            let described = match former.contract == now.contract {
                true => BTreeSet::new(),
                false => described_otherwise(old, new),
            };
            let names = old.methods.iter().chain(&new.methods);
            let names: BTreeSet<&String> = names.map(|method| &method.name).collect();
            for name in names {
                let old = marks_of(old, name, &former.marks);
                let new = marks_of(new, name, &now.marks);
                if own || old != new || described.contains(name) {
                    let change = (!new.is_empty(), is_more(&old, &new));
                    methods.entry(change).or_default().push(name.clone());
                }
            }
        }
    }
    let touched = |methods, marks| Touched {
        service: after.service,
        version: version.map(str::to_owned),
        methods,
        days: after.keeping.days,
        marks,
    };
    let mut all = Vec::new();
    if before.keeping != after.keeping {
        let others = methods.values().flatten().cloned().collect();
        all.push(touched(Methods::AllBut(others), None));
    }
    for ((left, more), names) in methods {
        let marks = MarksChange { left, more };
        all.push(touched(Methods::Only(names), Some(marks)));
    }
    all
}

/// The methods of which a contract does not describe the same fields any more.
fn described_otherwise(before: &Contract, after: &Contract) -> BTreeSet<String> {
    let compared = compare::compare(before, after);
    let fields = compared.fields.into_iter().flat_map(|field| field.methods);
    let gone = compared.removed.into_iter().chain(compared.added);
    gone.chain(fields).collect()
}

/// Whether something is marked, that was not.
fn is_more(before: &Marks, after: &Marks) -> bool {
    after.iter().any(|(model, now)| match before.get(model) {
        None => true,
        Some(had) if had.is_empty() => false,
        Some(had) => now.is_empty() || !now.is_subset(had),
    })
}

/// The same for settings that go to the production.
pub async fn touched_by_settings(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<MessagesTouched> {
    let (former, now) = (kept_in(before)?, kept_in(after)?);
    if former == now {
        return Ok(MessagesTouched::default());
    }
    let mut contracts = Contracts::new();
    for state in [before, after] {
        for row in state.get(crate::CONTRACTS).into_iter().flatten() {
            let id: Uuid = serde_json::from_value(row["id"].clone())?;
            if let Entry::Vacant(missing) = contracts.entry(id) {
                let files: Vec<File> = serde_json::from_value(row["files"].clone())?;
                missing.insert(reading::again::<Contract>(files).await?.1);
            }
        }
    }
    touched(tx, &former, &now, &contracts).await
}

/// The services of settings that are not in use here.
fn kept_in(state: &SettingsState) -> Result<Vec<Judging>> {
    fn read<T: serde::de::DeserializeOwned>(row: &Value, key: &str) -> Result<T> {
        Ok(serde_json::from_value(row[key].clone())?)
    }
    let rows = |table: &str| state.get(table).map(Vec::as_slice).unwrap_or_default();
    let service = |row: &Value| {
        let versions = (rows(VERSIONS).iter())
            .filter(|version| version["service_id"] == row["id"] && version["removed"] != true);
        let mut versions = versions
            .map(|version| {
                Ok(JudgingVersion {
                    name: read(version, "name")?,
                    contract: read(version, "contract_id")?,
                    marks: read(version, "personal")?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        versions.sort_by(|a, b| (a.name.len(), &a.name).cmp(&(b.name.len(), &b.name)));
        let (source, name): (Option<MethodSource>, Option<String>) =
            (read(row, "version_source")?, read(row, "version_name")?);
        let method_name: String = read(row, "method_name")?;
        Ok(Judging {
            service: read(row, "id")?,
            key: read(row, "contract_key")?,
            keeping: Keeping {
                days: read(row, "retention_days")?,
                action: read(row, "retention_action")?,
            },
            own: own_fields(
                (read(row, "method_source")?, &method_name),
                source.zip(name.as_deref()),
            ),
            versions,
        })
    };
    rows(SERVICES).iter().map(service).collect()
}

/// Refuses settings where a service keeps its messages longer than the tenant allows.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let rows = |table: &str| settings.get(table).into_iter().flatten();
    let Some(max) = rows(LIMITS).find_map(|row| row["max_days"].as_i64()) else {
        return Ok(());
    };
    let is_longer = |row: &&Value| row["retention_days"].as_i64() > Some(max);
    match rows(SERVICES).find(is_longer) {
        None => Ok(()),
        Some(row) => Err(Error::conflict(Reason::RetentionTooLongFor {
            service: row["name"].as_str().unwrap_or_default().to_owned(),
            max: max.try_into().unwrap_or(MAX_DAYS),
        })),
    }
}

/// Whether what is changed here is at once what the messages received meet: no copy is
/// there to try it first, and nobody is told later.
fn is_direct(lock: &SettingsLock) -> bool {
    lock.in_batch.is_some() && lock.any.is_none()
}

/// The services before a change.
pub struct Before {
    services: Vec<Judging>,
    /// Of their contracts: one that is not used any more goes with the change.
    files: HashMap<Uuid, Vec<File>>,
}

impl Before {
    pub async fn of(tx: &mut TenantTx, id: Uuid) -> Result<Self> {
        let service = store::service(tx, id).await?;
        let mut files = HashMap::new();
        for version in service.taken() {
            let id = version.contract_id;
            files.insert(id, store::contract(tx, id).await?.files.0);
        }
        Ok(Self {
            services: vec![Judging::of(id, &service)],
            files,
        })
    }
}

/// The messages already received that a change just made in this transaction concerns.
/// `None` in a copy: it is told once the change goes to the production.
async fn touched_now(tx: &mut TenantTx, before: &Before) -> Result<Option<MessagesTouched>> {
    if !is_direct(&crm_kernel::settings_lock(tx).await?) {
        return Ok(None);
    }
    let Before {
        services: before,
        files,
    } = before;
    let after: Vec<Judging> = (store::kept(tx).await?.into_iter())
        .filter(|now| before.iter().any(|one| one.service == now.service))
        .collect();
    let changed = (before.iter())
        .filter(|one| !after.contains(one))
        .flat_map(|one| {
            let now = after.iter().find(|now| now.service == one.service);
            one.versions
                .iter()
                .chain(now.into_iter().flat_map(|now| &now.versions))
        });
    let ids: BTreeSet<Uuid> = changed.map(|version| version.contract).collect();
    let mut contracts = Contracts::new();
    for id in ids {
        let files = match files.get(&id) {
            Some(files) => files.clone(),
            None => store::contract(tx, id).await?.files.0,
        };
        contracts.insert(id, reading::again::<Contract>(files).await?.1);
    }
    Ok(Some(touched(tx, before, &after, &contracts).await?))
}

/// Refuses a change that concerns messages already received, unless whoever makes it knows.
/// To be asked once it is made, before it is kept.
pub async fn check_confirmed(tx: &mut TenantTx, before: &Before, confirmed: bool) -> Result<()> {
    if confirmed {
        return Ok(());
    }
    match touched_now(tx, before).await? {
        Some(messages) if !messages.is_empty() => {
            Err(Error::conflict(Reason::RetentionConfirm { messages }))
        }
        _ => Ok(()),
    }
}

/// What is changed here. The screens have something to do for each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "WebhookLimitAction")]
pub enum LimitAction {
    SaveMaximum,
}

/// The longest that the tenant lets its services keep their messages.
#[derive(Serialize, TS)]
#[ts(export, rename = "WebhookLimit")]
pub struct Limit {
    /// `null`: it set none.
    max_days: Option<i32>,
    /// What a new service has.
    usual_days: i32,
    save: Action<LimitAction>,
}

pub async fn limit(tx: &mut TenantTx) -> Result<Limit> {
    let max_days = store::max_days(tx).await?;
    let lock = crm_kernel::settings_lock(tx).await?;
    let names = Names::new("Enregistrer", "Save", "Guardar", "Speichern", "Salva");
    Ok(Limit {
        max_days,
        usual_days: usual(max_days).days,
        save: Action::new(LimitAction::SaveMaximum, names, lock.any.as_ref()),
    })
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "WebhookLimitInput")]
pub struct LimitInput {
    /// `null`: none.
    max_days: Option<i32>,
    /// Whoever asks knows which services change, and how many messages.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    confirmed: bool,
}

/// A service that keeps its messages longer than a new maximum.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "WebhookAbove")]
pub struct Above {
    pub id: Uuid,
    pub name: String,
    pub days: i32,
}

/// The services above the new maximum are brought to it, once whoever asks knows which.
pub async fn set_limit(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<LimitInput>,
) -> Result<Json<Limit>> {
    let max = match input.max_days {
        None => None,
        typed => Some(checked_days("max_days", typed)?),
    };
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    uses::lock(&mut tx).await?;
    let before = Before {
        services: store::kept(&mut tx).await?,
        files: HashMap::new(),
    };
    store::set_max_days(&mut tx, max).await?;
    let above = match max {
        Some(max) => store::bring_to(&mut tx, max).await?,
        None => Vec::new(),
    };
    if !above.is_empty() && !input.confirmed {
        let messages = touched_now(&mut tx, &before).await?;
        let reason = Reason::RetentionAbove {
            services: above,
            messages,
        };
        return Err(Error::conflict(reason).on("max_days"));
    }
    let limit = limit(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(limit))
}

/// Of the events of the maximum.
pub fn limit_event(before: Option<i32>, after: Option<i32>) -> Option<events::EventType> {
    match (before, after) {
        (None, Some(_)) => Some(objects::LIMIT_CREATED),
        (Some(before), Some(after)) if before != after => Some(objects::LIMIT_UPDATED),
        (Some(_), None) => Some(objects::LIMIT_DELETED),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn marks(all: &[(&str, &[&str])]) -> Marks {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        (all.iter())
            .map(|(key, properties)| ((*key).to_owned(), names(properties)))
            .collect()
    }

    fn refusal<T>(result: Result<T>) -> String {
        let error = result.err().expect("refused");
        let reason = error.reason().and_then(|reason| reason["reason"].as_str());
        reason.unwrap_or_default().to_owned()
    }

    fn kept(days: i32, marked: Marks) -> Judging {
        Judging {
            service: Uuid::nil(),
            key: "shop".to_owned(),
            keeping: Keeping {
                days,
                action: MessageEnd::Anonymise,
            },
            own: vec!["_type".to_owned()],
            versions: vec![JudgingVersion {
                name: "v1".to_owned(),
                contract: Uuid::nil(),
                marks: marked,
            }],
        }
    }

    #[test]
    fn nothing_is_kept_for_ever() {
        let typed = |days| {
            let action = MessageEnd::Erase;
            RetentionInput { days, action }.checked()
        };
        assert_eq!(refusal(typed(None)), "required");
        for days in [0, -1, MAX_DAYS + 1] {
            assert_eq!(refusal(typed(Some(days))), "retention_days");
        }
        assert_eq!(typed(Some(1)).unwrap().days, 1);
        assert_eq!(usual(None).days, 90);
        assert_eq!(usual(Some(30)).days, 30);
        assert_eq!(usual(Some(365)).days, 90);
        let keeping = usual(None);
        assert!(within(keeping, Some(90)).is_ok());
        assert_eq!(refusal(within(keeping, Some(89))), "retention_too_long");
    }

    #[test]
    fn settings_above_the_maximum_are_refused() {
        let mut state = SettingsState::new();
        let service = json!({ "name": "Shop", "retention_days": 90 });
        state.insert(SERVICES.to_owned(), vec![service]);
        assert!(check_settings(&state).is_ok());
        for (max, ok) in [(90, true), (89, false)] {
            state.insert(LIMITS.to_owned(), vec![json!({ "max_days": max })]);
            assert_eq!(check_settings(&state).is_ok(), ok);
        }
    }

    #[test]
    fn a_message_is_judged_again_once_anything_changes() {
        let now = kept(90, marks(&[]));
        let rule = |kept: &Judging| kept.rule(kept.versions.first());
        assert_eq!(rule(&now), rule(&now.clone()));
        assert_ne!(rule(&now), rule(&kept(30, marks(&[]))));
        assert_ne!(rule(&now), rule(&kept(90, marks(&[("Client", &[])]))));
        assert_ne!(rule(&now), now.rule(None));
        // Nobody knows which version it follows: all of it is about people.
        let judged = now.judged(None, None);
        assert_eq!(judged.personal, Some(Personal::whole()));
        assert_eq!(now.judged(Some("v1"), None).personal, None);
        assert_eq!(
            now.judged(Some("v2"), None).personal,
            Some(Personal::whole())
        );
    }

    #[test]
    fn a_mark_more_is_told_from_a_mark_less() {
        let none = marks(&[]);
        let email = marks(&[("Client", &["email"])]);
        let both = marks(&[("Client", &["email", "name"])]);
        let whole = marks(&[("Client", &[])]);
        for (before, after, more) in [
            (&none, &email, true),
            (&email, &both, true),
            (&both, &whole, true),
            (&whole, &both, false),
            (&both, &email, false),
            (&email, &none, false),
        ] {
            assert_eq!(is_more(before, after), more, "{before:?} {after:?}");
        }
    }

    #[test]
    fn a_change_says_which_messages_it_concerns() {
        let model = |key: &str| crate::Model {
            key: key.to_owned(),
            ..crate::Model::default()
        };
        let method = |name: &str, key: &str| crate::Method {
            name: name.to_owned(),
            documentation: None,
            body: Some(crate::Shape {
                models: vec![key.to_owned()],
                ..crate::Shape::default()
            }),
        };
        let contract = Contract {
            methods: vec![method("order", "Order"), method("ping", "Ping")],
            models: vec![model("Order"), model("Ping")],
            ..Contract::default()
        };
        let contracts = Contracts::from([(Uuid::nil(), contract)]);
        let told = |before: &Judging, after: &Judging, version| {
            let told = |one: Touched| {
                let (but, names) = match one.methods {
                    Methods::Only(names) => ("", names),
                    Methods::AllBut(names) => ("not ", names),
                };
                let marks = one.marks.map(|marks| (marks.left, marks.more));
                (format!("{but}{}", names.join(" ")), marks)
            };
            let all = changes(before, after, version, &contracts);
            all.into_iter().map(told).collect::<Vec<_>>()
        };
        let (now, order) = (kept(90, marks(&[])), marks(&[("Order", &[])]));
        assert!(told(&now, &now, Some("v1")).is_empty());
        // Only the dates change.
        let shorter = kept(30, marks(&[]));
        assert_eq!(
            told(&now, &shorter, Some("v1")),
            [("not ".to_owned(), None)]
        );
        assert_eq!(told(&now, &shorter, None), [("not ".to_owned(), None)]);
        // Only the methods with this model.
        let marked = kept(90, order.clone());
        let more = [("order".to_owned(), Some((true, true)))];
        assert_eq!(told(&now, &marked, Some("v1")), more);
        assert!(told(&now, &marked, None).is_empty());
        let less = [("order".to_owned(), Some((false, false)))];
        assert_eq!(told(&marked, &now, Some("v1")), less);
        let both = told(&now, &kept(30, order), Some("v1"));
        assert_eq!(both, [("not order".to_owned(), None), more[0].clone()]);
    }
}
