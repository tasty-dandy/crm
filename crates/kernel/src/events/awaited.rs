//! What listens to an event of the tenant says of it before it is sent: whether it is waited
//! for now, and whether it would be refused. Whoever offers to send one asks for it, and
//! knows nothing of who listens.
//!
//! What handles an event sees everything: so do those that answer here, whoever asks.

use std::collections::HashMap;

use uuid::Uuid;

use super::Sent;
use crate::{Result, TenantTx};

/// Among these events, by key, those that something listens to when they come from this
/// record, each with whether it is waited for now.
pub async fn awaited(
    tx: &mut TenantTx,
    from: (&str, Uuid),
    events: &[String],
) -> Result<HashMap<String, bool>> {
    let mut all = HashMap::new();
    if events.is_empty() {
        return Ok(all);
    }
    let settings = tx.settings();
    let everything = tx.context().seeing_all();
    let asking = tx.asked_by(everything);
    let mut done = Ok(());
    for module in settings.modules() {
        match module.awaits(tx, from, events).await {
            Ok(found) => {
                for (event, now) in found {
                    *all.entry(event).or_default() |= now;
                }
            }
            Err(error) => {
                done = Err(error);
                break;
            }
        }
    }
    tx.asked_by(asking);
    done.map(|()| all)
}

/// Refuses an event that is about to be sent if what waits for it would do nothing of it.
pub async fn check_sending(tx: &mut TenantTx, sent: &Sent) -> Result<()> {
    let settings = tx.settings();
    let everything = tx.context().seeing_all();
    let asking = tx.asked_by(everything);
    let mut done = Ok(());
    for module in settings.modules() {
        done = module.check_sending(tx, sent).await;
        if done.is_err() {
            break;
        }
    }
    tx.asked_by(asking);
    done
}
