//! The event that another setting brings with it: « Formulaire « Contact » déposé ». It is
//! one of the tenant like the others: whatever listens to events listens to it. Only its
//! name and its fields follow that setting, each time that it is saved.

use crm_kernel::culture::Labels;
use crm_kernel::uses;
use crm_kernel::{Error, Result, TenantTx};
use serde_json::{from_value, json};

use crate::business::{self, BusinessEvent, BusinessEventInput};
use crate::model::{Field, FieldType};
use crate::{Definition, Table, own, store};

/// A field of such an event. It takes whatever the setting lets through: neither a norm nor
/// a limit, and it is never required.
#[derive(Clone, Debug)]
pub struct MirroredField {
    pub key: String,
    pub labels: Labels,
    pub field_type: FieldType,
    pub multiple: bool,
    /// Key of its list, for a list.
    pub list: Option<String>,
}

impl MirroredField {
    fn is_same_kind(&self, field: &Field) -> bool {
        (self.field_type, self.multiple, &self.list)
            == (field.field_type, field.multiple, &field.list)
    }
}

/// Makes the event, with its fields in this order.
pub async fn make_mirrored(
    tx: &mut TenantTx,
    known: &'static [Table],
    input: BusinessEventInput,
    fields: &[MirroredField],
) -> Result<BusinessEvent> {
    let event = business::make(tx, input).await?;
    follow(tx, known, &event, fields).await?;
    Ok(event)
}

/// Gives the event this name and these fields. One that it does not have any more is
/// archived: what was sent with it stays readable. To call once the setting is saved.
pub async fn keep_mirrored(
    tx: &mut TenantTx,
    known: &'static [Table],
    key: &str,
    labels: Labels,
    fields: &[MirroredField],
) -> Result<()> {
    let (event, _) = found(tx, key).await?;
    let event = match event.labels == labels {
        true => event,
        false => business::change(tx, event.id, labels, None).await?,
    };
    follow(tx, known, &event, fields).await
}

/// To call once the setting is gone. Refused while anything listens to the event.
pub async fn remove_mirrored(tx: &mut TenantTx, key: &str) -> Result<()> {
    let (event, _) = found(tx, key).await?;
    business::remove(tx, event.id).await
}

async fn found(tx: &mut TenantTx, key: &str) -> Result<(BusinessEvent, Definition)> {
    let found = business::event_with_fields(tx, key).await?;
    found.ok_or(Error::NotFound)
}

async fn follow(
    tx: &mut TenantTx,
    known: &'static [Table],
    event: &BusinessEvent,
    fields: &[MirroredField],
) -> Result<()> {
    uses::lock(tx).await?;
    let schema = store::for_target(tx, &event.target()).await?;
    let schema = schema.ok_or(Error::NotFound)?;
    let id = schema.schema.id;
    let there: Vec<Field> = schema.fields_of(id).to_vec();
    drop(schema);
    let tables = own::tables(tx, known).await?;
    // First those that go: another one may take their name.
    for field in &there {
        let is_left = fields.iter().any(|one| one.key == field.key);
        if !is_left && field.archived_at.is_none() {
            store::set_field_archived(tx, &tables, id, field.id, true).await?;
        }
    }
    for (position, one) in fields.iter().enumerate() {
        let Some(field) = there.iter().find(|field| field.key == one.key) else {
            let input = json!({
                "key": one.key, "labels": one.labels, "type": one.field_type,
                "multiple": one.multiple, "list": one.list, "nested_schema_id": null,
                "position": position,
            });
            store::add_field(tx, &tables, id, from_value(input)?).await?;
            continue;
        };
        if field.archived_at.is_some() {
            store::set_field_archived(tx, &tables, id, field.id, false).await?;
        }
        let is_same = one.is_same_kind(field);
        let is_placed = usize::try_from(field.position).ok() == Some(position);
        if is_same && is_placed && field.labels == one.labels {
            continue;
        }
        let kind = (!is_same).then_some(one.field_type);
        let input = json!({
            "labels": one.labels, "type": kind, "multiple": one.multiple, "required": false,
            "list": one.list.as_ref().filter(|_| !is_same), "position": position,
        });
        store::update_field(tx, &tables, id, field.id, from_value(input)?).await?;
    }
    Ok(())
}
