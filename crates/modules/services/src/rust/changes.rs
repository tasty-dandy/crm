//! What a version of a service takes and gives otherwise than another one.

use crm_kernel::culture::Labels;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Result, TenantTx};
use serde::Serialize;
use ts_rs::TS;

use super::store::setting;
use super::{INPUT, INPUT_CHOICE, OUTPUT, RustContent, RustField, RustNamed, RustService};
use crate::FILL;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "RustChangeSide")]
pub enum Side {
    Input,
    Output,
    Refusal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "what", rename_all = "snake_case")]
#[ts(export)]
pub enum RustChangeKind {
    Added {
        required: bool,
    },
    Removed,
    /// It was a number, and is a text.
    Type,
    /// It was optional, or may have been left out.
    NowRequired,
    NowOptional,
    ChoicesAdded {
        choices: Vec<Labels>,
    },
    ChoicesRemoved {
        choices: Vec<RustNamed>,
    },
}

/// One of the differences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RustChange {
    pub side: Side,
    /// Of what is taken, given or answered.
    pub key: String,
    pub labels: Labels,
    #[serde(flatten)]
    pub kind: RustChangeKind,
    /// What uses what goes away: nothing changes as long as there is any.
    pub used_by: Vec<Usage>,
    /// What has to give something more afterwards.
    pub completes: Vec<Usage>,
}

fn fields(side: Side, before: &[RustField], after: &[RustField], all: &mut Vec<RustChange>) {
    let mut add = |field: &RustField, kind| {
        all.push(RustChange {
            side,
            key: field.key.clone(),
            labels: field.labels.clone(),
            kind,
            used_by: Vec::new(),
            completes: Vec::new(),
        });
    };
    for was in before {
        let Some(now) = after.iter().find(|one| one.key == was.key) else {
            add(was, RustChangeKind::Removed);
            continue;
        };
        if was.kind != now.kind {
            add(now, RustChangeKind::Type);
            continue;
        }
        let lacks = |of: &RustField, one: &RustNamed| of.choices.iter().all(|it| it.key != one.key);
        let removed: Vec<_> = was.choices.iter().filter(|one| lacks(now, one)).collect();
        let added: Vec<_> = now.choices.iter().filter(|one| lacks(was, one)).collect();
        if !removed.is_empty() {
            let choices = removed.into_iter().cloned().collect();
            add(now, RustChangeKind::ChoicesRemoved { choices });
        }
        if !added.is_empty() {
            let choices = added.into_iter().map(|one| one.labels.clone()).collect();
            add(now, RustChangeKind::ChoicesAdded { choices });
        }
        match (was.required, now.required) {
            (false, true) => add(now, RustChangeKind::NowRequired),
            (true, false) => add(now, RustChangeKind::NowOptional),
            _ => {}
        }
    }
    for now in after {
        if before.iter().all(|one| one.key != now.key) {
            let required = now.required;
            add(now, RustChangeKind::Added { required });
        }
    }
}

/// From one to the other: what it takes, then what it gives, then what it can answer. Names
/// alone are no change.
pub fn between(before: &RustContent, after: &RustContent) -> Vec<RustChange> {
    let mut all = Vec::new();
    fields(Side::Input, &before.inputs, &after.inputs, &mut all);
    fields(Side::Output, &before.outputs, &after.outputs, &mut all);
    let refusal = |one: &RustNamed, kind| RustChange {
        side: Side::Refusal,
        key: one.key.clone(),
        labels: one.labels.clone(),
        kind,
        used_by: Vec::new(),
        completes: Vec::new(),
    };
    let not_in = |all: &[RustNamed], one: &RustNamed| all.iter().all(|it| it.key != one.key);
    let gone = before.refusals.iter();
    let gone = gone.filter(|one| not_in(&after.refusals, one));
    all.extend(gone.map(|one| refusal(one, RustChangeKind::Removed)));
    let new = after.refusals.iter();
    let new = new.filter(|one| not_in(&before.refusals, one));
    all.extend(new.map(|one| refusal(one, RustChangeKind::Added { required: false })));
    all
}

