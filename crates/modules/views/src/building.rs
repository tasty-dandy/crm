//! What programs do in « Modules »: the same as the grids of the screen, that the modules of
//! the program tell ([`crm_kernel::building`]). An agent sends what changes, and the rest
//! stays as it is.

use std::collections::HashMap;

use axum::http::HeaderMap;
use crm_kernel::building::{self, Ahead, Built, Came, Form, Site, Wrong};
use crm_kernel::culture::Names;
use crm_kernel::deeds::{self, Asks, Deed};
use crm_kernel::fields::{self, Field};
use crm_kernel::parameters::{self, ParameterKind};
use crm_kernel::services::Caller;
use crm_kernel::{Batch, CHANGE_SETTINGS, Context, Db, Error, Reason, Result, TenantTx};
use crm_schemas::{Norm, lock_structure};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::calls::{Chosen, begin};
use crate::contract::{Action, ActionSummary, Done, DoneParts, FieldType, FilterValue, Parameter};
use crate::deeds::{check, checked, wrongs_told};
use crate::modules::{self, VIEW};
use crate::requests::{self, Request};
use crate::sheet::Named;
use crate::teller::{self, Teller, Words};
use crate::{batch, menu, reason, telling};
use crm_schemas::norms_of;

const SETTINGS_LOCKED: &str = "settings_locked";
const ONLY_IN_COPY: &str = "only_in_copy";

const TRIED: Names = Names::new("Résultat", "Result", "Resultado", "Ergebnis", "Risultato");

const LOCKED: Names = Names::new(
    "Réglages verrouillés. Commencez par l'action « Modifier les réglages » de la vue « Modules ».",
    "Settings locked. Start with the action “Change the settings” of the view “Modules”.",
    "Ajustes bloqueados. Empiece por la acción «Modificar los ajustes» de la vista «Módulos».",
    "Einstellungen gesperrt. Beginnen Sie mit der Aktion „Einstellungen ändern“ der Ansicht „Module“.",
    "Impostazioni bloccate. Cominci con l'azione «Modificare le impostazioni» della vista «Moduli».",
);

/// Why it cannot be done now, as the screens tell it in a refusal.
fn reason_of(error: &Error) -> &str {
    let told = error.reason().and_then(|told| told["reason"].as_str());
    told.unwrap_or_default()
}

fn summary(words: &Words, deed: &Deed) -> ActionSummary {
    let mut summary = telling::summary(words, deed);
    if let Some(unavailable) = &mut summary.unavailable {
        let text = match unavailable.reason.as_str() {
            SETTINGS_LOCKED => Some(LOCKED),
            ONLY_IN_COPY => Some(batch::note(None)),
            _ => None,
        };
        if let Some(text) = text {
            unavailable.text = Some(text.get(words.language).to_owned());
        }
    }
    summary
}

/// What is told to a program that tries anyway.
fn refusal(off: Error) -> Error {
    match reason_of(&off) {
        SETTINGS_LOCKED => reason::settings_locked(),
        ONLY_IN_COPY => reason::only_in_copy(),
        _ => off,
    }
}

pub async fn actions(
    tx: &mut TenantTx,
    teller: &Teller,
    site: &Site,
) -> Result<Vec<ActionSummary>> {
    let all = building::deeds(tx, site).await?;
    let allowed = all.iter().filter(|deed| deed.is_allowed);
    Ok(allowed.map(|deed| summary(&teller.words, deed)).collect())
}

/// One that the person does not see is refused as if it did not exist.
async fn deed_of(tx: &mut TenantTx, db: &Db, site: &Site, chosen: &Chosen<'_>) -> Result<Deed> {
    let mut all = building::deeds(tx, site).await?;
    all.retain(|deed| deed.is_allowed);
    let mut known: Vec<_> = all.iter().map(|deed| deed.key.clone()).collect();
    if let Some(deed) = all.into_iter().find(|deed| deed.key == chosen.action) {
        return Ok(deed);
    }
    let ctx = tx.context().clone();
    if chosen.key.is_none() && matches!(crm_kernel::batch(db, &ctx).await?, Some(Batch::Closed(_)))
    {
        known.insert(0, CHANGE_SETTINGS.key.to_owned());
    }
    Err(reason::unknown_action(chosen.action, &known))
}

async fn site_of(tx: &mut TenantTx, ctx: &Context, chosen: &Chosen<'_>) -> Result<Site> {
    let id = chosen.key.map(teller::id).transpose()?;
    modules::site(tx, ctx, id).await
}

