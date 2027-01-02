//! The forms that a tenant sets, and whether each one is open here.

use std::collections::{HashMap, HashSet};

use crm_kernel::culture::{self, Labels};
use crm_kernel::events;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Reason as Common, Result, SettingsState, TenantTx, Whole};
use crm_schemas::{
    BusinessEventInput, DUPLICATE_RULE, HEARD, SENT, Table, block_of, is_key, property_key,
};
use crm_transactions::{LinkedTable, row_field};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::asking::{Record, gone};
use crate::form::{Form, FormInput, MAX_KEY, event_key, event_labels, site_address};
use crate::objects::{FORM_CREATED, FORM_DELETED, FORM_UPDATED, OPENING_UPDATED};
use crate::{FORM, FORMS, Reason};

const COLUMNS: &str = "id, module, key, labels, object, rule, event, questions, presets, \
                       languages, thanks, page, closed, consent, campaign, version";
/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";
const MAX_SITES: usize = 50;

/// Those that are not archived.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Form>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM public_forms.forms f
         WHERE public_forms.is_live(module, object) ORDER BY module, id"
    );
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Form> {
    let mut all = all(tx).await?.into_iter();
    all.find(|form| form.id == id).ok_or(Error::NotFound)
}

pub async fn create(
    tx: &mut TenantTx,
    known: &'static [Table],
    module: &str,
    key: &str,
    input: FormInput,
) -> Result<Form> {
    crm_schemas::check_module(tx, module).await?;
    check_key(tx, key).await?;
    let (input, record) = checked(tx, module, input).await?;
    let event = BusinessEventInput {
        module: module.to_owned(),
        workflow: None,
        key: event_key(key),
        labels: event_labels(&input.labels),
        roles: Vec::new(),
    };
    let fields = record.mirrored(&input);
    let event = crm_schemas::make_mirrored(tx, known, event, &fields).await;
    // Its name is not typed by anyone: it comes from that of the form.
    let event = event.map_err(|error| error.on("key"))?;
    let form = made(Uuid::now_v7(), module, key, event.key, 1, input);
    save(tx, &form).await?;
    events::record(tx, FORM_CREATED, form.id).await?;
    Ok(form)
}

/// `version`: the one that was read.
pub async fn update(
    tx: &mut TenantTx,
    known: &'static [Table],
    id: Uuid,
    version: i32,
    input: FormInput,
) -> Result<Form> {
    let before = find(tx, id).await?;
    if before.version != version {
        let last = events::history(tx, id, None, 1).await?;
        let by = last.into_iter().next().and_then(|event| event.actor_name);
        return Err(Error::conflict(Reason::PublicFormChanged { by }));
    }
    let (input, record) = checked(tx, &before.module, input).await?;
    let (labels, fields) = (event_labels(&input.labels), record.mirrored(&input));
    let (module, key) = (before.module, before.key);
    let form = made(id, &module, &key, before.event, version + 1, input);
    save(tx, &form).await?;
    crm_schemas::keep_mirrored(tx, known, &form.event, labels, &fields).await?;
    events::record(tx, FORM_UPDATED, id).await?;
    Ok(form)
}

/// Its event goes with it, unless something listens to it: then nothing goes.
pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let form = find(tx, id).await?;
    for sql in [
        "DELETE FROM public_forms.openings WHERE id = $1",
        "DELETE FROM public_forms.deposits WHERE form_id = $1",
        "DELETE FROM public_forms.forms WHERE id = $1",
    ] {
        sqlx::query(sql).bind(id).execute(tx.conn()).await?;
    }
    crm_schemas::remove_mirrored(tx, &form.event).await?;
    events::record(tx, FORM_DELETED, id).await
}

fn made(id: Uuid, module: &str, key: &str, event: String, version: i32, input: FormInput) -> Form {
    Form {
        id,
        module: module.to_owned(),
        key: key.to_owned(),
        labels: input.labels,
        object: input.object,
        rule: input.rule,
        event,
        questions: input.questions,
        presets: input.presets,
        languages: input.languages,
        thanks: input.thanks,
        page: input.page,
        closed: input.closed,
        consent: input.consent,
        campaign: input.campaign,
        version,
    }
}

