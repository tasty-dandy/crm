//! What is done when a record enters a step, stays there or leaves it: each action calls a service, in
//! the transaction that has the record advance. The workflow does it, not the person:
//! nobody needs the right to create a ticket for a workflow to make one.
//!
//! What leaves the CRM comes last, and is only asked for here: see [`calling`].

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Days, NaiveDate, TimeDelta, Utc};
use crm_guards::{Catalogue, Information};
use crm_kernel::culture::Labels;
use crm_kernel::events::{self, Sent};
use crm_kernel::records::{EXTENDED, RecordType};
use crm_kernel::{Error, IN_CHARGE, Reason as Common, Result, TenantTx};
use crm_presets::{Composed, Fill, Part, Row, Since};
use crm_services::{Asks, Field, Given, Inputs, Offer};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::automations::{self, Launched};
use crate::calling::{self, Asked};
use crate::composing::{self, Origin, Piece, StepFact, Writer};
use crate::counting;
use crate::engine::Move;
use crate::finding::{Settling, ToSettle};
use crate::following::{ADVANCING, By, is_archived};
use crate::model::{Action, CREATE, Definition, Moment, Step, copied};
use crate::objects::{RECORDS_FOUND, RECORDS_MADE};
use crate::origin::Known;
use crate::person;
use crate::reason::Failed;
use crate::results::{self, Computed, RESULT, Results};
use crate::sending::{self, EventSent, Sender};
use crate::sources::{At, Place, RECORD, information, place};
use crate::turns::{self, Chosen};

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
    /// The last one archived with the same values, for a duplicate rule: it could have been
    /// restored instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub archived_duplicate: Option<Uuid>,
    /// Those that look like it, for a duplicate rule: it may be one of them. The nearest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Uuid>>", optional)]
    pub similar: Vec<Uuid>,
    /// It was there already: see [`crate::finding`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub found: bool,
    /// Names of its fields that were empty, and were filled in then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Labels>>", optional)]
    pub filled: Vec<Labels>,
}

impl Made {
    /// The same for one that was just added.
    pub async fn added(tx: &mut TenantTx, kind: &RecordType, id: Uuid) -> Result<Self> {
        let twins = crm_schemas::twins_of(tx, kind.object.name, id).await?;
        let similar = crm_schemas::similar_of(tx, kind.object.name, id).await?;
        Ok(Self {
            archived_duplicate: twins.first().map(|twin| twin.id),
            similar: similar.into_iter().map(|(one, _)| one.id).collect(),
            ..Self::new(kind, id)
        })
    }

    pub fn new(kind: &RecordType, id: Uuid) -> Self {
        Self {
            object: kind.object.name.to_owned(),
            id,
            labels: kind.object.names.into(),
            target: (kind.object.properties.as_ref()).map(|one| one.target.to_owned()),
            archived_duplicate: None,
            similar: Vec::new(),
            found: false,
            filled: Vec::new(),
        }
    }
}

/// By key of the action: the last record that each one added.
pub type AllMade = BTreeMap<String, Uuid>;

/// What the actions that were done before left to this one.
#[derive(Clone, Copy)]
pub struct Before<'a> {
    pub made: &'a AllMade,
    pub results: &'a Results,
}

/// What an action is given its values with: what the others did so far, and the name of the
/// service outside the CRM that will have them, if it is one.
type Giving<'a> = (Before<'a>, Option<&'a Labels>);