/// Tells what an action takes. `given`: what the program has said so far.
pub async fn describe(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    chosen: &Chosen<'_>,
    given: &Map<String, Value>,
) -> Result<Action> {
    let (mut tx, _, mut teller) = begin(db, ctx, headers).await?;
    let site = site_of(&mut tx, ctx, chosen).await?;
    let deed = deed_of(&mut tx, db, &site, chosen).await?;
    let form = building::form(&mut tx, &site, &deed.key, given).await?;
    // Tried in this transaction, which ends here.
    let confirmation = match deed.off {
        Some(_) => None,
        None => building::confirmation(&mut tx, &site, &deed.key).await?,
    };
    Ok(Action {
        confirmation: confirmation.map(|asked| teller.words.text(&asked)),
        ..told(&mut tx, &mut teller, &deed, &form).await?
    })
}

/// What one try of an action ends with.
enum Ended {
    Done(Box<Done>),
    /// Something comes before, with no transaction open. What it is given.
    Ahead(Box<Site>, String, Map<String, Value>),
}

/// As the person would from the grid of the screen.
pub async fn act(
    (db, ctx, caller): (&Db, &Context, &Caller),
    headers: &HeaderMap,
    chosen: &Chosen<'_>,
    values: &Map<String, Value>,
    request: Option<Request>,
) -> Result<Done> {
    let first = attempt((db, ctx), headers, chosen, values, request.as_ref(), None).await?;
    let (site, key, kept) = match first {
        Ended::Done(done) => return Ok(*done),
        Ended::Ahead(site, key, kept) => (*site, key, kept),
    };
    let asked = Ahead {
        db,
        ctx,
        caller,
        site: &site,
        key: &key,
        values: &kept,
    };
    let came = match building::ahead(asked).await {
        Ok(Some(came)) => came,
        Ok(None) => Came::Ready(Map::new()),
        Err(error) => Came::Over(Built::Wrong(vec![on_field(error)?])),
    };
    // Everything is checked again: someone may have changed it meanwhile.
    let came = Some(came);
    match attempt((db, ctx), headers, chosen, values, request.as_ref(), came).await? {
        Ended::Done(done) => Ok(*done),
        Ended::Ahead(..) => Err(Error::Internal(format!("{key} never ends"))),
    }
}

/// What is wrong with a value, or a refusal of the whole.
fn on_field(error: Error) -> Result<Wrong> {
    match (error.field(), error.reason()) {
        (Some(field), Some(_)) => Ok(Wrong {
            field: field.to_owned(),
            error,
        }),
        _ => Err(refusal(error)),
    }
}

