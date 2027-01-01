use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::parameters::{Parameter, ParameterGroup};
use crm_kernel::records::Values;
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx};
use crm_schemas::LinkedRecord;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::asked::{self, Chosen};
use crate::model::{Side, Type, TypeInput, TypeUpdate};
use crate::relating::{self, Here, Input, Offered, Relation};
use crate::{Reason, SET_TYPES, store};

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/types", get(types).post(create))
        .route("/types/form", get(new_form))
        .route("/types/{id}", put(update).delete(delete))
        .route("/types/{id}/form", get(form))
        .route("/types/{id}/archive", post(archive))
        .route("/types/{id}/restore", post(restore))
        .route("/records/{object}/{id}", get(of_record).post(relate))
        .route("/records/{object}/{id}/offered", get(offered))
        .route("/records/{object}/{id}/search", get(search))
        .route(
            "/records/{object}/{id}/{relation}",
            put(edit).delete(remove),
        )
}

/// What can be done with a type of relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RelationTypeAction {
    Add,
    Update,
    Archive,
    Restore,
    Delete,
}

type Told = Action<RelationTypeAction>;

impl RelationTypeAction {
    const fn names(self) -> Names {
        match self {
            Self::Add => Names::new(
                "Ajouter un type",
                "Add a type",
                "Añadir un tipo",
                "Typ hinzufügen",
                "Aggiungi un tipo",
            ),
            Self::Update => Names::new("Modifier", "Change", "Modificar", "Ändern", "Modifica"),
            Self::Archive => {
                Names::new("Archiver", "Archive", "Archivar", "Archivieren", "Archivia")
            }
            Self::Restore => Names::new(
                "Rétablir",
                "Restore",
                "Restaurar",
                "Wiederherstellen",
                "Ripristina",
            ),
            Self::Delete => Names::new("Supprimer", "Delete", "Eliminar", "Löschen", "Elimina"),
        }
    }

    fn told(self, off: Option<&Error>) -> Told {
        Action::new(self, self.names(), off)
    }
}

/// `used`: records were related with it at least once.
fn actions(archived: bool, used: bool, lock: Option<&Error>) -> Vec<Told> {
    use RelationTypeAction::{Archive, Delete, Restore, Update};
    let held = Error::conflict(Reason::RelationTypeUsed);
    let end = match (archived, used) {
        (true, _) => Restore.told(lock),
        (false, _) => Archive.told(lock),
    };
    let delete = Delete.told(lock.or(used.then_some(&held)));
    match (archived, used) {
        (true, true) => vec![end],
        (true, false) => vec![end, delete],
        (false, true) => vec![Update.told(lock), end, delete],
        (false, false) => vec![Update.told(lock), delete],
    }
}

/// A type, for the screens.
#[derive(Serialize, TS)]
#[ts(export, rename = "RelationTypeDetail")]
struct Detail {
    #[serde(flatten)]
    one: Type,
    /// How many relations of this type there are.
    #[ts(type = "number")]
    count: i64,
    /// Records were related with it at least once.
    used: bool,
    actions: Vec<Told>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "RelationTypes")]
struct Types {
    types: Vec<Detail>,
    add: Told,
}

/// Everyone knows of them, as of the fields.
async fn types(State(db): State<Db>, ctx: Context) -> Result<Json<Types>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(told(&mut tx).await?))
}

async fn told(tx: &mut TenantTx) -> Result<Types> {
    let lock = store::lock(tx).await?;
    let counts = store::counts(tx).await?;
    let used = store::ever_used(tx).await?;
    let types = store::all(tx).await?.into_iter().map(|one| {
        let used = used.contains(&one.id);
        Detail {
            count: counts.get(&one.id).copied().unwrap_or(0),
            used,
            actions: actions(one.archived_at.is_some(), used, lock.as_ref()),
            one,
        }
    });
    Ok(Types {
        types: types.collect(),
        add: RelationTypeAction::Add.told(lock.as_ref()),
    })
}

/// What a type asks for.
#[derive(Serialize, TS)]
#[ts(export, rename = "RelationTypeForm")]
struct Form {
    /// To add it, or to change it.
    action: Told,
    groups: Vec<ParameterGroup>,
    parameters: Vec<Parameter>,
}

#[derive(Deserialize)]
struct FormQuery {
    module: Option<String>,
    source: Option<String>,
    target: Option<String>,
}

impl From<FormQuery> for Chosen {
    fn from(query: FormQuery) -> Self {
        let given = |text: Option<String>| text.filter(|text| !text.is_empty());
        Self {
            module: given(query.module),
            source: given(query.source),
            target: given(query.target),
        }
    }
}

async fn form_of(
    tx: &mut TenantTx,
    action: RelationTypeAction,
    parameters: Vec<Parameter>,
) -> Result<Json<Form>> {
    let lock = store::lock(tx).await?;
    Ok(Json(Form {
        action: action.told(lock.as_ref()),
        groups: asked::groups(&parameters),
        parameters,
    }))
}

