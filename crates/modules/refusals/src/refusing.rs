//! What the rules say of something about to be done to a record.

use crm_guards::Subject;
use crm_kernel::acts::{self, Act, EDIT};
use crm_kernel::auth;
use crm_kernel::people::Person;
use crm_kernel::{Error, Result, TenantTx, events};
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::Rule;
use crate::objects::OVERRIDDEN;
use crate::{OVERRIDES, Reason, RefusedBy, store};

/// Refuses it if a rule does, unless the person can go on and said why. All the rules that
/// refuse it are told together.
pub async fn check(tx: &mut TenantTx, act: &Act<'_>) -> Result<()> {
    let rules = store::about(tx, act.object, act.key).await?;
    if rules.is_empty() {
        return Ok(());
    }
    let found = match act.key {
        // An operation that writes a record in several times is judged on what it was before.
        EDIT => match acts::judged(tx, act.record) {
            Some(found) => found,
            None => {
                let found = refusing(tx, act, &rules).await?;
                acts::note_judged(tx, act.record, found.clone());
                found
            }
        },
        _ => refusing(tx, act, &rules).await?,
    };
    let refused: Vec<(Rule, bool)> = rules
        .into_iter()
        .filter(|rule| act.key != EDIT || rule.covers(act.fields))
        .filter_map(|rule| {
            let (_, broken) = found.iter().find(|(id, _)| *id == rule.id)?;
            Some((rule, *broken))
        })
        .collect();
    if refused.is_empty() {
        return Ok(());
    }
    let may_override = may_override(tx, &refused).await?;
    let ctx = tx.context().clone();
    let asked = ctx.overrides(act.record, act.key);
    if let Some(reason) = asked.filter(|_| may_override) {
        let mut left = found;
        left.retain(|(id, _)| !refused.iter().any(|(rule, _)| rule.id == *id));
        for (rule, _) in &refused {
            note(tx, act, rule, reason).await?;
        }
        if act.key == EDIT {
            acts::note_judged(tx, act.record, left);
        }
        return Ok(());
    }
    let rules = refused.into_iter().map(|(rule, broken)| RefusedBy {
        key: rule.key,
        labels: rule.labels,
        message: rule.message,
        broken,
    });
    Err(Error::conflict(Reason::RefusedByRules {
        action: act.key.to_owned(),
        rules: rules.collect(),
        may_override,
    }))
}

/// Those that refuse the record as it is now, each with whether it can no longer be read.
/// What the person sees does not matter.
async fn refusing(tx: &mut TenantTx, act: &Act<'_>, rules: &[Rule]) -> Result<Vec<(Uuid, bool)>> {
    let looking = events::look_as_them(tx);
    let found = met(tx, act, rules).await;
    looking.over(tx);
    found
}

async fn met(tx: &mut TenantTx, act: &Act<'_>, rules: &[Rule]) -> Result<Vec<(Uuid, bool)>> {
    let ctx = tx.context().clone();
    let subject = Subject::Saved(act.record);
    let mut found = Vec::new();
    for rule in rules {
        let met = crm_guards::is_met(tx, &ctx, &rule.guard, act.object, subject, act.other);
        let met = match (met.await, act.other) {
            // Whichever of the two stays.
            (Ok(false), Some(other)) => {
                let (subject, other) = (Subject::Saved(other), Some(act.record));
                crm_guards::is_met(tx, &ctx, &rule.guard, act.object, subject, other).await
            }
            (met, _) => met,
        };
        match met {
            Ok(true) => found.push((rule.id, false)),
            Ok(false) => {}
            // What cannot be read lets nothing through.
            Err(error) if error.reason().is_some() => {
                tracing::warn!(?error, rule = %rule.id, "a rule cannot be read");
                found.push((rule.id, true));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(found)
}

/// Whether the person has a role that goes on in spite of all of them. Nobody does anything
/// in the name of a token of the company, nor of a workflow.
async fn may_override(tx: &mut TenantTx, refused: &[(Rule, bool)]) -> Result<bool> {
    if refused.iter().any(|(rule, _)| rule.roles.is_empty()) {
        return Ok(false);
    }
    let role = auth::own_role(tx).await?;
    Ok(role.is_some_and(|role| refused.iter().all(|(rule, _)| rule.roles.contains(&role))))
}

/// The history of the record tells it.
async fn note(tx: &mut TenantTx, act: &Act<'_>, rule: &Rule, reason: &str) -> Result<()> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO refusals.overrides (id, object, record_id, rule_id, rule, labels, action, reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(act.object)
    .bind(act.record)
    .bind(rule.id)
    .bind(&rule.key)
    .bind(Json(&rule.labels))
    .bind(act.key)
    .bind(reason)
    .execute(tx.conn())
    .await?;
    events::record_about(tx, OVERRIDDEN, id, &[(act.object, act.record)]).await
}

/// What was said about someone who is anonymised, or that has their e-mail or phone.
pub async fn forget(tx: &mut TenantTx, person: &Person) -> Result<()> {
    let about: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE refusals.overrides SET reason = NULL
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
        "rule_id",
        "rule",
        "labels",
        "action",
        "created_at",
    ];
    for id in about {
        sqlx::query("SELECT kernel.empty_past($1, 'id', $2, $3, '{}')")
            .bind(OVERRIDES)
            .bind(id)
            .bind(&kept[..])
            .execute(tx.conn())
            .await?;
    }
    Ok(())
}
