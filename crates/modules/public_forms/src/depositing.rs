//! What becomes of the answers to a form, once they are kept: the record is found or made,
//! then the event of the form is sent from it, with every answer. Whatever the tenant wants
//! next listens to this event: an automation, a workflow.
//!
//! What cannot be done waits with its reason, as any message: someone corrects the cause and
//! asks for it again.

use std::collections::BTreeSet;

use crm_kernel::culture::Language;
use crm_kernel::events::{
    self, Checked, Expected, Former, IncomingError, Known, Processing, Received, StepFailure,
    StepSimilar, StepWarnings, VersionFrom,
};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx};
use crm_schemas::{Sending, property_key};
use crm_transactions::{Completed, Rows, Unwritten, Wanted, apart, complete, row_field};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::asking::{CAMPAIGN, CONSENT, PAGE, Record, VERSION, event_field};
use crate::form::Form;
use crate::receiving::{KNOWN, METHOD, keeping, known, rule};
use crate::store;

/// Records change meanwhile: how many times it starts again before it is put off.
const TRIES: usize = 3;
/// Deposits done at once.
const PART: i64 = 50;

/// What a message holds.
#[derive(Debug, Serialize, Deserialize)]
pub struct Deposited {
    /// By the key of each question.
    pub answers: Map<String, Value>,
    pub language: Language,
    pub page: Option<String>,
    /// Of the form, when it was answered.
    pub version: i32,
    /// The words that the visitor agreed to.
    pub consent: Option<String>,
    /// In the order of [`CAMPAIGN`].
    pub campaign: Vec<Option<String>>,
}

pub async fn all_expected(tx: &mut TenantTx) -> Result<Vec<Expected>> {
    let forms = store::all(tx).await?.into_iter();
    let expected = forms.map(|form| {
        let Known { version, method } = known();
        Expected {
            service: form.id,
            version,
            method,
            object: form.object,
        }
    });
    Ok(expected.collect())
}

pub async fn expects(tx: &mut TenantTx, service: Uuid, message: &Known) -> Result<bool> {
    let is_one = message.version == KNOWN && message.method == METHOD;
    Ok(is_one && form(tx, service).await?.is_some())
}

/// `None` if it is not one, or not any more.
async fn form(tx: &mut TenantTx, id: Uuid) -> Result<Option<Form>> {
    match store::find(tx, id).await {
        Err(Error::NotFound) => Ok(None),
        found => Ok(Some(found?)),
    }
}

/// What is wrong with a deposit is never in what it says: it is done again as it is.
pub async fn check_again(db: &Db, ctx: &Context, message: &Former) -> Result<Option<Checked>> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    let form = form(&mut tx, message.service).await?;
    Ok(form.map(|_| Checked {
        known: Some(known()),
        version_from: None::<VersionFrom>,
        error: None,
        identifying: None,
    }))
}

pub async fn receive(db: &Db, message: &Received) -> Result<Processing> {
    for _ in 0..TRIES {
        let mut tx = message.begin(db).await?;
        let Some(form) = form(&mut tx, message.service).await? else {
            return Ok(Processing::Nothing);
        };
        let Some(record) = Record::find(&mut tx, &form.object).await? else {
            return Ok(Processing::Later);
        };
        let table = store::target(&record).unwrap_or(&form.object).to_owned();
        match deposit(&mut tx, (&form, &record, &table), message).await {
            Ok(warnings) => {
                message.done(&mut tx, warnings).await?;
                tx.commit().await?;
                return Ok(Processing::Done);
            }
            Err(Unwritten::Moved) => {}
            Err(Unwritten::Later) => return Ok(Processing::Later),
            Err(Unwritten::Failed(failure)) => {
                let error = IncomingError::Step {
                    step: 1,
                    table,
                    row: None,
                    failure: Box::new(failure),
                };
                return Ok(Processing::Failed(error, StepWarnings::default()));
            }
        }
    }
    Ok(Processing::Later)
}

