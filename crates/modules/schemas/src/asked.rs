//! What is asked to make something in « Modules », or to change it: its grid on the
//! screen, and the parameters of a program that does the same.

use std::collections::HashMap;

use axum::extract::State;
use axum::{Extension, Router, routing::get};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::events::Properties;
use crm_kernel::http::{Json, Path};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, conditions};
use serde::Serialize;
use ts_rs::TS;

use crate::linked::Kind;
use crate::linked_routes::OWN_RIGHTS;
use crate::menus::{Locks, ModuleAction, Told};
use crate::modules::{self, Needable};
use crate::reach::block_of;
use crate::routes::Tables;
use crate::{
    field_building, formulas, gathered, linked, lists, number_routes, own, retention, unseen,
};

pub fn routes() -> Router<Db> {
    Router::new()
        // Not below the modules: a module can have any key.
        .route("/new-module/form", get(new_module))
        .route("/modules/{module}/form", get(module))
        .route("/modules/{module}/new-object/form", get(new_object))
        .route("/modules/{module}/objects/{key}/form", get(object))
        .route(
            "/modules/{module}/linked_tables/{object}/{key}/form",
            get(linked_table),
        )
        .route(
            "/tables/{target}/new-linked-table/form",
            get(new_linked_table),
        )
        .route(
            "/tables/{target}/new-specialization/form",
            get(new_specialization),
        )
        .merge(field_building::routes())
        .merge(formulas::routes())
        .merge(number_routes::routes())
        .merge(gathered::routes())
        .route("/new-list/form", get(new_list))
        .route("/lists/{list}/form", get(list))
}

/// What an action needs to know.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ActionForm {
    action: Told,
    groups: Vec<ParameterGroup>,
    parameters: Vec<Parameter>,
}

impl ActionForm {
    fn new(action: Told, parameters: Vec<Parameter>) -> Json<Self> {
        Json(Self::of(action, parameters))
    }

    /// With groups that only its own module knows.
    pub fn with(action: Told, groups: Vec<ParameterGroup>, parameters: Vec<Parameter>) -> Self {
        Self {
            action,
            groups,
            parameters,
        }
    }

    pub fn of(action: Told, parameters: Vec<Parameter>) -> Self {
        Self {
            action,
            groups: groups(&parameters),
            parameters,
        }
    }
}

pub const GENERAL: &str = "general";
/// What only some records have.
const RULES: &str = "conditions";
pub const NEEDS: &str = "needs";
/// Who can see and change what only some records have.
const RIGHTS: &str = "rights";
/// What gives the numbers of a field.
pub const COUNTER: &str = "counter";
/// What can be typed in a field.
pub const ENTRY: &str = "entry";
/// What it asks of the rows of a record.
pub const ROWS: &str = "rules";
/// Who can see what a field has.
pub const PRIVACY: &str = "privacy";
/// Who accepts what changes in a field.
pub const CHANGES: &str = "changes";
const TRANSLATIONS: &str = "translations";

async fn new_module(State(db): State<Db>, ctx: Context) -> Result<Json<ActionForm>> {
    of_module(&db, &ctx, None).await
}

async fn module(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
) -> Result<Json<ActionForm>> {
    of_module(&db, &ctx, Some(&module)).await
}

/// `module`: none for a new one.
async fn of_module(db: &Db, ctx: &Context, module: Option<&str>) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let locks = Locks::of(&mut tx).await?;
    let action = match module {
        None => ModuleAction::AddModule,
        Some(_) => ModuleAction::Update,
    };
    let action = action.told(locks.modules.as_ref());
    Ok(ActionForm::new(action, for_module(&mut tx, module).await?))
}

/// What a module is made with. `module`: none for a new one.
pub async fn for_module(tx: &mut TenantTx, module: Option<&str>) -> Result<Vec<Parameter>> {
    let languages = culture::languages(tx).await?;
    let mut objects: HashMap<&str, Vec<Labels>> = HashMap::new();
    let records = tx.records().await?;
    for record in records.iter() {
        let names = objects.entry(block_of(record.object.name)).or_default();
        names.push(record.table.names.into());
    }
    let mut blocks = tx.blocks();
    blocks.retain(|block| objects.contains_key(block.key));
    let needable = modules::needable(tx, &blocks, module).await?;
    let new = module.is_none();
    let mut parameters = names(&languages, new);
    parameters.push(key(new));
    parameters.extend(descriptions(&languages));
    parameters.extend(needable.into_iter().map(|one| {
        let objects = objects.remove(one.key.as_str());
        need(one, objects.unwrap_or_default())
    }));
    Ok(parameters)
}

