//! Linking a table to an object, from a module of the tenant, and naming it
//! again. It is told to the rest of the program by `linked`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use crm_kernel::auth::{self, RoleName};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::http::{Json, Path};
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx, events};
use serde::Deserialize;
use serde_json::json;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::agreeing::{naming, together};
use crate::linked::{self, Kind, Linked, OwnTable, Shown};
use crate::model::is_key;
use crate::own::{self, MAX_LENGTH};
use crate::reach::block_of;
use crate::routes::Tables;
use crate::{Reason, Table, modules, objects, specializations, store, unseen};

/// What any record has, whether its module tells it or not.
const ALWAYS: [&str; 6] = [
    "id",
    "version",
    "extended",
    "created_at",
    "updated_at",
    "archived_at",
];

/// The parameter, and the column.
pub const OWN_RIGHTS: &str = "own_rights";

/// Next to those of the objects.
pub fn routes() -> Router<Db> {
    Router::new()
        .route("/linked_tables", get(all))
        .route("/modules/{module}/linked_tables", post(add))
        .route(
            "/modules/{module}/linked_tables/{object}/{key}",
            put(update),
        )
}

/// Everyone knows of them, as of the objects.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Shown>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let unknown = unseen::unknown(&mut tx).await?;
    let all = linked::find_all(&mut tx).await?.into_iter();
    let known = all.filter(|one| one.table().is_none_or(|name| !unknown.contains(&name)));
    Ok(Json(known.map(|one| Shown::of(&tx, one)).collect()))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "LinkedTableInput")]
pub struct Input {
    /// Lines if it is not told.
    #[serde(default = "lines")]
    pub kind: Kind,
    /// Key of the one that the records have to meet, only for a specialization.
    #[serde(default)]
    pub guard: Option<String>,
    /// Name of the object in the schemas.
    pub object: String,
    /// Name in the schemas of a table linked to it, for a specialization of its rows. The
    /// guard is then about them.
    #[serde(default)]
    pub host: Option<String>,
    /// Made from its name in English. It never changes.
    pub key: String,
    pub labels: Labels,
    /// It has rights of its own, instead of those of the record. Only for a specialization.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub own_rights: bool,
}

/// What may change once it exists: neither its object nor its key.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "LinkedTableUpdate")]
pub struct Update {
    pub labels: Labels,
    /// As in [`Input`].
    #[serde(default)]
    pub guard: Option<String>,
    /// As in [`Input`]. It stays as it is if nothing is said.
    #[serde(default)]
    #[ts(optional)]
    pub own_rights: Option<bool>,
    /// Whoever gives it back the rights of the record knows who will see it again.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub confirmed: bool,
}

fn lines() -> Kind {
    Kind::Lines
}

/// Only a specialization has a guard, about the records of its object or the rows of `of`.
async fn check_guard(tx: &mut TenantTx, of: &Table, kind: Kind, guard: Option<&str>) -> Result<()> {
    match (kind, guard) {
        (_, None) => Ok(()),
        (Kind::Lines, Some(_)) => Err(Error::invalid(Reason::OnlyForSpecialization).on("guard")),
        (Kind::Specialization, Some(key)) => specializations::check_guard(tx, of, key).await,
    }
}

/// The same for its own rights.
fn check_rights(kind: Kind, own_rights: bool) -> Result<()> {
    match (kind, own_rights) {
        (Kind::Lines, true) => Err(Error::invalid(Reason::OnlyForSpecialization).on(OWN_RIGHTS)),
        _ => Ok(()),
    }
}

/// What tells the program about one, as it is now.
fn told(one: &Linked, object: &Table) -> Result<&'static OwnTable> {
    let told = linked::tell(std::slice::from_ref(one), &[object], Language::En);
    let mut told = told.into_iter();
    told.next()
        .ok_or_else(|| Error::Internal("a linked table without a name".to_owned()))
}

