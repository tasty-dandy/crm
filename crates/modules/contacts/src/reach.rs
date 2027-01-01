//! The ways to reach someone: any number of e-mails and phones, each with a
//! type that the tenant chooses.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{post, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::events::EventType;
use crm_kernel::http::{Json, Path};
use crm_kernel::text::{normalized_email, required};
use crm_kernel::{Context, Db, Error, Held, Removal, Result, SettingsState, TenantTx, events};
use crm_schemas::{Table, ValueList, value_events};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::{EMAIL_TABLE, PHONE_TABLE, READ, Reason, WRITE, objects, store};

/// E-mails or phones. Both work the same way.
pub struct Channel {
    table: Table,
    /// Its name in the requests.
    name: &'static str,
    /// Something was added to a contact, changed, removed from it.
    added: EventType,
    updated: EventType,
    removed: EventType,
    pub types: ValueList,
    clean: fn(String) -> Result<String>,
}

pub static EMAILS: Channel = Channel {
    table: EMAIL_TABLE,
    name: "email",
    added: objects::EMAIL_ADDED,
    updated: objects::EMAIL_UPDATED,
    removed: objects::EMAIL_REMOVED,
    types: ValueList {
        list: "contacts.email_types",
        column: "kind",
        never_empty: true,
        events: value_events!("email_type"),
        read: READ,
    },
    clean: |value| {
        let value = required("value", value)?;
        normalized_email(&value).map_err(|error| error.on("value"))
    },
};

pub static PHONES: Channel = Channel {
    table: PHONE_TABLE,
    name: "phone",
    added: objects::PHONE_ADDED,
    updated: objects::PHONE_UPDATED,
    removed: objects::PHONE_REMOVED,
    types: ValueList {
        list: "contacts.phone_types",
        column: "kind",
        never_empty: true,
        events: value_events!("phone_type"),
        read: READ,
    },
    clean: |value| required("value", value),
};

/// An e-mail address or a phone number.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Reach {
    pub id: Uuid,
    /// Key of its type.
    pub kind: String,
    pub value: String,
}

/// The same with the values of its custom properties.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ExtendedReach {
    #[serde(flatten)]
    reach: Reach,
    extended: Map<String, Value>,
}

impl ExtendedReach {
    pub fn into_parts(self) -> (Reach, Map<String, Value>) {
        (self.reach, self.extended)
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ReachInput {
    kind: String,
    value: String,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    extended: Map<String, Value>,
}

#[derive(sqlx::FromRow)]
struct Row {
    contact_id: Uuid,
    #[sqlx(flatten)]
    reach: Reach,
}

impl Channel {
    pub fn routes(&'static self) -> Router<Db> {
        Router::new()
            .route("/", post(add))
            .route("/{reach_id}", put(update).delete(remove))
            .layer(Extension(self))
    }

    /// The types that go away with a change of the settings.
    pub fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        let table = self.table.name;
        self.types.removals(
            Held::Part,
            |key| format!("SELECT count(DISTINCT contact_id) FROM {table} WHERE kind = {key}"),
            |key| format!("DELETE FROM {table} WHERE kind = {key};"),
            before,
            after,
        )
    }

    /// Those of some contacts, in the order of the types.
    pub async fn of(
        &self,
        tx: &mut TenantTx,
        contacts: &[Uuid],
    ) -> Result<HashMap<Uuid, Vec<Reach>>> {
        let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT contact_id, id, kind, value FROM {} WHERE contact_id = ANY($1)",
            self.table.name
        )))
        .bind(contacts)
        .fetch_all(tx.conn())
        .await?;
        let mut result: HashMap<Uuid, Vec<Reach>> = HashMap::new();
        for row in rows {
            result.entry(row.contact_id).or_default().push(row.reach);
        }
        let positions = self.types.positions(tx).await?;
        for reaches in result.values_mut() {
            sort(reaches, &positions, |reach| reach);
        }
        Ok(result)
    }

    /// Those of a contact, with their custom properties.
    pub async fn of_one(&self, tx: &mut TenantTx, contact_id: Uuid) -> Result<Vec<ExtendedReach>> {
        let definition = self.table.definition(tx).await?;
        let mut found = self.of(tx, &[contact_id]).await?;
        let reaches = found.remove(&contact_id).unwrap_or_default();
        let ids: Vec<Uuid> = reaches.iter().map(|reach| reach.id).collect();
        let mut values = self.table.read_all(tx, &ids, definition.as_ref()).await?;
        let reaches = reaches.into_iter().map(|reach| ExtendedReach {
            extended: values.remove(&reach.id).unwrap_or_default(),
            reach,
        });
        Ok(reaches.collect())
    }

    /// Those of a contact at a past time.
    pub async fn at(
        &self,
        tx: &mut TenantTx,
        contact_id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Vec<ExtendedReach>> {
        let rows = self.table.rows_at(tx, contact_id, at).await?;
        let mut reaches: Vec<_> = rows
            .into_iter()
            .map(|(reach, extended)| ExtendedReach { reach, extended })
            // Emptied since: the contact was anonymised.
            .filter(|one| !one.reach.value.is_empty())
            .collect();
        let positions = self.types.positions(tx).await?;
        sort(&mut reaches, &positions, |extended| &extended.reach);
        Ok(reaches)
    }

    /// Those given with a new contact.
    pub async fn add_all(
        &self,
        tx: &mut TenantTx,
        contact_id: Uuid,
        inputs: Vec<ReachInput>,
    ) -> Result<()> {
        for (index, input) in inputs.into_iter().enumerate() {
            let place = format!("{}s[{index}]", self.name);
            self.insert(tx, contact_id, input)
                .await
                .map_err(|error| error.within(&place))?;
        }
        Ok(())
    }

    async fn insert(
        &self,
        tx: &mut TenantTx,
        contact_id: Uuid,
        input: ReachInput,
    ) -> Result<ExtendedReach> {
        let value = (self.clean)(input.value)?;
        self.types.check(tx, &input.kind, None).await?;
        self.check_new(tx, contact_id, &value, None).await?;
        let definition = self.table.definition(tx).await?;
        let extended = crm_schemas::validate(definition.as_ref(), &input.extended, &Map::new())?;
        let reach: Reach = sqlx::query_as(AssertSqlSafe(format!(
            "INSERT INTO {} (id, contact_id, kind, value) VALUES ($1, $2, $3, $4)
             RETURNING id, kind, value",
            self.table.name
        )))
        .bind(Uuid::now_v7())
        .bind(contact_id)
        .bind(input.kind)
        .bind(value)
        .fetch_one(tx.conn())
        .await?;
        self.table
            .save(tx, reach.id, definition.as_ref(), &extended, &Map::new())
            .await?;
        Ok(ExtendedReach { reach, extended })
    }

    /// The contact is locked by now: nobody else adds the same meanwhile.
    async fn check_new(
        &self,
        tx: &mut TenantTx,
        contact_id: Uuid,
        value: &str,
        except: Option<Uuid>,
    ) -> Result<()> {
        let taken: bool = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT EXISTS (SELECT FROM {}
                 WHERE contact_id = $1 AND value = $2 AND id IS DISTINCT FROM $3)",
            self.table.name
        )))
        .bind(contact_id)
        .bind(value)
        .bind(except)
        .fetch_one(tx.conn())
        .await?;
        if taken {
            return Err(Error::conflict(Reason::AlreadyThere).on("value"));
        }
        Ok(())
    }
}

