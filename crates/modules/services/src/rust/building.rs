//! The services written in Rust, as a program adds, opens, changes and tries them: with the
//! same checks as the screen.

use crm_kernel::building::{Ahead, Built, Came, Form};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::Detail;
use crm_kernel::parameters::{ParameterChoice, ParameterKind};
use crm_kernel::uses;
use crm_kernel::views::{Column, Kind as Told, Line};
use crm_kernel::{Error, Result, TenantTx, registries};
use crm_schemas::{WRITE, check_confirmed, confirmed, naming};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::routes::{RustAction, chosen, same};
use super::running::bring;
use super::words::*;
use super::{RustChange, RustDefinition, RustField, RustNamed, RustService, changes, store, tried};
use crate::building::{
    Given, TRY, asked, came, form_of, line, named, owned, ready, section, table, text, users,
};
use crate::call::Inputs;
use crate::words::{
    BOOLEAN, CONCERNED, DATE, FOR_GOOD, KEPT, KEY_NAMES, NAME, NUMBER, PROBLEM, REQUIRED, TEXT,
    TYPE, USED_BY,
};

pub const ADD_ONE: &str = "add_rust_service";
pub const LOOK: &str = "find_rust_services";
const CHANGES: &str = "see_version_changes";
const CHANGE_VERSION: &str = "change_version";
pub const DELETE: &str = "delete";

/// As many versions as an answer tells at once.
const MAX_VERSIONS: usize = 50;

const TYPES: [(&str, Names); 7] = [
    ("text", TEXT),
    ("number", NUMBER),
    ("amount", AMOUNT),
    ("percentage", PERCENTAGE),
    ("date", DATE),
    ("yes_no", BOOLEAN),
    ("choice", CHOICE),
];
const SIDES: [(&str, Names); 3] = [("input", TAKES), ("output", GIVES), ("refusal", REFUSALS)];
const WHAT: [(&str, Names); 7] = [
    ("added", ADDED),
    ("removed", REMOVED),
    ("type", OTHER_TYPE),
    ("now_required", NOW_REQUIRED),
    ("now_optional", NOW_OPTIONAL),
    ("choices_added", CHOICES_ADDED),
    ("choices_removed", CHOICES_REMOVED),
];

/// What is done on a module.
pub fn of_module(deed: impl Fn(&str, Labels) -> Deed) -> [Deed; 2] {
    [deed(ADD_ONE, ADD.into()), deed(LOOK, LOOK_UP.into())]
}

/// What is done on one. `deed` has what the modules refuse now, or what is given.
pub async fn deeds(
    tx: &mut TenantTx,
    one: &RustService,
    deed: impl Fn(&str, Labels, Option<&Error>) -> Deed,
) -> Result<Vec<Deed>> {
    let used_by = uses::of(tx, store::setting(&one.module, &one.key)).await?;
    let used = crate::building::used(used_by);
    let names = |action: RustAction| action.names().into();
    Ok(vec![
        Deed::new(CHANGES, SEE_CHANGES, None),
        deed(CHANGE_VERSION, names(RustAction::ChangeVersion), None),
        Deed::new(TRY, names(RustAction::Try), None),
        deed(DELETE, names(RustAction::Delete), used.as_ref()),
    ])
}

/// On a module.
pub async fn form_for_module(tx: &mut TenantTx, key: &str) -> Result<Option<Form>> {
    if key != ADD_ONE && key != LOOK {
        return Ok(None);
    }
    let registries = registries::all_for(tx).await?.into_iter();
    let registries = registries
        .map(|one| ParameterChoice::new(one.address, Labels::in_every_language(&one.name)));
    let registry = asked("registry", REGISTRY, ParameterKind::Choice).required();
    let package = asked("package", PACKAGE, ParameterKind::Text).required();
    let version = asked("version", VERSION, ParameterKind::Text);
    let mut all = vec![
        registry.choices(registries.collect()),
        package.help(PACKAGE_HELP),
    ];
    if key == ADD_ONE {
        all.push(version.required().help(VERSION_HELP));
        all.push(asked("service", SERVICE, ParameterKind::Text).help(SERVICE_HELP));
    } else {
        all.push(version.help(VERSION_SEEN));
    }
    Ok(Some(Form {
        ahead: true,
        ..form_of(all, Given::new(), None)
    }))
}