async fn deposit(
    tx: &mut TenantTx,
    (form, record, table): (&Form, &Record, &str),
    message: &Received,
) -> std::result::Result<StepWarnings, Unwritten> {
    let content = message.content.as_deref().unwrap_or_default();
    let Ok(mut deposited) = serde_json::from_str::<Deposited>(content) else {
        return Err(Unwritten::Failed(StepFailure::NotRecord));
    };
    // What nobody asks any more has no place left: its message still has it.
    deposited.answers.retain(|key, _| {
        let asked = form.questions.iter().any(|one| one.field == *key);
        asked && record.field(key).is_some()
    });
    let (own, rows) = given(form, &deposited.answers);
    let mut values = Map::new();
    for (key, value) in own {
        values.insert(property_key(&key).unwrap_or(&key).to_owned(), value);
    }
    let wanted = Wanted {
        object: &form.object,
        rule: form.rule.as_deref(),
        values: &values,
        rows: &rows,
    };
    let done = complete(tx, wanted).await?;
    let alike = alike(tx, form, done.id).await?;
    let sent = crm_schemas::send(
        tx,
        Sending {
            key: &form.event,
            by: &form.module,
            record: Some((&form.object, done.id)),
            values: &told(form, &deposited),
            shown: true,
        },
    )
    .await?;
    note(tx, form, message.event, &done, &alike, sent).await?;
    let mut records = alike;
    records.extend(&done.archived);
    let similar = (!records.is_empty()).then(|| StepSimilar {
        step: 1,
        table: table.to_owned(),
        row: None,
        object: form.object.clone(),
        records,
    });
    Ok(StepWarnings {
        similar: similar.into_iter().collect(),
        ..StepWarnings::default()
    })
}

/// What a deposit gives, for the record and for the rows that go with it. What the form gives
/// by itself to a row only completes what the visitor answered there: without any answer, there
/// is no such row.
fn given(form: &Form, answers: &Map<String, Value>) -> (Map<String, Value>, Rows) {
    let table = |field: &str| row_field(field).map(|(table, _)| table.to_owned());
    let asked: BTreeSet<_> = (form.questions.iter())
        .filter_map(|one| table(&one.field))
        .collect();
    let answered: BTreeSet<_> = answers.keys().filter_map(|key| table(key)).collect();
    let mut all = form.presets.clone();
    all.retain(|key, _| {
        table(key).is_none_or(|table| answered.contains(&table) || !asked.contains(&table))
    });
    all.extend(answers.clone());
    apart(&all)
}

/// The values of the event, by field: the answers, even those that changed nothing in the
/// record, then what the program says of them.
fn told(form: &Form, deposited: &Deposited) -> Map<String, Value> {
    let answers = deposited.answers.iter();
    let mut told: Map<String, Value> = answers
        .map(|(key, value)| (event_field(key), value.clone()))
        .collect();
    let mut add = |key: &str, text: &Option<String>| {
        if let Some(text) = text {
            told.insert(key.to_owned(), text.clone().into());
        }
    };
    add(PAGE, &deposited.page);
    if form.consent.is_some() {
        add(CONSENT, &deposited.consent);
    }
    if form.campaign {
        for (key, word) in CAMPAIGN.iter().zip(&deposited.campaign) {
            add(key, word);
        }
    }
    told.insert(VERSION.to_owned(), deposited.version.into());
    told
}

/// The records that look like this one, if it was written just now.
async fn alike(tx: &mut TenantTx, form: &Form, id: Uuid) -> Result<Vec<Uuid>> {
    if !crm_schemas::written_alike(tx).await?.contains(&id) {
        return Ok(Vec::new());
    }
    let similar = crm_schemas::similar_of(tx, &form.object, id).await?;
    Ok(similar.into_iter().map(|(one, _)| one.id).collect())
}