/// A type deleted since comes last.
fn sort<T>(reaches: &mut [T], positions: &HashMap<String, i32>, of: impl Fn(&T) -> &Reach) {
    reaches.sort_by_key(|reach| {
        let reach = of(reach);
        let position = positions.get(&reach.kind).copied();
        (position.unwrap_or(i32::MAX), reach.id)
    });
}

type Of = Extension<&'static Channel>;

async fn add(
    State(db): State<Db>,
    Extension(channel): Of,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<ReachInput>,
) -> Result<(StatusCode, Json<ExtendedReach>)> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::lock(&mut tx, id).await?;
    let reach = channel.insert(&mut tx, id, input).await?;
    events::record(&mut tx, channel.added, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(reach)))
}

/// Does nothing if already so.
async fn update(
    State(db): State<Db>,
    Extension(channel): Of,
    ctx: Context,
    Path((id, reach_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<ReachInput>,
) -> Result<Json<ExtendedReach>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::lock(&mut tx, id).await?;
    let current: Reach = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT id, kind, value FROM {} WHERE id = $1 AND contact_id = $2",
        channel.table.name
    )))
    .bind(reach_id)
    .bind(id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    let value = (channel.clean)(input.value)?;
    let types = &channel.types;
    types
        .check(&mut tx, &input.kind, Some(&current.kind))
        .await?;
    let table = &channel.table;
    let definition = table.definition(&mut tx).await?;
    let known = table.read(&mut tx, reach_id, definition.as_ref()).await?;
    let extended = crm_schemas::validate(definition.as_ref(), &input.extended, &known)?;
    if current.kind == input.kind && current.value == value && extended == known {
        let reach = current;
        return Ok(Json(ExtendedReach { reach, extended }));
    }
    channel
        .check_new(&mut tx, id, &value, Some(reach_id))
        .await?;
    let reach = sqlx::query_as(AssertSqlSafe(format!(
        "UPDATE {} SET kind = $2, value = $3 WHERE id = $1 RETURNING id, kind, value",
        table.name
    )))
    .bind(reach_id)
    .bind(input.kind)
    .bind(value)
    .fetch_one(tx.conn())
    .await?;
    table
        .save(&mut tx, reach_id, definition.as_ref(), &extended, &known)
        .await?;
    events::record(&mut tx, channel.updated, id).await?;
    tx.commit().await?;
    Ok(Json(ExtendedReach { reach, extended }))
}

async fn remove(
    State(db): State<Db>,
    Extension(channel): Of,
    ctx: Context,
    Path((id, reach_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    store::lock(&mut tx, id).await?;
    let removed = sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM {} WHERE id = $1 AND contact_id = $2",
        channel.table.name
    )))
    .bind(reach_id)
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    events::record(&mut tx, channel.removed, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