/// What the person has to agree with: what uses it works otherwise afterwards.
async fn concerned(tx: &mut TenantTx, one: &RustService) -> Result<Vec<Labels>> {
    let used_by = uses::of(tx, store::setting(&one.module, &one.key)).await?;
    let names: Vec<_> = used_by.into_iter().map(|one| one.labels).collect();
    let agreed = (!names.is_empty()).then(|| naming(CONCERNED, &names));
    Ok(agreed.into_iter().collect())
}

pub async fn form(tx: &mut TenantTx, one: &RustService, key: &str) -> Result<Option<Form>> {
    let digest = Some(one.definition.digest.clone());
    let version = || {
        let version = asked("version", VERSION, ParameterKind::Text);
        version.required().help(VERSION_HELP)
    };
    let (parameters, known, ahead) = match key {
        CHANGES => (vec![version()], None, true),
        CHANGE_VERSION => {
            let mut all = vec![version()];
            all.extend(confirmed(&concerned(tx, one).await?));
            (all, digest, true)
        }
        TRY => (for_try(one), None, true),
        DELETE => {
            let for_good = confirmed(&[FOR_GOOD.into()]);
            (for_good.into_iter().collect(), digest, false)
        }
        _ => return Ok(None),
    };
    Ok(Some(Form {
        ahead,
        ..form_of(parameters, Given::new(), known)
    }))
}

fn for_try(one: &RustService) -> Vec<crm_kernel::parameters::Parameter> {
    use super::RustKind::{Amount, Choice, Date, Number, Percentage, Text, YesNo};
    let inputs = one.definition.content.inputs.iter().map(|input| {
        let kind = match input.kind {
            Text => ParameterKind::Text,
            Number | Amount | Percentage => ParameterKind::Number,
            Date => ParameterKind::Date,
            YesNo => ParameterKind::YesNo,
            Choice => ParameterKind::Choice,
        };
        let choices = input.choices.iter();
        let choices = choices.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
        let asked = asked(format!("inputs.{}", input.key), input.labels.clone(), kind)
            .choices(choices.collect());
        match input.required {
            true => asked.required(),
            false => asked,
        }
    });
    inputs.collect()
}

/// A version that was read, with no transaction open, and whose file is kept.
#[derive(Serialize, Deserialize)]
struct Read {
    labels: Labels,
    definition: RustDefinition,
}

/// Where one is, as the program says it.
fn place(values: &Given) -> (String, String) {
    let given = |key| owned(values, key).unwrap_or_default();
    (given("registry"), given("package"))
}

pub async fn ahead_for_module(asked: &Ahead<'_>, id: Uuid) -> Result<Option<Came>> {
    let (db, ctx, caller) = (asked.db, asked.ctx, asked.caller);
    let (registry, package) = place(asked.values);
    let version = owned(asked.values, "version");
    if asked.key == ADD_ONE {
        let version = version.unwrap_or_default();
        let brought = bring(db, ctx, caller, (&registry, &package, &version)).await?;
        let (labels, content) = chosen(&brought, text(asked.values, "service"))?;
        let definition = brought.keep(db, content).await?;
        return came(&Read { labels, definition }).map(Some);
    }
    if asked.key != LOOK {
        return Ok(None);
    }
    let mut versions = caller
        .package_versions(db, ctx, &registry, &package)
        .await?;
    let version = version.or_else(|| versions.first().cloned());
    let services = match &version {
        Some(version) => {
            let place = (&*registry, &*package, version.as_str());
            bring(db, ctx, caller, place).await?.services
        }
        None => Vec::new(),
    };
    versions.truncate(MAX_VERSIONS);
    let services = services.into_iter().map(|(labels, content)| {
        let mut told = json!(content);
        told["labels"] = json!(labels);
        told
    });
    let values = json!({
        "versions": versions,
        "version": version,
        "services": services.collect::<Vec<_>>(),
    });
    let columns = vec![
        Column::new("versions", VERSIONS, Told::Text).many(),
        Column::new("version", VERSION, Told::Text),
        Column::new("services", SERVICES, Told::Raw),
    ];
    Ok(Some(Came::Over(Built::Tried {
        id,
        shown: Some(table(columns, vec![line(None, values)])),
        note: None,
    })))
}