/// The same for a service, with what uses it.
pub async fn told(
    tx: &mut TenantTx,
    service: &RustService,
    after: &RustContent,
) -> Result<Vec<RustChange>> {
    let mut all = between(&service.definition.content, after);
    let name = service.name();
    for one in &mut all {
        let kind = match one.side {
            Side::Input => INPUT,
            Side::Output => OUTPUT,
            Side::Refusal => continue,
        };
        let part = Setting {
            kind,
            within: &name,
            key: &one.key,
        };
        match &one.kind {
            RustChangeKind::Removed | RustChangeKind::Type => {
                one.used_by = uses::of(tx, part).await?;
            }
            RustChangeKind::ChoicesRemoved { choices } if one.side == Side::Input => {
                let within = format!("{name}.{}", one.key);
                for choice in choices {
                    let value = Setting {
                        kind: INPUT_CHOICE,
                        within: &within,
                        key: &choice.key,
                    };
                    for usage in uses::of(tx, value).await? {
                        if !one.used_by.contains(&usage) {
                            one.used_by.push(usage);
                        }
                    }
                }
            }
            RustChangeKind::Added { required: true } if one.side == Side::Input => {
                one.completes = uses::of(tx, setting(&service.module, &service.key)).await?;
            }
            RustChangeKind::NowRequired if one.side == Side::Input => {
                let given = uses::of(tx, part).await?;
                let all = uses::of(tx, setting(&service.module, &service.key)).await?;
                one.completes = all.into_iter().filter(|it| !given.contains(it)).collect();
            }
            RustChangeKind::Added { required: false } if one.side == Side::Input => {
                one.completes = uses::of(tx, setting(&service.module, &service.key)).await?;
                one.completes.retain(|usage| usage.object == FILL);
            }
            _ => {}
        }
        // Whoever fills a table types one text: nobody would give the rest.
        let fills = one.completes.extract_if(.., |usage| usage.object == FILL);
        let fills: Vec<_> = fills.collect();
        if after.typed().is_none() {
            one.used_by.extend(fills);
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rust::RustKind;

    fn named(key: &str) -> RustNamed {
        RustNamed {
            key: key.to_owned(),
            labels: Labels::in_every_language(key),
        }
    }

    fn field(key: &str, kind: RustKind, required: bool) -> RustField {
        RustField {
            key: key.to_owned(),
            labels: Labels::in_every_language(key),
            kind,
            required,
            choices: Vec::new(),
        }
    }

    fn content(inputs: Vec<RustField>, outputs: Vec<RustField>, refusals: &[&str]) -> RustContent {
        RustContent {
            service: "price".to_owned(),
            description: Labels::default(),
            inputs,
            outputs,
            refusals: refusals.iter().map(|key| named(key)).collect(),
        }
    }

    fn summary(before: &RustContent, after: &RustContent) -> Vec<(Side, String, RustChangeKind)> {
        let all = between(before, after).into_iter();
        all.map(|one| (one.side, one.key, one.kind)).collect()
    }

    #[test]
    fn what_changes_is_told_in_order() {
        let before = content(
            vec![
                field("quantity", RustKind::Number, true),
                field("code", RustKind::Number, false),
            ],
            vec![
                field("total", RustKind::Amount, true),
                field("discount", RustKind::Amount, true),
            ],
            &["too_large"],
        );
        let after = content(
            vec![
                field("quantity", RustKind::Number, false),
                field("code", RustKind::Text, true),
                field("country", RustKind::Text, false),
            ],
            vec![field("total", RustKind::Amount, true)],
            &["closed"],
        );
        let (input, refusal) = (Side::Input, Side::Refusal);
        let optional = RustChangeKind::Added { required: false };
        assert_eq!(
            summary(&before, &after),
            [
                (input, "quantity".to_owned(), RustChangeKind::NowOptional),
                (input, "code".to_owned(), RustChangeKind::Type),
                (input, "country".to_owned(), optional.clone()),
                (Side::Output, "discount".to_owned(), RustChangeKind::Removed),
                (refusal, "too_large".to_owned(), RustChangeKind::Removed),
                (refusal, "closed".to_owned(), optional),
            ]
        );
        assert!(summary(&before, &before).is_empty());
    }

    #[test]
    fn the_values_of_a_list_are_compared() {
        let list = |keys: &[&str]| RustField {
            choices: keys.iter().map(|key| named(key)).collect(),
            ..field("country", RustKind::Choice, true)
        };
        let before = content(vec![list(&["fr", "be"])], Vec::new(), &[]);
        let after = content(vec![list(&["fr", "ch"])], Vec::new(), &[]);
        let kinds: Vec<_> = summary(&before, &after)
            .into_iter()
            .map(|(.., kind)| kind)
            .collect();
        assert_eq!(
            kinds,
            [
                RustChangeKind::ChoicesRemoved {
                    choices: vec![named("be")]
                },
                RustChangeKind::ChoicesAdded {
                    choices: vec![Labels::in_every_language("ch")]
                },
            ]
        );
    }
}
