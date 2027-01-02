//! What can be done with each thing of a module: the menu of the right button in
//! the diagram, and the actions that a program is given. Both read it here, and
//! nothing else tells it: what is added to a menu is in both at once.

use std::collections::{BTreeMap, HashMap, HashSet};

use axum::extract::State;
use axum::{Extension, Router, routing::get};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, settings_lock};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

use crate::reach::{self, BASE, block_of};
use crate::routes::Tables;
use crate::structure::Properties;
use crate::{Field, Reason, WRITE, business, linked, modules, own, store};

pub fn routes() -> Router<Db> {
    Router::new().route("/modules/{module}/actions", get(of_module))
}

/// The screens have something to do for each one: theirs is not complete until they
/// have it for a new one too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModuleAction {
    AddModule,
    UpdateModule,
    Update,
    /// Has the numbers of a field go further. They belong to each environment: it is done in
    /// production too.
    AdvanceCounter,
    SeeRecords,
    AddTable,
    AddLinkedTable,
    AddSpecialization,
    AddDuplicateRule,
    AddList,
    AddField,
    AddValues,
    AddReference,
    AddPage,
    AddWidget,
    AddForm,
    Withdraw,
    PutBack,
    Archive,
    Restore,
    /// What was put aside whole: a module, an object or a linked table.
    BringBack,
    Delete,
    /// The same, for good. Only for people: production loses its records.
    Erase,
}

impl ModuleAction {
    pub const fn names(self) -> Names {
        match self {
            Self::AddModule => Names::new(
                "Nouveau module",
                "New module",
                "Nuevo módulo",
                "Neues Modul",
                "Nuovo modulo",
            ),
            Self::UpdateModule => Names::new(
                "Modifier le module",
                "Change the module",
                "Modificar el módulo",
                "Modul ändern",
                "Modifica il modulo",
            ),
            Self::Update => Names::new("Modifier", "Change", "Modificar", "Ändern", "Modifica"),
            Self::AdvanceCounter => Names::new(
                "Avancer le compteur",
                "Move the counter on",
                "Avanzar el contador",
                "Zähler weiterstellen",
                "Far avanzare il contatore",
            ),
            Self::SeeRecords => Names::new(
                "Voir les fiches",
                "See the records",
                "Ver las fichas",
                "Einträge ansehen",
                "Vedi le schede",
            ),
            Self::AddTable => Names::new(
                "Ajouter une table",
                "Add a table",
                "Añadir una tabla",
                "Tabelle hinzufügen",
                "Aggiungi una tabella",
            ),
            Self::AddLinkedTable => Names::new(
                "Ajouter une table liée",
                "Add a linked table",
                "Añadir una tabla vinculada",
                "Verknüpfte Tabelle hinzufügen",
                "Aggiungi una tabella collegata",
            ),
            Self::AddSpecialization => Names::new(
                "Ajouter une spécialisation",
                "Add a specialization",
                "Añadir una especialización",
                "Spezialisierung hinzufügen",
                "Aggiungi una specializzazione",
            ),
            Self::AddDuplicateRule => Names::new(
                "Nouvelle règle de dédoublonnage",
                "New duplicate rule",
                "Nueva regla de duplicados",
                "Neue Dublettenregel",
                "Nuova regola sui duplicati",
            ),
            Self::AddList => Names::new(
                "Ajouter un référentiel (liste de valeurs)",
                "Add a reference list (list of values)",
                "Añadir un referencial (lista de valores)",
                "Referenzliste hinzufügen (Werteliste)",
                "Aggiungi un elenco di riferimento (elenco di valori)",
            ),
            Self::AddField => Names::new(
                "Ajouter un champ",
                "Add a field",
                "Añadir un campo",
                "Feld hinzufügen",
                "Aggiungi un campo",
            ),
            Self::AddValues => Names::new(
                "Ajouter des valeurs",
                "Add values",
                "Añadir valores",
                "Werte hinzufügen",
                "Aggiungi valori",
            ),
            Self::AddReference => Names::new(
                "Ajouter une donnée de référence",
                "Add reference data",
                "Añadir un dato de referencia",
                "Referenzdatensatz hinzufügen",
                "Aggiungi un dato di riferimento",
            ),
            Self::AddPage => Names::new(
                "Ajouter une page",
                "Add a page",
                "Añadir una página",
                "Seite hinzufügen",
                "Aggiungi una pagina",
            ),
            Self::AddWidget => Names::new(
                "Ajouter un widget",
                "Add a widget",
                "Añadir un widget",
                "Widget hinzufügen",
                "Aggiungi un widget",
            ),
            Self::AddForm => Names::new(
                "Ajouter une forme avec du code",
                "Add a form with code",
                "Añadir una forma con código",
                "Form mit Code hinzufügen",
                "Aggiungi una forma con codice",
            ),
            Self::Withdraw => {
                Names::new("Retirer", "Withdraw", "Retirar", "Zurückziehen", "Ritira")
            }
            Self::PutBack => Names::new(
                "Remettre",
                "Put back",
                "Reponer",
                "Wieder aufnehmen",
                "Reinserisci",
            ),
            Self::Archive => {
                Names::new("Archiver", "Archive", "Archivar", "Archivieren", "Archivia")
            }
            Self::Restore => Names::new(
                "Restaurer",
                "Restore",
                "Restaurar",
                "Wiederherstellen",
                "Ripristina",
            ),
            Self::BringBack => Names::new(
                "Rétablir",
                "Restore",
                "Restablecer",
                "Wiederherstellen",
                "Ripristinare",
            ),
            Self::Erase => Names::new(
                "Supprimer pour de bon",
                "Delete for good",
                "Eliminar definitivamente",
                "Endgültig löschen",
                "Eliminare definitivamente",
            ),
            Self::Delete => Names::new("Supprimer", "Delete", "Eliminar", "Löschen", "Elimina"),
        }
    }