async fn note(
    tx: &mut TenantTx,
    form: &Form,
    message: Uuid,
    done: &Completed,
    alike: &[Uuid],
    sent: Uuid,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO public_forms.deposits
             (event_id, form_id, record_id, created, filled, archived, alike, sent)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(message)
    .bind(form.id)
    .bind(done.id)
    .bind(done.created)
    .bind(i32::try_from(done.filled.len()).unwrap_or(i32::MAX))
    .bind(&done.archived)
    .bind(alike)
    .bind(sent)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Once a message was emptied at its date, so are the answers in the event that it sent. What
/// the visitor agreed to stays, with the version of the form: it says nothing of them, and
/// the company has to be able to show it. Returns whether there was anything to do.
pub async fn keep_messages(tx: &mut TenantTx) -> Result<bool> {
    // In a copy, what is being changed is not what there will be.
    let is_changing = crm_kernel::settings_lock(tx).await?.in_batch.is_none();
    let keeping = keeping(tx).await?;
    let forms = match is_changing {
        true => Vec::new(),
        false => store::all(tx).await?,
    };
    for form in forms {
        if events::judge_dates(tx, form.id, Some(KNOWN), &rule(keeping), keeping).await? {
            return Ok(true);
        }
    }
    let due: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT d.event_id, d.sent FROM public_forms.deposits d
             JOIN kernel.incoming_retention r USING (event_id)
         WHERE d.sent IS NOT NULL AND r.done_at IS NOT NULL
         ORDER BY d.event_id LIMIT $1 FOR UPDATE OF d SKIP LOCKED",
    )
    .bind(PART)
    .fetch_all(tx.conn())
    .await?;
    for (message, sent) in &due {
        let own = crate::words::OWN_FIELDS.map(|(key, _)| key.to_owned());
        sqlx::query(
            "SELECT kernel.empty_event($1, ARRAY(
                 SELECT jsonb_object_keys(payload -> 'values') FROM kernel.events
                 WHERE uid = $1 EXCEPT SELECT unnest($2::text[])))",
        )
        .bind(sent)
        .bind(own.to_vec())
        .execute(tx.conn())
        .await?;
        sqlx::query("UPDATE public_forms.deposits SET sent = NULL WHERE event_id = $1")
            .bind(message)
            .execute(tx.conn())
            .await?;
    }
    if !due.is_empty() {
        return Ok(true);
    }
    // A page that can no longer be sent is not sent twice either.
    let gone =
        sqlx::query("DELETE FROM public_forms.pages WHERE sent_at < now() - $1 * interval '1 day'")
            .bind(i32::try_from(crate::receiving::MAX_AGE + 1).unwrap_or(i32::MAX))
            .execute(tx.conn())
            .await?;
    Ok(gone.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_row_that_nobody_answered_is_not_given() {
        let form: Form = serde_json::from_value(json!({
            "id": Uuid::nil(), "module": "sales", "key": "contact", "labels": { "fr": "Contact" },
            "object": "contact", "rule": null, "event": "contact_submitted",
            "questions": [{ "field": "last_name", "required": true },
                          { "field": "emails.value", "required": false }],
            "presets": { "emails.kind": "work", "phones.value": "0601020304",
                         "extended.origin": "web" },
            "languages": [], "thanks": null, "page": null, "closed": null, "consent": null,
            "campaign": false, "version": 1,
        }))
        .unwrap();
        let of = |answers: Value| {
            let answers: Map<String, Value> = serde_json::from_value(answers).unwrap();
            let (own, rows) = given(&form, &answers);
            json!({ "own": own, "rows": rows })
        };
        assert_eq!(
            of(json!({ "last_name": "Byron" })),
            json!({ "own": { "last_name": "Byron", "extended.origin": "web" },
                    "rows": { "phones": { "value": "0601020304" } } })
        );
        assert_eq!(
            of(json!({ "last_name": "Byron", "emails.value": "ada@example.com" }))["rows"]["emails"],
            json!({ "kind": "work", "value": "ada@example.com" })
        );
    }
}