async fn save(tx: &mut TenantTx, form: &Form) -> Result<()> {
    let sql = format!(
        "INSERT INTO public_forms.forms ({COLUMNS})
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
         ON CONFLICT (id) DO UPDATE
             SET labels = EXCLUDED.labels, object = EXCLUDED.object, rule = EXCLUDED.rule,
                 questions = EXCLUDED.questions, presets = EXCLUDED.presets,
                 languages = EXCLUDED.languages, thanks = EXCLUDED.thanks,
                 page = EXCLUDED.page, closed = EXCLUDED.closed, consent = EXCLUDED.consent,
                 campaign = EXCLUDED.campaign, version = EXCLUDED.version"
    );
    sqlx::query(AssertSqlSafe(sql))
        .bind(form.id)
        .bind(&form.module)
        .bind(&form.key)
        .bind(Json(&form.labels))
        .bind(&form.object)
        .bind(&form.rule)
        .bind(&form.event)
        .bind(Json(&form.questions))
        .bind(Json(&form.presets))
        .bind(Json(&form.languages))
        .bind(form.thanks.as_ref().map(Json))
        .bind(&form.page)
        .bind(form.closed.as_ref().map(Json))
        .bind(form.consent.as_ref().map(Json))
        .bind(form.campaign)
        .bind(form.version)
        .execute(tx.conn())
        .await?;
    Ok(())
}

async fn check_key(tx: &mut TenantTx, key: &str) -> Result<()> {
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_KEY {
        Error::invalid(Common::TooLong { max: MAX_KEY })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(crm_schemas::Reason::KeyFormat)
    } else {
        // Even in an archived module.
        let taken = "SELECT EXISTS (SELECT FROM public_forms.forms WHERE key = $1)";
        let taken: bool = sqlx::query_scalar(taken)
            .bind(key)
            .fetch_one(tx.conn())
            .await?;
        if !taken {
            return Ok(());
        }
        let key = key.to_owned();
        Error::conflict(Reason::PublicFormKeyTaken { key })
    };
    Err(refused.on("key"))
}

/// Cleaned up. What it leads to exists, and its module can use it.
async fn checked(tx: &mut TenantTx, module: &str, input: FormInput) -> Result<(FormInput, Record)> {
    // Nothing that it relies on goes away meanwhile.
    uses::lock(tx).await?;
    let reference = culture::reference(tx).await?.language();
    let mut input = input.validated(reference)?;
    let record = Record::find(tx, &input.object).await?.ok_or_else(gone)?;
    let needs = crm_schemas::needs_of(tx, module).await?;
    let record = record.within(module, &needs);
    if !is_in_reach(module, &needs, &input.object) {
        let module = block_of(&input.object).to_owned();
        return Err(Error::invalid(Reason::RecordsOutOfReach { module }).on("object"));
    }
    if !finds(tx, &record, input.rule.as_deref()).await? {
        return Err(Error::invalid(Reason::UnknownDuplicateRule).on("rule"));
    }
    for (rank, question) in input.questions.iter().enumerate() {
        if record.field(&question.field).is_none() {
            let field = format!("questions[{rank}].field");
            return Err(Error::invalid(Reason::FieldNotAsked).on(field));
        }
    }
    input.presets = given(tx, &record, &input.presets).await?;
    Ok((input, record))
}

pub fn is_in_reach(module: &str, needs: &[String], object: &str) -> bool {
    let block = block_of(object);
    block == module || needs.iter().any(|need| need == block)
}

/// Whether this rule tells which of these records is the same one.
async fn finds(tx: &mut TenantTx, record: &Record, rule: Option<&str>) -> Result<bool> {
    let Some(rule) = rule else { return Ok(true) };
    let rules = rules(tx, record).await?;
    Ok(rules.iter().any(|(key, _)| key == rule))
}

/// The exact duplicate rules of some records, then those of the tables linked to them, each
/// with its name: `emails.email` is the rule `email` of the table `emails`.
pub async fn rules(tx: &mut TenantTx, record: &Record) -> Result<Vec<(String, Labels)>> {
    let mut all = Vec::new();
    if let Some(target) = target(record) {
        let own = crm_schemas::duplicate_rules_of(tx, target).await?;
        all.extend(own.into_iter().map(|rule| (rule.key, rule.labels)));
    }
    for linked in &record.linked {
        let LinkedTable { key, table, .. } = linked.table;
        for rule in crm_schemas::duplicate_rules_of(tx, table.target).await? {
            let labels = Labels::in_each(|language| {
                let rule = rule.labels.get(language).or_else(|| {
                    let mut any = rule.labels.iter();
                    any.next().map(|(_, name)| name)
                });
                format!("{} – {}", table.one.get(language), rule.unwrap_or_default())
            });
            all.push((format!("{key}.{}", rule.key), labels));
        }
    }
    Ok(all)
}