/// A record that goes to another step, or starts.
pub struct Going<'a> {
    pub catalogue: &'a Catalogue,
    /// Where it is noted: the record in the workflow, or the run of an automation.
    pub instance: Uuid,
    /// Key of the module of the workflow or of the automation.
    pub module: &'a str,
    /// Which one it is, for what it starts.
    pub sender: Sender,
    pub object: &'a str,
    pub record: Uuid,
    pub definition: &'a Definition,
    /// The step that it leaves, and when it entered it. That where it stays, for what is
    /// done during it.
    pub from: Option<(&'a Step, DateTime<Utc>)>,
    pub to: &'a Step,
    pub at: DateTime<Utc>,
    /// What the event was about. Nothing for a button.
    pub about: &'a [Named],
    /// The event of the tenant that the record started with.
    pub sent: Option<&'a Sent>,
    /// The event of the tenant that has the record take this way, if one does.
    pub arrived: Option<&'a Sent>,
    /// Who makes the passage: see [`person`].
    pub person: Option<Uuid>,
    /// Someone is there to choose, when the CRM cannot tell which record it is.
    pub settling: Option<&'a Settling>,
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
        if going.from.is_some() {
            results::forget(tx, going.instance).await?;
        }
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
        let (mut added, mut sent_events, mut calls) = (Vec::new(), Vec::new(), Vec::new());
        let (mut kept, mut told, mut chosen) = (Vec::new(), Vec::new(), Vec::new());
        let mut computed = Vec::new();
        let is_about = |(.., action): &(_, _, _, &Action)| {
            action.computes() || action.sources().any(|(place, _)| place.starts_with(RESULT))
        };
        let computes = actions.iter().any(is_about);
        // Those of the step where the record was, until one of the next step is done.
        let mut results = match (computes, self.from) {
            (true, Some(_)) => results::of(tx, self.instance).await?,
            _ => Results::new(),
        };
        let mut is_there = self.from.is_none();
        for (step, moment, rank, action) in actions {
            if moment == Moment::Enter && !is_there {
                results.clear();
                is_there = true;
            }
            if !self.meets(tx, action.guard.as_deref()).await? {
                // What it made another time is not from now.
                made.remove(&action.key);
                results.remove(&action.key);
                continue;
            }
            let mut context = Doing {
                step,
                moment,
                rank,
                action,
                service: None,
                fields: Vec::new(),
                chosen: Vec::new(),
            };
            let before = Before {
                made,
                results: &results,
            };
            let done = self.one(tx, &mut context, before).await;
            chosen.append(&mut context.chosen);
            match done {
                Ok(Done::Here | Done::Launched(_)) => {}
                Ok(Done::Made(one, seen)) => {
                    made.insert(action.key.clone(), one.id);
                    added.push(*one);
                    told.extend(seen);
                }
                Ok(Done::Kept(field)) => kept.push(field),
                Ok(Done::Computed(what, values)) => {
                    results.insert(action.key.clone(), values);
                    computed.push(what);
                }
                Ok(Done::Wait(_)) => {
                    return Err(Error::Internal("a step does not wait".to_owned()));
                }
                Ok(Done::Sent(event)) => sent_events.push(event),
                Ok(Done::Asked(values)) => {
                    calls.push(Asked {
                        step,
                        moment,
                        service: &action.service,
                        labels: context.service.map(|one| one.labels).unwrap_or_default(),
                        context: &action.context,
                        values,
                    });
                }
                Err(error) => return Err(self.explained(error, context)),
            }
        }
        if let Some(settling) = self.settling {
            settling.check(told)?;
        }
        calling::ask(tx, self, calls).await?;
        let stays = (moved.actions.iter()).any(|(moment, _)| *moment == Moment::During);
        if !is_there && !stays {
            // Nothing of a step is for the next one.
            results.clear();
        }
        if computes {
            results::keep(tx, self.instance, self.to, results).await?;
        } else if self.from.is_some() && !stays {
            results::forget(tx, self.instance).await?;
        }
        if !computed.is_empty() {
            sqlx::query(
                "UPDATE workflows.instances
                 SET last = last || jsonb_build_object('computed', $2::jsonb) WHERE id = $1",
            )
            .bind(self.instance)
            .bind(Json(&computed))
            .execute(tx.conn())
            .await?;
        }
        if !kept.is_empty() {
            sqlx::query(
                "UPDATE workflows.instances
                 SET last = last || jsonb_build_object('kept', $2::jsonb) WHERE id = $1",
            )
            .bind(self.instance)
            .bind(Json(&kept))
            .execute(tx.conn())
            .await?;
        }
        if !chosen.is_empty() {
            sqlx::query(
                "UPDATE workflows.instances
                 SET last = last || jsonb_build_object('chosen', $2::jsonb) WHERE id = $1",
            )
            .bind(self.instance)
            .bind(Json(&chosen))
            .execute(tx.conn())
            .await?;
        }
        if !sent_events.is_empty() {
            sqlx::query(
                "UPDATE workflows.instances
                 SET last = last || jsonb_build_object('sent_events', $2::jsonb) WHERE id = $1",
            )
            .bind(self.instance)
            .bind(Json(&sent_events))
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
        let about = |found: Option<bool>| -> Vec<(&str, Uuid)> {
            let all = added
                .iter()
                .filter(|one| found.is_none_or(|is| one.found == is));
            all.map(|one| (one.object.as_str(), one.id)).collect()
        };
        counting::attach(tx, self.instance, &about(None), self.at).await?;
        for (event, found) in [(RECORDS_MADE, false), (RECORDS_FOUND, true)] {
            let about = about(Some(found));
            if !about.is_empty() {
                events::record_about(tx, event, self.instance, &about).await?;
            }
        }
        Ok(())
    }

    async fn meets(&self, tx: &mut TenantTx, guard: Option<&str>) -> Result<bool> {
        let ctx = tx.context().clone();
        let known = Known {
            object: self.object,
            record: self.record,
            sent: self.sent,
            arrived: None,
        };
        known.meets(tx, &ctx, self.catalogue, guard).await
    }

    /// Calls the service, unless it leaves the CRM: then only what it is given is known,
    /// and right.
    pub async fn one(
        &self,
        tx: &mut TenantTx,
        doing: &mut Doing<'_>,
        before: Before<'_>,
    ) -> Result<Done> {
        let action = doing.action;
        let service = crm_services::find(tx, &action.service).await?;
        let service = doing.service.insert(service);
        doing.fields = service.fields(tx, &action.context).await?;
        // What leaves the CRM has masked values in full, and the history says who got them.
        let out = action.leaves_to().map(|_| service.labels.clone());
        let mut values = Inputs::new();
        // The turns that were taken, each with the field that it is for.
        let mut turns = Vec::new();
        for field in &doing.fields {
            let Some(fill) = action.values.get(&field.key) else {
                continue;
            };
            if let Fill::Team(sharing) = fill {
                let counted = action
                    .counted(&field.key)
                    .ok_or_else(|| Error::conflict(Reason::UnsuitedSource))?;
                let about = (&field.labels, counted);
                let (mut one, taken) = turns::choose(tx, self.catalogue, about, sharing).await?;
                let person = one.person;
                if person.is_none() && action.changes() {
                    one.field = self.keep(tx, action, &values, Reason::NobodyFree).await?;
                    doing.chosen.push(one);
                    return Ok(Done::Here);
                }
                if person.is_none() && field.required {
                    let nobody = Error::conflict(Reason::NobodyFree);
                    return Err(nobody.on(format!("inputs.{}", field.key)));
                }
                if action.changes() {
                    one.field = self.target(tx, action).await?.0;
                }
                doing.chosen.push(one);
                turns.extend(taken.map(|taken| (field.labels.clone(), taken)));
                if let Some(person) = person {
                    let person = Value::from(person.to_string());
                    let value = match field.multiple {
                        true => Value::Array(vec![person]),
                        false => person,
                    };
                    values.insert(field.key.clone(), value);
                }
                continue;
            }
            let spot = (doing.step, doing.moment);
            let value = self.value(tx, spot, fill, (before, out.as_ref())).await?;
            if value.is_none() && action.changes() && person::is_read(fill) {
                let kept = self.keep(tx, action, &values, Reason::NobodyThere).await;
                return kept.map(Done::Kept);
            }
            if let Some(value) = value {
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
            call = call.by(self.module);
        }
        match call.asks() {
            Some(Asks::Wait(time)) => return Ok(Done::Wait(*time)),
            Some(Asks::Start { automation, record }) => {
                let by = By::Launch(self.sender.clone());
                let started =
                    automations::launch(tx, self.catalogue, automation, *record, (by, self.person))
                        .await?;
                return Ok(Done::Launched(started));
            }
            None => {}
        }
        if !call.undoable() {
            return Ok(Done::Asked(values));
        }
        if let Some(object) = action.makes() {
            let kind = self.catalogue.record(object).map_err(Error::conflict)?;
            let values = (&*doing.fields, &values);
            let (made, told) = self.record(tx, action, kind, values, call).await?;
            for (field, taken) in turns {
                // It was there already, with someone: nobody received it.
                if made.found && !made.filled.contains(&field) {
                    doing.chosen.retain(|one| one.field != field);
                    turns::give_back(tx, taken).await?;
                }
            }
            return Ok(Done::Made(Box::new(made), told));
        }
        let computed = call.computes().map(|service| Computed {
            service: service.labels.clone(),
            version: service.definition.version.clone(),
        });
        let found = call.run(tx).await?;
        let found = found.into_iter().next().unwrap_or_default();
        if let Some(computed) = computed {
            let values = doing.service.as_ref().map(|service| service.given(found));
            return Ok(Done::Computed(computed, values.unwrap_or_default()));
        }
        if let Some(event) = sending::sent(tx, action, &found).await? {
            return Ok(Done::Sent(event));
        }
        Ok(Done::Here)
    }

    /// The field of a record that an action writes in: its name, and whether a record needs it.
    async fn target(&self, tx: &mut TenantTx, action: &Action) -> Result<(Labels, bool)> {
        let filled = action.filled();
        let key = filled.first().copied().unwrap_or(IN_CHARGE.key);
        let creation = crm_services::find(tx, CREATE).await?;
        let object = action.object().unwrap_or_default();
        let context = Given::from([("object".to_owned(), object.to_owned())]);
        let fields = creation.fields(tx, &context).await?;
        let field = fields.into_iter().find(|field| field.key == key);
        Ok(match field {
            Some(field) => (field.labels, field.required),
            None => (IN_CHARGE.names.into(), false),
        })
    }

    /// A field goes to the person who makes the passage, or to someone of a team, and there is
    /// nobody: it stays as it is. Refused if the record needs one and has none. Gives its name.
    async fn keep(
        &self,
        tx: &mut TenantTx,
        action: &Action,
        values: &Inputs,
        nobody: Reason,
    ) -> Result<Labels> {
        let (key, given) = match action.filled().first() {
            Some(field) => (*field, "value"),
            None => (IN_CHARGE.key, "user"),
        };
        let object = action.object().unwrap_or_default();
        let (labels, required) = self.target(tx, action).await?;
        if required {
            let id = values.get(RECORD).and_then(Value::as_str);
            let id: Option<Uuid> = id.and_then(|id| id.parse().ok());
            let row = match id {
                Some(id) => self.read(tx, object, id).await?,
                None => None,
            };
            if row.is_some_and(|row| row.value(key).is_none_or(crm_schemas::is_empty)) {
                return Err(Error::conflict(nobody).on(format!("inputs.{given}")));
            }
        }
        Ok(labels)
    }

    /// What a field is given now. A source that has nothing gives nothing.
    async fn value(
        &self,
        tx: &mut TenantTx,
        (step, moment): (&Step, Moment),
        fill: &Fill,
        made: Giving<'_>,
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
            Fill::DaysAfter { days, source } => {
                let from = self.copy(tx, source, made).await?;
                // A moment starts with its day.
                let from = from.as_ref().and_then(|from| from.as_str()?.get(..10));
                let from: Option<NaiveDate> = from.and_then(|from| from.parse().ok());
                let day = from.and_then(|day| day.checked_add_days(Days::new((*days).into())));
                day.map(|day| day.to_string().into())
            }
            Fill::Link { source } => {
                let there = match self.there(tx, source, made.0.made).await? {
                    // Nothing can lead to an archived record, and whoever set this could
                    // not know that the one of the click would be.
                    Some((object, id)) if self.is_gone(tx, source, &object, id).await? => None,
                    there => there,
                };
                there.map(|(_, id)| id.to_string().into())
            }
            Fill::Copy { source } => self.copy(tx, source, made).await?,
            Fill::Text { text } => self.text(tx, (step, moment), text, made).await?,
            Fill::Cases { cases, otherwise } => {
                let mut chosen = otherwise;
                for case in cases {
                    if self.meets(tx, Some(&case.guard)).await? {
                        chosen = &case.text;
                        break;
                    }
                }
                self.text(tx, (step, moment), chosen, made).await?
            }
            // Chosen before, with what it needs to know of the action.
            Fill::Team(_) => None,
        })
    }

    /// What a source has now.
    async fn copy(
        &self,
        tx: &mut TenantTx,
        source: &str,
        made: Giving<'_>,
    ) -> Result<Option<Value>> {
        match copied(source) {
            Some((place, key)) => {
                let told = self.told(tx, place, key, made).await?;
                // A mask is not a value.
                let told = told.filter(|(_, _, is_mask)| !is_mask);
                Ok(told.map(|(value, ..)| value))
            }
            None => Ok(None),
        }
    }

    /// What a place says in one of its fields, with the place, and whether it is the mask of
    /// a value rather than this value.
    async fn told<'a>(
        &'a self,
        tx: &mut TenantTx,
        place: &'a str,
        key: &str,
        (before, out): Giving<'_>,
    ) -> Result<Option<(Value, Place<'a>, bool)>> {
        let Some(found) = self.place(place) else {
            return Ok(None);
        };
        let sent = match found.at {
            At::Started(event) => Some((event, self.sent)),
            At::Arrived(event) => Some((event, self.arrived)),
            _ => None,
        };
        if let Some((event, sent)) = sent {
            let sent = sent.filter(|sent| sent.key == event);
            let value = key.strip_prefix(EXTENDED).and_then(|key| {
                let key = key.strip_prefix('.')?;
                sent?.values.get(key).cloned()
            });
            return Ok(value.map(|value| (value, found, false)));
        }
        if let At::Result(action) = found.at {
            let value = before.results.get(action).and_then(|one| one.get(key));
            return Ok(value.map(|value| (value.clone(), found, false)));
        }
        if let At::Person = found.at {
            let value = match self.person {
                Some(person) => person::told(tx, person, key).await?,
                None => None,
            };
            return Ok(value.map(|value| (value, found, false)));
        }
        let Some((object, id)) = self.there(tx, place, before.made).await? else {
            return Ok(None);
        };
        let Some(row) = self.read(tx, &object, id).await? else {
            return Ok(None);
        };
        let whole = row.whole(key);
        if let (Some((field, value)), Some(service)) = (whole, out) {
            crm_schemas::note_shown(tx, &object, id, field, Some(service)).await?;
            return Ok(Some((value.clone(), found, false)));
        }
        Ok((row.value(key)).map(|value| (value.clone(), found, whole.is_some())))
    }

    fn place<'a>(&'a self, key: &'a str) -> Option<Place<'a>> {
        place(self.catalogue, self.object, self.definition, key)
    }

    /// When the record entered the step of an action.
    fn entered(&self, moment: Moment) -> DateTime<Utc> {
        match self.from {
            Some((_, entered)) if moment != Moment::Enter => entered,
            _ => self.at,
        }
    }

    /// A text once its holes are filled. Nothing if it is empty.
    async fn text(
        &self,
        tx: &mut TenantTx,
        (step, moment): (&Step, Moment),
        text: &Composed,
        made: Giving<'_>,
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
                Some(Origin::Field(place, key)) => {
                    let told = self.told(tx, place, key, made).await?;
                    match told {
                        Some((value, place, _)) => match place.at {
                            At::Result(_) => {
                                let field = self.given(tx, place.object, key).await?;
                                match field {
                                    Some(field) => {
                                        writer.value(tx, &value, &field, hole.look).await?
                                    }
                                    None => None,
                                }
                            }
                            _ => match information(self.catalogue, &place, key) {
                                Some(field) => writer.value(tx, &value, field, hole.look).await?,
                                None => None,
                            },
                        },
                        None => None,
                    }
                }
            };
            pieces.push(Writer::piece(hole, value));
        }
        Ok(composing::whole(pieces).map(Value::from))
    }

    /// What a service written in Rust tells of something that it gives.
    async fn given(
        &self,
        tx: &mut TenantTx,
        service: &str,
        key: &str,
    ) -> Result<Option<Information>> {
        let Some(service) = crm_services::rust_named(tx, service).await? else {
            return Ok(None);
        };
        let fields = service.definition.content.results();
        let field = fields.iter().find(|field| field.key == key);
        Ok(field.and_then(results::information))
    }

    /// The type and the id of the record of a place, if there is one now.
    async fn there(
        &self,
        tx: &mut TenantTx,
        key: &str,
        made: &AllMade,
    ) -> Result<Option<(String, Uuid)>> {
        let Some(found) = self.place(key) else {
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
            At::Origin(object) => {
                let from = self.sent.and_then(|sent| sent.record.as_ref());
                from.filter(|(from, _)| from == object).map(|(_, id)| *id)
            }
            At::Result(_) | At::Started(_) | At::Arrived(_) | At::Person => None,
        };
        Ok(id.map(|id| (found.object.to_owned(), id)))
    }

    /// Whether it is the record that sent the event, archived since.
    async fn is_gone(&self, tx: &mut TenantTx, key: &str, object: &str, id: Uuid) -> Result<bool> {
        let origin = self
            .place(key)
            .is_some_and(|place| matches!(place.at, At::Origin(_)));
        let Some(record) = self.catalogue.record(object).ok().filter(|_| origin) else {
            return Ok(false);
        };
        Ok(is_archived(tx, self.catalogue, record, id).await? != Some(false))
    }

    pub async fn read(&self, tx: &mut TenantTx, object: &str, id: Uuid) -> Result<Option<Row>> {
        let Ok(record) = self.catalogue.record(object) else {
            return Ok(None);
        };
        let ctx = tx.context().clone();
        crm_presets::row(tx, &ctx, record, id).await
    }

    /// Why an action could not be done, for people. What is not a refusal stays as it
    /// is, and so does what will go through in a moment.
    fn explained(&self, error: Error, doing: Doing<'_>) -> Error {
        let Some(Refused { cause, on }) = refused(&error, &doing.fields) else {
            return error;
        };
        let Doing {
            step,
            moment,
            rank,
            action,
            service,
            ..
        } = doing;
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
            rank: step.turn(moment, rank) + 1,
            service: service.map(|service| service.labels).unwrap_or_default(),
            creates: action.makes().is_some(),
            object: record.map(|record| record.object.names.into()),
            name: (!name.is_empty()).then(|| name.join(" ")),
            on,
            cause,
        })))
    }
}