const SEEN_AGAIN: Names = Names::new(
    "Ces rôles la verront de nouveau : {names}.",
    "These roles will see it again: {names}.",
    "Estos roles volverán a verla: {names}.",
    "Diese Rollen sehen sie wieder: {names}.",
    "Questi ruoli la vedranno di nuovo: {names}.",
);
const CHANGED_AGAIN: Names = Names::new(
    "Ces rôles la modifieront de nouveau : {names}.",
    "These roles will change it again: {names}.",
    "Estos roles volverán a modificarla: {names}.",
    "Diese Rollen ändern sie wieder: {names}.",
    "Questi ruoli la modificheranno di nuovo: {names}.",
);
const CHANGED_NO_MORE: Names = Names::new(
    "Ces rôles ne la modifieront plus : {names}.",
    "These roles will no longer change it: {names}.",
    "Estos roles ya no la modificarán: {names}.",
    "Diese Rollen ändern sie nicht mehr: {names}.",
    "Questi ruoli non la modificheranno più: {names}.",
);

/// Whose rights change once it follows the record again, each in a sentence.
pub async fn following_again(
    tx: &mut TenantTx,
    known: &'static [Table],
    one: &Linked,
) -> Result<Vec<Labels>> {
    if !one.own_rights {
        return Ok(Vec::new());
    }
    let object = object(tx, known, &one.module, &one.object).await?;
    let (own, write) = (told(one, object)?, linked::write_of(object.read));
    let [sees, saw] = [object.read.name(), own.table.read.name()];
    let (sees, saw) = (
        auth::named_with(tx, sees).await?,
        auth::named_with(tx, saw).await?,
    );
    let changes = auth::named_with(tx, write).await?;
    let changed = auth::named_with(tx, own.write.name()).await?;
    let only = |these: &[RoleName], others: &[RoleName]| -> Vec<Labels> {
        let only = these.iter();
        let only = only.filter(|role| !others.iter().any(|other| other.id == role.id));
        only.map(RoleName::labels).collect()
    };
    let all = [
        (SEEN_AGAIN, only(&sees, &saw)),
        (CHANGED_AGAIN, only(&changes, &changed)),
        (CHANGED_NO_MORE, only(&changed, &changes)),
    ];
    let all = all.into_iter().filter(|(_, roles)| !roles.is_empty());
    Ok(all
        .map(|(sentence, roles)| naming(sentence, &roles))
        .collect())
}

/// Who could see and change the record can do so there too, and nobody else.
async fn give_rights(tx: &mut TenantTx, one: &Linked, object: &Table) -> Result<()> {
    let Some(rights) = told(one, object)?.part.rights else {
        return Ok(());
    };
    auth::follow(tx, rights.read, Some(object.read.name())).await?;
    auth::follow(tx, rights.write, Some(linked::write_of(object.read))).await
}

/// The linked table of this object whose rows a specialization of this module can be about:
/// not another specialization, nor one of another module of the tenant.
async fn host(
    tx: &mut TenantTx,
    known: &'static [Table],
    module: &str,
    object: &Table,
    target: &str,
) -> Result<&'static Table> {
    let refused = |reason| Error::invalid(reason).on("host");
    let of_object = |table: &&Table| table.owner.is_some() && table.object == object.name;
    let mut tables = own::tables(tx, known).await?.into_iter().filter(of_object);
    let host = tables
        .find(|table| table.target == target)
        .ok_or_else(|| refused(Reason::UnknownObject))?;
    if linked::is_specialization(tx, target).await? {
        return Err(refused(Reason::UnknownObject));
    }
    match own::module_of(target) {
        Some(of) if of != module => {
            let module = of.to_owned();
            Err(refused(Reason::ObjectOutOfReach { module }))
        }
        _ => Ok(host),
    }
}