/// Name in the schemas of the table of these records.
pub fn target(record: &Record) -> Option<&'static str> {
    Some(record.record.object.properties.as_ref()?.target)
}

/// Values as a record takes them, each refusal with its field: `presets.extended.origin`.
async fn given(
    tx: &mut TenantTx,
    record: &Record,
    values: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    let on = |error: Error, key: &str| error.on(format!("presets.{key}"));
    let mut all = Map::new();
    for (key, value) in values {
        let field = record.field(key);
        let field = field.ok_or_else(|| on(Error::invalid(Reason::FieldNotAsked), key))?;
        let one = Map::from_iter([(key.clone(), value.clone())]);
        let checked = crate::answers::checked(tx, record, &one).await;
        let checked = checked.map_err(|error| on(error, &field.key))?;
        all.extend(checked);
    }
    Ok(all)
}

impl Form {
    /// The properties that it asks or gives. `linked`: the key of the table that they are of
    /// among those of its records, `None` for the records themselves.
    fn has_property(&self, linked: Option<&str>, key: &str) -> bool {
        let fields = self.questions.iter().map(|one| &one.field);
        let mut fields = fields.chain(self.presets.keys());
        fields.any(|field| match row_field(field) {
            Some((table, field)) => linked == Some(table) && property_key(field) == Some(key),
            None => linked.is_none() && property_key(field) == Some(key),
        })
    }

    /// The same for the rule that finds its records.
    fn has_rule(&self, linked: Option<&str>, key: &str) -> bool {
        let rule = self.rule.as_deref();
        match linked {
            Some(table) => rule.and_then(|rule| rule.split_once('.')) == Some((table, key)),
            None => rule == Some(key),
        }
    }

    fn usage(self) -> Usage {
        Usage {
            object: FORM,
            id: self.id,
            labels: self.labels,
        }
    }
}

/// The forms that rely on a setting.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, PROPERTY | DUPLICATE_RULE | SENT | MODULE) {
        return Ok(Vec::new());
    }
    let mut forms = all(tx).await?;
    if forms.is_empty() {
        return Ok(Vec::new());
    }
    let records = tx.records().await?;
    // Whether a table of the schemas is that of its records, or the key of this one among those
    // linked to them.
    let place = |form: &Form, within: &str| {
        let mut records = records.iter();
        let record = records.find(|one| one.object.name == form.object)?;
        let is_it = |own: &Option<crm_kernel::events::Properties>| {
            own.as_ref().is_some_and(|own| own.target == within)
        };
        if is_it(&record.object.properties) {
            return Some(None);
        }
        let mut parts = record.object.parts.iter();
        Some(Some(parts.find(|part| is_it(&part.properties))?.field))
    };
    // The fields of its event are in a schema of their own.
    let event = crm_schemas::event_in(setting.within);
    forms.retain(|form| match setting.kind {
        PROPERTY => match event {
            Some(event) => form.event == event,
            None => place(form, setting.within)
                .is_some_and(|linked| form.has_property(linked, setting.key)),
        },
        DUPLICATE_RULE => {
            let place = place(form, setting.within);
            place.is_some_and(|linked| form.has_rule(linked, setting.key))
        }
        SENT => form.event == setting.key,
        _ => form.module == setting.within && block_of(&form.object) == setting.key,
    });
    Ok(forms.into_iter().map(Form::usage).collect())
}

/// Those that lost something they lead to.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let mut lost = Vec::new();
    for form in all(tx).await? {
        if !is_sound(tx, &form).await? {
            lost.push(form.usage());
        }
    }
    Ok(lost)
}

async fn is_sound(tx: &mut TenantTx, form: &Form) -> Result<bool> {
    let Some(record) = Record::find(tx, &form.object).await? else {
        return Ok(false);
    };
    let event = crm_schemas::event_with_fields(tx, &form.event).await?;
    let Some((_, event)) = event else {
        return Ok(false);
    };
    let mirrored = record.mirrored(&form.clone().into_input());
    let has = |field: &crm_schemas::MirroredField| {
        let mut fields = event.active_fields();
        fields.any(|one| one.key == field.key)
    };
    let questions = form.questions.iter();
    Ok(questions
        .clone()
        .all(|one| record.field(&one.field).is_some())
        && mirrored.iter().all(has)
        && finds(tx, &record, form.rule.as_deref()).await?
        && given(tx, &record, &form.presets).await.is_ok())
}

