//! The ways to reach someone: any number of e-mails and phones, each with a
//! type that the tenant chooses.

use std::collections::{BTreeMap, HashMap};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{post, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::culture::Names;
use crm_kernel::events::EventType;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::text::{normalized_email, required};
use crm_kernel::{
    Context, Db, Error, Held, Permission, Removal, Result, SettingsState, TenantTx, acts, events,
};
use crm_schemas::{Heirs, Specialization, Specializations, Table, ValueList, value_events};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::anonymising::CONTACT;
use crate::{EMAIL_TABLE, PHONE_TABLE, READ, Reason, WRITE, objects, store};

/// E-mails or phones. Both work the same way.
pub struct Channel {
    pub table: Table,
    /// One of them in the requests, in the deeds, and in several words with an `s`.
    pub name: &'static str,
    /// Its linked table among those of a contact.
    field: &'static str,
    /// Something was added to a contact, changed, removed from it.
    added: EventType,
    updated: EventType,
    removed: EventType,
    /// Its buttons: to add one, to change it, to remove it.
    pub deeds: [Names; 3],
    pub types: ValueList,
    clean: fn(String) -> Result<String>,
}

pub static EMAILS: Channel = Channel {
    table: EMAIL_TABLE,
    name: "email",
    field: "emails",
    added: objects::EMAIL_ADDED,
    updated: objects::EMAIL_UPDATED,
    removed: objects::EMAIL_REMOVED,
    deeds: [
        Names::new(
            "Ajouter un e-mail",
            "Add an email",
            "Añadir un correo",
            "E-Mail hinzufügen",
            "Aggiungi un'e-mail",
        ),
        Names::new(
            "Modifier l'e-mail",
            "Edit the email",
            "Modificar el correo",
            "E-Mail bearbeiten",
            "Modifica l'e-mail",
        ),
        Names::new(
            "Retirer l'e-mail",
            "Remove the email",
            "Quitar el correo",
            "E-Mail entfernen",
            "Rimuovi l'e-mail",
        ),
    ],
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
    field: "phones",
    added: objects::PHONE_ADDED,
    updated: objects::PHONE_UPDATED,
    removed: objects::PHONE_REMOVED,
    deeds: [
        Names::new(
            "Ajouter un téléphone",
            "Add a phone",
            "Añadir un teléfono",
            "Telefonnummer hinzufügen",
            "Aggiungi un telefono",
        ),
        Names::new(
            "Modifier le téléphone",
            "Edit the phone",
            "Modificar el teléfono",
            "Telefonnummer bearbeiten",
            "Modifica il telefono",
        ),
        Names::new(
            "Retirer le téléphone",
            "Remove the phone",
            "Quitar el teléfono",
            "Telefonnummer entfernen",
            "Rimuovi il telefono",
        ),
    ],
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
    pub reach: Reach,
    pub extended: Map<String, Value>,
    /// What only some of them have.
    pub specializations: Vec<Specialization>,
}

impl ExtendedReach {
    pub fn id(&self) -> Uuid {
        self.reach.id
    }

    pub fn value(&self) -> &str {
        &self.reach.value
    }
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ReachInput {
    pub kind: String,
    pub value: String,
    /// Values of the custom properties, by property key.
    #[serde(default)]
    pub extended: Map<String, Value>,
    /// Values of the specializations of its rows, by key then by property. Those that are not
    /// there stay as they are.
    #[serde(default)]
    pub specializations: Map<String, Value>,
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
        let mut theirs = crm_schemas::specializations_of_rows(tx, &self.table, &ids).await?;
        let reaches = reaches.into_iter().map(|reach| ExtendedReach {
            specializations: theirs.remove(&reach.id).unwrap_or_default(),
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
        let rows: Vec<(Reach, _)> = self.table.rows_at(tx, contact_id, at).await?;
        let theirs = crm_schemas::specializations_of_rows_at(tx, &self.table, contact_id, at);
        let mut theirs = theirs.await?;
        let mut reaches: Vec<_> = rows
            .into_iter()
            .map(|(reach, extended)| ExtendedReach {
                specializations: theirs.remove(&reach.id).unwrap_or_default(),
                reach,
                extended,
            })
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
            self.insert(tx, (contact_id, Uuid::now_v7()), input)
                .await
                .map_err(|error| error.within(&place))?;
        }
        Ok(())
    }

    async fn insert(
        &self,
        tx: &mut TenantTx,
        (contact_id, id): (Uuid, Uuid),
        input: ReachInput,
    ) -> Result<ExtendedReach> {
        let value = (self.clean)(input.value)?;
        self.types.check(tx, &input.kind, None).await?;
        self.check_new(tx, contact_id, &value, None).await?;
        let definition = self.table.definition(tx).await?;
        let given = self
            .table
            .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
            .await?;
        let specializations = &input.specializations;
        let specializations = Specializations::of(tx, &self.table, None, specializations).await?;
        let reach: Reach = sqlx::query_as(AssertSqlSafe(format!(
            "INSERT INTO {} (id, contact_id, kind, value) VALUES ($1, $2, $3, $4)
             RETURNING id, kind, value",
            self.table.name
        )))
        .bind(id)
        .bind(contact_id)
        .bind(input.kind)
        .bind(value)
        .fetch_one(tx.conn())
        .await?;
        self.table
            .save(tx, reach.id, definition.as_ref(), &given, &Map::new())
            .await?;
        specializations.save(tx, reach.id).await?;
        let extended = self.table.read(tx, reach.id, definition.as_ref()).await?;
        self.told(tx, reach, extended).await
    }

    async fn told(
        &self,
        tx: &mut TenantTx,
        reach: Reach,
        extended: Map<String, Value>,
    ) -> Result<ExtendedReach> {
        Ok(ExtendedReach {
            specializations: crm_schemas::specializations(tx, &self.table, reach.id).await?,
            reach,
            extended,
        })
    }

    /// One more for a contact.
    pub async fn add(
        &self,
        tx: &mut TenantTx,
        contact_id: Uuid,
        input: ReachInput,
    ) -> Result<ExtendedReach> {
        self.add_as(tx, (contact_id, Uuid::now_v7()), input).await
    }

    /// The same with an id that was chosen before.
    pub async fn add_as(
        &self,
        tx: &mut TenantTx,
        (contact_id, id): (Uuid, Uuid),
        input: ReachInput,
    ) -> Result<ExtendedReach> {
        store::lock(tx, contact_id).await?;
        acts::check_rows(tx, CONTACT, contact_id, self.field).await?;
        let reach = self.insert(tx, (contact_id, id), input).await?;
        events::record(tx, self.added, contact_id).await?;
        Ok(reach)
    }

    /// Does nothing if already so. `needs`: as for [`store::update`].
    pub async fn change(
        &self,
        tx: &mut TenantTx,
        (contact_id, id): (Uuid, Uuid),
        input: ReachInput,
        needs: Option<Permission>,
    ) -> Result<ExtendedReach> {
        store::lock(tx, contact_id).await?;
        let current: Reach = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, kind, value FROM {} WHERE id = $1 AND contact_id = $2",
            self.table.name
        )))
        .bind(id)
        .bind(contact_id)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)?;
        let value = (self.clean)(input.value)?;
        let types = &self.types;
        types.check(tx, &input.kind, Some(&current.kind)).await?;
        let table = &self.table;
        let definition = table.definition(tx).await?;
        let known = table.read(tx, id, definition.as_ref()).await?;
        let given = table
            .given(tx, Some(id), definition.as_ref(), &input.extended, &known)
            .await?;
        let specializations = &input.specializations;
        let specializations = Specializations::of(tx, table, Some(id), specializations).await?;
        let same = current.kind == input.kind && current.value == value && *given.now() == known;
        specializations.check(tx, needs, !same || given.waits())?;
        if same && !specializations.change() {
            if given.waits() || specializations.waits() {
                // All that changes waits.
                acts::check_rows(tx, CONTACT, contact_id, self.field).await?;
                table
                    .save(tx, id, definition.as_ref(), &given, &known)
                    .await?;
                specializations.save(tx, id).await?;
            }
            return self.told(tx, current, known).await;
        }
        self.check_new(tx, contact_id, &value, Some(id)).await?;
        acts::check_rows(tx, CONTACT, contact_id, self.field).await?;
        let reach = sqlx::query_as(AssertSqlSafe(format!(
            "UPDATE {} SET kind = $2, value = $3 WHERE id = $1 RETURNING id, kind, value",
            table.name
        )))
        .bind(id)
        .bind(input.kind)
        .bind(value)
        .fetch_one(tx.conn())
        .await?;
        table
            .save(tx, id, definition.as_ref(), &given, &known)
            .await?;
        specializations.save(tx, id).await?;
        events::record(tx, self.updated, contact_id).await?;
        let extended = crm_schemas::told(definition.as_ref(), given.into_now());
        self.told(tx, reach, extended).await
    }

    pub async fn remove(
        &self,
        tx: &mut TenantTx,
        (contact_id, id): (Uuid, Uuid),
        heirs: &Heirs,
    ) -> Result<()> {
        store::lock(tx, contact_id).await?;
        acts::check_rows(tx, CONTACT, contact_id, self.field).await?;
        let rows = (contact_id, &[id][..]);
        let leaving = crm_schemas::leaving(tx, &self.table, rows, heirs).await?;
        let removed = sqlx::query(AssertSqlSafe(format!(
            "DELETE FROM {} WHERE id = $1 AND contact_id = $2",
            self.table.name
        )))
        .bind(id)
        .bind(contact_id)
        .execute(tx.conn())
        .await?
        .rows_affected();
        if removed == 0 {
            return Err(Error::NotFound);
        }
        leaving.gone(tx).await?;
        events::record(tx, self.removed, contact_id).await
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
    let reach = channel.add(&mut tx, id, input).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(reach)))
}

async fn update(
    State(db): State<Db>,
    Extension(channel): Of,
    ctx: Context,
    Path(one): Path<(Uuid, Uuid)>,
    Json(input): Json<ReachInput>,
) -> Result<Json<ExtendedReach>> {
    let mut tx = db.begin(&ctx, READ).await?;
    ctx.require(crm_schemas::edit_needs(&mut tx, channel.table.target, WRITE).await?)?;
    let reach = channel.change(&mut tx, one, input, Some(WRITE)).await?;
    tx.commit().await?;
    Ok(Json(reach))
}

async fn remove(
    State(db): State<Db>,
    Extension(channel): Of,
    ctx: Context,
    Path(one): Path<(Uuid, Uuid)>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    channel.remove(&mut tx, one, &Heirs::asked(&query)?).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