async fn new_object(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    modules::check_exists(&mut tx, &module).await?;
    of_object(&mut tx, ModuleAction::AddTable, None).await
}

async fn object(
    State(db): State<Db>,
    ctx: Context,
    Path((module, key)): Path<(String, String)>,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let all = own::find_all(&mut tx).await?;
    let is = |one: &&own::Object| one.module == module && one.key == key;
    let object = all.iter().find(is).ok_or(Error::NotFound)?;
    of_object(&mut tx, ModuleAction::Update, Some(object)).await
}

async fn of_object(
    tx: &mut TenantTx,
    action: ModuleAction,
    object: Option<&own::Object>,
) -> Result<Json<ActionForm>> {
    let locks = Locks::of(tx).await?;
    let languages = culture::languages(tx).await?;
    let parameters = for_object(tx, &languages, object).await?;
    Ok(ActionForm::new(
        action.told(locks.modules.as_ref()),
        parameters,
    ))
}

/// What an object is made with, but its fields. `object`: none for a new one, which has no date
/// to count from yet.
pub async fn for_object(
    tx: &mut TenantTx,
    languages: &[Language],
    object: Option<&own::Object>,
) -> Result<Vec<Parameter>> {
    let new = object.is_none();
    let mut parameters = with_plurals(names(languages, new), languages);
    parameters.push(key(new));
    if let Some(table) = object.and_then(own::Object::table) {
        let dates = retention::choices(tx, &table).await?;
        parameters.extend(retention::parameters(dates));
    }
    Ok(parameters)
}

async fn linked_table(
    State(db): State<Db>,
    ctx: Context,
    Path((module, object, key)): Path<(String, String, String)>,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let all = linked::find_all(&mut tx).await?;
    let is = |one: &linked::Linked| one.module == module && one.object == object && one.key == key;
    let one = all.iter().find(|one| is(one)).ok_or(Error::NotFound)?;
    let unknown = unseen::unknown(&mut tx).await?;
    if one.table().is_some_and(|name| unknown.contains(&name)) {
        return Err(Error::NotFound);
    }
    let guards = match one.kind {
        Kind::Lines => None,
        Kind::Specialization => {
            Some(guards(&mut tx, one.host.as_deref().unwrap_or(&object)).await?)
        }
    };
    of_linked(&mut tx, ModuleAction::Update, None, guards).await
}

/// The guards that a specialization can have: their keys and names.
pub struct Guards {
    pub all: Vec<(String, Labels)>,
    /// They are about the rows of a linked table, not about records.
    rows: bool,
}

/// Those for a specialization of this object, or of the rows of this linked table.
pub async fn guards(tx: &mut TenantTx, target: &str) -> Result<Guards> {
    let records = tx.records().await?;
    let is = |properties: Option<&Properties>| properties.is_some_and(|one| one.target == target);
    let mut all = records.iter();
    let record = all.find(|record| is(record.object.properties.as_ref()));
    let mut parts = records.iter().flat_map(|record| record.object.parts);
    let (about, rows) = match record {
        Some(record) => (record.object.name, false),
        None if parts.any(|part| is(part.properties.as_ref())) => (target, true),
        None => return Err(Error::NotFound),
    };
    let all = conditions::about(tx, about).await?;
    Ok(Guards { all, rows })
}

async fn new_linked_table(
    db: State<Db>,
    known: Tables,
    ctx: Context,
    object: Path<String>,
) -> Result<Json<ActionForm>> {
    new_linked(db, known, ctx, object, Kind::Lines).await
}

async fn new_specialization(
    db: State<Db>,
    known: Tables,
    ctx: Context,
    object: Path<String>,
) -> Result<Json<ActionForm>> {
    new_linked(db, known, ctx, object, Kind::Specialization).await
}

