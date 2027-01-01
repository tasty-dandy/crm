//! What someone has to look at in the transactions that were copied to a new version of a
//! contract. Their scripts are read, never run:
//!
//! - what reads a field that is no longer there is **to review**, until the script does
//!   not read it any more;
//! - what reads a field that has another type is to review too, until someone changes the
//!   script or says that it is fine;
//! - what cannot be known is **to check**: a name that is made by the script, or the whole
//!   of something where a field changed. It is never said to be ready by itself.
//!
//! The changes of the settings do not end while there is something to review.

use std::collections::HashMap;

use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use crm_scripts::{Places, Read};
use crm_webhooks::{Contract, Fate, fate, is_same};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::model::EVENT;
use crate::store::{self, Transaction};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TransactionReviewState")]
pub enum State {
    Ready,
    Review,
    Check,
}

/// Why someone has to look at a place of a script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "why", rename_all = "snake_case")]
#[ts(export, rename = "TransactionReviewWhy")]
pub enum Why {
    /// It reads this field, that the contract does not have any more.
    Removed { field: String },
    /// The same for one that is now something else.
    Type { field: String },
    /// It reads the whole of something where this field is not the same.
    Under { field: String },
    /// What it reads there depends on the message.
    Unseen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "TransactionReviewNote")]
pub struct Note {
    /// The first one is 1, as for the lines and the columns.
    pub step: usize,
    pub line: usize,
    pub column: usize,
    #[serde(flatten)]
    pub why: Why,
}

/// What is done with a copy. The screens have something to do for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "TransactionReviewAction")]
pub enum ReviewAction {
    Check,
}

/// A transaction that was copied.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "TransactionReview")]
pub struct Review {
    /// Of the transaction.
    pub id: Uuid,
    pub service_id: Uuid,
    pub contract_version: String,
    pub method: String,
    pub state: State,
    /// In the order of the steps and of their scripts.
    pub notes: Vec<Note>,
    /// To say that it is fine as it is. `null`: nothing waits for that.
    pub check: Option<Action<ReviewAction>>,
}

fn state_of(notes: &[Note]) -> State {
    let counts = |note: &Note| matches!(note.why, Why::Removed { .. } | Why::Type { .. });
    match notes {
        [] => State::Ready,
        notes if notes.iter().any(counts) => State::Review,
        _ => State::Check,
    }
}

/// What a script reads in the message. `copied`: nobody looked at it since.
fn notes(
    step: usize,
    places: &Places,
    copied: bool,
    fate: impl Fn(&[String]) -> Fate,
) -> Vec<Note> {
    let note = |at: crm_scripts::Place, why| Note {
        step,
        line: at.line,
        column: at.column,
        why,
    };
    let mut all: Vec<Note> = Vec::new();
    for Read { path, at } in &places.reads {
        let inside = match path.split_first() {
            Some((first, inside)) if first == EVENT => inside,
            // What a step before gave.
            Some(_) => continue,
            // All that it is given.
            None => &[],
        };
        let why = match fate(inside) {
            Fate::Removed(field) => Why::Removed { field },
            Fate::Type(field) if copied => Why::Type { field },
            Fate::Under(field) if copied => Why::Under { field },
            _ => continue,
        };
        all.push(note(*at, why));
    }
    if let Some(at) = places.unseen.filter(|_| copied) {
        all.push(note(at, Why::Unseen));
    }
    all.sort_by_key(|one| (one.line, one.column));
    all
}

/// Those that were copied, with what each one still has to be looked at for. No
/// transaction of the database is open while the scripts are read.
async fn found(db: &Db, mut tx: TenantTx) -> Result<Vec<(Transaction, Vec<Note>)>> {
    let all = store::copies(&mut tx).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let successive = crm_webhooks::successive(&mut tx).await?;
    let tenant = tx.tenant_id();
    drop(tx);
    let mut contracts: HashMap<(Uuid, String), (Contract, Contract)> = HashMap::new();
    for one in successive {
        let key = (one.service, one.version.clone());
        if all
            .iter()
            .any(|known| (known.service_id, &known.contract_version) == (key.0, &key.1))
        {
            contracts.insert(key, one.read().await?);
        }
    }
    let mut told = Vec::with_capacity(all.len());
    for one in all {
        let key = (one.service_id, one.contract_version.clone());
        let mut noted = Vec::new();
        // The version before is long gone: it was looked at then.
        if let Some((before, after)) = contracts.get(&key)
            && let Some(from) = &one.copied_from
            && !is_same((before, from), (after, &one.method))
        {
            for (rank, step) in one.steps.iter().enumerate() {
                let reads = db.scripts().reads(tenant, &step.script).await;
                let reads = match reads {
                    Ok(reads) => reads,
                    Err(failure) if failure.origin() == crm_scripts::Origin::Crm => {
                        return Err(Error::Unavailable);
                    }
                    // It was read when it was saved: its own page tells what is wrong.
                    Err(_) => continue,
                };
                let fate = |path: &[String]| fate((before, from), (after, &one.method), path);
                noted.extend(notes(rank + 1, &reads.places, step.copied, fate));
            }
        }
        told.push((one, noted));
    }
    Ok(told)
}

