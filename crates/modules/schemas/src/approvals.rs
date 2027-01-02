//! The fields whose changes wait until someone else accepts them, such as an IBAN. Until
//! then the record keeps what it has: whatever reads it, here or outside, reads that. What
//! waits is in a request, and nowhere else.
//!
//! All that writes a record sorts what it is given with [`Table::given`], then saves it with
//! [`Table::save`]: a screen, a program, a message and a workflow are treated the same way.

use std::collections::{BTreeMap, HashMap};

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Extension, Router, response::IntoResponse};
use chrono::{DateTime, Utc};
use crm_kernel::acts::{self, Act, EDIT};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{self, Asks, Deed, Done, Place, ScreenAction};
use crm_kernel::events::{self, Column, EventType, ObjectType};
use crm_kernel::fields::{Choice, Field as Asked, Kind};
use crm_kernel::files::{self, Spot};
use crm_kernel::http::{Json, Path};
use crm_kernel::people::Person;
use crm_kernel::records::{EXTENDED, RecordType, Values};
use crm_kernel::text::required;
use crm_kernel::{Context, Db, Error, Follower, Permission, Result, TenantTx, auth, masks};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::masked::WholeValue;
use crate::model::Settled;
use crate::routes::Tables;
use crate::{
    Definition, Field, FieldType, Reason, Table, held, links, masked, named, numbers, own,
    retention, store, unseen, values,
};
use crate::{building::point, specializations};

pub const NEEDED: Names = Names::new(
    "À valider par une autre personne",
    "To be approved by someone else",
    "Debe aprobarlo otra persona",
    "Von einer anderen Person freizugeben",
    "Da approvare da un'altra persona",
);
pub const APPROVERS: Names = Names::new(
    "Qui peut valider",
    "Who can approve",
    "Quién puede aprobar",
    "Wer freigeben kann",
    "Chi può approvare",
);

/// What says, with the field, what becomes of those that wait.
pub const SETTLED: &str = "waiting_changes";

const REQUEST: &str = "change_request";
pub const TABLE: &str = "schemas.change_requests";

/// Keys of the actions.
const ACCEPT: &str = "accept_change";
const REFUSE: &str = "refuse_change";
const WITHDRAW: &str = "withdraw_change";
/// What tells which request, and why it is refused.
const CHANGE: &str = "change";
const REASON: &str = "reason";

const ACCEPTS: Names = Names::new("Accepter", "Accept", "Aceptar", "Annehmen", "Accetta");
const REFUSES: Names = Names::new("Refuser", "Refuse", "Rechazar", "Ablehnen", "Rifiuta");
const WITHDRAWS: Names = Names::new(
    "Retirer ma demande",
    "Withdraw my request",
    "Retirar mi solicitud",
    "Meine Anfrage zurückziehen",
    "Ritira la mia richiesta",
);
/// The same where several deeds are told together, without the change that they are about.
const ACCEPTS_CHANGE: Names = Names::new(
    "Accepter un changement",
    "Accept a change",
    "Aceptar un cambio",
    "Änderung annehmen",
    "Accetta una modifica",
);
const REFUSES_CHANGE: Names = Names::new(
    "Refuser un changement",
    "Refuse a change",
    "Rechazar un cambio",
    "Änderung ablehnen",
    "Rifiuta una modifica",
);
const CHANGES: Names = Names::new("Changement", "Change", "Cambio", "Änderung", "Modifica");
const WHY: Names = Names::new("Motif", "Reason", "Motivo", "Grund", "Motivo");

crm_kernel::declare_events! { EVENTS:
    CREATED = "change_request.created", Names::new(
        "Changement à valider demandé",
        "Change to approve requested",
        "Cambio por aprobar solicitado",
        "Freizugebende Änderung angefragt",
        "Modifica da approvare richiesta",
    );
    ACCEPTED = "change_request.accepted", Names::new(
        "Changement accepté",
        "Change accepted",
        "Cambio aceptado",
        "Änderung angenommen",
        "Modifica accettata",
    );
    REFUSED = "change_request.refused", Names::new(
        "Changement refusé",
        "Change refused",
        "Cambio rechazado",
        "Änderung abgelehnt",
        "Modifica rifiutata",
    );
    WITHDRAWN = "change_request.withdrawn", Names::new(
        "Demande de changement retirée",
        "Change request withdrawn",
        "Solicitud de cambio retirada",
        "Änderungsanfrage zurückgezogen",
        "Richiesta di modifica ritirata",
    );
    CANCELLED = "change_request.cancelled", Names::new(
        "Demande de changement annulée",
        "Change request cancelled",
        "Solicitud de cambio anulada",
        "Änderungsanfrage aufgehoben",
        "Richiesta di modifica annullata",
    );
}

/// It never says the values.
pub const OBJECT: ObjectType = ObjectType {
    name: REQUEST,
    names: Names::new(
        "Changement à valider",
        "Change to approve",
        "Cambio por aprobar",
        "Freizugebende Änderung",
        "Modifica da approvare",
    ),
    table: TABLE,
    list: None,
    id: "id",
    title: &["labels"],
    links: &[],
    fields: &[
        Column {
            key: "object",
            names: Names::new(
                "Type de fiche",
                "Type of record",
                "Tipo de ficha",
                "Art des Datensatzes",
                "Tipo di scheda",
            ),
        },
        Column {
            key: "labels",
            names: Names::new("Champs", "Fields", "Campos", "Felder", "Campi"),
        },
        Column {
            key: "state",
            names: Names::new("État", "State", "Estado", "Status", "Stato"),
        },
        Column {
            key: "reason",
            names: WHY,
        },
    ],
    archivable: false,
    parts: &[],
    properties: None,
    events: EVENTS,
};

/// The history of a record tells what was asked for it, and what became of it.
pub const FOLLOWER: Follower = Follower {
    object: REQUEST,
    table: TABLE,
    to: &[("object", "record_id")],
};

/// What someone wants a record to have, sorted: what is written now, and what waits.
#[derive(Debug, Default)]
pub struct Given {
    now: Map<String, Value>,
    /// By key, null to empty the field.
    waits: Map<String, Value>,
}

impl Given {
    /// What the record has once it is saved.
    pub fn now(&self) -> &Map<String, Value> {
        &self.now
    }

    pub fn into_now(self) -> Map<String, Value> {
        self.now
    }

    /// Something has to be accepted by someone else.
    pub fn waits(&self) -> bool {
        !self.waits.is_empty()
    }

    /// What the record would have if everything was accepted.
    pub fn all(&self) -> Map<String, Value> {
        over(self.now.clone(), &self.waits)
    }
}