async fn attempt(
    (db, ctx): (&Db, &Context),
    headers: &HeaderMap,
    chosen: &Chosen<'_>,
    values: &Map<String, Value>,
    request: Option<&Request>,
    came: Option<Came>,
) -> Result<Ended> {
    let (mut tx, _, mut teller) = begin(db, ctx, headers).await?;
    if let Some(request) = request {
        let asked = json!([VIEW, chosen.key, chosen.action, values]);
        if let Some(done) = requests::already_done(&mut tx, ctx, request.id, &asked).await? {
            return done_at(&mut tx, ctx, done.id)
                .await
                .map(|done| Ended::Done(Box::new(done)));
        }
    }
    // Nobody changes it between what was told and what is done.
    lock_structure(&mut tx).await?;
    let site = site_of(&mut tx, ctx, chosen).await?;
    let mut deed = deed_of(&mut tx, db, &site, chosen).await?;
    if let Some(off) = deed.off.take() {
        return Err(refusal(off));
    }
    let form = building::form(&mut tx, &site, &deed.key, values).await?;
    if let (Some(object), Some(key)) = (&form.records, chosen.key) {
        if let Some(name) = values.keys().next() {
            return Err(reason::unknown_parameter(&[]).on(name.clone()));
        }
        let view = menu::view_of(&mut tx, &teller, object).await?;
        return Ok(Ended::Done(Box::new(Done {
            view: Some(view),
            ..done_at(&mut tx, ctx, teller::id(key)?).await?
        })));
    }
    if form.version.is_some() {
        let seen = request.and_then(|request| request.version.clone());
        let seen = seen.ok_or_else(reason::describe_first)?;
        if form.version != Some(seen) {
            let now = told(&mut tx, &mut teller, &deed, &form).await?;
            return Err(reason::changed_since(now));
        }
    }
    let start = form.start.clone();
    let (groups, single): (Vec<Field>, Vec<Field>) =
        (form.fields.into_iter()).partition(|one| one.kind == fields::Kind::Group && one.multiple);
    let norms = norms_of(&single).into_iter().chain(norms_of(&groups));
    let norms = crm_schemas::norms(&mut tx, &norms.collect::<Vec<_>>()).await?;
    let mut fields = fields_of(&form.parameters);
    fields.extend(single);
    let asks = Asks {
        fields,
        start: form.start,
        ..Asks::default()
    };
    let (mut kept, mut wrong) = checked(&asks, &norms, values);
    for lines in form.parameters.iter().filter(|one| is_lines(one)) {
        let (given, more) = checked_lines(lines, start.get(&lines.key), values.get(&lines.key));
        kept.insert(lines.key.clone(), given);
        wrong.extend(more);
    }
    for group in &groups {
        let (given, more) = checked_records(group, &norms, values.get(&group.key));
        kept.extend(given.map(|given| (group.key.clone(), given)));
        wrong.extend(more);
    }
    let known = form.parameters.iter().filter(|one| !one.read_only);
    let known = known.map(|one| &one.key);
    let of_record = asks.fields.iter().chain(&groups).map(|one| &one.key);
    let mut known: Vec<String> = known.chain(of_record).cloned().collect();
    let mut seen = std::collections::HashSet::new();
    known.retain(|key| seen.insert(key.clone()));
    wrong.extend(
        values
            .keys()
            .filter(|key| !known.contains(key))
            .map(|key| Wrong {
                field: key.clone(),
                error: reason::unknown_parameter(&known),
            }),
    );
    if wrong.is_empty() {
        let built = match came {
            None if form.ahead => return Ok(Ended::Ahead(Box::new(site), deed.key, kept)),
            Some(Came::Over(built)) => Ok(Some(built)),
            Some(Came::Ready(more)) => {
                kept.extend(more);
                building::build(&mut tx, &site, &deed.key, &kept).await
            }
            None => building::build(&mut tx, &site, &deed.key, &kept).await,
        };
        match built {
            Ok(Some(Built::Wrong(more))) => wrong.extend(more),
            Ok(Some(Built::Tried { id, shown, note })) => {
                let mut tried = None;
                if let Some(table) = shown {
                    let named = Named {
                        name: "tried".to_owned(),
                        label: teller.words.text(&TRIED.into()),
                    };
                    tried = Some(named.lines(&mut tx, &mut teller, table, None).await?);
                }
                // The transaction ends here with all that it changed.
                return Ok(Ended::Done(Box::new(Done {
                    tried,
                    note: note.map(|note| teller.words.text(&note)),
                    ..done_at(&mut tx, ctx, id).await?
                })));
            }
            Ok(Some(Built::Done { id, parts, note })) => {
                if let Some(request) = request {
                    let object = VIEW.to_owned();
                    requests::note(&mut tx, request.id, &deeds::Done::new(object, id)).await?;
                }
                let done = Done {
                    note: note.map(|note| teller.words.text(&note)),
                    parts: parts.map(|parts| DoneParts {
                        added: parts.added,
                        changed: parts.changed,
                        kept: parts.kept,
                        removed: parts.removed,
                    }),
                    ..done_at(&mut tx, ctx, id).await?
                };
                tx.commit().await?;
                building::after(db, ctx, &site, &deed.key).await;
                return Ok(Ended::Done(Box::new(done)));
            }
            Ok(None) => return Err(Error::Internal(format!("nobody does {}", deed.key))),
            Err(error) => wrong.push(on_field(error)?),
        }
    }
    drop(tx);
    let action = describe(db, ctx, headers, chosen, values).await?;
    Err(reason::wrong_values(wrongs_told(wrong), action))
}

async fn done_at(tx: &mut TenantTx, ctx: &Context, id: Uuid) -> Result<Done> {
    Ok(Done {
        view: Some(VIEW.to_owned()),
        key: id,
        name: modules::name_of(tx, ctx, id).await?,
        parts: None,
        note: None,
        tried: None,
        archived_duplicates: Vec::new(),
        similar: Vec::new(),
        shown: None,
    })
}

/// Those that can be given, to check them as the others.
fn fields_of(asked: &[parameters::Parameter]) -> Vec<Field> {
    let asked = asked.iter().filter(|one| !one.read_only && !is_lines(one));
    asked.map(field_of).collect()
}

fn is_lines(one: &parameters::Parameter) -> bool {
    one.kind == ParameterKind::Lines
}