async fn new_form(
    State(db): State<Db>,
    ctx: Context,
    Query(query): Query<FormQuery>,
) -> Result<Json<Form>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let parameters = asked::parameters(&mut tx, None, &query.into()).await?;
    form_of(&mut tx, RelationTypeAction::Add, parameters).await
}

async fn form(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(query): Query<FormQuery>,
) -> Result<Json<Form>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let one = store::current(&mut tx, id).await?;
    let used = store::ever_used(&mut tx).await?.contains(&id);
    let parameters = asked::parameters(&mut tx, Some((&one, used)), &query.into()).await?;
    form_of(&mut tx, RelationTypeAction::Update, parameters).await
}

async fn create(
    State(db): State<Db>,
    ctx: Context,
    Json(input): Json<TypeInput>,
) -> Result<(StatusCode, Json<Type>)> {
    let mut tx = db.begin(&ctx, SET_TYPES).await?;
    let created = store::create(&mut tx, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<TypeUpdate>,
) -> Result<Json<Type>> {
    let mut tx = db.begin(&ctx, SET_TYPES).await?;
    let saved = store::update(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

async fn archive(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<Type>> {
    set_archived(&db, &ctx, id, true).await
}

async fn restore(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<Json<Type>> {
    set_archived(&db, &ctx, id, false).await
}

async fn set_archived(db: &Db, ctx: &Context, id: Uuid, archived: bool) -> Result<Json<Type>> {
    let mut tx = db.begin(ctx, SET_TYPES).await?;
    let saved = store::set_archived(&mut tx, id, archived).await?;
    tx.commit().await?;
    Ok(Json(saved))
}

async fn delete(State(db): State<Db>, ctx: Context, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, SET_TYPES).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Where a record is, for whoever sees it.
async fn begin(db: &Db, ctx: &Context, object: &str, id: Uuid) -> Result<(TenantTx, Here)> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let here = Here::of(&mut tx, object, id).await?;
    Ok((tx, here))
}

#[derive(Deserialize)]
struct AtQuery {
    /// Those that the record had at that time.
    at: Option<DateTime<Utc>>,
}

async fn of_record(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Query(query): Query<AtQuery>,
) -> Result<Json<Vec<Relation>>> {
    let (mut tx, here) = begin(&db, &ctx, &object, id).await?;
    Ok(Json(relating::all(&mut tx, &here, query.at).await?))
}

async fn offered(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Vec<Offered>>> {
    let (mut tx, here) = begin(&db, &ctx, &object, id).await?;
    Ok(Json(relating::offered(&mut tx, &here).await?))
}

#[derive(Deserialize)]
struct Search {
    #[serde(rename = "type")]
    type_id: Uuid,
    side: Side,
    #[serde(default)]
    search: String,
}

async fn search(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Query(query): Query<Search>,
) -> Result<Json<Vec<LinkedRecord>>> {
    if query.search.contains('\0') {
        return Err(Error::invalid(Common::ForbiddenCharacter).on("search"));
    }
    let (mut tx, here) = begin(&db, &ctx, &object, id).await?;
    let asked = (query.type_id, query.side);
    let found = relating::candidates(&mut tx, &here, asked, &query.search).await?;
    Ok(Json(found))
}

/// The relations that the record has then.
async fn relate(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Vec<Relation>>)> {
    let (mut tx, here) = begin(&db, &ctx, &object, id).await?;
    relating::relate(&mut tx, &here, input).await?;
    let all = relating::all(&mut tx, &here, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(all)))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "RelationUpdate")]
struct Update {
    /// The fields of the record in the middle that change.
    #[ts(type = "Record<string, unknown>")]
    middle: Values,
}

async fn edit(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id, relation)): Path<(String, Uuid, Uuid)>,
    Json(input): Json<Update>,
) -> Result<Json<Vec<Relation>>> {
    let (mut tx, here) = begin(&db, &ctx, &object, id).await?;
    relating::edit(&mut tx, &here, relation, &input.middle).await?;
    let all = relating::all(&mut tx, &here, None).await?;
    tx.commit().await?;
    Ok(Json(all))
}

async fn remove(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id, relation)): Path<(String, Uuid, Uuid)>,
) -> Result<StatusCode> {
    let (mut tx, here) = begin(&db, &ctx, &object, id).await?;
    relating::remove(&mut tx, &here, relation).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(actions: &[Told]) -> Vec<(RelationTypeAction, bool)> {
        let all = actions.iter();
        all.map(|action| (action.key, action.off.is_none()))
            .collect()
    }

    #[test]
    fn a_type_that_was_used_is_archived() {
        use RelationTypeAction::{Archive, Delete, Restore, Update};
        let all = keys(&actions(false, true, None));
        assert_eq!(all, [(Update, true), (Archive, true), (Delete, false)]);
        assert_eq!(
            keys(&actions(false, false, None)),
            [(Update, true), (Delete, true)]
        );
        assert_eq!(keys(&actions(true, true, None)), [(Restore, true)]);
    }
}