/// The object that a table of this module can be linked to.
async fn object(
    tx: &mut TenantTx,
    known: &'static [Table],
    module: &str,
    target: &str,
) -> Result<&'static Table> {
    let refused = |reason| Error::invalid(reason).on("object");
    let tables = own::tables(tx, known).await?;
    let mut objects = tables.into_iter().filter(|table| table.owner.is_none());
    let object = objects
        .find(|table| table.target == target)
        .ok_or_else(|| refused(Reason::UnknownObject))?;
    // Never to that of another module of the tenant, even if this one needs it.
    let of = block_of(object.target);
    let needs = modules::needs_of(tx, module).await?;
    let program = own::module_of(object.target).is_none();
    if of != module && !(program && needs.iter().any(|needed| needed == of)) {
        let module = of.to_owned();
        return Err(refused(Reason::ObjectOutOfReach { module }));
    }
    Ok(object)
}

/// All that the object has, whichever modules tell it.
async fn record(tx: &mut TenantTx, object: &Table) -> Result<RecordType> {
    // Even what whoever asks may not see: it has its key and its name.
    let looking = events::look_as_them(tx);
    let records = tx.records().await;
    looking.over(tx);
    let records = records?;
    let record = records.iter().find(|one| one.object.table == object.name);
    // One that takes no fields of its own takes no table either.
    let record = record.cloned();
    record.ok_or_else(|| Error::invalid(Reason::UnknownObject).on("object"))
}

async fn add(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Shown>)> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let made = make(&mut tx, tables, module, input).await?;
    let shown = Shown::of(&tx, made);
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(shown)))
}

/// Makes one in this module. After [`modules::enter`].
pub async fn make(
    tx: &mut TenantTx,
    tables: &'static [Table],
    module: String,
    input: Input,
) -> Result<Linked> {
    modules::check_exists(tx, &module).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let object = object(tx, tables, &module, &input.object).await?;
    let record = record(tx, object).await?;
    check_key(&record, &input.key)?;
    let others = linked::find_every(tx).await?;
    check_name(tx, &record, &labels, None).await?;
    let about = match (&input.host, input.kind) {
        (None, _) => object,
        (Some(_), Kind::Lines) => {
            return Err(Error::invalid(Reason::OnlyForSpecialization).on("host"));
        }
        (Some(target), _) => host(tx, tables, &module, object, target).await?,
    };
    check_guard(tx, about, input.kind, input.guard.as_deref()).await?;
    check_rights(input.kind, input.own_rights)?;
    let one = Linked {
        id: Uuid::now_v7(),
        module,
        object: object.target.to_owned(),
        key: input.key,
        labels,
        kind: input.kind,
        guard: input.guard,
        host: input.host,
        own_rights: input.own_rights,
    };
    let own = own::find_every(tx).await?;
    let table = one.table().filter(|table| {
        let own = own.iter().filter_map(|object| object.table());
        let others = others.iter().filter_map(Linked::table);
        !own.chain(others).any(|other| other == *table)
    });
    let Some(table) = table else {
        let key = one.key;
        return Err(Error::conflict(Reason::ObjectKeyReserved { key }).on("key"));
    };
    let made: Linked = sqlx::query_as(
        "INSERT INTO schemas.linked_tables (id, module, object, key, labels, kind, guard, host, own_rights)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING *",
    )
    .bind(one.id)
    .bind(one.module)
    .bind(one.object)
    .bind(one.key)
    .bind(Jsonb(one.labels))
    .bind(one.kind)
    .bind(one.guard)
    .bind(one.host)
    .bind(one.own_rights)
    .fetch_one(tx.conn())
    .await?;
    store::run(tx, &linked::create(&table, object.name, &made)).await?;
    events::record(tx, objects::LINKED_CREATED, made.id).await?;
    give_rights(tx, &made, object).await?;
    Ok(made)
}