/// `object`: its name in the schemas, or that of the linked table whose rows a specialization
/// is about.
async fn new_linked(
    State(db): State<Db>,
    Extension(known): Tables,
    ctx: Context,
    Path(object): Path<String>,
    kind: Kind,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let all = own::tables(&mut tx, known).await?;
    let found = all.iter().find(|one| one.target == object);
    let found = found.ok_or(Error::NotFound)?;
    if found.owner.is_some()
        && (kind == Kind::Lines || linked::is_specialization(&mut tx, &object).await?)
    {
        return Err(Error::NotFound);
    }
    let homes = homes(&mut tx, &object).await?;
    let (action, guards) = match kind {
        Kind::Lines => (ModuleAction::AddLinkedTable, None),
        Kind::Specialization => {
            let guards = guards(&mut tx, &object).await?;
            (ModuleAction::AddSpecialization, Some(guards))
        }
    };
    of_linked(&mut tx, action, homes, guards).await
}

/// The modules where a table linked to this object can be, when there is a choice: never in
/// another module of the tenant than that of the object.
pub async fn homes(tx: &mut TenantTx, object: &str) -> Result<Option<Vec<(String, Labels)>>> {
    Ok(match own::module_of(object) {
        Some(_) => None,
        None => Some(modules::needing(tx, block_of(object)).await?),
    })
}

/// What a linked table is made with, but its fields. `homes`: the modules where it can be,
/// when there is a choice. `guards`: those that it can have, for a specialization.
pub fn for_linked(
    languages: &[Language],
    new: bool,
    homes: Option<Vec<(String, Labels)>>,
    guards: Option<Guards>,
) -> Vec<Parameter> {
    let mut parameters = names(languages, new);
    parameters.push(key(new));
    if let Some(guards) = guards {
        parameters.extend([guard(guards), own_rights()]);
    }
    parameters.extend(homes.map(home));
    parameters
}

async fn of_linked(
    tx: &mut TenantTx,
    action: ModuleAction,
    homes: Option<Vec<(String, Labels)>>,
    guards: Option<Guards>,
) -> Result<Json<ActionForm>> {
    let locks = Locks::of(tx).await?;
    let languages = culture::languages(tx).await?;
    let new = action != ModuleAction::Update;
    Ok(ActionForm::new(
        action.told(locks.modules.as_ref()),
        for_linked(&languages, new, homes, guards),
    ))
}

async fn new_list(State(db): State<Db>, ctx: Context) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    of_list(&mut tx, ModuleAction::AddList).await
}

/// Only for those that the tenant made: the others keep their names.
async fn list(
    State(db): State<Db>,
    ctx: Context,
    Path(list): Path<String>,
) -> Result<Json<ActionForm>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    if !lists::is_own(&mut tx, &list).await? {
        return Err(Error::NotFound);
    }
    of_list(&mut tx, ModuleAction::Update).await
}

/// What a list is made with, but its values.
pub fn for_list(languages: &[Language], new: bool) -> Vec<Parameter> {
    of_list_named(names(languages, new), new)
}

async fn of_list(tx: &mut TenantTx, action: ModuleAction) -> Result<Json<ActionForm>> {
    let locks = Locks::of(tx).await?;
    let languages = culture::languages(tx).await?;
    let new = action != ModuleAction::Update;
    let parameters = for_list(&languages, new);
    Ok(ActionForm::new(
        action.told(locks.fields.as_ref()),
        parameters,
    ))
}

