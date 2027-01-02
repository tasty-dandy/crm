//! What a program does with the presets: the same as on their page.

use std::collections::HashMap;

use crm_kernel::actions::Action;
use crm_kernel::building::{Built, Form, Parts, Site, Wrong};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, Kind as Of, Section};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterKind};
use crm_kernel::views::{Column, Kind as Told, Line, Lines, Table as View};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, settings_lock};
use crm_schemas::{
    Definition, GENERAL, Table, asked_groups, asked_names, check_confirmed, confirmed, given_texts,
    labels_told, naming, together,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::building_words as words;
use crate::fillable::{self, Kind, Target};
use crate::model::{Fill, Fills, PresetDetail, PresetInput, PresetUpdate};
use crate::source::{self, Slot, Source};
use crate::{Reason, TABLE, WRITE, store};

/// What can be done with a preset: the buttons of its screen, and what a program is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PresetDeed {
    Add,
    Change,
    Delete,
}

impl PresetDeed {
    pub const fn names(self) -> Names {
        match self {
            Self::Add => words::ADD,
            Self::Change => words::CHANGE,
            Self::Delete => words::DELETE,
        }
    }
}

/// The same for each preset.
pub async fn actions(tx: &mut TenantTx) -> Result<Vec<Action<PresetDeed>>> {
    let lock = lock(tx).await?;
    let all = [PresetDeed::Add, PresetDeed::Change, PresetDeed::Delete];
    let all = all.map(|one| Action::new(one, one.names(), lock.as_ref()));
    Ok(all.into())
}

/// What would refuse a change of any preset.
async fn lock(tx: &mut TenantTx) -> Result<Option<Error>> {
    Ok(match tx.context().require(WRITE) {
        Err(refused) => Some(refused),
        Ok(()) => settings_lock(tx).await?.any,
    })
}

const ADD_PRESET: &str = "add_preset";
const UPDATE: &str = "update";
const DELETE: &str = "delete";

const LABELS: &str = "labels";
const OBJECT: &str = "object";
const VALUES: &str = "values";
const FIELD: &str = "field";
const SOURCE: &str = "source";
const VALUE: &str = "value";
/// Before the key of a property of the tenant.
const EXTENDED: &str = "extended.";

type Given = Map<String, Value>;

fn text<'a>(given: &'a Given, name: &str) -> Option<&'a str> {
    let text = given.get(name)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn is_preset(site: &Site) -> Option<&Element> {
    match site {
        Site::Element(element) if element.kind == Of::Preset && element.archived_at.is_none() => {
            Some(element)
        }
        _ => None,
    }
}

// ---- What can be filled

/// A field of what a preset fills.
struct Field {
    /// With `extended.` before those of the tenant.
    key: String,
    labels: Labels,
    /// Nothing can be copied to one without any.
    slot: Option<Slot>,
    /// Key of the list of its values.
    list: Option<String>,
    choices: Vec<&'static str>,
}

struct Board {
    target: Target,
    fields: Vec<Field>,
    sources: Vec<Source>,
}

