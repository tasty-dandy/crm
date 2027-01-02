//! What a module of the tenant can use of the others: only the lists and the
//! objects of those that it says it needs. Nothing else tells what leads from one to another, so
//! that a module can be taken elsewhere with what it needs.

use std::collections::{BTreeSet, HashMap};

use crm_kernel::{Error, Result, SettingsState, TenantTx};
use serde_json::Value;
use uuid::Uuid;

use crate::lists::{LISTS, VALUES};
use crate::model::Field;
use crate::named::named;
use crate::reference::REFERENCE;
use crate::structure::{FIELDS, Properties};
use crate::{Reason, own};

/// For the modules of the tenants, those of the program are only one. See the
/// blocks of [`crm_kernel::structure`].
pub const BASE: &str = "base";

/// Key of the module that a type of record is in, as the modules of a tenant say
/// that they need it.
pub fn block_of(object: &str) -> &str {
    own::module_of(object).unwrap_or(BASE)
}

/// Which module uses another one, when something about this type of record uses a
/// setting whose full name is like this: a form on a widget, a service on a table. The
/// base one needs nothing: on its records, the module of the setting is the one that
/// uses the other.
pub fn link<'a>(object: &'a str, setting: &'a str) -> Option<(&'a str, &'a str)> {
    // The key of a setting is made like the name of an object.
    let from = block_of(setting);
    match block_of(object) {
        _ if from == BASE => None,
        BASE => Some((from, BASE)),
        module if module == from => None,
        module => Some((module, from)),
    }
}

/// A field with the values of a list, or that leads to an object, in the records
/// of a module.
pub struct Choice<'a> {
    pub field: &'a Field,
    /// Keys of the modules of the records, then of the list or of the object.
    pub of: &'a str,
    pub from: &'a str,
}

impl Choice<'_> {
    /// Whether the module of the records does not have to say anything.
    fn is_inside(&self) -> bool {
        self.of == self.from
    }
}

/// The modules that tenants made some lists in, by the keys of these. The others
/// come with the program, or were made on its objects.
pub type Lists = HashMap<String, String>;

pub async fn lists(tx: &mut TenantTx) -> Result<Lists> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT key, own_module FROM schemas.lists WHERE own_module IS NOT NULL")
            .fetch_all(tx.conn())
            .await?;
    Ok(rows.into_iter().collect())
}

/// The modules whose records have what each schema describes: a group of fields
/// can be in several.
pub fn modules(properties: &Properties) -> HashMap<Uuid, BTreeSet<&str>> {
    let mut modules: HashMap<_, BTreeSet<_>> = HashMap::new();
    for root in &properties.schemas {
        if let Some(target) = &root.target {
            let module = block_of(target);
            for schema in within(properties, root.id) {
                modules.entry(schema).or_default().insert(module);
            }
        }
    }
    modules
}

/// A schema, and those of the groups inside it.
pub fn within(properties: &Properties, root: Uuid) -> BTreeSet<Uuid> {
    let mut seen = BTreeSet::new();
    let mut left = vec![root];
    while let Some(schema) = left.pop() {
        if seen.insert(schema) {
            let fields = properties.fields.iter();
            let fields = fields.filter(|field| field.schema_id == schema);
            left.extend(fields.filter_map(|field| field.nested_schema_id));
        }
    }
    seen
}

/// Every field with a list or a link, archived ones included: their values are still there.
pub fn choices<'a>(properties: &'a Properties, lists: &'a Lists) -> Vec<Choice<'a>> {
    let modules = modules(properties);
    let mut choices = Vec::new();
    for field in &properties.fields {
        let from = match (&field.list, &field.target) {
            (Some(list), _) => lists.get(list).map_or(BASE, String::as_str),
            // Every company has people.
            (_, Some(target)) if named(target).is_some() => continue,
            (_, Some(target)) => block_of(target),
            _ => continue,
        };
        let modules = modules.get(&field.schema_id).into_iter().flatten();
        choices.extend(modules.map(|&of| Choice { field, of, from }));
    }
    choices
}

/// Refuses a list or an object out of the reach of the module that has a field
/// with it.
/// `needs` gives what each module of the tenant needs.
pub fn check(
    properties: &Properties,
    lists: &Lists,
    needs: &HashMap<&str, &[String]>,
) -> Result<()> {
    for choice in choices(properties, lists) {
        let needed = needs.get(choice.of).copied().unwrap_or_default();
        if !choice.is_inside() && !needed.iter().any(|key| key == choice.from) {
            let module = choice.from.to_owned();
            let name = choice.field.labels.clone();
            return Err(match choice.field.target {
                Some(_) => Error::invalid(Reason::ObjectOutOfReach { module }).on("target"),
                None => Error::invalid(Reason::ListOutOfReach { name, module }).on("list"),
            });
        }
    }
    Ok(())
}

/// The lists of some settings, as [`lists`] gives them.
pub fn lists_in(settings: &SettingsState) -> Lists {
    by(settings, LISTS, "key", "own_module")
}

/// The ids of the rows of a table, each with the module that this column tells.
pub fn told(settings: &SettingsState, table: &str, column: &str) -> HashMap<String, String> {
    by(settings, table, "id", column)
}

fn by(settings: &SettingsState, table: &str, key: &str, value: &str) -> HashMap<String, String> {
    let rows = settings.get(table).into_iter().flatten();
    let text = |value: &Value| Some(value.as_str()?.to_owned());
    rows.filter_map(|row| Some((text(&row[key])?, text(&row[value])?)))
        .collect()
}

/// The schemas that are in one module of the tenant only.
pub fn schemas_in(settings: &SettingsState) -> HashMap<String, String> {
    let properties = Properties::of(settings);
    let modules = modules(&properties).into_iter();
    modules
        .filter_map(|(schema, modules)| match Vec::from_iter(modules)[..] {
            [module] if module != BASE => Some((schema.to_string(), module.to_owned())),
            _ => None,
        })
        .collect()
}

pub fn fields_in(settings: &SettingsState) -> HashMap<String, String> {
    through(told(settings, FIELDS, "schema_id"), &schemas_in(settings))
}

/// The reference data, by that of the module of its object.
pub fn references_in(settings: &SettingsState) -> HashMap<String, String> {
    let objects = told(settings, own::OBJECTS, "module");
    through(told(settings, REFERENCE, "object_id"), &objects)
}

pub fn values_in(settings: &SettingsState) -> HashMap<String, String> {
    through(told(settings, VALUES, "list"), &lists_in(settings))
}

fn through(
    rows: HashMap<String, String>,
    modules: &HashMap<String, String>,
) -> HashMap<String, String> {
    let rows = rows.into_iter();
    rows.filter_map(|(id, other)| Some((id, modules.get(&other)?.clone())))
        .collect()
}