/// Only those that have something.
pub fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let all = [
        ParameterGroup {
            key: GENERAL,
            names: Names::new("Général", "General", "General", "Allgemein", "Generale"),
            help: None,
        },
        ParameterGroup {
            key: RULES,
            names: Names::new("Règles", "Rules", "Reglas", "Regeln", "Regole"),
            help: None,
        },
        ParameterGroup {
            key: RIGHTS,
            names: Names::new("Droits", "Rights", "Derechos", "Rechte", "Diritti"),
            help: None,
        },
        ParameterGroup {
            key: NEEDS,
            names: Names::new(
                "A besoin de",
                "Needs",
                "Necesita",
                "Benötigt",
                "Ha bisogno di",
            ),
            help: Some(Names::new(
                "Vous ne pourrez utiliser que les objets, les listes et les formes des modules cochés.",
                "You will only be able to use the objects, the lists and the forms of the ticked modules.",
                "Solo podrá usar los objetos, las listas y las formas de los módulos marcados.",
                "Sie können nur die Objekte, Listen und Formen der angekreuzten Module verwenden.",
                "Potrà usare solo gli oggetti, le liste e le forme dei moduli selezionati.",
            )),
        },
        ParameterGroup {
            key: retention::RETENTION,
            names: retention::GROUP,
            help: Some(retention::HELP),
        },
        ParameterGroup {
            key: TRANSLATIONS,
            names: Names::new(
                "Traductions",
                "Translations",
                "Traducciones",
                "Übersetzungen",
                "Traduzioni",
            ),
            help: None,
        },
        ParameterGroup {
            key: COUNTER,
            names: Names::new(
                "Son compteur",
                "Its counter",
                "Su contador",
                "Sein Zähler",
                "Il suo contatore",
            ),
            help: None,
        },
        ParameterGroup {
            key: ENTRY,
            names: Names::new("Saisie", "Entry", "Entrada", "Eingabe", "Inserimento"),
            help: None,
        },
        ParameterGroup {
            key: ROWS,
            names: Names::new("Règles", "Rules", "Reglas", "Regeln", "Regole"),
            help: None,
        },
        ParameterGroup {
            key: PRIVACY,
            names: Names::new(
                "Confidentialité",
                "Privacy",
                "Confidencialidad",
                "Vertraulichkeit",
                "Riservatezza",
            ),
            help: None,
        },
        ParameterGroup {
            key: CHANGES,
            names: Names::new(
                "Changements",
                "Changes",
                "Cambios",
                "Änderungen",
                "Modifiche",
            ),
            help: None,
        },
    ];
    let used = |group: &ParameterGroup| parameters.iter().any(|one| one.group == group.key);
    all.into_iter().filter(used).collect()
}

const TREE: Names = Names::new(
    "Hiérarchie",
    "Hierarchy",
    "Jerarquía",
    "Hierarchie",
    "Gerarchia",
);
const TREE_HELP: Names = Names::new(
    "Une valeur peut faire partie d'une autre.",
    "A value can be part of another.",
    "Un valor puede formar parte de otro.",
    "Ein Wert kann zu einem anderen gehören.",
    "Un valore può far parte di un altro.",
);
const LIST_EXAMPLE: Names = Names::new(
    "Exemple : Origines du contact",
    "Example: Contact sources",
    "Ejemplo: Orígenes del contacto",
    "Beispiel: Herkunft des Kontakts",
    "Esempio: Origini del contatto",
);
const LIST_RENAMED: Names = Names::new(
    "Les fiches ne changent pas.",
    "The records do not change.",
    "Las fichas no cambian.",
    "Die Einträge ändern sich nicht.",
    "Le schede non cambiano.",
);
const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const ENGLISH_NAME: Names = Names::new(
    "Nom en anglais",
    "Name in English",
    "Nombre en inglés",
    "Name auf Englisch",
    "Nome in inglese",
);
const ENGLISH_HELP: Names = Names::new(
    "Sert à créer la clé.",
    "Used to make the key.",
    "Sirve para crear la clave.",
    "Daraus wird der Schlüssel gebildet.",
    "Serve a creare la chiave.",
);
const PLURAL: Names = Names::new(
    "Au pluriel",
    "Plural",
    "En plural",
    "Im Plural",
    "Al plurale",
);
const KEY: Names = Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave");
const KEY_HELP: Names = Names::new(
    "Créée à partir du nom en anglais. Elle ne changera plus.",
    "Made from the English name. It will never change.",
    "Creada a partir del nombre en inglés. Ya no cambiará.",
    "Aus dem englischen Namen gebildet. Er ändert sich nicht mehr.",
    "Creata dal nome in inglese. Non cambierà più.",
);
const DESCRIPTION: Names = Names::new(
    "Description",
    "Description",
    "Descripción",
    "Beschreibung",
    "Descrizione",
);