/// These values with those changed. A null one goes.
fn over(mut values: Map<String, Value>, changed: &Map<String, Value>) -> Map<String, Value> {
    for (key, value) in changed {
        match value {
            Value::Null => values.remove(key),
            value => values.insert(key.clone(), value.clone()),
        };
    }
    values
}

/// A value that waits for a field. Those of a field that no longer waits are left out: they
/// are about to be cancelled, see [`tidy`].
#[derive(Clone, sqlx::FromRow)]
struct Proposed {
    request_id: Uuid,
    field_id: Uuid,
    #[sqlx(json)]
    value: Value,
}

const PROPOSED: &str = "SELECT v.request_id, v.field_id, v.value
    FROM schemas.proposed_values v JOIN schemas.fields f ON f.id = v.field_id
        AND f.needs_approval AND f.archived_at IS NULL AND f.column_name = v.column_name";

async fn proposed_for(tx: &mut TenantTx, row: Uuid) -> Result<Vec<Proposed>> {
    Ok(
        sqlx::query_as(AssertSqlSafe(format!("{PROPOSED} WHERE v.row_id = $1")))
            .bind(row)
            .fetch_all(tx.conn())
            .await?,
    )
}

/// The fields of this row that have a value on its way.
pub(crate) async fn awaited(tx: &mut TenantTx, row: Uuid) -> Result<Vec<Uuid>> {
    let all = proposed_for(tx, row).await?.into_iter();
    Ok(all.map(|one| one.field_id).collect())
}

async fn proposed_in(tx: &mut TenantTx, requests: &[Uuid]) -> Result<Vec<Proposed>> {
    Ok(sqlx::query_as(AssertSqlSafe(format!(
        "{PROPOSED} WHERE v.request_id = ANY ($1) ORDER BY f.position, f.id"
    )))
    .bind(requests)
    .fetch_all(tx.conn())
    .await?)
}

/// Those whose changes wait.
fn watched(definition: Option<&Definition>) -> impl Iterator<Item = &Field> {
    let all = definition.into_iter().flat_map(Definition::active_fields);
    all.filter(|field| field.needs_approval)
}

/// Nothing is given that is not there already.
fn stays(input: &Map<String, Value>, current: &Map<String, Value>) -> bool {
    let given = input.iter().filter(|(_, value)| !value.is_null());
    given.clone().count() == current.len()
        && given
            .into_iter()
            .all(|(key, value)| current.get(key) == Some(value))
}

impl Table {
    /// Checks the values that someone gives to a row, and sorts them. `row`: none for a new
    /// one. `current`: what it has now.
    pub async fn given(
        &self,
        tx: &mut TenantTx,
        row: Option<Uuid>,
        definition: Option<&Definition>,
        input: &Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<Given> {
        let input = &named::with_ids(tx, definition, input).await?;
        let waiting = match row {
            Some(row) if watched(definition).next().is_some() => proposed_for(tx, row).await?,
            _ => Vec::new(),
        };
        let wanted = match definition {
            None => values::validate(None, input, current),
            Some(definition) => {
                // It can stay empty: its value is on its way.
                let empty = watched(Some(definition))
                    .filter(|field| !current.contains_key(&field.key))
                    .map(|field| field.id);
                let coming: Vec<Uuid> = empty
                    .filter(|id| waiting.iter().any(|one| one.field_id == *id))
                    .collect();
                definition.validate_but(input, current, &coming)
            }
        };
        let wanted = match wanted {
            Ok(wanted) => wanted,
            // They change something else, and could not give what it lacks.
            Err(error) => match row.is_some() && stays(input, current) && !self.writes(tx).await? {
                true => current.clone(),
                false => return Err(error),
            },
        };
        self.sorted(tx, row, definition, wanted, current).await
    }

    /// Whether whoever asks may change the records that these rows belong to.
    async fn writes(&self, tx: &mut TenantTx) -> Result<bool> {
        let records = tx.records().await?;
        let mut all = records.iter();
        let record = all.find(|one| one.object.table == self.object);
        let write = record.and_then(|record| record.write);
        Ok(write.is_none_or(|write| tx.allows(write)))
    }

    /// The same for values that were checked already.
    pub async fn sorted(
        &self,
        tx: &mut TenantTx,
        row: Option<Uuid>,
        definition: Option<&Definition>,
        mut wanted: Map<String, Value>,
        current: &Map<String, Value>,
    ) -> Result<Given> {
        held::own(tx, row, definition, &mut wanted, current).await?;
        let changed: Vec<&Field> = watched(definition)
            .filter(|field| wanted.get(&field.key) != current.get(&field.key))
            .collect();
        let mut given = Given {
            now: wanted,
            waits: Map::new(),
        };
        if changed.is_empty() {
            return Ok(given);
        }
        let (mut waiting, mut whole) = (Vec::new(), Map::new());
        if let Some(row) = row {
            waiting = proposed_for(tx, row).await?;
            // Someone can type again all of a masked value.
            let mut rows = values::whole_rows(tx, self.name, &[row], definition).await?;
            whole = rows.remove(&row).unwrap_or_default();
        }
        for field in changed {
            let key = &field.key;
            let new = given.now.remove(key);
            if let Some(had) = current.get(key) {
                given.now.insert(key.clone(), had.clone());
            }
            if new.as_ref() == whole.get(key) {
                continue;
            }
            let new = new.unwrap_or_default();
            let asked = waiting.iter().find(|one| one.field_id == field.id);
            if asked.is_none_or(|asked| asked.value != new) {
                given.waits.insert(key.clone(), new);
            }
        }
        Ok(given)
    }

    /// Writes what can be, and has the rest wait. What would be refused once accepted is
    /// refused right now.
    pub async fn save(
        &self,
        tx: &mut TenantTx,
        row: Uuid,
        definition: Option<&Definition>,
        given: &Given,
        current: &Map<String, Value>,
    ) -> Result<()> {
        numbers::check(tx, self, row, definition, &given.now, current).await?;
        if given.waits() {
            point(tx, "SAVEPOINT proposed_values").await?;
            let tried = self.put(tx, row, definition, &given.all(), current).await;
            if !matches!(tried, Err(Error::Database(_))) {
                point(tx, "ROLLBACK TO SAVEPOINT proposed_values").await?;
            }
            tried?;
        }
        self.put(tx, row, definition, &given.now, current).await?;
        numbers::give(tx, self, row, definition, &given.now).await?;
        match definition.filter(|_| given.waits()) {
            Some(definition) => ask(tx, self, row, definition, &given.waits).await,
            None => Ok(()),
        }
    }
}

/// Nobody else asks for a change of this record, or answers, until the end of the
/// transaction. To call once the record itself is held, if it has to be.
async fn lock(tx: &mut TenantTx, record: Uuid) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('schemas.approvals:' || $1, 0))")
        .bind(record.to_string())
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// The person behind an actor of the events.
fn person_of(actor: &str) -> Option<Uuid> {
    actor.strip_prefix("user:")?.parse().ok()
}

