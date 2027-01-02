//! Making an object in a module of the tenant, and naming it again. It is told
//! to the rest of the program by `own`.

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use crm_kernel::culture::{self, Labels};
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx, events};
use serde::{Deserialize, Deserializer};
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::is_key;
use crate::own::{self, MAX_LENGTH, Object};
use crate::retention::Chosen;
use crate::{Reason, linked, modules, objects, store};

/// Next to those of the modules.
pub fn routes() -> Router<Db> {
    Router::new()
        .route("/objects", get(all))
        .route("/modules/{module}/objects", post(add))
        .route("/modules/{module}/objects/{key}", put(update))
}

/// Everyone knows of them, as of those of the program: only their records are
/// not for everyone.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<Vec<Object>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(own::find_all(&mut tx).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnObjectInput")]
pub struct ObjectInput {
    /// Made from its name in English. It never changes.
    pub key: String,
    pub labels: Labels,
    pub plurals: Labels,
}

/// What may change once it exists: its key may not.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "OwnObjectUpdate")]
pub struct ObjectUpdate {
    pub labels: Labels,
    pub plurals: Labels,
    /// How many years its records are kept. Null: for ever. Left out, it stays as it is.
    #[serde(default, deserialize_with = "given")]
    #[ts(optional, type = "number | null")]
    pub retention_years: Option<Option<i32>>,
    /// `extended.` then the key of the date that it is counted from. Null: their last activity.
    #[serde(default, deserialize_with = "given")]
    #[ts(optional, type = "string | null")]
    pub retention_from: Option<Option<String>>,
}

/// Tells null from what is left out.
fn given<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    from: D,
) -> std::result::Result<Option<Option<T>>, D::Error> {
    Option::deserialize(from).map(Some)
}

impl ObjectUpdate {
    async fn validated(self, tx: &mut TenantTx) -> Result<Self> {
        let language = culture::reference(tx).await?.language();
        Ok(Self {
            labels: self.labels.validated("labels", language)?,
            plurals: self.plurals.validated("plurals", language)?,
            ..self
        })
    }
}

async fn add(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
    Json(input): Json<ObjectInput>,
) -> Result<(StatusCode, Json<Object>)> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let object = make(&mut tx, &module, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(object)))
}

/// Makes the object, and the table of its records. After [`modules::enter`].
pub async fn make(tx: &mut TenantTx, module: &str, input: ObjectInput) -> Result<Object> {
    let ObjectInput {
        key,
        labels,
        plurals,
    } = input;
    modules::check_exists(tx, module).await?;
    let input = ObjectUpdate {
        labels,
        plurals,
        retention_years: None,
        retention_from: None,
    };
    let input = input.validated(tx).await?;
    let others = own::find_every(tx).await?;
    let present = own::find_all(tx).await?;
    check_key(module, &key, &others, &present)?;
    // A table linked to another object may have the name that its own would.
    let table = own::name_of_table(module, &key);
    let linked = linked::find_every(tx).await?;
    if linked.iter().any(|one| one.table() == table) {
        return Err(Error::conflict(Reason::ObjectKeyReserved { key }).on("key"));
    }
    check_names(tx, module, &input, None).await?;
    let object: Object = sqlx::query_as(
        "INSERT INTO schemas.objects (id, module, key, labels, plurals)
         VALUES ($1, $2, $3, $4, $5) RETURNING *",
    )
    .bind(Uuid::now_v7())
    .bind(module)
    .bind(key)
    .bind(Jsonb(input.labels))
    .bind(Jsonb(input.plurals))
    .fetch_one(tx.conn())
    .await?;
    let table = object
        .table()
        .ok_or_else(|| Error::Internal("an object without a table".to_owned()))?;
    store::run(tx, &own::create(&table)).await?;
    events::record(tx, objects::OBJECT_CREATED, object.id).await?;
    Ok(object)
}

async fn update(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
    Json(input): Json<ObjectUpdate>,
) -> Result<Json<Object>> {
    let mut tx = modules::begin(&db, &ctx).await?;
    let all = own::find_all(&mut tx).await?;
    let mut all = all.iter();
    let before = all.find(|object| object.module == module && object.key == key);
    let object = change(&mut tx, before.ok_or(Error::NotFound)?, input).await?;
    tx.commit().await?;
    Ok(Json(object))
}

/// Names it again, and says how long its records are kept. After [`modules::enter`].
pub async fn change(tx: &mut TenantTx, before: &Object, input: ObjectUpdate) -> Result<Object> {
    let input = input.validated(tx).await?;
    check_names(tx, &before.module, &input, Some(before.id)).await?;
    let was = Chosen::of(before);
    let chosen = Chosen {
        years: input.retention_years.unwrap_or(was.years),
        from: input.retention_from.unwrap_or(was.from),
    };
    let chosen = chosen.validated(tx, before).await?;
    let object: Object = sqlx::query_as(
        "UPDATE schemas.objects SET labels = $2, plurals = $3,
             retention_years = $4, retention_from = $5
         WHERE id = $1 RETURNING *",
    )
    .bind(before.id)
    .bind(Jsonb(input.labels))
    .bind(Jsonb(input.plurals))
    .bind(chosen.years)
    .bind(chosen.from)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, objects::OBJECT_UPDATED, before.id).await?;
    // Its fields are told by its name too.
    let language = culture::reference(tx).await?.language();
    if let (Some(table), Some(name)) = (object.table(), object.plurals.get(language)) {
        store::name_again(tx, &table, name).await?;
    }
    Ok(object)
}

fn check_key(module: &str, key: &str, others: &[Object], present: &[Object]) -> Result<()> {
    let mut others = others.iter().filter(|object| object.module == module);
    let refused = if key.is_empty() {
        Error::invalid(Common::Required)
    } else if key.len() > MAX_LENGTH {
        Error::invalid(Common::TooLong { max: MAX_LENGTH })
    } else if !is_key(key) || !key.starts_with(|c: char| c.is_ascii_lowercase()) {
        Error::invalid(Reason::KeyFormat)
    } else if let Some(other) = others.find(|object| object.key == key) {
        Error::conflict(Reason::ObjectKeyTaken {
            key: key.to_owned(),
            name: other.labels.clone(),
            archived: !present.iter().any(|one| one.id == other.id),
        })
    } else if own::is_reserved(key) {
        let key = key.to_owned();
        Error::conflict(Reason::ObjectKeyReserved { key })
    } else {
        return Ok(());
    };
    Err(refused.on("key"))
}

/// Two objects of a module never have the same name, in the same language, be it
/// for one of them or for several. The two names of one object can be the same.
async fn check_names(
    tx: &mut TenantTx,
    module: &str,
    input: &ObjectUpdate,
    except: Option<Uuid>,
) -> Result<()> {
    for (field, names) in [("labels", &input.labels), ("plurals", &input.plurals)] {
        let taken: Option<(String, String)> = sqlx::query_as(
            "SELECT language, theirs.value
             FROM schemas.objects o, LATERAL (VALUES (o.labels), (o.plurals)) n (names),
                 jsonb_each_text(n.names) theirs (language, value)
             JOIN jsonb_each_text($1) ours (language, value) USING (language)
             WHERE o.module = $2 AND o.id IS DISTINCT FROM $3
                 AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
             LIMIT 1",
        )
        .bind(Jsonb(names))
        .bind(module)
        .bind(except)
        .fetch_optional(tx.conn())
        .await?;
        if let Some((language, name)) = taken {
            let error = Error::conflict(Reason::ObjectExists { name });
            return Err(error.on(format!("{field}.{language}")));
        }
    }
    Ok(())
}