/// Its name in each language. `languages`: those of the tenant, its own one first.
/// The name in English is always asked for a new one: the key comes from it.
pub fn names(languages: &[Language], new: bool) -> Vec<Parameter> {
    use ParameterKind::Text;
    let Some((&own, others)) = languages.split_first() else {
        return Vec::new();
    };
    let label = |language: Language| format!("labels.{}", language.code());
    let mut all = Vec::new();
    let name = Parameter::new(label(own), NAME, GENERAL, Text).required();
    if new && own == Language::En {
        // Told to whoever reads the screens in another language.
        let names = Labels::in_each(|read| match read {
            Language::En => NAME.get(read).to_owned(),
            _ => ENGLISH_NAME.get(read).to_owned(),
        });
        let help = Labels::from(ENGLISH_HELP);
        let help = help.iter().filter(|(read, _)| *read != Language::En);
        let help: Labels = help.map(|(read, text)| (read, text.to_owned())).collect();
        all.push(Parameter { names, ..name }.help(help));
    } else {
        all.push(name);
        if new {
            let english = Parameter::new(label(Language::En), ENGLISH_NAME, GENERAL, Text);
            all.push(english.required().help(ENGLISH_HELP));
        }
    }
    let translated: Vec<_> = others
        .iter()
        .copied()
        .filter(|language| !(new && *language == Language::En))
        .collect();
    for (index, language) in translated.iter().enumerate() {
        let names = Labels::in_each(|read| capital(language.names().get(read)));
        let one = Parameter::new(label(*language), names, TRANSLATIONS, Text);
        // Once is enough.
        all.push(match index + 1 == translated.len() {
            true => one.help(Labels::in_each(|read| untranslated(own, read))),
            false => one,
        });
    }
    all
}

/// Another text that it has in each language, such as its name the other way around.
pub fn texts(key: &str, names: impl Into<Labels>, languages: &[Language]) -> Vec<Parameter> {
    let names = names.into();
    let text = |(index, language): (usize, &Language)| {
        let key = format!("{key}.{}", language.code());
        if index == 0 {
            return Parameter::new(key, names.clone(), GENERAL, ParameterKind::Text).required();
        }
        let names = Labels::in_each(|read| {
            let language = capital(language.names().get(read));
            format!(
                "{language}, {}",
                uncapital(names.get(read).unwrap_or_default())
            )
        });
        Parameter::new(key, names, TRANSLATIONS, ParameterKind::Text)
    };
    languages.iter().enumerate().map(text).collect()
}

/// Those of several of them, each in the group of the name that it goes with.
fn with_plurals(names: Vec<Parameter>, languages: &[Language]) -> Vec<Parameter> {
    let plural = |index: usize, language: Language| {
        let key = format!("plurals.{}", language.code());
        if index == 0 {
            return Parameter::new(key, PLURAL, GENERAL, ParameterKind::Text).required();
        }
        let names = Labels::in_each(|read| {
            let language = capital(language.names().get(read));
            format!("{language}, {}", uncapital(PLURAL.get(read)))
        });
        Parameter::new(key, names, TRANSLATIONS, ParameterKind::Text)
    };
    let mut plurals = (languages.iter().enumerate()).map(|(index, one)| plural(index, *one));
    let mut names = names.into_iter();
    let first = names.next().into_iter().chain(plurals.next());
    first.chain(names).chain(plurals).collect()
}

pub fn key(new: bool) -> Parameter {
    let key = Parameter::new("key", KEY, GENERAL, ParameterKind::Text).read_only();
    if new { key.help(KEY_HELP) } else { key }
}

fn descriptions(languages: &[Language]) -> Vec<Parameter> {
    let describe = |(index, language): (usize, &Language)| {
        let (names, group) = if index == 0 {
            (DESCRIPTION.into(), GENERAL)
        } else {
            let names = Labels::in_each(|read| {
                let language = language.names().get(read);
                format!("{} ({language})", DESCRIPTION.get(read))
            });
            (names, TRANSLATIONS)
        };
        let key = format!("descriptions.{}", language.code());
        Parameter::new(key, names, group, ParameterKind::LongText)
    };
    languages.iter().enumerate().map(describe).collect()
}

/// What a list asks for, with these names. Whether it is a tree never changes.
fn of_list_named(names: Vec<Parameter>, new: bool) -> Vec<Parameter> {
    let help = if new { LIST_EXAMPLE } else { LIST_RENAMED };
    let mut all = names.into_iter();
    let first = all.next().map(|name| {
        // What makes the key is told first, where it has to be.
        let told = name.help.clone().unwrap_or_default();
        name.help(Labels::in_each(|read| {
            told.get(read).unwrap_or(help.get(read)).to_owned()
        }))
    });
    let tree = Parameter::new("tree", TREE, GENERAL, ParameterKind::YesNo);
    let tree = new.then(|| tree.help(TREE_HELP));
    let rest = all.chain([key(new)]).chain(tree);
    first.into_iter().chain(rest).collect()
}