/// Who asks: what the system does because of someone, they did. None if nobody can be told.
async fn asking(tx: &mut TenantTx) -> Result<Option<Uuid>> {
    if let Some(person) = tx.context().user_id() {
        return Ok(Some(person));
    }
    let first: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(root_actor, actor) FROM kernel.events WHERE uid = kernel.current_cause()",
    )
    .fetch_optional(tx.conn())
    .await?;
    Ok(first.as_deref().and_then(person_of))
}

/// « IBAN, Holder ».
fn joined(fields: &[&Field]) -> Labels {
    Labels::in_each(|language| {
        let names = fields.iter().map(|field| {
            let any = field.labels.iter().next().map(|(_, name)| name);
            let name = field.labels.get(language).or(any);
            name.unwrap_or(&field.key).to_owned()
        });
        names.collect::<Vec<_>>().join(", ")
    })
}

/// The record that a row belongs to.
pub async fn record_of(
    tx: &mut TenantTx,
    table: &Table,
    row: Uuid,
) -> Result<(&'static str, Uuid)> {
    let records = tx.records().await?;
    let mut records = records.iter();
    let record = records.find(|one| one.object.table == table.object);
    let object = record.map(|one| one.object.name);
    let object =
        object.ok_or_else(|| Error::Internal(format!("{} has no records", table.object)))?;
    let id = match &table.owner {
        None => row,
        Some(owner) => {
            // Names only come from the code, or were checked when they were made.
            sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT \"{}\" FROM {} WHERE id = $1",
                owner.key, table.name
            )))
            .bind(row)
            .fetch_one(tx.conn())
            .await?
        }
    };
    Ok((object, id))
}

/// A request that has these values for a row. Whoever changes again what they asked for has a
/// single request, and someone else who changes it asks in their place.
async fn ask(
    tx: &mut TenantTx,
    table: &Table,
    row: Uuid,
    definition: &Definition,
    waits: &Map<String, Value>,
) -> Result<()> {
    let (object, record) = record_of(tx, table, row).await?;
    lock(tx, record).await?;
    let author = asking(tx).await?;
    let asked = watched(Some(definition)).filter_map(|field| {
        let value = waits.get(&field.key)?;
        Some((field.id, value.clone()))
    });
    let mut asked: BTreeMap<Uuid, Value> = asked.collect();
    let before = proposed_for(tx, row).await?;
    let mut requests: Vec<Uuid> = before.iter().map(|one| one.request_id).collect();
    requests.sort_unstable();
    requests.dedup();
    for request in requests {
        let its = || before.iter().filter(|one| one.request_id == request);
        if !its().any(|one| asked.contains_key(&one.field_id)) {
            continue;
        }
        let same: bool = sqlx::query_scalar(
            "SELECT author IS NOT DISTINCT FROM $2
                 AND (author IS NOT NULL OR actor = kernel.current_actor())
             FROM schemas.change_requests WHERE id = $1",
        )
        .bind(request)
        .bind(author)
        .fetch_one(tx.conn())
        .await?;
        if same {
            for one in its() {
                let value = asked.entry(one.field_id);
                value.or_insert_with(|| one.value.clone());
            }
        }
        let taken: Vec<Uuid> = asked.keys().copied().collect();
        take(tx, request, &taken, "replaced", None).await?;
    }
    let fields: Vec<&Field> = watched(Some(definition))
        .filter(|field| asked.contains_key(&field.id))
        .collect();
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO schemas.change_requests (id, object, record_id, target, row_id, labels, author)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(object)
    .bind(record)
    .bind(table.target)
    .bind(row)
    .bind(Jsonb(joined(&fields)))
    .bind(author)
    .execute(tx.conn())
    .await?;
    for field in fields {
        sqlx::query(
            "INSERT INTO schemas.proposed_values (request_id, row_id, field_id, column_name, value)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(row)
        .bind(field.id)
        .bind(&field.column_name)
        .bind(Jsonb(&asked[&field.id]))
        .execute(tx.conn())
        .await?;
        if field.field_type == FieldType::File {
            let spot = Spot {
                object,
                record,
                row,
            };
            files::have_wait(tx, spot, field.id, &held::ids(asked.get(&field.id))).await?;
        }
    }
    events::record_about(tx, CREATED, id, &[(object, record)]).await
}

/// The files among these values no longer wait. Those that the record did not get are erased.
async fn stop_waiting(tx: &mut TenantTx, values: &[Value]) -> Result<()> {
    let ids: Vec<Uuid> = (values.iter())
        .flat_map(|value| held::ids(Some(value)))
        .collect();
    files::stop_waiting(tx, &ids).await
}

/// These fields are no longer in this request. Without any other, it is over, and becomes so.
/// Returns whether it is.
async fn take(
    tx: &mut TenantTx,
    request: Uuid,
    fields: &[Uuid],
    state: &str,
    event: Option<EventType>,
) -> Result<bool> {
    let gone: Vec<Value> = sqlx::query_scalar(
        "DELETE FROM schemas.proposed_values WHERE request_id = $1 AND field_id = ANY ($2)
         RETURNING value",
    )
    .bind(request)
    .bind(fields)
    .fetch_all(tx.conn())
    .await?;
    stop_waiting(tx, &gone).await?;
    let left = proposed_in(tx, &[request]).await?;
    if left.is_empty() {
        end(tx, &[request], state, event).await?;
        return Ok(true);
    }
    let all = store::all_fields(tx).await?;
    let left = left.iter().map(|one| one.field_id);
    let left: Vec<&Field> = left
        .filter_map(|id| all.iter().find(|field| field.id == id))
        .collect();
    sqlx::query("UPDATE schemas.change_requests SET labels = $2 WHERE id = $1")
        .bind(request)
        .bind(Jsonb(joined(&left)))
        .execute(tx.conn())
        .await?;
    Ok(false)
}

/// What these waited for is decided: nothing of their values stays.
async fn end(
    tx: &mut TenantTx,
    requests: &[Uuid],
    state: &str,
    event: Option<EventType>,
) -> Result<()> {
    if requests.is_empty() {
        return Ok(());
    }
    let gone: Vec<Value> = sqlx::query_scalar(
        "DELETE FROM schemas.proposed_values WHERE request_id = ANY ($1) RETURNING value",
    )
    .bind(requests)
    .fetch_all(tx.conn())
    .await?;
    stop_waiting(tx, &gone).await?;
    let over: Vec<(Uuid, String, Uuid)> = sqlx::query_as(
        "UPDATE schemas.change_requests
         SET state = $2, decided_by = kernel.current_actor(), decided_at = now()
         WHERE id = ANY ($1) AND state = 'waiting' RETURNING id, object, record_id",
    )
    .bind(requests)
    .bind(state)
    .fetch_all(tx.conn())
    .await?;
    if let Some(event) = event {
        for (id, object, record) in over {
            events::record_about(tx, event, id, &[(&object, record)]).await?;
        }
    }
    Ok(())
}

async fn cancel(tx: &mut TenantTx, requests: &[Uuid]) -> Result<()> {
    end(tx, requests, "cancelled", Some(CANCELLED)).await
}

/// A record is being archived: nothing waits for it any more.
pub async fn cancel_record(tx: &mut TenantTx, object: &str, record: Uuid) -> Result<()> {
    hold_record(tx, object, record).await?;
    let waiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM schemas.change_requests WHERE record_id = $1 AND state = 'waiting'",
    )
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    cancel(tx, &waiting).await
}

