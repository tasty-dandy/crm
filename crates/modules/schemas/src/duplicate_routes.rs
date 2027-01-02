//! The rules that tell which records are the same one twice, in « Modules ».

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Extension, Router};
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::duplicates::Duplicates;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::{
    Context, Db, Error, Permission, Reason as Common, Result, TenantTx, events, uses,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::alike::{self, AlikeFields, AlikeToday};
use crate::asked::{self, GENERAL};
use crate::duplicates::{DuplicateRule, FIELDS_TOGETHER, LOOSE, RULE, Watch};
use crate::menus::{Locks, ModuleAction, Told};
use crate::model::is_key;
use crate::own::MAX_LENGTH;
use crate::routes::{Tables, find};
use crate::structure::{Properties, Storage};
use crate::{Reason, Table, WRITE, objects, store};

/// More would mean nothing to anyone.
const MAX_FIELDS: usize = 10;

/// The choice of a field that is not alike.
const SAME: &str = "same";
const COMPARISON: Names = Names::new(
    "Comparaison",
    "Comparison",
    "Comparación",
    "Vergleich",
    "Confronto",
);
const IDENTICAL: Names = Names::new(
    "Identique",
    "Identical",
    "Idéntico",
    "Identisch",
    "Identico",
);
const STRICT: Names = Names::new(
    "Ressemblant, strict",
    "Alike, strict",
    "Parecido, estricto",
    "Ähnlich, streng",
    "Simile, rigoroso",
);
const NORMAL: Names = Names::new(
    "Ressemblant, normal",
    "Alike, normal",
    "Parecido, normal",
    "Ähnlich, normal",
    "Simile, normale",
);
const FLEXIBLE: Names = Names::new(
    "Ressemblant, souple",
    "Alike, flexible",
    "Parecido, flexible",
    "Ähnlich, locker",
    "Simile, flessibile",
);
const IGNORED: Names = Names::new(
    "Mots à ignorer",
    "Words to ignore",
    "Palabras que ignorar",
    "Zu ignorierende Wörter",
    "Parole da ignorare",
);

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/duplicate_rules", get(all))
        .route("/duplicate_rules/{id}", put(update).delete(remove))
        .route("/duplicate_rules/{id}/form", get(form))
        .route("/tables/{target}/duplicate_rules", get(attempt).post(add))
        .route("/tables/{target}/duplicate_rules/form", get(new_form))
}

/// Everyone knows of them, as of the fields.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<DuplicateRule>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(
        sqlx::query_as(
            "SELECT * FROM schemas.duplicate_rules WHERE NOT schemas.is_archived(target)
             ORDER BY target, key",
        )
        .fetch_all(tx.conn())
        .await?,
    ))
}

/// What a rule asks for, and what can be done with it.
#[derive(Serialize, TS)]
#[ts(export)]
struct DuplicateRuleForm {
    /// To add it, or to change it.
    action: Told,
    /// None for a new one.
    delete: Option<Told>,
    /// The fields that can be compared are the choices of `fields`.
    parameters: Vec<Parameter>,
    /// Those of its fields that can only be alike. How each one is compared is `level`, and the
    /// words that it ignores are `ignored`.
    texts: Vec<String>,
}

/// The fields of a table that a rule can compare: those with a single value.
fn comparable(table: &Table, properties: &Properties) -> Vec<ParameterChoice> {
    let own = table
        .columns
        .iter()
        .map(|column| ParameterChoice::new(column.key, column.names));
    let root = properties.root(table);
    let mut added = root.map_or_else(Vec::new, |root| properties.fields_of(root.schema));
    added.retain(|field| field.archived_at.is_none() && Storage::of(field) == Storage::Column);
    added.sort_by_key(|field| (field.position, field.id));
    let added = added
        .into_iter()
        .map(|field| ParameterChoice::new(format!("extended.{}", field.key), field.labels.clone()));
    own.chain(added).collect()
}

