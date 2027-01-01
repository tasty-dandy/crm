//! What is asked to make a module, or to change one: its grid on the screen, and
//! the parameters of a program that does the same.

use std::collections::HashMap;

use axum::extract::State;
use axum::{Router, routing::get};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::http::{Json, Path};
use crm_kernel::parameters::{Parameter, ParameterGroup, ParameterKind};
use crm_kernel::{Context, Db, Permission, Result};
use serde::Serialize;
use ts_rs::TS;

use crate::menus::{Locks, ModuleAction, Told};
use crate::modules::{self, Needable};
use crate::reach::block_of;

pub fn routes() -> Router<Db> {
    Router::new()
        // Not below the modules: a module can have any key.
        .route("/new-module/form", get(of_new))
        .route("/modules/{module}/form", get(of_known))
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct ModuleForm {
    /// What its values are for.
    action: Told,
    groups: Vec<ParameterGroup>,
    parameters: Vec<Parameter>,
}

const GENERAL: &str = "general";
const NEEDS: &str = "needs";
const TRANSLATIONS: &str = "translations";

async fn of_new(State(db): State<Db>, ctx: Context) -> Result<Json<ModuleForm>> {
    form(&db, &ctx, None).await
}

async fn of_known(
    State(db): State<Db>,
    ctx: Context,
    Path(module): Path<String>,
) -> Result<Json<ModuleForm>> {
    form(&db, &ctx, Some(&module)).await
}

/// `module`: none for a new one.
async fn form(db: &Db, ctx: &Context, module: Option<&str>) -> Result<Json<ModuleForm>> {
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let locks = Locks::of(&mut tx).await?;
    let languages = culture::languages(&mut tx).await?;
    let mut objects: HashMap<&str, Vec<Labels>> = HashMap::new();
    let records = tx.records().await?;
    for record in records.iter() {
        let names = objects.entry(block_of(record.object.name)).or_default();
        names.push(record.table.names.into());
    }
    let mut blocks = db.blocks();
    blocks.retain(|block| objects.contains_key(block.key));
    let needable = modules::needable(&mut tx, &blocks, module).await?;
    let mut parameters = names(&languages, module.is_none());
    parameters.extend(needable.into_iter().map(|one| {
        let objects = objects.remove(one.key.as_str());
        need(one, objects.unwrap_or_default())
    }));
    let action = match module {
        None => ModuleAction::AddModule,
        Some(_) => ModuleAction::Update,
    };
    Ok(Json(ModuleForm {
        action: action.told(locks.modules.as_ref()),
        groups: groups(&parameters),
        parameters,
    }))
}

/// Only those that have something.
fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let all = [
        ParameterGroup {
            key: GENERAL,
            names: Names::new("Général", "General", "General", "Allgemein", "Generale"),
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
    ];
    let used = |group: &ParameterGroup| parameters.iter().any(|one| one.group == group.key);
    all.into_iter().filter(used).collect()
}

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

/// Its name, its key and its description. `languages`: those of the tenant, its own
/// one first. The name in English is always asked for a new one: the key comes from it.
fn names(languages: &[Language], new: bool) -> Vec<Parameter> {
    use ParameterKind::{LongText, Text};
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
    let key = Parameter::new("key", KEY, GENERAL, Text).read_only();
    all.push(if new { key.help(KEY_HELP) } else { key });
    for language in languages {
        let (names, group) = if *language == own {
            (DESCRIPTION.into(), GENERAL)
        } else {
            let names = Labels::in_each(|read| {
                let language = language.names().get(read);
                format!("{} ({language})", DESCRIPTION.get(read))
            });
            (names, TRANSLATIONS)
        };
        let key = format!("descriptions.{}", language.code());
        all.push(Parameter::new(key, names, group, LongText));
    }
    all
}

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

    fn keys(all: &[Parameter]) -> Vec<&str> {
        all.iter().map(|one| one.key.as_str()).collect()
    }

    fn of<'a>(all: &'a [Parameter], key: &str) -> &'a Parameter {
        all.iter().find(|one| one.key == key).unwrap()
    }

    #[test]
    fn a_new_module_asks_for_its_name_in_english() {
        let all = names(&[Language::Fr, Language::En, Language::De], true);
        let expected = [
            "labels.fr",
            "labels.en",
            "labels.de",
            "key",
            "descriptions.fr",
            "descriptions.en",
            "descriptions.de",
        ];
        assert_eq!(keys(&all), expected);
        let english = of(&all, "labels.en");
        assert!(english.required && english.group == GENERAL);
        let german = of(&all, "labels.de");
        assert!(!german.required && german.group == TRANSLATIONS);
        assert_eq!(german.names.get(Language::Fr), Some("Allemand"));
        let help = german.help.as_ref().unwrap();
        let text = "Sans traduction, le nom en français est affiché.";
        assert_eq!(help.get(Language::Fr), Some(text));
        let description = of(&all, "descriptions.de");
        let name = description.names.get(Language::Fr);
        assert_eq!(name, Some("Description (allemand)"));

        // Once made, its key does not change: the name in English is a translation.
        let known = names(&[Language::Fr, Language::En, Language::De], false);
        assert_eq!(keys(&known), expected);
        let english = of(&known, "labels.en");
        assert!(!english.required && english.group == TRANSLATIONS);
        assert!(of(&known, "key").read_only && of(&known, "key").help.is_none());
    }

    #[test]
    fn a_company_in_english_is_asked_once() {
        let all = names(&[Language::En], true);
        assert_eq!(keys(&all), ["labels.en", "key", "descriptions.en"]);
        let name = of(&all, "labels.en");
        assert_eq!(name.names.get(Language::En), Some("Name"));
        assert_eq!(name.names.get(Language::Fr), Some("Nom en anglais"));
        let help = name.help.as_ref().unwrap();
        assert_eq!(help.get(Language::En), None);
        assert_eq!(help.get(Language::Fr), Some("Sert à créer la clé."));
        assert!(!groups(&all).iter().any(|group| group.key == TRANSLATIONS));
    }
}