/// What an event led to ask for this record, and that still waits, is asked no more.
pub async fn cancel_asked_by(tx: &mut TenantTx, record: Uuid, root: Uuid) -> Result<()> {
    lock(tx, record).await?;
    let waiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT r.id FROM schemas.change_requests r
         WHERE r.record_id = $1 AND r.state = 'waiting' AND EXISTS (
             SELECT FROM kernel.events e
             WHERE e.entity_id = r.id AND e.root_id = $2)",
    )
    .bind(record)
    .bind(root)
    .fetch_all(tx.conn())
    .await?;
    cancel(tx, &waiting).await
}

/// Whether this transaction asked for a change of this record that waits.
pub async fn just_asked(tx: &mut TenantTx, record: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM schemas.change_requests
                        WHERE record_id = $1 AND state = 'waiting' AND created_at = now())",
    )
    .bind(record)
    .fetch_one(tx.conn())
    .await?)
}

/// The values that this transaction asked for in this record, and that wait: by key, null to
/// empty the field. Masked ones are whole.
pub async fn just_proposed(tx: &mut TenantTx, record: Uuid) -> Result<Map<String, Value>> {
    let asked: Vec<(String, Jsonb<Value>)> = sqlx::query_as(
        "SELECT f.key, v.value FROM schemas.proposed_values v
             JOIN schemas.change_requests r ON r.id = v.request_id
             JOIN schemas.fields f ON f.id = v.field_id
         WHERE v.row_id = $1 AND r.state = 'waiting' AND r.created_at = now()",
    )
    .bind(record)
    .fetch_all(tx.conn())
    .await?;
    Ok(asked
        .into_iter()
        .map(|(key, Jsonb(value))| (key, value))
        .collect())
}

/// The same for rows that were just removed from a linked table. Their files go too.
pub async fn rows_removed(tx: &mut TenantTx, rows: &[Uuid]) -> Result<()> {
    files::rows_removed(tx, rows).await?;
    let waiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM schemas.change_requests WHERE row_id = ANY ($1) AND state = 'waiting'",
    )
    .bind(rows)
    .fetch_all(tx.conn())
    .await?;
    cancel(tx, &waiting).await
}

/// Someone is being anonymised: what was asked for them goes, and why it was refused.
pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    cancel_record(tx, person.object, person.id).await?;
    let about: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE schemas.change_requests SET reason = NULL
         WHERE reason IS NOT NULL AND ((object = $1 AND record_id = $2)
             OR kernel.speaks_of(to_jsonb(reason), $3, $4))
         RETURNING id",
    )
    .bind(person.object)
    .bind(person.id)
    .bind(&person.emails)
    .bind(&person.phones)
    .fetch_all(tx.conn())
    .await?;
    let kept = [
        "id",
        "object",
        "record_id",
        "target",
        "row_id",
        "labels",
        "actor",
        "connection_id",
        "author",
        "state",
        "alone",
        "created_at",
        "decided_by",
        "decided_at",
    ];
    for id in about {
        sqlx::query("SELECT kernel.empty_past($1, 'id', $2, $3, '{}')")
            .bind(TABLE)
            .bind(id)
            .bind(&kept[..])
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}

/// Cancels what waits for a field that no longer has its changes accepted, was archived or
/// deleted, or got another type: a version of the settings can do it. Returns whether there
/// was any.
pub async fn tidy(tx: &mut TenantTx) -> Result<bool> {
    // A copy of a company has the requests, without their values.
    let lost: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT r.id, v.field_id FROM schemas.change_requests r
             LEFT JOIN schemas.proposed_values v ON v.request_id = r.id
         WHERE r.state = 'waiting' AND NOT EXISTS (SELECT FROM schemas.fields f
             WHERE f.id = v.field_id AND f.needs_approval AND f.archived_at IS NULL
                 AND f.column_name = v.column_name)
         LIMIT 100",
    )
    .fetch_all(tx.conn())
    .await?;
    if lost.is_empty() || deeds::pause(tx).await?.is_some() {
        return Ok(false);
    }
    for (request, field) in lost {
        let record: Uuid =
            sqlx::query_scalar("SELECT record_id FROM schemas.change_requests WHERE id = $1")
                .bind(request)
                .fetch_one(tx.conn())
                .await?;
        lock(tx, record).await?;
        let lost: Vec<Uuid> = field.into_iter().collect();
        take(tx, request, &lost, "cancelled", Some(CANCELLED)).await?;
    }
    Ok(true)
}

/// What a record is waiting for: its table in the schemas or a linked one, and the key of the
/// field there. Those can be empty, even if the field is required.
pub async fn coming(tx: &mut TenantTx, record: Uuid) -> Result<Vec<(String, String)>> {
    let all = waiting(tx, Some(record)).await?;
    let all = all.into_iter().flat_map(|one| {
        let target = one.request.target;
        let fields = one.values.into_iter();
        fields.map(move |(field, _)| (target.clone(), field.key))
    });
    Ok(all.collect())
}

/// How many changes wait for a field.
pub async fn count(tx: &mut TenantTx, field: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*) FROM ({PROPOSED}) w WHERE field_id = $1"
    )))
    .bind(field)
    .fetch_one(tx.conn())
    .await?)
}

