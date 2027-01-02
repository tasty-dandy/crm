//! What records that are about to be written would start, told before anyone writes them.

use crm_kernel::culture::Labels;
use crm_kernel::{Result, TenantTx};

use crate::automations;
use crate::model::Start;
use crate::store;

/// A workflow or an automation that an event starts.
#[derive(Clone, Debug)]
pub struct Starting {
    pub labels: Labels,
    pub automation: bool,
    /// A guard, or the value that a field goes to, decides for each record.
    pub sometimes: bool,
}

/// Those that this event starts on records of this type. `changed`: the fields that change,
/// by their keys, when the event tells of a change.
pub async fn starting(
    tx: &mut TenantTx,
    object: &str,
    event: &str,
    changed: Option<&[&str]>,
) -> Result<Vec<Starting>> {
    let mut all = Vec::new();
    for one in store::started_by(tx, event, Some(object)).await? {
        all.push((one.labels, false, one.definition.starts));
    }
    for one in automations::started_by(tx, event, Some(object)).await? {
        all.push((one.labels, true, one.definition.starts));
    }
    let told = all.into_iter().filter_map(|(labels, automation, starts)| {
        let mut starts = starts.iter().filter(|start| start.event == event);
        let sometimes = starts.try_fold(None, |sometimes: Option<bool>, start| {
            match (can_be(start, changed), sometimes) {
                (None, before) => Ok(before),
                // One that always does is enough.
                (Some(false), _) => Err(false),
                (Some(true), _) => Ok(Some(true)),
            }
        });
        Some(Starting {
            labels,
            automation,
            sometimes: sometimes.unwrap_or_else(Some)?,
        })
    });
    Ok(told.collect())
}

/// Whether it depends on each record. `None` when what it waits for does not change.
fn can_be(start: &Start, changed: Option<&[&str]>) -> Option<bool> {
    if let (Some(change), Some(changed)) = (&start.change, changed)
        && !changed.contains(&change.field.as_str())
    {
        return None;
    }
    Some(start.guard.is_some() || start.change.is_some())
}