async fn form_of(
    tx: &mut TenantTx,
    table: &'static Table,
    new: bool,
) -> Result<Json<DuplicateRuleForm>> {
    let locks = Locks::of(tx).await?;
    let lock = locks.fields.as_ref();
    let languages = culture::languages(tx).await?;
    let properties = store::properties(tx).await?;
    let mut parameters = asked::names(&languages, new);
    parameters.push(asked::key(new));
    parameters.push(
        Parameter::new("fields", FIELDS_TOGETHER, GENERAL, ParameterKind::Choice)
            .required()
            .choices(comparable(table, &properties)),
    );
    parameters.push(Parameter::new(
        "loose",
        LOOSE,
        GENERAL,
        ParameterKind::YesNo,
    ));
    parameters.push(
        Parameter::new("level", COMPARISON, GENERAL, ParameterKind::Choice)
            .required()
            .choices(vec![
                ParameterChoice::new(SAME, IDENTICAL),
                ParameterChoice::new("strict", STRICT),
                ParameterChoice::new("normal", NORMAL),
                ParameterChoice::new("flexible", FLEXIBLE),
            ]),
    );
    let lists: Vec<(String, Jsonb<Labels>)> = sqlx::query_as(
        "SELECT key, labels FROM schemas.lists
         WHERE own_module IS NULL OR NOT schemas.is_archived('m_' || own_module || '.')
         ORDER BY module, key",
    )
    .fetch_all(tx.conn())
    .await?;
    let lists = lists.into_iter();
    parameters.push(
        Parameter::new("ignored", IGNORED, GENERAL, ParameterKind::Choice).choices(
            lists
                .map(|(key, Jsonb(labels))| ParameterChoice::new(key, labels))
                .collect(),
        ),
    );
    let texts = alike::texts(tx, table, &properties).await?;
    let action = match new {
        true => ModuleAction::AddDuplicateRule,
        false => ModuleAction::Update,
    };
    Ok(Json(DuplicateRuleForm {
        action: action.told(lock),
        delete: (!new).then(|| ModuleAction::Delete.told(lock)),
        parameters,
        texts: texts.into_iter().collect(),
    }))
}

async fn new_form(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(target): Path<String>,
) -> Result<Json<DuplicateRuleForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let table = find(&mut tx, tables, &target).await?;
    form_of(&mut tx, table, true).await
}

async fn form(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<DuplicateRuleForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let rule = rule(&mut tx, id).await?;
    let table = find(&mut tx, tables, &rule.target).await?;
    form_of(&mut tx, table, false).await
}

async fn rule(tx: &mut TenantTx, id: Uuid) -> Result<DuplicateRule> {
    let rule = sqlx::query_as("SELECT * FROM schemas.duplicate_rules WHERE id = $1")
        .bind(id)
        .fetch_optional(tx.conn());
    rule.await?.ok_or(Error::NotFound)
}

#[derive(Deserialize)]
struct Tried {
    /// Separated by commas.
    fields: String,
    loose: bool,
    /// [`AlikeFields`], as a JSON text.
    alike: Option<String>,
}

/// What a rule finds today.
#[derive(Serialize, TS)]
#[ts(export)]
struct DuplicatesToday {
    /// How many records it looks at.
    #[ts(type = "number")]
    records: i64,
    duplicates: Option<Duplicates>,
    /// For a rule that has fields that are only alike.
    alike: Option<AlikeToday>,
}