fn change_lines(changes: Vec<RustChange>) -> Vec<Line> {
    let lines = changes.into_iter().map(|change| {
        let told = json!(change);
        let of = |key: &str| told[key].as_str().unwrap_or_default().to_owned();
        let users = |used_by: &[uses::Usage]| -> Vec<Labels> {
            used_by.iter().map(|one| one.labels.clone()).collect()
        };
        line(
            None,
            json!({
                "side": named(&of("side"), &SIDES),
                "name": change.labels,
                "key": change.key,
                "what": named(&of("what"), &WHAT),
                "required": told["required"],
                "used_by": users(&change.used_by),
                "completes": users(&change.completes),
            }),
        )
    });
    lines.collect()
}

fn change_columns() -> Vec<Column> {
    vec![
        Column::new("side", WHERE, Told::Named),
        Column::new("name", NAME, Told::Labels),
        Column::new("key", KEY_NAMES, Told::Text),
        Column::new("what", CHANGE, Told::Named),
        Column::new("required", REQUIRED, Told::Boolean),
        Column::new("used_by", USED_BY, Told::Labels).many(),
        Column::new("completes", TO_COMPLETE, Told::Labels).many(),
    ]
}

pub async fn ahead(asked: &Ahead<'_>, one: RustService) -> Result<Option<Came>> {
    let (db, ctx, caller) = (asked.db, asked.ctx, asked.caller);
    let definition = &one.definition;
    Ok(match asked.key {
        CHANGES | CHANGE_VERSION => {
            let version = owned(asked.values, "version").unwrap_or_default();
            let place = (&*definition.registry, &*definition.package, &*version);
            let brought = bring(db, ctx, caller, place).await?;
            let (labels, content) = same(&brought, &definition.content.service)?;
            if asked.key == CHANGE_VERSION {
                let definition = brought.keep(db, content).await?;
                return came(&Read { labels, definition }).map(Some);
            }
            let mut tx = db.begin(ctx, WRITE).await?;
            let changes = changes::told(&mut tx, &one, &content).await?;
            Some(Came::Over(Built::Tried {
                id: one.id,
                shown: Some(table(change_columns(), change_lines(changes))),
                note: None,
            }))
        }
        TRY => {
            let given = asked.values.iter().filter_map(|(key, value)| {
                let key = key.strip_prefix("inputs.")?;
                Some((key.to_owned(), value.clone()))
            });
            let trial = tried(db, ctx, definition, &given.collect::<Inputs>()).await?;
            let values = json!({
                "kept": trial.outputs,
                "problem": trial.trouble,
                "duration": trial.milliseconds,
            });
            let columns = vec![
                Column::new("kept", KEPT, Told::Raw),
                Column::new("problem", PROBLEM, Told::Raw),
                Column::new("duration", DURATION, Told::Number),
            ];
            Some(Came::Over(Built::Tried {
                id: one.id,
                shown: Some(table(columns, vec![line(None, values)])),
                note: None,
            }))
        }
        _ => None,
    })
}

