//! What is done when a record enters a step or leaves it: each action calls a service, in
//! the transaction that has the record advance. The workflow does it, not the person:
//! nobody needs the right to create a ticket for a workflow to make one.
//!
//! What leaves the CRM comes last, and is only asked for here: see [`calling`].

use std::collections::BTreeMap;

use chrono::{DateTime, TimeDelta, Utc};
use crm_guards::{Catalogue, Subject};
use crm_kernel::culture::Labels;
use crm_kernel::records::RecordType;
use crm_kernel::{Error, Reason as Common, Result, TenantTx, events};
use crm_presets::{Composed, Fill, Part, Row, Since};
use crm_services::{Field, Inputs, Offer};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::calling::{self, Asked};
use crate::composing::{self, Origin, Piece, StepFact, Writer};
use crate::counting;
use crate::engine::Move;
use crate::following::ADVANCING;
use crate::model::{Action, Definition, Moment, Step, copied};
use crate::objects::RECORDS_MADE;
use crate::reason::Failed;
use crate::sending::{self, EventSent};
use crate::sources::{At, place};
use crate::store::changing;

/// A record, by its type and its id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    #[serde(rename = "type")]
    pub object: String,
    pub id: Uuid,
}

/// A record of the workflow. Its name is not told: not everyone sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "WorkflowRecord")]
pub struct Made {
    pub object: String,
    pub id: Uuid,
    /// Of its type.
    pub labels: Labels,
    /// Name of its table in the schemas: where the screens read what it is called.
    pub target: Option<String>,
}

impl Made {
    pub fn new(kind: &RecordType, id: Uuid) -> Self {
        Self {
            object: kind.object.name.to_owned(),
            id,
            labels: kind.object.names.into(),
            target: (kind.object.properties.as_ref()).map(|one| one.target.to_owned()),
        }
    }
}

/// By key of the action: the last record that each one added.
pub type AllMade = BTreeMap<String, Uuid>;

/// A record that goes to another step, or starts.
pub struct Going<'a> {
    pub catalogue: &'a Catalogue,
    pub instance: Uuid,
    pub object: &'a str,
    pub record: Uuid,
    pub definition: &'a Definition,
    /// The step that it leaves, and when it entered it.
    pub from: Option<(&'a Step, DateTime<Utc>)>,
    pub to: &'a Step,
    pub at: DateTime<Utc>,
    /// What the event was about. Nothing for a button.
    pub about: &'a [Named],
}

/// Does all that the engine asks, in order. The record is at its new step already, and
/// the last event of the instance says it. Fails with [`Reason::ActionFailed`] if an
/// action cannot be done: whoever calls keeps nothing then.
pub async fn act(
    tx: &mut TenantTx,
    going: &Going<'_>,
    moved: &Move,
    made: &mut AllMade,
) -> Result<()> {
    if moved.actions.is_empty() {
        return Ok(());
    }
    let asking = events::react(tx, ADVANCING, going.instance).await?;
    let done = going.all(tx, moved, made).await;
    asking.again(tx, done).await
}