fn is_several(one: &parameters::Parameter) -> bool {
    is_lines(one) || one.kind == ParameterKind::Choices
}

/// Several groups of fields at once, such as the records that come with an object: what each
/// was given, with everything wrong in them. Nothing if it was not given.
fn checked_records(
    asked: &Field,
    norms: &[Norm],
    given: Option<&Value>,
) -> (Option<Value>, Vec<Wrong>) {
    let wrong = |error| {
        let field = asked.key.clone();
        (None, vec![Wrong { field, error }])
    };
    let lines = match given {
        None | Some(Value::Null) => &[],
        Some(Value::Array(lines)) => lines.as_slice(),
        Some(_) => return wrong(Error::invalid(crm_schemas::Reason::ListExpected)),
    };
    if lines.is_empty() {
        return match asked.required {
            true => wrong(Error::invalid(Reason::Required)),
            false => (None, Vec::new()),
        };
    }
    let asks = Asks {
        fields: asked.fields.clone(),
        ..Asks::default()
    };
    let known: Vec<_> = asked.fields.iter().map(|one| one.key.clone()).collect();
    let (mut all, mut wrong) = (Vec::with_capacity(lines.len()), Vec::new());
    for (at, line) in lines.iter().enumerate() {
        let within = format!("{}[{at}]", asked.key);
        let Some(line) = line.as_object() else {
            let error = Error::invalid(crm_schemas::Reason::GroupExpected);
            let field = within;
            wrong.push(Wrong { field, error });
            continue;
        };
        let (kept, more) = checked(&asks, norms, line);
        let unknown = line.keys().filter(|key| !known.contains(key));
        let unknown = unknown.map(|key| Wrong {
            field: key.clone(),
            error: reason::unknown_parameter(&known),
        });
        wrong.extend(more.into_iter().chain(unknown).map(|one| Wrong {
            field: format!("{within}.{}", one.field),
            ..one
        }));
        all.push(Value::Object(kept));
    }
    (Some(Value::Array(all)), wrong)
}

/// The column for what a line says. When several have this name, it is the one that suits the
/// other settings of the line best.
fn column_for<'a>(
    columns: &'a [parameters::Parameter],
    name: &str,
    line: &Map<String, Value>,
) -> Option<&'a parameters::Parameter> {
    let said = |when: &&parameters::When| {
        let value = line.get(when.key).and_then(Value::as_str);
        value.is_some_and(|value| when.values.contains(&value))
    };
    let all = columns.iter().filter(|one| one.key == name);
    // The first one of those that suit as well.
    all.rev()
        .max_by_key(|one| one.when.iter().filter(said).count())
}

/// What each line was given, with everything wrong in them. What is emptied stays there as
/// null: it is not the same as what is left out. `start`: the lines that are there.
fn checked_lines(
    asked: &parameters::Parameter,
    start: Option<&Value>,
    given: Option<&Value>,
) -> (Value, Vec<Wrong>) {
    let given = given.cloned().unwrap_or_default();
    // Only that they are lines: what is in them is told all at once below.
    let given = Map::from_iter([(asked.key.clone(), given)]);
    let lines = match crm_services::check(&[field_of(asked)], &[], &given) {
        Ok(mut kept) => kept.remove(&asked.key),
        Err(error) => {
            let field = error
                .field()
                .and_then(|field| field.strip_prefix("inputs."));
            let field = field.unwrap_or(&asked.key).to_owned();
            return (Value::Null, vec![Wrong { field, error }]);
        }
    };
    let lines = match lines {
        Some(Value::Array(lines)) => lines,
        _ => Vec::new(),
    };
    let mut known: Vec<String> = Vec::new();
    for column in &asked.columns {
        if !known.contains(&column.key) {
            known.push(column.key.clone());
        }
    }
    let there = |line: &Map<String, Value>| {
        let key = line.get("key").filter(|key| !key.is_null())?;
        let mut start = start?.as_array()?.iter();
        start.find(|one| one["key"] == *key)?.as_object().cloned()
    };
    let mut wrong = Vec::new();
    let mut all = Vec::with_capacity(lines.len());
    for (at, line) in lines.iter().enumerate() {
        let mut kept = Map::new();
        let Some(line) = line.as_object() else {
            continue;
        };
        let mut now = there(line).unwrap_or_default();
        now.extend(line.clone());
        for (key, value) in line {
            let at = format!("{}[{at}]", asked.key);
            let Some(column) = column_for(&asked.columns, key, &now) else {
                wrong.push(Wrong {
                    field: format!("{at}.{key}"),
                    error: reason::unknown_parameter(&known),
                });
                continue;
            };
            if column.kind == ParameterKind::Code {
                match value {
                    Value::String(_) | Value::Null => {
                        kept.insert(key.clone(), value.clone());
                    }
                    _ => wrong.push(Wrong {
                        field: format!("{at}.{key}"),
                        error: Error::invalid(crm_schemas::Reason::TextExpected),
                    }),
                }
                continue;
            }
            match check(&field_of(column), &[], value.clone()) {
                Ok(value) => {
                    kept.insert(key.clone(), value);
                }
                Err(one) => wrong.push(Wrong {
                    field: format!("{at}.{}", one.field),
                    error: one.error,
                }),
            }
        }
        all.push(Value::Object(kept));
    }
    (Value::Array(all), wrong)
}

