//! The service that sends an event of the tenant, from a record. Which one is told by its
//! context, and gives the fields. It knows nothing of who calls it, nor of who listens:
//! an event that nobody waits for is sent all the same.

use crm_kernel::culture::Names;
use crm_kernel::records::EXTENDED;
use crm_kernel::{Error, Permission, Result, TenantTx, events};
use crm_schemas::{BusinessEvent, Definition, Sending};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::Reason;
use crate::base::{Expected, Field, Given, Kind};
use crate::call::Inputs;
use crate::model::Found;
use crate::native::{CRM, RECORD, refused};

pub const KEY: &str = "send_event";

pub const NAMES: Names = Names::new(
    "Déclencher un évènement",
    "Send an event",
    "Activar un evento",
    "Ereignis auslösen",
    "Attivare un evento",
);

pub const CONTEXT: &[Expected] = &[Expected::Object, Expected::Event];

/// Among what it gives: the id of the event in the journal.
pub const EVENT: &str = "event";

pub fn name() -> String {
    format!("{CRM}:{KEY}")
}

/// An event, and the type of record that it is sent from.
pub struct Chosen {
    event: BusinessEvent,
    definition: Definition,
    object: &'static str,
    /// Whoever can change such a record can send one from it.
    write: Option<Permission>,
    fields: Vec<Field>,
}

/// Refused if it is not told, or not there any more.
pub async fn within(tx: &mut TenantTx, given: &Given) -> Result<Chosen> {
    let told = |expected: Expected| {
        let told = given.get(expected.key()).filter(|told| !told.is_empty());
        told.ok_or_else(|| refused(Reason::ContextMissing, expected))
    };
    let (object, target) = (told(Expected::Object)?, told(Expected::Event)?);
    let records = tx.records().await?;
    let record = records.iter().find(|record| record.object.name == object);
    let record = record.ok_or_else(|| refused(Reason::ContextUnknown, Expected::Object))?;
    let found = match crm_schemas::event_in(target) {
        Some(key) => crm_schemas::event_with_fields(tx, key).await?,
        None => None,
    };
    // Its key could now be that of another module.
    let found = found.filter(|(event, _)| event.target() == *target);
    let (event, definition) =
        found.ok_or_else(|| refused(Reason::ContextUnknown, Expected::Event))?;
    let from = Field {
        object: Some(object.clone()),
        ..Field::new(RECORD, record.object.names, Kind::Record)
    };
    let own = crm_schemas::schema_fields(tx, &definition)
        .await?
        .into_iter();
    let own = own.map(|field| Field {
        key: format!("{EXTENDED}.{}", field.key),
        ..field
    });
    Ok(Chosen {
        fields: std::iter::once(from.required()).chain(own).collect(),
        object: record.object.name,
        write: record.write,
        event,
        definition,
    })
}

/// An event ready to leave.
pub struct Departure {
    key: String,
    /// Key of the module of what sends it.
    pub by: String,
    object: &'static str,
    record: Uuid,
    values: Map<String, Value>,
    write: Option<Permission>,
}

impl Departure {
    pub fn needs(&self) -> Option<Permission> {
        self.write
    }
}

impl Chosen {
    pub fn fields(&self) -> Vec<Field> {
        self.fields.clone()
    }

    /// `given` suits the fields. They also have limits, which their schema knows.
    pub fn depart(self, given: &Inputs) -> Result<Departure> {
        let record = given.get(RECORD).and_then(Value::as_str);
        let record = record.and_then(|id| Uuid::parse_str(id).ok());
        let record = record.ok_or_else(|| Error::Internal("no record to send from".into()))?;
        let values = given.iter().filter_map(|(key, value)| {
            let key = key.strip_prefix(EXTENDED)?.strip_prefix('.')?;
            Some((key.to_owned(), value.clone()))
        });
        let checked = self.definition.validate(&values.collect(), &Map::new());
        Ok(Departure {
            values: checked.map_err(|error| error.within("inputs"))?,
            key: self.event.key,
            by: self.event.module,
            object: self.object,
            record,
            write: self.write,
        })
    }
}

/// Gives the record and the event. Whoever calls undoes it if it fails.
pub async fn run(tx: &mut TenantTx, departure: Departure) -> Result<Found> {
    events::check_chain(tx).await?;
    let Departure {
        key,
        by,
        object,
        record,
        values,
        ..
    } = &departure;
    let sending = Sending {
        key,
        by,
        record: Some((object, *record)),
        values,
        shown: false,
    };
    let sent = crm_schemas::send(tx, sending).await;
    let id = sent.map_err(|error| error.within("inputs"))?;
    Ok(Found::from([
        (RECORD.to_owned(), record.to_string()),
        (EVENT.to_owned(), id.to_string()),
    ]))
}