/// What a rule would find today, before adding it.
async fn attempt(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(target): Path<String>,
    Query(tried): Query<Tried>,
) -> Result<Json<DuplicatesToday>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let table = find(&mut tx, tables, &target).await?;
    let properties = store::properties(&mut tx).await?;
    let fields: Vec<_> = tried.fields.split(',').map(str::to_owned).collect();
    let alike = tried.alike.as_deref().unwrap_or("{}");
    let alike = serde_json::from_str(alike)
        .map_err(|_| Error::invalid(Reason::NotComparable).on("fields"))?;
    let rule = DuplicateRule {
        id: Uuid::nil(),
        target,
        key: String::new(),
        labels: Labels::default(),
        fields,
        loose: tried.loose,
        alike,
    };
    let watch = watch(&mut tx, &rule, table, &properties).await?;
    let records = watch.count(&mut tx).await?;
    Ok(Json(match rule.is_sure() {
        true => DuplicatesToday {
            records,
            duplicates: watch.found(&mut tx).await?,
            alike: None,
        },
        false => DuplicatesToday {
            records,
            duplicates: None,
            alike: Some(alike::tried(&mut tx, &watch, records).await?),
        },
    }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct DuplicateRuleInput {
    /// Made from its name in English. It never changes.
    key: String,
    labels: Labels,
    /// `registration_number`, or `extended.size` for a property.
    fields: Vec<String>,
    loose: bool,
    /// Those of its fields that are only alike, by field.
    #[serde(default)]
    alike: AlikeFields,
}

/// What may change once it exists.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct DuplicateRuleUpdate {
    labels: Labels,
    fields: Vec<String>,
    loose: bool,
    /// Those of its fields that are only alike, by field.
    #[serde(default)]
    alike: AlikeFields,
}

/// What a rule looks at, if it can.
async fn watch(
    tx: &mut TenantTx,
    rule: &DuplicateRule,
    table: &'static Table,
    properties: &Properties,
) -> Result<Watch> {
    let refused = |error: Error| Err(error.on("fields"));
    let choices = comparable(table, properties);
    let mut seen = std::collections::HashSet::new();
    if rule.fields.is_empty() {
        return refused(Error::invalid(Common::Required));
    }
    if rule.fields.len() > MAX_FIELDS {
        return refused(Error::invalid(Reason::TooManyItems { max: MAX_FIELDS }));
    }
    for field in &rule.fields {
        if !seen.insert(field) {
            return refused(Error::invalid(Reason::DuplicateValue));
        }
        if !choices.iter().any(|choice| choice.value == *field) {
            return refused(Error::invalid(Reason::NotComparable));
        }
    }
    alike::check(tx, rule, table, properties).await?;
    Watch::of(rule, &[table], properties)
        .ok_or_else(|| Error::invalid(Reason::NotComparable).on("fields"))
}

/// Starts to compare, and refuses if records are the same one already. Nothing is certain
/// until the end of the transaction.
async fn start(tx: &mut TenantTx, watch: &Watch) -> Result<()> {
    store::run(tx, &[watch.start()]).await?;
    // What is only alike can be there already.
    if !watch.alike.is_empty() {
        return Ok(());
    }
    match watch.found(tx).await? {
        None => Ok(()),
        Some(duplicates) => {
            Err(Error::conflict(Reason::DuplicatesExist { duplicates }).on("fields"))
        }
    }
}

async fn add(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(target): Path<String>,
    Json(input): Json<DuplicateRuleInput>,
) -> Result<(StatusCode, Json<DuplicateRule>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let language = culture::reference(&mut tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let key = input.key;
    let refused = |error: Error| Err(error.on("key"));
    if key.is_empty() {
        return refused(Error::invalid(Common::Required));
    }
    if key.len() > MAX_LENGTH {
        return refused(Error::invalid(Common::TooLong { max: MAX_LENGTH }));
    }
    if !is_key(&key) {
        return refused(Error::invalid(Reason::KeyFormat));
    }
    uses::lock(&mut tx).await?;
    // No field changes meanwhile.
    let properties = store::start_change(&mut tx).await?;
    let table = find(&mut tx, tables, &target).await?;
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM schemas.duplicate_rules WHERE target = $1 AND key = $2)",
    )
    .bind(&target)
    .bind(&key)
    .fetch_one(tx.conn())
    .await?;
    if taken {
        return refused(Error::conflict(Reason::KeyTaken { key }));
    }
    check_labels(&mut tx, &target, &labels, None).await?;
    let rule = DuplicateRule {
        id: Uuid::now_v7(),
        target,
        key,
        labels,
        fields: input.fields,
        loose: input.loose,
        alike: input.alike,
    };
    let watch = watch(&mut tx, &rule, table, &properties).await?;
    sqlx::query(
        "INSERT INTO schemas.duplicate_rules (id, target, key, labels, fields, loose, alike)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(rule.id)
    .bind(&rule.target)
    .bind(&rule.key)
    .bind(Jsonb(&rule.labels))
    .bind(&rule.fields)
    .bind(rule.loose)
    .bind(Jsonb(&rule.alike))
    .execute(tx.conn())
    .await?;
    start(&mut tx, &watch).await?;
    events::record(&mut tx, objects::RULE_CREATED, rule.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

async fn update(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<DuplicateRuleUpdate>,
) -> Result<Json<DuplicateRule>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let language = culture::reference(&mut tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    uses::lock(&mut tx).await?;
    let properties = store::start_change(&mut tx).await?;
    let before = rule(&mut tx, id).await?;
    let table = find(&mut tx, tables, &before.target).await?;
    check_labels(&mut tx, &before.target, &labels, Some(id)).await?;
    let after = DuplicateRule {
        labels,
        fields: input.fields,
        loose: input.loose,
        alike: input.alike,
        ..before.clone()
    };
    let new = watch(&mut tx, &after, table, &properties).await?;
    sqlx::query(
        "UPDATE schemas.duplicate_rules 
         SET labels = $2, fields = $3, loose = $4, alike = $5 WHERE id = $1",
    )
    .bind(id)
    .bind(Jsonb(&after.labels))
    .bind(&after.fields)
    .bind(after.loose)
    .bind(Jsonb(&after.alike))
    .execute(tx.conn())
    .await?;
    let old = Watch::of(&before, &[table], &properties);
    if old.as_ref() != Some(&new) {
        store::run(&mut tx, &[new.stop()]).await?;
        start(&mut tx, &new).await?;
    }
    events::record(&mut tx, objects::RULE_UPDATED, id).await?;
    tx.commit().await?;
    Ok(Json(after))
}

/// Duplicates are possible again. No record changes.
async fn remove(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    uses::lock(&mut tx).await?;
    store::start_change(&mut tx).await?;
    let gone = rule(&mut tx, id).await?;
    // A form may find its records with it.
    let gone = uses::Setting {
        kind: RULE,
        within: &gone.target,
        key: &gone.key,
    };
    uses::check_none(&mut tx, gone).await?;
    sqlx::query("DELETE FROM schemas.duplicate_rules WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    store::run(&mut tx, &[Watch::stopped(id)]).await?;
    events::record(&mut tx, objects::RULE_DELETED, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Two rules of a table never have the same name, in the same language.
async fn check_labels(
    tx: &mut TenantTx,
    target: &str,
    labels: &Labels,
    except: Option<Uuid>,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM schemas.duplicate_rules, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE target = $2 AND id IS DISTINCT FROM $3
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Jsonb(labels))
    .bind(target)
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::DuplicateRuleExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}