    /// `off`: what would refuse it now.
    pub fn told(self, off: Option<&Error>) -> Told {
        Action::new(self, self.names(), off)
    }
}

pub type Told = Action<ModuleAction>;

/// In the order of the menus.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ModuleActions {
    /// Of the module itself: the background of its diagram.
    pub module: Vec<Told>,
    /// Of the module as a whole: at the bottom of its own grid.
    pub whole: Vec<Told>,
    /// Of each object, linked table and list, by its key in the structure. Those of the
    /// other modules are there too: they are shown next to those of this one.
    pub tables: BTreeMap<String, Vec<Told>>,
    /// Of each field that the tenant added, by its id.
    pub fields: BTreeMap<Uuid, Vec<Told>>,
    /// Of every field that the program supplies.
    pub supplied_field: Vec<Told>,
    /// Of every record that comes with an object of the tenant.
    pub reference: Vec<Told>,
}

/// What would refuse each kind of change, whatever it is about.
pub struct Locks {
    pub modules: Option<Error>,
    /// Also for the lists that the tenant made.
    pub fields: Option<Error>,
    /// For the lists of the program.
    supplied_lists: Option<Error>,
}

impl Locks {
    pub async fn of(tx: &mut TenantTx) -> Result<Self> {
        let modules = modules::lock(tx).await?;
        let lock = settings_lock(tx).await?;
        let any = || lock.any.as_ref().map(again);
        let without = |permission| tx.context().require(permission).err();
        Ok(Self {
            modules,
            fields: without(WRITE).or_else(any),
            supplied_lists: without(Permission::Admin).or_else(any),
        })
    }
}

/// What would refuse a change of something about the records of this module.
pub async fn lock_of(tx: &mut TenantTx, module: &str) -> Result<Option<Error>> {
    let locks = Locks::of(tx).await?;
    Ok(if module == BASE {
        locks.fields
    } else {
        locks.modules
    })
}

/// The same refusal.
fn again(error: &Error) -> Error {
    Error::conflict(error.reason())
}

enum TableKind {
    Object,
    /// Linked to an object, or a relation.
    Part,
    /// What only some records, or some rows of a linked table, have.
    Specialization,
    /// How many fields have it.
    List(usize),
}

/// What decides of the actions on a table.
struct Table {
    kind: TableKind,
    /// The tenant made it.
    own: bool,
    /// It is shown in the module, but belongs to another one.
    elsewhere: bool,
    /// The tenant can add fields to it.
    extended: bool,
    /// Whoever asks can see its records.
    readable: bool,
}