/// The module that will have a linked table.
fn home(homes: Vec<(String, Labels)>) -> Parameter {
    let names = Names::new("Module", "Module", "Módulo", "Modul", "Modulo");
    let choices = homes.into_iter();
    let choices = choices.map(|(value, names)| ParameterChoice::new(value, names));
    Parameter::new("module", names, GENERAL, ParameterKind::Choice)
        .required()
        .choices(choices.collect())
        .help(Names::new(
            "La table sera rangée dans ce module, et ira en production avec lui.",
            "The table will be kept in this module, and go to production with it.",
            "La tabla se guardará en este módulo e irá a producción con él.",
            "Die Tabelle gehört dann zu diesem Modul und geht mit ihm in die Produktion.",
            "La tabella starà in questo modulo e andrà in produzione con esso.",
        ))
}

/// What tells which records have a specialization.
fn guard(Guards { all, rows }: Guards) -> Parameter {
    let names = Names::new("Guard", "Guard", "Guard", "Guard", "Guard");
    let choices = all.into_iter();
    let choices = choices.map(|(value, names)| ParameterChoice::new(value, names));
    Parameter::new("guard", names, RULES, ParameterKind::Choice)
        .choices(choices.collect())
        .help(if rows { ROWS_GUARD_HELP } else { GUARD_HELP })
}

/// Whether it follows the rights of the record.
fn own_rights() -> Parameter {
    let names = Names::new(
        "Droits séparés de la fiche",
        "Rights separate from the record",
        "Derechos separados de la ficha",
        "Vom Eintrag getrennte Rechte",
        "Diritti separati dalla scheda",
    );
    Parameter::new(OWN_RIGHTS, names, RIGHTS, ParameterKind::YesNo).help(Names::new(
        "Non d’office : elle suit alors les droits de la fiche. Au départ, rien ne change : les rôles qui voient ou modifient la fiche gardent ces droits ici. Vous les retirez ensuite dans « Rôles ».",
        "No by default: it then follows the rights of the record. At first nothing changes: the roles that see or change the record keep these rights here. You then remove them in “Roles”.",
        "No por defecto: sigue entonces los derechos de la ficha. Al principio nada cambia: los roles que ven o modifican la ficha conservan aquí esos derechos. Después los retira en «Roles».",
        "Standardmäßig nein: Sie folgt dann den Rechten des Eintrags. Zunächst ändert sich nichts: Rollen, die den Eintrag sehen oder ändern, behalten diese Rechte hier. Sie entziehen sie danach unter „Rollen“.",
        "No per impostazione predefinita: segue allora i diritti della scheda. All’inizio non cambia nulla: i ruoli che vedono o modificano la scheda conservano qui questi diritti. Poi li si toglie in «Ruoli».",
    ))
}

const GUARD_HELP: Names = Names::new(
    "Seules les fiches qui le respectent ont cette spécialisation. Sans guard, toutes l’ont.",
    "Only the records that meet it have this specialization. Without a guard, all have it.",
    "Solo las fichas que lo cumplen tienen esta especialización. Sin guard, la tienen todas.",
    "Nur die Einträge, die ihn erfüllen, haben diese Spezialisierung. Ohne Guard haben sie alle.",
    "Solo le schede che lo rispettano hanno questa specializzazione. Senza guard, l’hanno tutte.",
);
const ROWS_GUARD_HELP: Names = Names::new(
    "Seules les lignes qui le respectent ont cette spécialisation. Sans guard, toutes l’ont.",
    "Only the rows that meet it have this specialization. Without a guard, all have it.",
    "Solo las líneas que lo cumplen tienen esta especialización. Sin guard, la tienen todas.",
    "Nur die Zeilen, die ihn erfüllen, haben diese Spezialisierung. Ohne Guard haben sie alle.",
    "Solo le righe che lo rispettano hanno questa specializzazione. Senza guard, l’hanno tutte.",
);