async fn update(
    State(db): State<Db>,
    Extension(tables): Tables,
    ctx: Context,
    Path((module, target, key)): Path<(String, String, String)>,
    Json(input): Json<Update>,
) -> Result<Json<Shown>> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let all = linked::find_all(&mut tx).await?;
    let mut all = all.iter();
    let before = all.find(|one| one.module == module && one.object == target && one.key == key);
    let table = change(&mut tx, tables, before.ok_or(Error::NotFound)?, input).await?;
    let shown = Shown::of(&tx, table);
    tx.commit().await?;
    Ok(Json(shown))
}

/// Names it again, or gives it another guard, or other rights. After [`modules::enter`].
pub async fn change(
    tx: &mut TenantTx,
    tables: &'static [Table],
    before: &Linked,
    input: Update,
) -> Result<Linked> {
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let object = object(tx, tables, &before.module, &before.object).await?;
    let record = record(tx, object).await?;
    let changed = labels.changed_from(&before.labels);
    check_name(tx, &record, &changed, Some(&before.key)).await?;
    let about = match &before.host {
        Some(target) => host(tx, tables, &before.module, object, target).await?,
        None => object,
    };
    check_guard(tx, about, before.kind, input.guard.as_deref()).await?;
    let own_rights = input.own_rights.unwrap_or(before.own_rights);
    check_rights(before.kind, own_rights)?;
    if before.own_rights && !own_rights {
        let consequences = following_again(tx, tables, before).await?;
        if !input.confirmed && !consequences.is_empty() {
            let consequences = together(&consequences);
            return Err(Error::conflict(Reason::FollowsAgain { consequences }).on(OWN_RIGHTS));
        }
        if let Some(rights) = told(before, object)?.part.rights {
            auth::follow(tx, rights.read, None).await?;
            auth::follow(tx, rights.write, None).await?;
        }
    }
    let table: Linked = sqlx::query_as(
        "UPDATE schemas.linked_tables SET labels = $2, guard = $3, own_rights = $4
         WHERE id = $1 RETURNING *",
    )
    .bind(before.id)
    .bind(Jsonb(labels))
    .bind(input.guard)
    .bind(own_rights)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::LINKED_UPDATED, before.id).await?;
    if !before.own_rights {
        give_rights(tx, &table, object).await?;
    }
    // Its fields are told by its name too.
    if let (Some(target), Some(name)) = (table.table(), table.labels.get(language)) {
        store::name_again(tx, &target, name).await?;
    }
    Ok(table)
}

/// An object never has two things with the same key: conditions and widgets name
/// them so.
fn check_key(record: &RecordType, key: &str) -> Result<()> {
    let taken = |name: Option<Names>| {
        let key = key.to_owned();
        Error::conflict(Reason::TableKeyTaken { key, name })
    };
    let mut columns = record.object.fields.iter();
    let mut parts = record.object.parts.iter();
    let mut relations = record.relations.iter();
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(Reason::KeyFormat)
    } else if let Some(column) = columns.find(|column| column.key == key) {
        taken(Some(column.names))
    } else if let Some(part) = parts.find(|part| part.field == key) {
        taken(Some(part.names))
    } else if let Some(relation) = relations.find(|relation| relation.key == key) {
        taken(Some(relation.names))
    } else if ALWAYS.contains(&key) {
        taken(None)
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

/// Two tables of an object never have the same name, in the same language.
/// `except` is the key of the one that is named.
async fn check_name(
    tx: &mut TenantTx,
    record: &RecordType,
    labels: &Labels,
    except: Option<&str>,
) -> Result<()> {
    let others = record.table.parts.iter();
    let others = others.filter(|part| Some(part.field) != except);
    let others: Vec<_> = others.map(|part| part.look.names()).collect();
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM jsonb_array_elements($1) other, jsonb_each_text(other) theirs (language, value)
         JOIN jsonb_each_text($2) ours (language, value) USING (language)
         WHERE schemas.plain_label(theirs.value) = schemas.plain_label(ours.value) LIMIT 1",
    )
    .bind(json!(others))
    .bind(Jsonb(labels))
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::TableExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}