impl Board {
    async fn load(
        tx: &mut TenantTx,
        tables: &[&'static Table],
        target: &str,
    ) -> Result<Option<Self>> {
        let properties = crm_schemas::fields_by_target(tx).await?;
        let records = tx.records().await?;
        let Some(target) = fillable::find(&records, tables, target).map(Target::for_presets) else {
            return Ok(None);
        };
        let sources = source::all(&records, tables, &properties, &target);
        let columns = target.fields.iter().map(|field| Field {
            key: field.key.to_owned(),
            labels: field.names.into(),
            slot: Some(Slot::of_column(field)),
            list: field.list.map(str::to_owned),
            choices: field.choices.iter().map(|one| one.key).collect(),
        });
        let mut fields: Vec<_> = columns.collect();
        let definition = target.table.definition(tx).await?;
        let active = definition.iter().flat_map(Definition::active_fields);
        // A group has no single value, and a file or a record is not in every environment.
        let active = active.filter(|field| !field.is_calculated());
        fields.extend(active.filter_map(|field| {
            Some(Field {
                key: format!("{EXTENDED}{}", field.key),
                labels: field.labels.clone(),
                slot: Some(Slot::of_property(field)?),
                list: field.list.clone(),
                choices: Vec::new(),
            })
        }));
        Ok(Some(Self {
            target,
            fields,
            sources: sources.into_iter().filter(|one| !one.archived).collect(),
        }))
    }

    /// « country (Pays) : value, source = company.country | parent.fields.country. »
    fn told(&self) -> Vec<Labels> {
        let all = self.fields.iter().map(|field| {
            let slot = field.slot.as_ref();
            let sources = self.sources.iter();
            let sources = sources.filter(|one| slot.is_some_and(|slot| slot.takes(&one.slot)));
            let sources: Vec<_> = sources.map(|one| one.key.as_str()).collect();
            let source = match sources.is_empty() {
                true => String::new(),
                false => format!(", source = {}", sources.join(" | ")),
            };
            let among = match (&field.list, field.choices.is_empty()) {
                (Some(list), _) => format!(" = {list}"),
                (None, false) => format!(" = {}", field.choices.join(" | ")),
                (None, true) => String::new(),
            };
            Labels::in_each(|language| {
                let name = said(&field.labels, language);
                format!("{} ({name}) : value{among}{source}.", field.key)
            })
        });
        all.collect()
    }

    fn values(&self) -> Parameter {
        let asked = |key: &str, names: Names, kind| Parameter::new(key, names, GENERAL, kind);
        let fields = self.fields.iter();
        let fields = fields.map(|one| ParameterChoice::new(&one.key, one.labels.clone()));
        let help = [words::VALUES_HELP.into()].into_iter().chain(self.told());
        let help: Vec<_> = help.collect();
        asked(VALUES, words::VALUES, ParameterKind::Lines)
            .columns(vec![
                asked(FIELD, words::FIELD, ParameterKind::Choice).choices(fields.collect()),
                asked(SOURCE, words::SOURCE, ParameterKind::Text),
                asked(VALUE, words::VALUE, ParameterKind::Text).help(words::VALUE_HELP),
            ])
            .help(together(&help))
    }

    /// A value of the kind of its field. One that is not stays a text, which is refused where
    /// it is checked.
    fn constant_of(&self, key: &str, value: &Value) -> Value {
        let field = self.fields.iter().find(|field| field.key == key);
        let slot = field.and_then(|field| field.slot.as_ref());
        let read = |text: &str| {
            let text = text.trim();
            let read = match slot.map(|slot| slot.kind) {
                Some(Kind::Number) => text.parse().ok().map(Value::Number),
                Some(Kind::Boolean) => text.parse().ok().map(Value::Bool),
                _ => None,
            };
            read.unwrap_or_else(|| json!(text))
        };
        match value.as_str() {
            Some(text) if slot.is_some_and(|slot| slot.multiple) => {
                let all = text.split(',').filter(|one| !one.trim().is_empty());
                all.map(read).collect()
            }
            Some(text) => read(text),
            None => value.clone(),
        }
    }
}

fn said(labels: &Labels, language: Language) -> &str {
    let own = labels.get(language).filter(|name| !name.is_empty());
    let mut any = labels.iter().map(|(_, name)| name);
    own.or_else(|| any.find(|name| !name.is_empty()))
        .unwrap_or_default()
}

/// A value as a text, whatever its kind.
fn typed(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(all) => all.iter().map(typed).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

/// All that it fills, by the keys that a program knows.
fn fills_of(preset: &PresetDetail) -> Fills {
    let columns = preset.preset.fields.iter();
    let columns = columns.map(|(key, fill)| (key.clone(), fill.clone()));
    let extended = preset.preset.extended.iter();
    let extended = extended.map(|(key, fill)| (format!("{EXTENDED}{key}"), fill.clone()));
    columns.chain(extended).collect()
}

/// The columns, then the properties.
fn apart(fills: Fills) -> (Fills, Fills) {
    let mut columns = Fills::new();
    let mut extended = Fills::new();
    for (key, fill) in fills {
        match key.strip_prefix(EXTENDED) {
            Some(key) => extended.insert(key.to_owned(), fill),
            None => columns.insert(key, fill),
        };
    }
    (columns, extended)
}

fn lines_of(fills: &Fills) -> Vec<Given> {
    let all = fills.iter().map(|(field, fill)| {
        let (way, value) = match fill {
            Fill::Copy { source } => (SOURCE, json!(source)),
            Fill::Constant { value } => (VALUE, json!(typed(value))),
            // Nothing else is ever saved.
            _ => (VALUE, Value::Null),
        };
        Given::from_iter([(FIELD.to_owned(), json!(field)), (way.to_owned(), value)])
    });
    all.collect()
}

// ---- What is asked

pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let all = if crm_schemas::is_open_module(tx, site).await? {
        vec![(ADD_PRESET, PresetDeed::Add)]
    } else if is_preset(site).is_some() {
        vec![(UPDATE, PresetDeed::Change), (DELETE, PresetDeed::Delete)]
    } else {
        return Ok(Vec::new());
    };
    let lock = lock(tx).await?;
    let is_allowed = tx.context().allows(WRITE);
    let all = all.into_iter().map(|(key, one)| Deed {
        is_allowed,
        off: lock.as_ref().map(|lock| Error::conflict(lock.told())),
        ..Deed::new(key, one.names(), None)
    });
    Ok(all.collect())
}

/// The profiles that have it, each with whether it is applied without being asked for.
async fn profiles_of(tx: &mut TenantTx, id: Uuid) -> Result<Vec<(String, bool)>> {
    Ok(sqlx::query_as(
        "SELECT p.name, g.is_default
         FROM presets.profile_presets g JOIN kernel.profiles p ON p.id = g.profile_id
         WHERE g.preset_id = $1 ORDER BY lower(p.name), p.id",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?)
}

/// Where a preset is used.
struct Used {
    profiles: Vec<(String, bool)>,
    /// Their names.
    imports: Vec<Labels>,
}

impl Used {
    async fn of(tx: &mut TenantTx, id: Uuid) -> Result<Self> {
        let imports = store::users(tx, id).await?.into_iter();
        Ok(Self {
            profiles: profiles_of(tx, id).await?,
            imports: imports.map(|one| one.labels).collect(),
        })
    }

    /// What those that have it make of a change, or of its end.
    fn consequence(&self, is_going: bool) -> Option<Labels> {
        let profiles = self.profiles.iter();
        let profiles = profiles.map(|(name, _)| Labels::in_every_language(name));
        let profiles: Vec<_> = profiles.collect();
        let of_profiles = match (profiles.len(), is_going) {
            (0, _) => None,
            (_, false) => Some(words::AT_ONCE),
            (1, true) => Some(words::ONE_LESS),
            (_, true) => Some(words::SOME_LESS),
        };
        let of_imports = match (self.imports.len(), is_going) {
            (0, _) => None,
            (_, false) => Some(words::NEXT_IMPORTS),
            (1, true) => Some(words::ONE_IMPORT_WAITS),
            (_, true) => Some(words::SOME_IMPORTS_WAIT),
        };
        let told = [(of_profiles, &profiles), (of_imports, &self.imports)];
        let told = told.into_iter().filter_map(|(sentence, names)| {
            let told = naming(sentence?, names);
            let count = names.len().to_string();
            Some(Labels::in_each(|language| {
                said(&told, language).replace("{count}", &count)
            }))
        });
        let told: Vec<_> = told.collect();
        (!told.is_empty()).then(|| together(&told))
    }
}

fn object_named(names: Names) -> Parameter {
    Parameter::new(OBJECT, names, GENERAL, ParameterKind::Choice)
}

pub async fn form(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    let languages = culture::languages(tx).await?;
    if key == ADD_PRESET && matches!(site, Site::Module { .. }) {
        let tables = crm_schemas::tables(tx, known).await?;
        let objects = fillable::all(&tx.records().await?, &tables);
        let objects = objects.iter();
        let objects = objects.map(|one| ParameterChoice::new(one.table.target, one.one));
        let mut parameters = asked_names(&languages, true);
        parameters.push(
            object_named(words::OBJECT)
                .required()
                .choices(objects.collect())
                .help(words::OBJECT_HELP),
        );
        if let Some(object) = text(given, OBJECT) {
            let board = Board::load(tx, &tables, object).await?;
            parameters.extend(board.map(|board| board.values()));
        }
        return Ok(Some(Form {
            groups: asked_groups(&parameters),
            parameters,
            ..Form::default()
        }));
    }
    let Some(element) = is_preset(site) else {
        return Ok(None);
    };
    let preset = store::get(tx, element.id).await?;
    let used = Used::of(tx, element.id).await?;
    let mut start = Given::new();
    let parameters = match key {
        UPDATE => {
            let tables = crm_schemas::tables(tx, known).await?;
            let board = Board::load(tx, &tables, &preset.preset.target).await?;
            let mut parameters = asked_names(&languages, false);
            parameters.push(
                Parameter::new(OBJECT, words::OBJECT, GENERAL, ParameterKind::Text).read_only(),
            );
            let filled = fills_of(&preset);
            if let Some(board) = board {
                parameters.push(board.values());
                // Another name asks for nothing.
                let is_changed = read(&board, &filled, given).fills != filled;
                let asked = confirmed(used.consequence(false).as_slice());
                parameters.extend(asked.map(|one| Parameter {
                    required: is_changed,
                    ..one
                }));
            }
            start.extend(labels_told(&preset.preset.labels));
            start.extend([
                (OBJECT.to_owned(), json!(preset.preset.target)),
                (VALUES.to_owned(), json!(lines_of(&filled))),
            ]);
            parameters
        }
        DELETE => Vec::from_iter(confirmed(used.consequence(true).as_slice())),
        _ => return Ok(None),
    };
    let dates = elements::dates(tx, &[(TABLE, element.id)]).await?;
    Ok(Some(Form {
        groups: asked_groups(&parameters),
        parameters,
        start,
        version: Some(dates.version.to_string()),
        ..Form::default()
    }))
}

pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let (DELETE, Some(element)) = (key, is_preset(site)) else {
        return Ok(None);
    };
    let used = Used::of(tx, element.id).await?;
    let told = used.consequence(true);
    Ok(Some(told.unwrap_or_else(|| words::UNUSED.into())))
}

// ---- Doing it

/// What is given, and all that is refused of it before it is saved.
struct Read {
    fills: Fills,
    /// The line that says each field.
    lined: HashMap<String, usize>,
    wrong: Vec<Wrong>,
}

fn read(board: &Board, before: &Fills, given: &Given) -> Read {
    let mut read = Read {
        fills: before.clone(),
        lined: HashMap::new(),
        wrong: Vec::new(),
    };
    let lines = given.get(VALUES).and_then(Value::as_array);
    for (rank, line) in lines.into_iter().flatten().enumerate() {
        let Some(line) = line.as_object() else {
            continue;
        };
        let mut refuse = |error: Error| {
            let field = format!("{VALUES}[{rank}].{FIELD}");
            read.wrong.push(Wrong { field, error });
        };
        let Some(key) = text(line, FIELD) else {
            refuse(Error::invalid(Common::Required));
            continue;
        };
        let is_known = board.fields.iter().any(|field| field.key == key);
        let is_there = before.contains_key(key);
        if !is_known && !is_there {
            refuse(Error::invalid(crm_schemas::Reason::UnknownProperty));
            continue;
        }
        let fill = match (text(line, SOURCE), line.get(VALUE)) {
            (Some(source), _) => Some(Fill::Copy {
                source: source.to_owned(),
            }),
            (None, Some(value)) if !value.is_null() && value != "" => Some(Fill::Constant {
                value: board.constant_of(key, value),
            }),
            _ => None,
        };
        read.lined.insert(key.to_owned(), rank);
        match fill {
            Some(fill) => read.fills.insert(key.to_owned(), fill),
            None => read.fills.remove(key),
        };
    }
    read
}

impl Read {
    /// Where a field was said. `path`: « fields.country », or « extended.region ».
    fn told_at(&self, path: &str) -> String {
        let (key, is_field) = match path.strip_prefix("fields.") {
            Some(key) => (key, true),
            None => (path, path.starts_with(EXTENDED)),
        };
        if !is_field {
            return path.to_owned();
        }
        // « extended.tags[1] » is about one of its values.
        let key = key.split('[').next().unwrap_or(key);
        let column = match self.fills.get(key) {
            Some(Fill::Copy { .. }) => SOURCE,
            _ => VALUE,
        };
        match self.lined.get(key) {
            Some(rank) => format!("{VALUES}[{rank}].{column}"),
            None => format!("{VALUES}.{key}"),
        }
    }

    /// Each field apart, to hear about all that is refused.
    async fn check(
        &mut self,
        tx: &mut TenantTx,
        tables: &[&'static Table],
        target: &Target,
        before: Option<&PresetDetail>,
    ) -> Result<()> {
        for (key, fill) in &self.fills {
            let alone = Fills::from_iter([(key.clone(), fill.clone())]);
            let before = before.map(|one| &one.preset);
            let (fields, extended) = apart(alone);
            let checked = store::checked(tx, tables, target, fields, extended, before).await;
            match checked {
                Ok(_) => {}
                Err(error) if error.reason().is_some() => self.wrong.push(Wrong {
                    field: self.told_at(error.field().unwrap_or_default()),
                    error,
                }),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// What became of the fields.
fn parts(before: &Fills, after: &Fills) -> Parts {
    let mut parts = Parts::default();
    for (key, fill) in after {
        let among = match before.get(key) {
            None => &mut parts.added,
            Some(one) if one == fill => &mut parts.kept,
            Some(_) => &mut parts.changed,
        };
        among.push(key.clone());
    }
    let gone = before.keys().filter(|key| !after.contains_key(*key));
    parts.removed = gone.cloned().collect();
    parts
}

async fn add(tx: &mut TenantTx, known: &'static [Table], values: &Given) -> Result<Built> {
    let languages = culture::languages(tx).await?;
    let tables = crm_schemas::tables(tx, known).await?;
    let object = text(values, OBJECT).unwrap_or_default();
    let board = Board::load(tx, &tables, object).await?;
    let board = board.ok_or_else(|| Error::invalid(Reason::UnknownPresetObject).on(OBJECT))?;
    let mut read = read(&board, &Fills::new(), values);
    read.check(tx, &tables, &board.target, None).await?;
    if !read.wrong.is_empty() {
        return Ok(Built::Wrong(read.wrong));
    }
    let parts = parts(&Fills::new(), &read.fills);
    let (fields, extended) = apart(read.fills);
    let input = PresetInput {
        target: object.to_owned(),
        labels: given_texts(values, LABELS, &languages),
        fields,
        extended,
    };
    Ok(Built::Done {
        id: store::create(tx, &tables, input).await?,
        parts: Some(parts),
        note: None,
    })
}

async fn update(
    tx: &mut TenantTx,
    known: &'static [Table],
    id: Uuid,
    values: &Given,
) -> Result<Built> {
    let before = store::get(tx, id).await?;
    let tables = crm_schemas::tables(tx, known).await?;
    let board = Board::load(tx, &tables, &before.preset.target).await?;
    let board = board.ok_or_else(|| Error::conflict(Reason::UnknownPresetObject))?;
    let filled = fills_of(&before);
    let mut read = read(&board, &filled, values);
    read.check(tx, &tables, &board.target, Some(&before))
        .await?;
    if !read.wrong.is_empty() {
        return Ok(Built::Wrong(read.wrong));
    }
    let note = match read.fills == filled {
        true => None,
        false => Used::of(tx, id).await?.consequence(false),
    };
    if let Some(wrong) = check_confirmed(note.as_slice(), values) {
        return Ok(wrong);
    }
    let parts = parts(&filled, &read.fills);
    let (fields, extended) = apart(read.fills);
    let input = PresetUpdate {
        labels: given_texts(values, LABELS, &Language::ALL),
        fields,
        extended,
    };
    store::update(tx, &tables, id, input).await?;
    Ok(Built::Done {
        id,
        parts: Some(parts),
        note,
    })
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    if key == ADD_PRESET && matches!(site, Site::Module { .. }) {
        return add(tx, known, values).await.map(Some);
    }
    let Some(element) = is_preset(site) else {
        return Ok(None);
    };
    Ok(Some(match key {
        UPDATE => update(tx, known, element.id, values).await?,
        DELETE => {
            let note = Used::of(tx, element.id).await?.consequence(true);
            if let Some(wrong) = check_confirmed(note.as_slice(), values) {
                return Ok(Some(wrong));
            }
            store::delete(tx, element.id).await?;
            Built::Done {
                id: element.id,
                parts: None,
                note,
            }
        }
        _ => return Ok(None),
    }))
}

// ---- Opening one

fn section(key: &str, names: Names, columns: Vec<Column>, lines: Vec<Given>) -> Section {
    let lines = lines.into_iter().map(|values| Line { id: None, values });
    let lines: Vec<_> = lines.collect();
    let total = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    Section {
        key: key.to_owned(),
        names: names.into(),
        table: View {
            object: None,
            columns,
            lines: Lines { lines, total },
        },
        opens: false,
        on_request: false,
    }
}

pub async fn detail(
    tx: &mut TenantTx,
    known: &'static [Table],
    element: &Element,
) -> Result<Option<Detail>> {
    if element.kind != Of::Preset || element.archived_at.is_some() {
        return Ok(None);
    }
    let preset = store::get(tx, element.id).await?;
    let tables = crm_schemas::tables(tx, known).await?;
    let objects = fillable::all(&tx.records().await?, &tables);
    let mut objects = objects.iter();
    let object = objects.find(|one| one.table.target == preset.preset.target);
    // One that is gone keeps its key.
    let labels: Labels = object.map(|one| one.one.into()).unwrap_or_default();
    let used = Used::of(tx, element.id).await?;
    let imports = used.imports.into_iter();
    let imports = imports.map(|name| {
        let name = name.iter().next().map(|(_, name)| name.to_owned());
        Given::from_iter([("name".to_owned(), json!(name))])
    });
    let imports: Vec<_> = imports.collect();
    let profiles = used.profiles.into_iter();
    let profiles = profiles.map(|(name, is_default)| {
        Given::from_iter([
            ("name".to_owned(), json!(name)),
            ("is_default".to_owned(), json!(is_default)),
        ])
    });
    let text = |key: &str, names: Names| Column::new(key, names, Told::Text);
    Ok(Some(Detail {
        columns: vec![Column::new(OBJECT, words::OBJECT, Told::Named)],
        values: Given::from_iter([(
            OBJECT.to_owned(),
            json!({ "key": preset.preset.target, "labels": labels }),
        )]),
        sections: vec![
            section(
                VALUES,
                words::VALUES,
                vec![
                    text(FIELD, words::FIELD),
                    text(SOURCE, words::SOURCE),
                    text(VALUE, words::VALUE),
                ],
                lines_of(&fills_of(&preset)),
            ),
            section(
                "profiles",
                words::PROFILES,
                vec![
                    text("name", words::PROFILE),
                    Column::new("is_default", words::BY_DEFAULT, Told::Boolean),
                ],
                profiles.collect(),
            ),
            section(
                "imports",
                words::IMPORTS,
                vec![text("name", words::IMPORT)],
                imports,
            ),
        ],
        rows: Vec::new(),
    }))
}