impl Table {
    fn actions(&self, locks: &Locks) -> Vec<Told> {
        use ModuleAction::{
            AddDuplicateRule, AddField, AddLinkedTable, AddReference, AddSpecialization, AddValues,
            Delete, SeeRecords, Update,
        };
        let mut all = Vec::new();
        if matches!(self.kind, TableKind::Object) && self.readable {
            all.push(SeeRecords.told(None));
        }
        if self.elsewhere {
            all.push(Delete.told(Some(&Error::conflict(Reason::OfAnotherModule))));
            return all;
        }
        let supplied = || Error::conflict(Reason::SuppliedByCrm);
        if let TableKind::List(users) = self.kind {
            let (lock, held) = match (self.own, users) {
                (false, _) => (&locks.supplied_lists, Some(supplied())),
                (true, 0) => (&locks.fields, None),
                (true, count) => {
                    let used = Error::conflict(Reason::ListHasFields { count });
                    (&locks.fields, Some(used))
                }
            };
            if self.own {
                all.push(Update.told(lock.as_ref()));
            }
            all.push(AddValues.told(lock.as_ref()));
            all.push(Delete.told(held.as_ref().or(lock.as_ref())));
            return all;
        }
        if self.own {
            all.push(Update.told(locks.modules.as_ref()));
        }
        if self.extended {
            all.push(AddField.told(locks.fields.as_ref()));
            if matches!(self.kind, TableKind::Object) {
                all.push(AddLinkedTable.told(locks.modules.as_ref()));
            }
            if !matches!(self.kind, TableKind::Specialization) {
                all.push(AddSpecialization.told(locks.modules.as_ref()));
            }
            all.push(AddDuplicateRule.told(locks.fields.as_ref()));
        }
        if self.own && matches!(self.kind, TableKind::Object) {
            all.push(AddReference.told(locks.modules.as_ref()));
        }
        let held = (!self.own).then(supplied);
        all.push(Delete.told(held.as_ref().or(locks.modules.as_ref())));
        all
    }
}

/// `own`: the tenant made it, rather than the program.
fn of_background(own: bool, locks: &Locks) -> Vec<Told> {
    use ModuleAction::{AddLinkedTable, AddList, AddTable, UpdateModule};
    let mut all = Vec::new();
    if own {
        all.push(UpdateModule.told(locks.modules.as_ref()));
        all.push(AddTable.told(locks.modules.as_ref()));
    }
    all.push(AddLinkedTable.told(locks.modules.as_ref()));
    all.push(AddList.told(locks.fields.as_ref()));
    all
}

/// `needed`: why the others cannot do without it.
fn of_whole(own: bool, needed: Option<&Error>, locks: &Locks) -> Vec<Told> {
    let supplied = (!own).then(|| Error::conflict(Reason::SuppliedByCrm));
    let off = supplied.as_ref().or(locks.modules.as_ref()).or(needed);
    vec![ModuleAction::Delete.told(off)]
}

/// Those of something that is archived. `within`: its module is archived too.
pub fn of_archive(within: bool, lock: Option<&Error>) -> Vec<Told> {
    let first = within.then(|| Error::conflict(Reason::ModuleArchived));
    vec![
        ModuleAction::BringBack.told(lock.or(first.as_ref())),
        ModuleAction::Erase.told(lock),
    ]
}

/// What decides of the actions on a field that the tenant added.
#[derive(Debug, Default)]
pub struct AddedField {
    /// It is shown in the module, but belongs to another one.
    pub elsewhere: bool,
    /// Some records have a value.
    pub used: bool,
    pub archived: bool,
    /// It has fields of its own.
    pub group: bool,
    /// The CRM gives it a number. Why whoever asks cannot have its counter go further.
    pub counter: Option<Option<Error>>,
}

impl AddedField {
    /// What [`AddedField::counter`] is for this field.
    pub fn counter_of(tx: &TenantTx, field: &Field) -> Option<Option<Error>> {
        field
            .is_numbered()
            .then(|| tx.context().require(WRITE).err())
    }
}

impl AddedField {
    /// `lock`: what would refuse a change of any field.
    pub fn actions(self, lock: Option<&Error>) -> Vec<Told> {
        use ModuleAction::{AddField, AdvanceCounter, Archive, Delete, Restore, Update};
        if self.elsewhere {
            return vec![Delete.told(Some(&Error::conflict(Reason::OfAnotherModule)))];
        }
        let mut all = Vec::new();
        if self.archived {
            all.push(Restore.told(lock));
        } else {
            all.push(Update.told(lock));
            if let Some(off) = &self.counter {
                all.push(AdvanceCounter.told(off.as_ref()));
            }
            all.extend(self.group.then(|| AddField.told(lock)));
            all.extend(self.used.then(|| Archive.told(lock)));
        }
        let held = self.used.then(|| Error::conflict(Reason::FieldHasValues));
        all.push(Delete.told(lock.or(held.as_ref())));
        all
    }
}