/// What came of an action.
pub enum Done {
    Here,
    /// The record that it added, or that was there already. With what someone who can choose
    /// is told of it.
    Made(Box<Made>, Option<ToSettle>),
    Sent(EventSent),
    Launched(Launched),
    /// What a service written in Rust gave, by key.
    Computed(Computed, Inputs),
    /// Nobody makes the passage: the field with this name stays as it was.
    Kept(Labels),
    /// Nothing more until this time is over.
    Wait(Duration),
    /// It calls an outside service with these values, once the passage is saved.
    Asked(Inputs),
}

/// An action being done.
pub struct Doing<'a> {
    pub step: &'a Step,
    pub moment: Moment,
    pub rank: usize,
    pub action: &'a Action,
    pub service: Option<Offer>,
    pub fields: Vec<Field>,
    /// Who was chosen in a team, or why nobody was.
    pub chosen: Vec<Chosen>,
}

/// Why something could not be done, for people.
pub struct Refused {
    /// As the service tells it. None if it only says that something is not there.
    pub cause: Option<Value>,
    /// The field that is refused.
    pub on: Option<Labels>,
}

/// None for what is not a refusal, and for what will go through in a moment.
pub fn refused(error: &Error, fields: &[Field]) -> Option<Refused> {
    let cause = match error.reason() {
        Some(reason) => Some(Value::Object(reason.clone())),
        None if matches!(error, Error::NotFound) => None,
        None => return None,
    };
    let passing = [Common::RecordsPaused, Common::SettingsLocked];
    let mut passing = passing
        .iter()
        .filter_map(|reason| serde_json::to_value(reason).ok());
    let is = |reason: Value| {
        cause
            .as_ref()
            .is_some_and(|one| one["reason"] == reason["reason"])
    };
    if passing.any(is) {
        return None;
    }
    let on = error.field().and_then(|at| {
        let at = at.strip_prefix("inputs.")?;
        let of = |field: &&Field| {
            let rest = at.strip_prefix(field.key.as_str());
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
        };
        fields.iter().find(of).map(|field| field.labels.clone())
    });
    Some(Refused { cause, on })
}