/// This field no longer has its changes accepted: whoever decides it says what becomes of
/// those that wait.
pub async fn settle_field(
    tx: &mut TenantTx,
    tables: &[&Table],
    field: &Field,
    how: Option<Settled>,
) -> Result<()> {
    let waiting: Vec<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT request_id FROM ({PROPOSED}) w WHERE field_id = $1 ORDER BY request_id"
    )))
    .bind(field.id)
    .fetch_all(tx.conn())
    .await?;
    if waiting.is_empty() {
        return Ok(());
    }
    let Some(how) = how else {
        let count = i64::try_from(waiting.len()).unwrap_or(i64::MAX);
        return Err(Error::conflict(Reason::ChangesWait { count }).on(SETTLED));
    };
    for id in waiting {
        let request = find(tx, id).await?.ok_or(Error::NotFound)?;
        let Some(request) = hold(tx, &request).await? else {
            continue;
        };
        let (state, event) = match how {
            Settled::Accept => {
                apply(tx, tables, &request, Some(field.id)).await?;
                ("accepted", ACCEPTED)
            }
            Settled::Cancel => ("cancelled", CANCELLED),
        };
        take(tx, id, &[field.id], state, Some(event)).await?;
    }
    Ok(())
}

#[derive(Clone, sqlx::FromRow)]
struct Request {
    id: Uuid,
    object: String,
    record_id: Uuid,
    target: String,
    row_id: Uuid,
    #[sqlx(json)]
    labels: Labels,
    actor: String,
    author: Option<Uuid>,
    /// Name of the author, and of the connection that asked for them.
    author_name: Option<String>,
    connection: Option<String>,
    state: String,
    reason: Option<String>,
    created_at: DateTime<Utc>,
    decided_by: Option<String>,
    decided_at: Option<DateTime<Utc>>,
}

const REQUESTS: &str = "SELECT r.id, r.object, r.record_id, r.target, r.row_id, r.labels,
        r.actor, r.author, m.name AS author_name, c.name AS connection, r.state, r.reason,
        r.created_at, d.name AS decided_by, r.decided_at
    FROM schemas.change_requests r
        LEFT JOIN kernel.members m ON m.user_id = r.author
        LEFT JOIN kernel.connections c ON c.id = r.connection_id
        LEFT JOIN kernel.members d ON r.decided_by = 'user:' || d.user_id";

async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Request>> {
    Ok(
        sqlx::query_as(AssertSqlSafe(format!("{REQUESTS} WHERE r.id = $1")))
            .bind(id)
            .fetch_optional(tx.conn())
            .await?,
    )
}

/// Nobody else changes the record of this request, nor answers it. As it is then: none if it
/// does not wait any more.
async fn hold(tx: &mut TenantTx, request: &Request) -> Result<Option<Request>> {
    hold_record(tx, &request.object, request.record_id).await?;
    let now = find(tx, request.id).await?;
    Ok(now.filter(|now| now.state == "waiting"))
}

/// Always in this order: the record, then what waits for it.
async fn hold_record(tx: &mut TenantTx, object: &str, id: Uuid) -> Result<()> {
    let table = match type_of(tx, object).await {
        // The records of an archived object leave too.
        Err(Error::NotFound) => {
            let own = retention::ever(tx, object).await?;
            own.ok_or(Error::NotFound)?.table.name
        }
        found => found?.object.table,
    };
    sqlx::query(AssertSqlSafe(format!(
        "SELECT FROM {table} WHERE id = $1 FOR UPDATE"
    )))
    .bind(id)
    .execute(tx.conn())
    .await?;
    lock(tx, id).await
}

async fn type_of(tx: &mut TenantTx, object: &str) -> Result<RecordType> {
    let records = tx.records().await?;
    let record = records.iter().find(|one| one.object.name == object);
    record.cloned().ok_or(Error::NotFound)
}

/// Gives a record what was asked for it, or only one of these fields. All is checked again:
/// the norms, the lists and the other records may not be what they were.
async fn apply(
    tx: &mut TenantTx,
    tables: &[&Table],
    request: &Request,
    only: Option<Uuid>,
) -> Result<()> {
    let over_by_now = || Error::conflict(Reason::ChangeDecided);
    let find = |is: &dyn Fn(&Table) -> bool| tables.iter().copied().find(|table| is(table));
    let table = find(&|table| table.target == request.target).ok_or_else(over_by_now)?;
    let record = type_of(tx, &request.object).await?;
    let definition = table.definition(tx).await?;
    let definition = definition.ok_or_else(over_by_now)?;
    let (row, id) = (request.row_id, request.record_id);
    let proposed = proposed_in(tx, &[request.id]).await?;
    let asked = definition.active_fields().filter_map(|field| {
        let mut all = proposed.iter();
        let one = all.find(|one| one.field_id == field.id)?;
        let is_asked = only.is_none_or(|only| only == field.id);
        is_asked.then(|| (field.key.clone(), one.value.clone()))
    });
    let asked: Map<String, Value> = asked.collect();
    if asked.is_empty() {
        return Err(over_by_now());
    }
    let asked = definition.validate_these(&asked)?;
    let mut rows = values::whole_rows(tx, table.name, &[row], Some(&definition)).await?;
    let current = rows.remove(&row).ok_or_else(over_by_now)?;
    let after = over(current.clone(), &asked);
    // What only some rows of a linked table have goes with them.
    let hosts = record.table.parts.iter().filter_map(|shown| {
        let mut parts = record.object.parts.iter();
        let part = parts.find(|part| part.field == shown.field)?;
        Some((part.table, shown.look.host()?))
    });
    let mut hosts = hosts.filter(|(of, _)| *of == table.name);
    let place = hosts.next().map_or(table.name, |(_, host)| host);
    let mut parts = record.object.parts.iter();
    let part = parts.find(|part| part.table == place);
    let fields = match (&table.owner, part) {
        (Some(_), Some(part)) => vec![acts::part(part.field)],
        _ => asked
            .keys()
            .map(|key| format!("{EXTENDED}.{key}"))
            .collect(),
    };
    specializations::check_active(tx, tables, table, row).await?;
    let act = Act {
        object: &request.object,
        record: id,
        key: EDIT,
        fields: &fields,
        other: None,
    };
    acts::check(tx, act).await?;
    table
        .put(tx, row, Some(&definition), &after, &current)
        .await?;
    // Whoever has the record open reads it again before changing it.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE {} SET version = version + 1, updated_at = now() WHERE id = $1",
        record.object.table
    )))
    .bind(id)
    .execute(tx.conn())
    .await?;
    let assignment = record.in_charge;
    let assignment = assignment
        .ok_or_else(|| Error::Internal(format!("nobody is in charge of {}", request.object)))?;
    events::record(tx, assignment.changed, id).await
}