/// What is shown without a translation, as read in this language.
fn untranslated(own: Language, read: Language) -> String {
    let name = own.names().get(read);
    match read {
        Language::Fr => format!("Sans traduction, le nom en {name} est affiché."),
        Language::En => format!("Without a translation, the {name} name is shown."),
        Language::Es => format!("Sin traducción, se muestra el nombre en {name}."),
        Language::De => format!("Ohne Übersetzung wird der Name auf {name} angezeigt."),
        Language::It => format!("Senza traduzione viene mostrato il nome in {name}."),
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// A name after a comma.
fn uncapital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_lowercase);
    first.chain(letters).collect()
}

/// A module that can be needed, with its objects.
fn need(one: Needable, objects: Vec<Labels>) -> Parameter {
    let objects = match objects.is_empty() {
        true => vec![
            Names::new(
                "Aucun objet",
                "No object",
                "Ningún objeto",
                "Kein Objekt",
                "Nessun oggetto",
            )
            .into(),
        ],
        false => objects,
    };
    let key = format!("needs.{}", one.key);
    Parameter::new(key, one.names, NEEDS, ParameterKind::Check)
        .detail(objects)
        .off(one.off.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREE: [Language; 3] = [Language::Fr, Language::En, Language::De];

    fn keys(all: &[Parameter]) -> Vec<&str> {
        all.iter().map(|one| one.key.as_str()).collect()
    }

    fn of<'a>(all: &'a [Parameter], key: &str) -> &'a Parameter {
        all.iter().find(|one| one.key == key).unwrap()
    }

    #[test]
    fn a_new_module_asks_for_its_name_in_english() {
        let all = names(&THREE, true);
        let expected = ["labels.fr", "labels.en", "labels.de"];
        assert_eq!(keys(&all), expected);
        let english = of(&all, "labels.en");
        assert!(english.required && english.group == GENERAL);
        let german = of(&all, "labels.de");
        assert!(!german.required && german.group == TRANSLATIONS);
        assert_eq!(german.names.get(Language::Fr), Some("Allemand"));
        let help = german.help.as_ref().unwrap();
        let text = "Sans traduction, le nom en français est affiché.";
        assert_eq!(help.get(Language::Fr), Some(text));
        assert!(key(true).read_only && key(true).help.is_some());
        let descriptions = descriptions(&THREE);
        let description = of(&descriptions, "descriptions.de");
        let name = description.names.get(Language::Fr);
        assert_eq!(name, Some("Description (allemand)"));

        // Once made, its key does not change: the name in English is a translation.
        let known = names(&THREE, false);
        assert_eq!(keys(&known), expected);
        let english = of(&known, "labels.en");
        assert!(!english.required && english.group == TRANSLATIONS);
        assert!(key(false).read_only && key(false).help.is_none());
    }

    #[test]
    fn a_company_in_english_is_asked_once() {
        let all = names(&[Language::En], true);
        assert_eq!(keys(&all), ["labels.en"]);
        let name = of(&all, "labels.en");
        assert_eq!(name.names.get(Language::En), Some("Name"));
        assert_eq!(name.names.get(Language::Fr), Some("Nom en anglais"));
        let help = name.help.as_ref().unwrap();
        assert_eq!(help.get(Language::En), None);
        assert_eq!(help.get(Language::Fr), Some("Sert à créer la clé."));
        assert!(!groups(&all).iter().any(|group| group.key == TRANSLATIONS));
    }

    #[test]
    fn only_a_new_list_says_whether_it_is_a_tree() {
        let new = of_list_named(names(&THREE, true), true);
        let expected = ["labels.fr", "labels.en", "labels.de", "key", "tree"];
        assert_eq!(keys(&new), expected);
        assert!(of(&new, "labels.fr").help.is_some());
        let known = of_list_named(names(&THREE, false), false);
        assert_eq!(keys(&known), ["labels.fr", "labels.en", "labels.de", "key"]);
    }

    #[test]
    fn each_name_has_its_plural() {
        let all = with_plurals(names(&THREE, true), &THREE);
        let expected = [
            "labels.fr",
            "plurals.fr",
            "labels.en",
            "labels.de",
            "plurals.en",
            "plurals.de",
        ];
        assert_eq!(keys(&all), expected);
        assert!(of(&all, "plurals.fr").required && !of(&all, "plurals.de").required);
        let german = &of(&all, "plurals.de").names;
        assert_eq!(german.get(Language::Fr), Some("Allemand, au pluriel"));
        assert_eq!(german.get(Language::De), Some("Deutsch, im Plural"));
    }
}