/// Where a value of a list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueState {
    Offered,
    /// The only one left of a list that always needs one.
    Last,
    Withdrawn,
    /// With the one that contains it, and it comes back with it.
    WithdrawnAbove,
}

/// `own`: the tenant made its list, rather than the program.
pub fn of_value(own: bool, state: ValueState, locks: &Locks) -> Vec<Told> {
    use ModuleAction::{PutBack, Update, Withdraw};
    let lock = match own {
        true => locks.fields.as_ref(),
        false => locks.supplied_lists.as_ref(),
    };
    let last = Error::conflict(Reason::LastValue);
    match state {
        ValueState::Offered => vec![Update.told(lock), Withdraw.told(lock)],
        ValueState::Last => vec![Update.told(lock), Withdraw.told(lock.or(Some(&last)))],
        ValueState::Withdrawn => vec![PutBack.told(lock)],
        ValueState::WithdrawnAbove => Vec::new(),
    }
}

/// Those of a record that comes with an object of the tenant.
pub fn of_reference(locks: &Locks) -> Vec<Told> {
    let all = [ModuleAction::Update, ModuleAction::Withdraw];
    all.map(|one| one.told(locks.modules.as_ref())).into()
}

/// How many fields have each list, archived ones and those of the groups included.
fn users(properties: &Properties) -> HashMap<&str, usize> {
    let mut users = HashMap::new();
    for list in properties.fields.iter().filter_map(|f| f.list.as_deref()) {
        *users.entry(list).or_default() += 1;
    }
    users
}

async fn of_module(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(module): Path<String>,
) -> Result<Json<ModuleActions>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Ok(Json(all(&mut tx, known, &module).await?))
}

/// What it refuses, rather than what went wrong.
fn refusal(tried: Result<()>) -> Result<Option<Error>> {
    match tried {
        Ok(()) => Ok(None),
        Err(error) if error.reason().is_some() => Ok(Some(error)),
        Err(error) => Err(error),
    }
}