/// Refuses settings where a form lacks its module or its event, or is about records that
/// this module does not need.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let rows = settings.get(FORMS).cloned().unwrap_or_default();
    if rows.is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let events = crm_schemas::events_in(settings);
    let mut keys = HashSet::new();
    for form in serde_json::from_value::<Vec<Form>>(Value::Array(rows))? {
        let missing = |needed: String, name| {
            Error::conflict(crm_schemas::Reason::NeededModuleMissing { name, needed })
        };
        let Some(needs) = needs.get(&form.module) else {
            return Err(missing(form.module, form.labels));
        };
        if events.get(form.event.as_str()) != Some(&form.module.as_str()) {
            return Err(Error::conflict(crm_schemas::Reason::UnknownBusinessEvent));
        }
        if !is_in_reach(&form.module, needs, &form.object) {
            let needed = block_of(&form.object).to_owned();
            return Err(missing(needed, form.labels));
        }
        if !keys.insert(form.key.clone()) {
            return Err(Error::conflict(Reason::PublicFormKeyTaken {
                key: form.key,
            }));
        }
    }
    Ok(())
}

/// Those of a module go away with it, and those on an object with this one.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    if let Some(forms) = state.get_mut(FORMS) {
        let is = |row: &Value, column: &str, gone: &dyn Fn(&str) -> bool| {
            row[column].as_str().is_some_and(gone)
        };
        forms.retain(|row| {
            !is(row, "module", &|key| whole.is_module(key))
                && !is(row, "object", &|name| whole.has(name))
        });
    }
}

/// Whether a form is open here, and the sites that can show it.
#[derive(Clone, Debug, Default, PartialEq, sqlx::FromRow)]
pub struct Opening {
    pub open: bool,
    #[sqlx(json)]
    pub sites: Vec<String>,
}

pub async fn opening(tx: &mut TenantTx, form: Uuid) -> Result<Opening> {
    Ok(openings(tx).await?.remove(&form).unwrap_or_default())
}

pub async fn openings(tx: &mut TenantTx) -> Result<HashMap<Uuid, Opening>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid,
        #[sqlx(flatten)]
        opening: Opening,
    }
    let all: Vec<Row> = sqlx::query_as("SELECT id, open, sites FROM public_forms.openings")
        .fetch_all(tx.conn())
        .await?;
    Ok(all.into_iter().map(|row| (row.id, row.opening)).collect())
}

/// Each site is refused with its place: `sites[1]`.
pub async fn set_opening(tx: &mut TenantTx, form: Uuid, mut opening: Opening) -> Result<Opening> {
    find(tx, form).await?;
    let mut sites: Vec<String> = Vec::new();
    for (rank, site) in opening.sites.iter().enumerate() {
        let site = site_address(site).map_err(|error| error.on(format!("sites[{rank}]")))?;
        if !sites.contains(&site) {
            sites.push(site);
        }
    }
    if sites.len() > MAX_SITES {
        let max = MAX_SITES;
        return Err(Error::invalid(Common::TooLong { max }).on("sites"));
    }
    opening.sites = sites;
    if self::opening(tx, form).await? == opening {
        return Ok(opening);
    }
    sqlx::query(
        "INSERT INTO public_forms.openings (id, open, sites) VALUES ($1, $2, $3)
         ON CONFLICT (id) DO UPDATE SET open = EXCLUDED.open, sites = EXCLUDED.sites",
    )
    .bind(form)
    .bind(opening.open)
    .bind(Json(&opening.sites))
    .execute(tx.conn())
    .await?;
    events::record(tx, OPENING_UPDATED, form).await?;
    Ok(opening)
}

/// What listens to the event of a form.
pub async fn listening(tx: &mut TenantTx, form: &Form) -> Result<Vec<Usage>> {
    let name = format!("event.{}", form.event);
    let heard = Setting {
        kind: HEARD,
        within: "",
        key: &name,
    };
    uses::of(tx, heard).await
}