/// Who asks for something about the requests, and what they can do with them.
struct Judge {
    person: Option<Uuid>,
    is_admin: bool,
    role: Option<Uuid>,
    /// The only one who can sign in: there is nobody else to ask.
    alone: bool,
}

impl Judge {
    async fn of(tx: &mut TenantTx) -> Result<Self> {
        let person = tx.context().user_id();
        let alone = sqlx::query_scalar(
            "SELECT count(*) = 1 AND bool_or(user_id = $1) IS TRUE
             FROM kernel.members WHERE active",
        )
        .bind(person)
        .fetch_one(tx.conn())
        .await?;
        Ok(Self {
            person,
            is_admin: tx.allows(Permission::Admin),
            role: auth::own_role(tx).await?,
            alone,
        })
    }

    fn is_author(&self, request: &Request) -> bool {
        self.person.is_some() && self.person == request.author
    }

    /// They can accept any change of these fields that someone else asks for. A token of the
    /// company is nobody.
    fn approves(&self, fields: &[&Field]) -> bool {
        let has_role = |field: &&Field| self.role.is_some_and(|it| field.approvers.contains(&it));
        self.person.is_some()
            && !fields.is_empty()
            && (self.is_admin || fields.iter().all(has_role))
    }

    /// Why they cannot answer this request.
    fn refusal(&self, request: &Request, fields: &[&Field]) -> Option<Reason> {
        match self.is_author(request) {
            true if self.alone => None,
            true => Some(Reason::OwnChange),
            false if self.approves(fields) => None,
            false => Some(Reason::NotApprover),
        }
    }
}

/// A request that waits, with the fields that it is about.
struct Waiting {
    request: Request,
    values: Vec<(Field, Value)>,
}

impl Waiting {
    fn fields(&self) -> Vec<&Field> {
        self.values.iter().map(|(field, _)| field).collect()
    }
}

/// Those that wait, among what whoever asks may see: all of them, or those of a record.
async fn waiting(tx: &mut TenantTx, record: Option<Uuid>) -> Result<Vec<Waiting>> {
    let requests: Vec<Request> = sqlx::query_as(AssertSqlSafe(format!(
        "{REQUESTS} WHERE r.state = 'waiting' AND ($1::uuid IS NULL OR r.record_id = $1)
             AND r.target <> ALL ($2)
         ORDER BY r.created_at, r.id"
    )))
    .bind(record)
    .bind(unseen::targets(tx).await?)
    .fetch_all(tx.conn())
    .await?;
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = requests.iter().map(|one| one.id).collect();
    let proposed = proposed_in(tx, &ids).await?;
    let fields = store::all_fields(tx).await?;
    let all = requests.into_iter().map(|request| {
        let its = proposed.iter().filter(|one| one.request_id == request.id);
        let values = its.filter_map(|one| {
            let field = fields.iter().find(|field| field.id == one.field_id)?;
            Some((field.clone(), one.value.clone()))
        });
        Waiting {
            values: values.collect(),
            request,
        }
    });
    Ok(all.filter(|one| !one.values.is_empty()).collect())
}

/// What is told of a value: those that are masked stay so.
fn told(field: &Field, value: &Value) -> Value {
    match (field.shown(), value) {
        (Some(shown), Value::String(text)) => masks::mask(text, shown).into(),
        _ => value.clone(),
    }
}

/// A change that waits, as the screens show it.
#[derive(Serialize, TS)]
#[ts(export, rename = "WaitingChange")]
struct Told {
    id: Uuid,
    /// The record: its type, its id and its name.
    object: String,
    record: Uuid,
    name: String,
    /// The linked table that has it, and its row there. None for the record itself.
    part: Option<Labels>,
    row: Option<Uuid>,
    /// Names of the fields.
    labels: Labels,
    values: Vec<ProposedValue>,
    /// Who asked, as the events tell it.
    actor: String,
    actor_name: Option<String>,
    connection: Option<String>,
    asked_at: DateTime<Utc>,
    /// The person asked for it themselves.
    own: bool,
    /// They are the only user of the company: they can accept it, and the history says so.
    alone: bool,
    /// Names of the roles that can accept it. An administrator always can, but for their own.
    roles: Vec<String>,
    /// Someone besides the author has one of them, without being an administrator.
    reachable: bool,
    #[ts(as = "Vec<ScreenAction>")]
    actions: Vec<Deed>,
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ProposedValue {
    field: Uuid,
    /// Null to empty the field.
    value: Value,
    /// To have all of it, when only its last characters are told. None for who cannot.
    #[ts(as = "Option<ScreenAction>")]
    reveal: Option<Deed>,
}

/// A change that the person asked for, and that was refused since.
#[derive(Serialize, TS)]
#[ts(export)]
struct RefusedChange {
    id: Uuid,
    labels: Labels,
    row: Option<Uuid>,
    reason: Option<String>,
    by: Option<String>,
    at: Option<DateTime<Utc>>,
}

/// What can be done with one of them, under the key and the name that a button has.
fn actions(judge: &Judge, one: &Waiting, place: &Place) -> Vec<Deed> {
    let deed = |key, names: Names| Deed::new(key, names, place.pause.as_ref());
    let mut all = Vec::new();
    if judge.refusal(&one.request, &one.fields()).is_none() {
        all.push(deed(ACCEPT, ACCEPTS));
        if !judge.is_author(&one.request) {
            all.push(deed(REFUSE, REFUSES));
        }
    }
    if judge.is_author(&one.request) {
        all.push(deed(WITHDRAW, WITHDRAWS));
    }
    all
}

/// The roles that can accept a change of all these fields, and whether someone besides its
/// author has one.
async fn approvers(
    tx: &mut TenantTx,
    fields: &[&Field],
    author: Option<Uuid>,
) -> Result<(Vec<String>, bool)> {
    let all: Vec<Uuid> = match fields.split_first() {
        None => Vec::new(),
        Some((first, others)) => {
            let in_all = |role: &&Uuid| others.iter().all(|field| field.approvers.contains(role));
            first.approvers.iter().filter(in_all).copied().collect()
        }
    };
    Ok(sqlx::query_as(
        "SELECT COALESCE(array_agg(r.name ORDER BY r.name), '{}'),
                COALESCE(bool_or(EXISTS (
                    SELECT FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
                    WHERE p.role_id = r.id AND m.active AND m.user_id IS DISTINCT FROM $2)), false)
         FROM kernel.roles r WHERE r.id = ANY ($1)",
    )
    .bind(all)
    .bind(author)
    .fetch_one(tx.conn())
    .await?)
}

async fn tell(
    tx: &mut TenantTx,
    judge: &Judge,
    place: &Place,
    name: &str,
    one: &Waiting,
) -> Result<Told> {
    let Waiting { request, values } = one;
    let mut parts = place.record.object.parts.iter();
    let part = parts.find(|part| {
        part.properties
            .is_some_and(|it| it.target == request.target)
    });
    let (roles, reachable) = approvers(tx, &one.fields(), request.author).await?;
    let mut shown = Vec::new();
    for (field, value) in values {
        let hidden = field.masked && !value.is_null();
        let can = hidden && masked::can_see(tx, field).await?;
        shown.push(ProposedValue {
            field: field.id,
            value: told(field, value),
            reveal: can.then(|| Deed::new(masked::REVEAL, masked::REVEALS, place.pause.as_ref())),
        });
    }
    let own = judge.is_author(request);
    Ok(Told {
        id: request.id,
        object: request.object.clone(),
        record: request.record_id,
        name: name.to_owned(),
        row: part.map(|_| request.row_id),
        part: part.map(|part| part.names.into()),
        labels: request.labels.clone(),
        values: shown,
        actor: request.actor.clone(),
        actor_name: request.author_name.clone(),
        connection: request.connection.clone(),
        asked_at: request.created_at,
        alone: own && judge.alone,
        own,
        roles,
        reachable,
        actions: actions(judge, one, place),
    })
}

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/approvals", get(all))
        .route("/approvals/{id}/accept", post(accept))
        .route("/approvals/{id}/refuse", post(refuse))
        .route("/approvals/{id}/withdraw", post(withdraw))
        .route("/approvals/{id}/reveal", post(reveal))
        .route("/approvals/records/{object}/{id}", get(of_record))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct ChangesToApprove {
    /// The person can accept the changes of a field at least.
    approver: bool,
    changes: Vec<Told>,
}

/// Those that the person can answer, on the records that they see, the oldest first.
async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<ChangesToApprove>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let judge = Judge::of(&mut tx).await?;
    let fields = store::all_fields(&mut tx).await?;
    let mut fields =
        (fields.iter()).filter(|field| field.needs_approval && field.archived_at.is_none());
    let approver = fields.any(|field| judge.approves(&[field]));
    let mut found: HashMap<String, Vec<Waiting>> = HashMap::new();
    for one in waiting(&mut tx, None).await? {
        if judge.refusal(&one.request, &one.fields()).is_none() {
            found
                .entry(one.request.object.clone())
                .or_default()
                .push(one);
        }
    }
    let mut changes = Vec::new();
    for (object, waiting) in found {
        // Not for who does not see these records, nor while their module is archived.
        let place = match Place::of(&mut tx, &object, None).await {
            Ok(place) => place,
            Err(error @ (Error::Database(_) | Error::Internal(_))) => return Err(error),
            Err(_) => continue,
        };
        let ids: Vec<Uuid> = waiting.iter().map(|one| one.request.record_id).collect();
        let names = links::names(&mut tx, &place.record, &ids).await?;
        for one in &waiting {
            if let Some(name) = names.get(&one.request.record_id) {
                changes.push(tell(&mut tx, &judge, &place, name, one).await?);
            }
        }
    }
    changes.sort_by_key(|one| (one.asked_at, one.id));
    Ok(Json(ChangesToApprove { approver, changes }))
}