/// The menus of everything that the diagrams of a module show: one of the tenant, or
/// the base one.
pub async fn all(
    tx: &mut TenantTx,
    known: &'static [crate::Table],
    module: &str,
) -> Result<ModuleActions> {
    let own = module != BASE;
    let mut needed = None;
    if own {
        modules::check_exists(tx, module).await?;
        needed = refusal(modules::check_unneeded(tx, module).await)?;
    }
    let ctx = tx.context().clone();
    let locks = Locks::of(tx).await?;
    let properties = store::properties(tx).await?;
    let own_objects: HashSet<String> = (own::find_all(tx).await?.iter())
        .filter_map(own::Object::table)
        .collect();
    let own_parts: HashMap<String, linked::Kind> = (linked::find_all(tx).await?.iter())
        .filter_map(|one| Some((one.table()?, one.kind)))
        .collect();

    let mut tables = BTreeMap::new();
    // Names in the schemas of what the module has itself.
    let mut here = HashSet::new();
    for record in tx.records().await?.iter() {
        let object = record.object;
        let elsewhere = block_of(object.name) != module;
        let of = |kind, own, target: Option<&'static str>| Table {
            kind,
            own,
            elsewhere,
            extended: target.is_some(),
            readable: ctx.allows(record.table.read),
        };
        let target = object.properties.as_ref().map(|p| p.target);
        let table = of(
            TableKind::Object,
            own_objects.contains(object.table),
            target,
        );
        tables.insert(object.table.to_owned(), table.actions(&locks));
        let mut targets = vec![target];
        for part in object.parts {
            let target = part.properties.as_ref().map(|p| p.target);
            let own = own_parts.get(part.table);
            let kind = match own {
                Some(linked::Kind::Specialization) => TableKind::Specialization,
                _ => TableKind::Part,
            };
            let table = of(kind, own.is_some(), target);
            tables.insert(part.table.to_owned(), table.actions(&locks));
            targets.push(target);
        }
        if !elsewhere {
            here.extend(targets.into_iter().flatten());
        }
    }
    let users = users(&properties);
    let lists: Vec<(String, bool)> =
        sqlx::query_as("SELECT key, module IS NULL FROM schemas.lists")
            .fetch_all(tx.conn())
            .await?;
    for (key, own) in lists {
        let table = Table {
            kind: TableKind::List(users.get(key.as_str()).copied().unwrap_or(0)),
            own,
            elsewhere: false,
            extended: false,
            readable: true,
        };
        tables.insert(key, table.actions(&locks));
    }

    let reached = own::tables(tx, known).await?;
    let used = store::used_fields(tx, &reached, None).await?;
    let used: HashSet<Uuid> = used.into_iter().collect();
    // A group of fields can be in several tables: one of this module is enough.
    let mut schemas: HashMap<Uuid, bool> = HashMap::new();
    for root in &properties.schemas {
        // What an event says is not a field of a table.
        if business::is_event(root.target.as_deref()) {
            continue;
        }
        let Some(target) = &root.target else { continue };
        for schema in reach::within(&properties, root.id) {
            *schemas.entry(schema).or_default() |= here.contains(target.as_str());
        }
    }
    let fields = properties.fields.iter().filter_map(|field| {
        let here = schemas.get(&field.schema_id)?;
        let added = AddedField {
            elsewhere: !here,
            used: used.contains(&field.id),
            archived: field.archived_at.is_some(),
            group: field.nested_schema_id.is_some(),
            counter: AddedField::counter_of(tx, field),
        };
        Some((field.id, added.actions(locks.fields.as_ref())))
    });
    Ok(ModuleActions {
        module: of_background(own, &locks),
        whole: of_whole(own, needed.as_ref(), &locks),
        fields: fields.collect(),
        tables,
        reference: of_reference(&locks),
        supplied_field: vec![
            ModuleAction::Delete.told(Some(&Error::conflict(Reason::SuppliedByCrm))),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Locks = Locks {
        modules: None,
        fields: None,
        supplied_lists: None,
    };

    fn locked() -> Locks {
        let lock = || Some(Error::conflict(crm_kernel::Reason::SettingsLocked));
        Locks {
            modules: lock(),
            fields: lock(),
            supplied_lists: lock(),
        }
    }

    fn table(kind: TableKind, own: bool) -> Table {
        Table {
            kind,
            own,
            elsewhere: false,
            extended: true,
            readable: true,
        }
    }

    /// Each action, with the reason when it is not possible.
    fn told(actions: &[Told]) -> Vec<String> {
        let tell = |action: &Told| {
            let key = serde_json::to_value(action.key).unwrap();
            let key = key.as_str().unwrap().to_owned();
            match &action.off {
                Some(off) => format!("{key}: {}", off["reason"].as_str().unwrap()),
                None => key,
            }
        };
        actions.iter().map(tell).collect()
    }

    #[test]
    fn an_object_of_the_tenant_has_its_whole_menu() {
        let object = table(TableKind::Object, true);
        let all = [
            "see_records",
            "update",
            "add_field",
            "add_linked_table",
            "add_specialization",
            "add_duplicate_rule",
            "add_reference",
            "delete",
        ];
        assert_eq!(told(&object.actions(&OPEN)), all);
        let off = [
            "see_records",
            "update: settings_locked",
            "add_field: settings_locked",
            "add_linked_table: settings_locked",
            "add_specialization: settings_locked",
            "add_duplicate_rule: settings_locked",
            "add_reference: settings_locked",
            "delete: settings_locked",
        ];
        assert_eq!(told(&object.actions(&locked())), off);
    }

    #[test]
    fn the_rows_of_a_linked_table_can_be_specialized_too() {
        let all = [
            "update",
            "add_field",
            "add_specialization",
            "add_duplicate_rule",
            "delete",
        ];
        assert_eq!(told(&table(TableKind::Part, true).actions(&OPEN)), all);
        let specialization = table(TableKind::Specialization, true);
        let mut told = told(&specialization.actions(&OPEN)).into_iter();
        assert!(!told.any(|action| action == "add_specialization"));
    }

    #[test]
    fn what_the_program_supplies_stays_even_locked() {
        for locks in [OPEN, locked()] {
            let object = told(&table(TableKind::Object, false).actions(&locks));
            assert_eq!(object.last().unwrap(), "delete: supplied_by_crm");
            let list = told(&table(TableKind::List(0), false).actions(&locks));
            assert_eq!(list.last().unwrap(), "delete: supplied_by_crm");
        }
    }

    #[test]
    fn what_is_elsewhere_is_only_seen() {
        let object = Table {
            elsewhere: true,
            ..table(TableKind::Object, true)
        };
        let all = ["see_records", "delete: of_another_module"];
        assert_eq!(told(&object.actions(&OPEN)), all);
        let hidden = Table {
            readable: false,
            ..object
        };
        let all = ["delete: of_another_module"];
        assert_eq!(told(&hidden.actions(&OPEN)), all);
    }

    #[test]
    fn a_list_stays_while_a_field_has_it() {
        let free = table(TableKind::List(0), true);
        assert_eq!(
            told(&free.actions(&OPEN)),
            ["update", "add_values", "delete"]
        );
        let used = table(TableKind::List(2), true).actions(&OPEN);
        assert_eq!(
            told(&used),
            ["update", "add_values", "delete: list_has_fields"]
        );
        assert_eq!(used[2].off.as_ref().unwrap()["count"], 2);
    }

    #[test]
    fn a_value_is_withdrawn_then_put_back() {
        let told = |state| told(&of_value(true, state, &OPEN));
        assert_eq!(told(ValueState::Offered), ["update", "withdraw"]);
        assert_eq!(told(ValueState::Last), ["update", "withdraw: last_value"]);
        assert_eq!(told(ValueState::Withdrawn), ["put_back"]);
        assert!(told(ValueState::WithdrawnAbove).is_empty());
    }

    #[test]
    fn a_field_with_values_is_archived() {
        let field = AddedField::default();
        assert_eq!(told(&field.actions(None)), ["update", "delete"]);
        let used = AddedField {
            used: true,
            ..AddedField::default()
        };
        let all = ["update", "archive", "delete: field_has_values"];
        assert_eq!(told(&used.actions(None)), all);
        let archived = AddedField {
            archived: true,
            used: true,
            ..AddedField::default()
        };
        let all = ["restore", "delete: field_has_values"];
        assert_eq!(told(&archived.actions(None)), all);
        let group = AddedField {
            group: true,
            ..AddedField::default()
        };
        let all = ["update", "add_field", "delete"];
        assert_eq!(told(&group.actions(None)), all);
        let elsewhere = AddedField {
            elsewhere: true,
            used: true,
            ..AddedField::default()
        };
        assert_eq!(
            told(&elsewhere.actions(None)),
            ["delete: of_another_module"]
        );
    }

    #[test]
    fn a_counter_goes_further_in_production_too() {
        let locked = Error::conflict(crm_kernel::Reason::SettingsLocked);
        let numbered = AddedField {
            used: true,
            counter: Some(None),
            ..AddedField::default()
        };
        let all = [
            "update: settings_locked",
            "advance_counter",
            "archive: settings_locked",
            "delete: settings_locked",
        ];
        assert_eq!(told(&numbered.actions(Some(&locked))), all);
    }

    #[test]
    fn a_module_goes_whole_unless_something_holds_it() {
        let needed = Error::conflict(Reason::ModuleArchived);
        assert_eq!(told(&of_whole(true, None, &OPEN)), ["delete"]);
        assert_eq!(
            told(&of_whole(true, Some(&needed), &OPEN)),
            ["delete: module_archived"]
        );
        assert_eq!(
            told(&of_whole(true, Some(&needed), &locked())),
            ["delete: settings_locked"]
        );
        assert_eq!(
            told(&of_whole(false, None, &locked())),
            ["delete: supplied_by_crm"]
        );
    }

    #[test]
    fn what_is_archived_comes_back_after_its_module() {
        assert_eq!(told(&of_archive(false, None)), ["bring_back", "erase"]);
        let within = ["bring_back: module_archived", "erase"];
        assert_eq!(told(&of_archive(true, None)), within);
        let off = ["bring_back: settings_locked", "erase: settings_locked"];
        assert_eq!(told(&of_archive(true, locked().modules.as_ref())), off);
    }

    #[test]
    fn only_a_module_of_the_tenant_gets_tables() {
        let own = ["update_module", "add_table", "add_linked_table", "add_list"];
        assert_eq!(told(&of_background(true, &OPEN)), own);
        assert_eq!(told(&of_background(false, &OPEN)), own[2..]);
    }
}