/// Adds one. The module can be changed: it was checked.
pub async fn add(tx: &mut TenantTx, module: &str, values: &Given) -> Result<Built> {
    let Read { labels, definition } = ready(values)?;
    let id = store::create(tx, module, &labels, &definition).await?;
    Ok(id.into())
}

/// The module can be changed: it was checked.
pub async fn build(
    tx: &mut TenantTx,
    one: RustService,
    (key, values): (&str, &Given),
) -> Result<Option<Built>> {
    match key {
        DELETE => {
            if let Some(wrong) = check_confirmed(&[FOR_GOOD.into()], values) {
                return Ok(Some(wrong));
            }
            store::delete(tx, one.id).await?;
            Ok(Some(one.id.into()))
        }
        CHANGE_VERSION => {
            if let Some(wrong) = check_confirmed(&concerned(tx, &one).await?, values) {
                return Ok(Some(wrong));
            }
            let Read { labels, definition } = ready(values)?;
            let changes = changes::told(tx, &one, &definition.content).await?;
            store::update(tx, one.id, &one.definition.digest, (&labels, &definition)).await?;
            let mut names: Vec<Labels> = Vec::new();
            for usage in changes.iter().flat_map(|change| &change.completes) {
                if !names.contains(&usage.labels) {
                    names.push(usage.labels.clone());
                }
            }
            Ok(Some(Built::Done {
                id: one.id,
                parts: None,
                note: (!names.is_empty()).then(|| naming(COMPLETE, &names)),
            }))
        }
        _ => Ok(None),
    }
}

fn field_columns() -> Vec<Column> {
    vec![
        Column::new("name", NAME, Told::Labels),
        Column::new("key", KEY_NAMES, Told::Text),
        Column::new("type", TYPE, Told::Named),
        Column::new("required", REQUIRED, Told::Boolean),
        Column::new("choices", CHOICE, Told::Named).many(),
    ]
}

fn field_lines(fields: &[RustField]) -> Vec<Line> {
    let choices = |all: &[RustNamed]| -> Value {
        let all = all.iter();
        all.map(|one| json!({ "key": one.key, "labels": one.labels }))
            .collect()
    };
    let lines = fields.iter().map(|one| {
        let kind = json!(one.kind);
        line(
            None,
            json!({
                "name": one.labels,
                "key": one.key,
                "type": named(kind.as_str().unwrap_or_default(), &TYPES),
                "required": one.required,
                "choices": choices(&one.choices),
            }),
        )
    });
    lines.collect()
}

/// What it takes, gives and refuses, and where it comes from.
pub async fn detail(tx: &mut TenantTx, service: RustService) -> Result<Detail> {
    let used_by = uses::of(tx, store::setting(&service.module, &service.key)).await?;
    let one = service.definition.0;
    let content = one.content;
    let refusals = content.refusals.iter();
    let refusals = refusals.map(|one| line(None, json!({ "name": one.labels, "key": one.key })));
    let refusal_columns = vec![
        Column::new("name", REFUSAL, Told::Labels),
        Column::new("key", KEY_NAMES, Told::Text),
    ];
    let values = json!({
        "registry": one.registry,
        "package": one.package,
        "version": one.version,
        "description": content.description,
    });
    Ok(Detail {
        columns: vec![
            Column::new("registry", REGISTRY, Told::Text),
            Column::new("package", PACKAGE, Told::Text),
            Column::new("version", VERSION, Told::Text),
            Column::new("description", DESCRIPTION, Told::Labels),
        ],
        values: line(None, values).values,
        sections: vec![
            section(
                "inputs",
                TAKES,
                field_columns(),
                field_lines(&content.inputs),
            ),
            section(
                "outputs",
                GIVES,
                field_columns(),
                field_lines(&content.outputs),
            ),
            section("refusals", REFUSALS, refusal_columns, refusals.collect()),
            users(used_by),
        ],
        ..Detail::default()
    })
}