fn field_of(one: &parameters::Parameter) -> Field {
    let kind = match one.kind {
        ParameterKind::Text | ParameterKind::LongText | ParameterKind::Code => fields::Kind::Text,
        ParameterKind::Check | ParameterKind::YesNo => fields::Kind::Boolean,
        ParameterKind::Choice | ParameterKind::Choices => fields::Kind::Choice,
        ParameterKind::Number => fields::Kind::Number,
        ParameterKind::Date => fields::Kind::Date,
        ParameterKind::Lines => fields::Kind::Group,
        ParameterKind::Formula => fields::Kind::Any,
    };
    let choices = one.choices.iter().map(|choice| fields::Choice {
        key: choice.value.clone(),
        labels: choice.names.clone(),
    });
    Field {
        required: one.required,
        choices: choices.collect(),
        multiple: is_several(one),
        ..Field::new(one.key.clone(), one.names.clone(), kind)
    }
}

async fn told(tx: &mut TenantTx, teller: &mut Teller, deed: &Deed, form: &Form) -> Result<Action> {
    let fields = telling::parameters(tx, teller, None, &form.fields, &form.start).await?;
    let words = &teller.words;
    let groups = form.groups.iter();
    let groups: HashMap<&str, String> = groups
        .map(|group| (group.key, group.names.get(words.language).to_owned()))
        .collect();
    let parameters = form.parameters.iter().map(|one| {
        let value = form.start.get(&one.key).cloned().unwrap_or_default();
        parameter(words, one, groups.get(one.group).cloned(), value)
    });
    Ok(Action {
        summary: summary(words, deed),
        parameters: parameters.chain(fields).collect(),
        confirmation: None,
        request: Request::new(form.version.clone()).text(),
    })
}

fn parameter(
    words: &Words,
    one: &parameters::Parameter,
    group: Option<String>,
    value: Value,
) -> Parameter {
    let choices = one.choices.iter().map(|choice| FilterValue {
        key: choice.value.clone(),
        text: words.text(&choice.names),
        parent: None,
        unavailable: (choice.off.as_ref())
            .map(|off| telling::unavailable(words, &Error::conflict(off))),
    });
    // It is not there in a language where it would say nothing new.
    let help = one.help.as_ref().and_then(|help| help.get(words.language));
    let off = one.off.as_ref().map(Error::conflict);
    Parameter {
        name: one.key.clone(),
        label: words.text(&one.names),
        kind: match one.kind {
            ParameterKind::Text | ParameterKind::LongText | ParameterKind::Code => FieldType::Text,
            ParameterKind::Check | ParameterKind::YesNo => FieldType::Boolean,
            ParameterKind::Choice | ParameterKind::Choices => FieldType::Choice,
            ParameterKind::Number => FieldType::Number,
            ParameterKind::Date => FieldType::Date,
            ParameterKind::Lines => FieldType::Group,
            ParameterKind::Formula => FieldType::Any,
        },
        multiple: is_several(one),
        required: one.required,
        value,
        values: matches!(one.kind, ParameterKind::Choice | ParameterKind::Choices)
            .then(|| choices.collect()),
        view: None,
        upload: None,
        fields: is_lines(one).then(|| {
            let columns = one.columns.iter();
            columns
                .map(|column| parameter(words, column, None, Value::Null))
                .collect()
        }),
        group,
        help: help.map(str::to_owned),
        detail: one.detail.iter().map(|one| words.text(one)).collect(),
        read_only: one.read_only,
        unavailable: off.map(|error| telling::unavailable(words, &error)),
    }
}
