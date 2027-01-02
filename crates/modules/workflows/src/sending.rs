//! The events of the tenant that the steps send, by a service like any other. Always from
//! the record that follows the workflow. What one of them starts says where it comes from.

use crm_kernel::culture::Labels;
use crm_kernel::events::{Change, Occurrence};
use crm_kernel::{Error, Result, TenantTx};
use crm_presets::Fill;
use crm_schemas::BusinessEvent;
use crm_services::{EVENT, Found};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::model::Action;
use crate::sources::RECORD;
use crate::{INSTANCES, Reason};

/// An event that an action sent, in the words of that day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowSentEvent")]
pub struct EventSent {
    /// In the journal.
    pub id: Uuid,
    pub labels: Labels,
}

/// What sent an event or started an automation, in the words of that day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowSender")]
pub struct Sender {
    /// Name of the workflow, or of the automation.
    pub workflow: Labels,
    /// The step where the record was going. None for an automation.
    pub to: Option<Labels>,
}

/// What an action just sent, if it sends something.
pub async fn sent(tx: &mut TenantTx, action: &Action, found: &Found) -> Result<Option<EventSent>> {
    let Some(target) = action.sends() else {
        return Ok(None);
    };
    let id = found.get(EVENT).and_then(|id| id.parse().ok());
    let mut all = crm_schemas::business_events(tx).await?.into_iter();
    let event = all.find(|event| event.target() == target);
    match id.zip(event) {
        Some((id, BusinessEvent { labels, .. })) => Ok(Some(EventSent { id, labels })),
        None => Err(Error::Internal(format!("{target} was not sent"))),
    }
}

/// Which workflow or automation sent this event, if one did. `changes`: those of its
/// operation, where the passage of a workflow says what it sent.
pub async fn sender(
    tx: &mut TenantTx,
    event: &Occurrence,
    changes: &[Change],
) -> Result<Option<Sender>> {
    #[derive(Deserialize)]
    struct Last {
        #[serde(default)]
        sent_events: Vec<EventSent>,
        #[serde(flatten)]
        sender: Sender,
    }
    let passages = changes.iter().filter(|one| one.table_name == INSTANCES);
    let mut passages = passages.filter_map(|one| {
        let last = one.after.as_ref()?.get("last")?;
        Last::deserialize(last).ok()
    });
    let passage = passages.find(|last| last.sent_events.iter().any(|one| one.id == event.id));
    if let Some(passage) = passage {
        return Ok(Some(passage.sender));
    }
    // No event tells the boxes of an automation one by one.
    let sql = "SELECT r.labels FROM workflows.runs r JOIN workflows.passages p ON p.run_id = r.id
               WHERE r.record_id = $1 AND p.sent ->> 'id' = $2 LIMIT 1";
    let automation: Option<Json<Labels>> = sqlx::query_scalar(sql)
        .bind(event.object_id)
        .bind(event.id.to_string())
        .fetch_optional(tx.conn())
        .await?;
    Ok(automation.map(|Json(workflow)| Sender { workflow, to: None }))
}

/// An event leaves from the record that follows the workflow, and from no other one:
/// whatever listens to it is about this one.
pub fn check(action: &Action) -> Result<()> {
    let from = |fill: &Fill| matches!(fill, Fill::Link { source } if source == RECORD);
    match action.values.get(RECORD) {
        Some(fill) if action.sends().is_some() && !from(fill) => {
            Err(Error::invalid(Reason::UnsuitedSource).on(format!("values.{RECORD}")))
        }
        _ => Ok(()),
    }
}

/// Whether the event of an action is still there. Any other action has none to lose.
pub fn is_there(events: &[BusinessEvent], action: &Action) -> bool {
    let is = |target: &str| events.iter().any(|event| event.target() == target);
    action.sends().is_none_or(is)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn action(service: &str, record: Value) -> Action {
        let event = "m_installation.event:installation_done";
        serde_json::from_value(json!({
            "key": "a", "service": service, "context": { "object": "account", "event": event },
            "values": { "record": record },
        }))
        .unwrap()
    }

    #[test]
    fn an_event_leaves_from_the_record_of_the_workflow() {
        let link = |source: &str| json!({ "mode": "link", "source": source });
        let refused = |action| check(&action).err().map(|error| error.to_string());
        assert_eq!(refused(action("crm:send_event", link("record"))), None);
        for other in ["record.parent", "made.one", "event.contact"] {
            let error = check(&action("crm:send_event", link(other))).unwrap_err();
            assert_eq!(error.field(), Some("values.record"), "{other}");
        }
        // The other services work on the record that they are given.
        assert_eq!(refused(action("crm:fill_field", link("made.one"))), None);
    }

    #[test]
    fn it_is_known_by_its_whole_name() {
        let mut event = BusinessEvent {
            id: Uuid::nil(),
            module: "installation".to_owned(),
            key: "installation_done".to_owned(),
            labels: Labels::default(),
            roles: Vec::new(),
        };
        let sends = action(
            "crm:send_event",
            json!({ "mode": "link", "source": "record" }),
        );
        assert!(!is_there(&[], &sends));
        assert!(is_there(std::slice::from_ref(&event), &sends));
        event.module = "sales".to_owned();
        assert!(!is_there(&[event], &sends));
        let other = action(
            "crm:fill_field",
            json!({ "mode": "link", "source": "record" }),
        );
        assert!(is_there(&[], &other));
    }
}