#[derive(Serialize, TS)]
#[ts(export)]
struct RecordChanges {
    waiting: Vec<Told>,
    /// Those of the person, until they ask again for a change there.
    refused: Vec<RefusedChange>,
}

/// What waits for a record.
async fn of_record(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<RecordChanges>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let place = Place::of(&mut tx, &object, Some(id)).await?;
    let judge = Judge::of(&mut tx).await?;
    let mut told = Vec::new();
    for one in waiting(&mut tx, Some(id)).await? {
        told.push(tell(&mut tx, &judge, &place, "", &one).await?);
    }
    let refused: Vec<Request> = sqlx::query_as(AssertSqlSafe(format!(
        "{REQUESTS} WHERE r.record_id = $1 AND r.author = $2 AND r.state = 'refused'
             AND r.target <> ALL ($3)
             AND r.decided_at > now() - interval '30 days'
             AND NOT EXISTS (SELECT FROM schemas.change_requests later
                             WHERE later.row_id = r.row_id AND later.created_at > r.decided_at)
         ORDER BY r.decided_at DESC"
    )))
    .bind(id)
    .bind(judge.person)
    .bind(unseen::targets(&mut tx).await?)
    .fetch_all(tx.conn())
    .await?;
    let refused = refused.into_iter().map(|one| RefusedChange {
        id: one.id,
        labels: one.labels,
        row: (one.row_id != id).then_some(one.row_id),
        reason: one.reason,
        by: one.decided_by,
        at: one.decided_at,
    });
    Ok(Json(RecordChanges {
        waiting: told,
        refused: refused.collect(),
    }))
}

/// What someone answers.
enum Answer {
    /// `alone`: they know that the change is theirs, and that they are the only user.
    Accept {
        alone: bool,
    },
    Refuse {
        reason: String,
    },
    Withdraw,
}

/// Only one answer counts: the others are told that it came too late.
async fn answer(
    tx: &mut TenantTx,
    known: &'static [Table],
    id: Uuid,
    answer: Answer,
) -> Result<Place> {
    let request = find(tx, id).await?.ok_or(Error::NotFound)?;
    // The same refusal for a record that they do not see and for what is not there.
    let place = Place::of(tx, &request.object, Some(request.record_id)).await?;
    if let Some(pause) = &place.pause {
        return Err(Error::conflict(pause.clone()));
    }
    let gone = || Error::conflict(Reason::ChangeDecided);
    let request = hold(tx, &request).await?.ok_or_else(gone)?;
    let judge = Judge::of(tx).await?;
    let all = waiting(tx, Some(request.record_id)).await?.into_iter();
    let one = all.into_iter().find(|one| one.request.id == id);
    let one = one.ok_or_else(gone)?;
    if let Answer::Withdraw = answer {
        if !judge.is_author(&request) {
            return Err(Error::forbidden(Reason::NotAuthor));
        }
        end(tx, &[id], "withdrawn", Some(WITHDRAWN)).await?;
        return Ok(place);
    }
    if let Some(refused) = judge.refusal(&request, &one.fields()) {
        return Err(Error::forbidden(refused));
    }
    let own = judge.is_author(&request);
    match answer {
        Answer::Accept { alone } => {
            if own && !alone {
                return Err(Error::conflict(Reason::OwnChangeAlone));
            }
            let tables = own::tables(tx, known).await?;
            apply(tx, &tables, &request, None).await?;
            if own {
                sqlx::query("UPDATE schemas.change_requests SET alone = true WHERE id = $1")
                    .bind(id)
                    .execute(tx.conn())
                    .await?;
            }
            end(tx, &[id], "accepted", Some(ACCEPTED)).await?;
        }
        Answer::Refuse { reason } => {
            let reason = required(REASON, reason)?;
            sqlx::query("UPDATE schemas.change_requests SET reason = $2 WHERE id = $1")
                .bind(id)
                .bind(reason)
                .execute(tx.conn())
                .await?;
            end(tx, &[id], "refused", Some(REFUSED)).await?;
        }
        Answer::Withdraw => {}
    }
    Ok(place)
}