impl Going<'_> {
    async fn all(&self, tx: &mut TenantTx, moved: &Move, made: &mut AllMade) -> Result<()> {
        let mut actions = Vec::with_capacity(moved.actions.len());
        for &(moment, rank) in &moved.actions {
            let step = match (moment, self.from) {
                (Moment::Exit, Some((from, _))) => from,
                _ => self.to,
            };
            let action = step.list(moment).get(rank);
            let action = action.ok_or_else(|| Error::Internal("no such action".to_owned()))?;
            actions.push((step, moment, rank, action));
        }
        // In the same order otherwise: outside services are given what the others did.
        actions.sort_by_key(|(.., action)| action.leaves_to().is_some());
        let (mut added, mut sent, mut calls) = (Vec::new(), Vec::new(), Vec::new());
        for (step, moment, rank, action) in actions {
            if let Some(key) = &action.guard {
                let ctx = tx.context().clone();
                let subject = Subject::Saved(self.record);
                if !crm_guards::is_met(tx, &ctx, key, self.object, subject, None).await? {
                    // What it made another time is not from now.
                    made.remove(&action.key);
                    continue;
                }
            }
            let mut context = Doing {
                step,
                moment,
                rank,
                action,
                service: None,
                fields: Vec::new(),
            };
            let done = self.one(tx, &mut context, made).await;
            let id = match done {
                Ok(Done::Here(id)) => id,
                Ok(Done::Sent(event)) => {
                    sent.push(event);
                    continue;
                }
                Ok(Done::Asked(values)) => {
                    calls.push(Asked {
                        step,
                        moment,
                        service: &action.service,
                        labels: context.service.map(|one| one.labels).unwrap_or_default(),
                        context: &action.context,
                        values,
                    });
                    continue;
                }
                Err(error) => return Err(self.explained(error, context)),
            };
            if let (Some(object), Some(id)) = (action.makes(), id) {
                let record = self.catalogue.record(object).map_err(Error::conflict)?;
                made.insert(action.key.clone(), id);
                added.push(Made::new(record, id));
            }
        }
        calling::ask(tx, self, calls).await?;
        if !sent.is_empty() {
            sqlx::query(
                "UPDATE workflows.instances
                 SET last = last || jsonb_build_object('sent', $2::jsonb) WHERE id = $1",
            )
            .bind(self.instance)
            .bind(Json(&sent))
            .execute(tx.conn())
            .await?;
        }
        if added.is_empty() {
            return Ok(());
        }
        sqlx::query(
            "UPDATE workflows.instances
             SET made = $2, last = last || jsonb_build_object('made', $3::jsonb) WHERE id = $1",
        )
        .bind(self.instance)
        .bind(Json(&*made))
        .bind(Json(&added))
        .execute(tx.conn())
        .await?;
        let about: Vec<_> = added
            .iter()
            .map(|one| (one.object.as_str(), one.id))
            .collect();
        counting::attach(tx, self.instance, &about, self.at).await?;
        events::record_about(tx, RECORDS_MADE, self.instance, &about).await
    }

    /// Calls the service, unless it leaves the CRM: then only what it is given is known,
    /// and right.
    async fn one(&self, tx: &mut TenantTx, doing: &mut Doing<'_>, made: &AllMade) -> Result<Done> {
        let action = doing.action;
        let service = crm_services::find(tx, &action.service).await?;
        let service = doing.service.insert(service);
        doing.fields = service.fields(tx, &action.context).await?;
        let mut values = Inputs::new();
        for field in &doing.fields {
            let Some(fill) = action.values.get(&field.key) else {
                continue;
            };
            let spot = (doing.step, doing.moment);
            if let Some(value) = self.value(tx, spot, fill, made).await? {
                let several = field.multiple && !value.is_array();
                let value = if several {
                    Value::Array(vec![value])
                } else {
                    value
                };
                values.insert(field.key.clone(), value);
            }
        }
        // A field that is gone since is refused, rather than forgotten.
        for (key, fill) in &action.values {
            let value = match fill {
                Fill::Constant { value } => value.clone(),
                Fill::Text { .. } | Fill::Cases { .. } => Value::Null,
                _ => continue,
            };
            values.entry(key.clone()).or_insert(value);
        }
        let mut call = service.prepare(tx, &action.context, &values).await?;
        if action.sends().is_some() {
            call = call.by(&sending::module(tx, self.instance).await?);
        }
        if !call.undoable() {
            return Ok(Done::Asked(values));
        }
        let found = call.run(tx).await?;
        let found = found.into_iter().next().unwrap_or_default();
        if let Some(event) = sending::sent(tx, action, &found).await? {
            return Ok(Done::Sent(event));
        }
        let id = found.get("record");
        Ok(Done::Here(id.and_then(|id| id.parse().ok())))
    }

    /// What a field is given now. A source that has nothing gives nothing.
    async fn value(
        &self,
        tx: &mut TenantTx,
        (step, moment): (&Step, Moment),
        fill: &Fill,
        made: &AllMade,
    ) -> Result<Option<Value>> {
        Ok(match fill {
            Fill::Constant { value } => Some(value.clone()),
            Fill::Date { days, since } => {
                let from = match since {
                    Since::Entered => self.entered(moment),
                    Since::Left => self.at,
                };
                let day = from.checked_add_signed(TimeDelta::days((*days).into()));
                day.map(|day| day.date_naive().to_string().into())
            }
            Fill::Link { source } => {
                let there = self.there(tx, source, made).await?;
                there.map(|(_, id)| id.to_string().into())
            }
            Fill::Copy { source } => {
                let Some((place, key)) = copied(source) else {
                    return Ok(None);
                };
                match self.there(tx, place, made).await? {
                    Some((object, id)) => {
                        let row = self.read(tx, &object, id).await?;
                        row.and_then(|row| row.value(key).cloned())
                    }
                    None => None,
                }
            }
            Fill::Text { text } => self.text(tx, (step, moment), text, made).await?,
            Fill::Cases { cases, otherwise } => {
                let ctx = tx.context().clone();
                let mut chosen = otherwise;
                for case in cases {
                    let subject = Subject::Saved(self.record);
                    let met = crm_guards::is_met(tx, &ctx, &case.guard, self.object, subject, None);
                    if met.await? {
                        chosen = &case.text;
                        break;
                    }
                }
                self.text(tx, (step, moment), chosen, made).await?
            }
        })
    }

    /// When the record entered the step of an action.
    fn entered(&self, moment: Moment) -> DateTime<Utc> {
        match self.from {
            Some((_, entered)) if moment == Moment::Exit => entered,
            _ => self.at,
        }
    }

    /// A text once its holes are filled. Nothing if it is empty.
    async fn text(
        &self,
        tx: &mut TenantTx,
        (step, moment): (&Step, Moment),
        text: &Composed,
        made: &AllMade,
    ) -> Result<Option<Value>> {
        let mut writer = Writer::new(tx).await?;
        let mut pieces = Vec::with_capacity(text.len());
        for part in text {
            let hole = match part {
                Part::Text(typed) => {
                    pieces.push(Piece::Typed(typed));
                    continue;
                }
                Part::Hole(hole) => hole,
            };
            let value = match composing::origin(&hole.source) {
                None => None,
                Some(Origin::Step(StepFact::Name)) => writer.step(&step.labels, hole.look),
                Some(Origin::Step(fact)) => {
                    let when = match fact {
                        StepFact::Entered => self.entered(moment),
                        _ => self.at,
                    };
                    Some(writer.day(when.date_naive(), hole.look))
                }
                Some(Origin::Field(place, key)) => match self.there(tx, place, made).await? {
                    Some((object, id)) => {
                        let row = self.read(tx, &object, id).await?;
                        match row.zip(changing(self.catalogue, &object, key)) {
                            Some((row, field)) => writer.field(tx, &row, field, hole.look).await?,
                            None => None,
                        }
                    }
                    None => None,
                },
            };
            pieces.push(Writer::piece(hole, value));
        }
        Ok(composing::whole(pieces).map(Value::from))
    }

    /// The type and the id of the record of a place, if there is one now.
    async fn there(
        &self,
        tx: &mut TenantTx,
        key: &str,
        made: &AllMade,
    ) -> Result<Option<(String, Uuid)>> {
        let Some(found) = place(self.catalogue, self.object, self.definition, key) else {
            return Ok(None);
        };
        let id = match found.at {
            At::Record => Some(self.record),
            At::Relation(column) => {
                let row = self.read(tx, self.object, self.record).await?;
                row.and_then(|row| row.value(column)?.as_str()?.parse().ok())
            }
            At::Made(action) => made.get(action).copied(),
            At::Event => {
                let mut about = self.about.iter();
                about
                    .find(|one| one.object == found.object)
                    .map(|one| one.id)
            }
        };
        Ok(id.map(|id| (found.object.to_owned(), id)))
    }

    async fn read(&self, tx: &mut TenantTx, object: &str, id: Uuid) -> Result<Option<Row>> {
        let Ok(record) = self.catalogue.record(object) else {
            return Ok(None);
        };
        let ctx = tx.context().clone();
        crm_presets::row(tx, &ctx, record, id).await
    }

    /// Why an action could not be done, for people. What is not a refusal stays as it
    /// is, and so does what will go through in a moment.
    fn explained(&self, error: Error, doing: Doing<'_>) -> Error {
        let cause = match error.reason() {
            Some(reason) => Some(Value::Object(reason.clone())),
            None if matches!(error, Error::NotFound) => None,
            None => return error,
        };
        let passing = [
            Common::RecordsLocked,
            Common::RecordsPaused,
            Common::SettingsLocked,
        ];
        let mut passing = passing
            .iter()
            .filter_map(|reason| serde_json::to_value(reason).ok());
        let is = |reason: Value| {
            cause
                .as_ref()
                .is_some_and(|one| one["reason"] == reason["reason"])
        };
        if passing.any(is) {
            return error;
        }
        let Doing {
            step,
            moment,
            rank,
            action,
            service,
            fields,
        } = doing;
        let field = error.field().and_then(|at| {
            let at = at.strip_prefix("inputs.")?;
            let of = |field: &&Field| {
                let rest = at.strip_prefix(field.key.as_str());
                rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
            };
            fields.iter().find(of).map(|field| field.labels.clone())
        });
        let record = action
            .object()
            .and_then(|name| self.catalogue.record(name).ok());
        let fixed = |key: &&str| match action.values.get(*key) {
            Some(Fill::Constant { value }) => value.as_str(),
            _ => None,
        };
        let name: Vec<_> = record
            .filter(|_| action.makes().is_some())
            .map_or(Vec::new(), |one| {
                one.object.title.iter().filter_map(fixed).collect()
            });
        Error::conflict(Reason::ActionFailed(Box::new(Failed {
            to: self.to.labels.clone(),
            step: step.labels.clone(),
            moment,
            rank: rank + 1,
            service: service.map(|service| service.labels).unwrap_or_default(),
            creates: action.makes().is_some(),
            object: record.map(|record| record.object.names.into()),
            name: (!name.is_empty()).then(|| name.join(" ")),
            on: field,
            cause,
        })))
    }
}

/// What came of an action.
enum Done {
    /// With the id of the record that it worked on.
    Here(Option<Uuid>),
    Sent(EventSent),
    /// It calls an outside service with these values, once the passage is saved.
    Asked(Inputs),
}

/// An action being done.
struct Doing<'a> {
    step: &'a Step,
    moment: Moment,
    rank: usize,
    action: &'a Action,
    service: Option<Offer>,
    fields: Vec<Field>,
}