pub async fn all(db: &Db, ctx: &Context) -> Result<Vec<Review>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let lock = crm_kernel::settings_lock(&mut tx).await?.in_batch;
    let names = Names::new(
        "C'est vérifié",
        "It is checked",
        "Está verificado",
        "Geprüft",
        "È verificata",
    );
    let found = found(db, tx).await?.into_iter();
    let told = found.map(|(one, notes)| {
        let waits = (notes.iter()).any(|note| !matches!(note.why, Why::Removed { .. }));
        Review {
            id: one.id,
            service_id: one.service_id,
            contract_version: one.contract_version,
            method: one.method,
            state: state_of(&notes),
            notes,
            check: waits.then(|| Action::new(ReviewAction::Check, names, lock.as_ref())),
        }
    });
    Ok(told.collect())
}

/// Refuses that the changes end while there is something to review.
pub async fn check_closing(db: &Db, ctx: &Context) -> Result<()> {
    let tx = db.begin(ctx, Permission::Member).await?;
    let mut left = found(db, tx).await?;
    left.retain(|(_, notes)| state_of(notes) == State::Review);
    if left.is_empty() {
        return Ok(());
    }
    let left = left.into_iter().map(|(one, _)| one).collect();
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let transactions = store::usages(&mut tx, left).await?;
    Err(Error::conflict(Reason::TransactionsToReview {
        transactions,
    }))
}

#[cfg(test)]
mod tests {
    use crm_scripts::Place;

    use super::*;

    fn read(line: usize, path: &str) -> Read {
        Read {
            path: path.split_terminator('.').map(str::to_owned).collect(),
            at: Place { line, column: 3 },
        }
    }

    /// `client.email` is gone, and `total` is a text.
    fn fate(path: &[String]) -> Fate {
        match path.join(".").as_str() {
            "client.email" => Fate::Removed("client.email".to_owned()),
            "total" => Fate::Type("total".to_owned()),
            "" | "client" => Fate::Under("client.email".to_owned()),
            _ => Fate::Same,
        }
    }

    fn told(reads: &[(usize, &str)], unseen: bool, copied: bool) -> (State, Vec<(usize, Why)>) {
        let places = Places {
            reads: reads.iter().map(|(line, path)| read(*line, path)).collect(),
            unseen: unseen.then_some(Place { line: 9, column: 1 }),
        };
        let notes = notes(1, &places, copied, fate);
        let state = state_of(&notes);
        (
            state,
            notes
                .into_iter()
                .map(|note| (note.line, note.why))
                .collect(),
        )
    }

    #[test]
    fn what_reads_nothing_that_changed_is_ready() {
        let fine = [
            (1, "event.number"),
            (2, "step_1.id"),
            (3, "event.client.name"),
        ];
        assert_eq!(told(&fine, false, true), (State::Ready, vec![]));
    }

    #[test]
    fn a_field_that_is_gone_or_something_else_is_to_review() {
        let field = || "client.email".to_owned();
        let removed = Why::Removed { field: field() };
        let gone = [(2, "event.client.email"), (4, "event.number")];
        let expected = (State::Review, vec![(2, removed.clone())]);
        assert_eq!(told(&gone, false, true), expected);
        // Even once someone changed something else in the script.
        assert_eq!(told(&gone, false, false), expected);
        let other = [(2, "event.total")];
        assert_eq!(told(&other, false, true).0, State::Review);
        assert_eq!(told(&other, false, false).0, State::Ready);
    }

    #[test]
    fn what_cannot_be_known_is_to_check_until_someone_does() {
        assert_eq!(
            told(&[], true, true),
            (State::Check, vec![(9, Why::Unseen)])
        );
        for whole in ["event", "event.client", ""] {
            assert_eq!(told(&[(1, whole)], false, true).0, State::Check, "{whole}");
        }
        assert_eq!(told(&[(1, "event")], true, false).0, State::Ready);
        assert_eq!(
            told(&[(1, "event.client.email")], true, true).0,
            State::Review
        );
    }
}