async fn answered(
    db: &Db,
    ctx: &Context,
    known: &'static [Table],
    id: Uuid,
    given: Answer,
) -> Result<Json<()>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    answer(&mut tx, known, id, given).await?;
    tx.commit().await?;
    Ok(Json(()))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ChangeAccepted {
    /// The only user of the company accepts their own change, and knows that it is told.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    alone: bool,
}

async fn accept(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(ChangeAccepted { alone }): Json<ChangeAccepted>,
) -> Result<Json<()>> {
    answered(&db, &ctx, known, id, Answer::Accept { alone }).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ChangeRefused {
    /// Why. The author of the change reads it.
    reason: String,
}

async fn refuse(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(ChangeRefused { reason }): Json<ChangeRefused>,
) -> Result<Json<()>> {
    answered(&db, &ctx, known, id, Answer::Refuse { reason }).await
}

async fn withdraw(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<()>> {
    answered(&db, &ctx, known, id, Answer::Withdraw).await
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct ProposedValueToShow {
    field: Uuid,
}

/// Gives the whole value that is asked for a masked field, and has the history tell it.
async fn reveal(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(asked): Json<ProposedValueToShow>,
) -> Result<impl IntoResponse> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let request = find(&mut tx, id).await?.ok_or(Error::NotFound)?;
    let (object, record) = (&request.object, request.record_id);
    let place = Place::of(&mut tx, object, Some(record)).await?;
    if let Some(pause) = place.pause {
        return Err(Error::conflict(pause));
    }
    let all = waiting(&mut tx, Some(record)).await?.into_iter();
    let its = all.filter(|one| one.request.id == id);
    let mut its = its.flat_map(|one| one.values);
    let found = its.find(|(field, _)| field.id == asked.field);
    let (field, value) = found.ok_or(Error::NotFound)?;
    let Value::String(value) = value else {
        return Err(Error::NotFound);
    };
    if !field.masked || !masked::can_see(&mut tx, &field).await? {
        return Err(Error::NotFound);
    }
    masked::note(&mut tx, object, record, &field, None).await?;
    tx.commit().await?;
    Ok((
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(WholeValue { value }),
    ))
}

/// Those of a record that this action can be about.
async fn choices(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Vec<Choice>> {
    let Some(one) = place.on.filter(|one| !one.closed) else {
        return Ok(Vec::new());
    };
    let judge = Judge::of(tx).await?;
    let all = waiting(tx, Some(one.id)).await?.into_iter().filter(|one| {
        let own = judge.is_author(&one.request);
        match key {
            WITHDRAW => own,
            // The screen asks the only user of a company whether they know what they do.
            _ => !own && judge.refusal(&one.request, &one.fields()).is_none(),
        }
    });
    let choices = all.map(|one| {
        let author = one.request.author_name.clone().unwrap_or_default();
        let labels = Labels::in_each(|language| {
            let values = one.values.iter().map(|(field, value)| {
                let any = field.labels.iter().next().map(|(_, name)| name);
                let name = field.labels.get(language).or(any).unwrap_or(&field.key);
                match told(field, value) {
                    Value::String(value) => format!("{name} · {value}"),
                    _ => name.to_owned(),
                }
            });
            let values = values.chain(Some(author.clone()).filter(|author| !author.is_empty()));
            values.collect::<Vec<_>>().join(" · ")
        });
        Choice {
            key: one.request.id.to_string(),
            labels,
        }
    });
    Ok(choices.collect())
}

/// For programs: the screens show each change with its own buttons.
pub async fn deeds(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let mut all = Vec::new();
    for (key, names) in [
        (ACCEPT, ACCEPTS_CHANGE),
        (REFUSE, REFUSES_CHANGE),
        (WITHDRAW, WITHDRAWS),
    ] {
        if !choices(tx, place, key).await?.is_empty() {
            all.push(place.deed(tx, key, names, Permission::Member));
        }
    }
    Ok(all)
}

pub async fn asks(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Asks>> {
    if ![ACCEPT, REFUSE, WITHDRAW].contains(&key) {
        return Ok(None);
    }
    let which = Asked {
        choices: choices(tx, place, key).await?,
        ..Asked::new(CHANGE, CHANGES, Kind::Choice).required()
    };
    let why = (key == REFUSE).then(|| Asked::new(REASON, WHY, Kind::Text).required());
    Ok(Some(Asks {
        fields: [which].into_iter().chain(why).collect(),
        ..Asks::default()
    }))
}

pub async fn act(
    tx: &mut TenantTx,
    known: &'static [Table],
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let text = |key: &str| values.get(key).and_then(Value::as_str).unwrap_or_default();
    let given = match key {
        ACCEPT => Answer::Accept { alone: false },
        REFUSE => Answer::Refuse {
            reason: text(REASON).to_owned(),
        },
        WITHDRAW => Answer::Withdraw,
        _ => return Ok(None),
    };
    let id = text(CHANGE).parse().map_err(|_| Error::NotFound)?;
    let on = place.on.map(|one| one.id);
    let request = find(tx, id).await?.ok_or(Error::NotFound)?;
    if Some(request.record_id) != on {
        return Err(Error::NotFound);
    }
    answer(tx, known, id, given).await?;
    Ok(Some(Done::new(place.object(), request.record_id)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn map(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn what_is_proposed_goes_over_what_is_there() {
        let had = map(json!({ "iban": "A", "bic": "B", "holder": "C" }));
        let asked = map(json!({ "iban": "Z", "bic": null, "note": "D" }));
        let all = over(had, &asked);
        assert_eq!(all, map(json!({ "iban": "Z", "holder": "C", "note": "D" })));
    }

    #[test]
    fn only_people_are_behind_an_actor() {
        let id = Uuid::from_u128(7);
        assert_eq!(person_of(&format!("user:{id}")), Some(id));
        assert_eq!(person_of("token:Site web"), None);
        assert_eq!(person_of("system:workflow"), None);
    }
}
