//! What a type of relation asks for: the grid of the screens, and the parameters of a
//! program that does the same.

use crm_kernel::culture::{self, Names};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::{Result, TenantTx};
use crm_schemas::{BASE, block_of};

use crate::model::Type;
use crate::store;

pub const INVERSE: Names = Names::new(
    "Dans l'autre sens",
    "The other way around",
    "En el otro sentido",
    "In der Gegenrichtung",
    "Nell'altro senso",
);
pub const SOURCE: Names = Names::new("Relie", "Relates", "Relaciona", "Verbindet", "Collega");
pub const TARGET: Names = Names::new("À", "To", "Con", "Mit", "A");
pub const TARGETS: Names = Names::new("Combien", "How many", "Cuántas", "Wie viele", "Quante");
pub const SOURCES: Names = Names::new(
    "Combien, dans l'autre sens",
    "How many, the other way around",
    "Cuántas, en el otro sentido",
    "Wie viele, in der Gegenrichtung",
    "Quante, nell'altro senso",
);
pub const MIDDLE: Names = Names::new(
    "Objet au milieu",
    "Object in the middle",
    "Objeto intermedio",
    "Objekt in der Mitte",
    "Oggetto intermedio",
);
pub const GUARD: Names = Names::new(
    "Possible si",
    "Possible if",
    "Posible si",
    "Möglich, wenn",
    "Possibile se",
);
pub const OFFER: Names = Names::new(
    "Proposée si",
    "Offered if",
    "Propuesta si",
    "Angeboten, wenn",
    "Proposta se",
);
pub const SEARCH: Names = Names::new(
    "Fiches proposées",
    "Records offered",
    "Fichas propuestas",
    "Angebotene Einträge",
    "Schede proposte",
);

const MODULE_NAME: Names = Names::new("Module", "Module", "Módulo", "Modul", "Modulo");
const MODULE_HELP: Names = Names::new(
    "Le type de liaison sera rangé dans ce module. Il part et revient avec lui.",
    "The type of relation will be kept in this module. It leaves and comes back with it.",
    "El tipo de relación se guardará en este módulo. Se va y vuelve con él.",
    "Der Beziehungstyp gehört zu diesem Modul. Er geht und kommt mit ihm.",
    "Il tipo di relazione sarà conservato in questo modulo. Va e torna con esso.",
);
const MIDDLE_HELP: Names = Names::new(
    "Facultatif. Un objet qui existe déjà dans un module, pour donner des informations sur la liaison.",
    "Optional. An object that is already in a module, to tell more about the relation.",
    "Opcional. Un objeto que ya existe en un módulo, para dar información sobre la relación.",
    "Optional. Ein Objekt, das es in einem Modul schon gibt, um mehr über die Beziehung zu sagen.",
    "Facoltativo. Un oggetto che esiste già in un modulo, per dare informazioni sulla relazione.",
);
const GUARD_HELP: Names = Names::new(
    "Sur la fiche de départ. Le serveur refuse les autres.",
    "About the record it starts from. The server refuses the others.",
    "Sobre la ficha de origen. El servidor rechaza las demás.",
    "Zum Ausgangseintrag. Der Server lehnt die anderen ab.",
    "Sulla scheda di partenza. Il server rifiuta le altre.",
);
const OFFER_HELP: Names = Names::new(
    "Sur la fiche de départ. Ne change que ce que l'écran propose.",
    "About the record it starts from. It only changes what the screen offers.",
    "Sobre la ficha de origen. Solo cambia lo que propone la pantalla.",
    "Zum Ausgangseintrag. Ändert nur, was der Bildschirm anbietet.",
    "Sulla scheda di partenza. Cambia solo ciò che propone la schermata.",
);
const SEARCH_HELP: Names = Names::new(
    "Sur la fiche d'arrivée. Le serveur refuse les autres.",
    "About the record it leads to. The server refuses the others.",
    "Sobre la ficha de destino. El servidor rechaza las demás.",
    "Zum Zieleintrag. Der Server lehnt die anderen ab.",
    "Sulla scheda di arrivo. Il server rifiuta le altre.",
);
const FIXED: Names = Names::new(
    "Ne change plus : des fiches sont reliées avec, ou l'ont été.",
    "It no longer changes: records are related with it, or were.",
    "Ya no cambia: hay fichas relacionadas con él, o las hubo.",
    "Ändert sich nicht mehr: Einträge sind oder waren damit verbunden.",
    "Non cambia più: ci sono schede collegate con esso, o ce ne sono state.",
);
const ONE: Names = Names::new("Une seule", "Only one", "Una sola", "Nur eine", "Una sola");
const MANY: Names = Names::new("Plusieurs", "Several", "Varias", "Mehrere", "Diverse");

/// Not one of those that every object has.
const CONDITIONS: &str = "guards";

/// What the grid knows already, which the rest depends on.
#[derive(Debug, Default)]
pub struct Chosen {
    pub module: Option<String>,
    pub source: Option<String>,
    pub target: Option<String>,
}

fn counts() -> Vec<ParameterChoice> {
    let all = [("one", ONE), ("many", MANY)].into_iter();
    all.map(|(value, names)| ParameterChoice::new(value.to_owned(), names))
        .collect()
}

/// `current`: the one that changes, and whether it was ever used. None for a new one.
pub async fn parameters(
    tx: &mut TenantTx,
    current: Option<(&Type, bool)>,
    chosen: &Chosen,
) -> Result<Vec<Parameter>> {
    use ParameterKind::Choice;
    let languages = culture::languages(tx).await?;
    let new = current.is_none();
    let fixed = current.is_some_and(|(_, used)| used);
    let (names, translations): (Vec<_>, Vec<_>) = crm_schemas::asked_names(&languages, new)
        .into_iter()
        .partition(|one| one.group == crm_schemas::GENERAL);
    let (inverse, translated): (Vec<_>, Vec<_>) =
        crm_schemas::asked_texts("inverse", INVERSE, &languages)
            .into_iter()
            .partition(|one| one.group == crm_schemas::GENERAL);

    let mut all = Vec::new();
    if new {
        let modules = crm_schemas::every_module(tx).await?.into_iter();
        let modules = modules.filter(|one| one.archived_at.is_none());
        let modules = modules.map(|one| ParameterChoice::new(one.key, one.labels));
        all.push(
            Parameter::new("module", MODULE_NAME, crm_schemas::GENERAL, Choice)
                .required()
                .choices(modules.collect())
                .help(MODULE_HELP),
        );
    }
    let module = current.map_or(chosen.module.as_deref(), |(one, _)| Some(&*one.module));
    let needs = match module {
        Some(module) => crm_schemas::needs_of(tx, module).await?,
        None => Vec::new(),
    };
    let records = tx.records().await?;
    let within = records.iter().filter(|record| {
        let block = block_of(record.object.name);
        module.is_some_and(|module| store::reaches(module, &needs, block))
    });
    let objects: Vec<_> = within
        .map(|record| ParameterChoice::new(record.object.name.to_owned(), record.object.names))
        .collect();
    let own = objects.iter().filter(|one| block_of(&one.value) != BASE);
    let own: Vec<_> = own.cloned().collect();
    let object = |key: &str, names: Names| {
        let one = Parameter::new(key, names, crm_schemas::GENERAL, Choice)
            .required()
            .choices(objects.clone());
        if fixed {
            one.read_only().help(FIXED)
        } else {
            one
        }
    };
    all.extend([object("source", SOURCE), object("target", TARGET)]);
    all.extend(names.into_iter().chain(inverse));
    all.push(
        Parameter::new("targets", TARGETS, crm_schemas::GENERAL, Choice)
            .required()
            .choices(counts()),
    );
    all.push(
        Parameter::new("sources", SOURCES, crm_schemas::GENERAL, Choice)
            .required()
            .choices(counts()),
    );
    let middle = Parameter::new("middle", MIDDLE, crm_schemas::GENERAL, Choice).choices(own);
    all.push(match fixed {
        true => middle.read_only().help(FIXED),
        false => middle.help(MIDDLE_HELP),
    });

    let source = (current.map(|(one, _)| &*one.source)).filter(|_| fixed);
    let source = source.or(chosen.source.as_deref());
    let source = source.or(current.map(|(one, _)| &*one.source));
    let target = (current.map(|(one, _)| &*one.target)).filter(|_| fixed);
    let target = target.or(chosen.target.as_deref());
    let target = target.or(current.map(|(one, _)| &*one.target));
    let guards = crm_guards::all(tx).await?;
    let about = |object: Option<&str>, other: Option<&str>| {
        let mut suited: Vec<_> = (guards.iter())
            .filter(|guard| Some(&*guard.object) == object)
            .filter(|guard| guard.other.is_none() || guard.other.as_deref() == other)
            .map(|guard| ParameterChoice::new(guard.key.clone(), guard.labels.clone()))
            .collect();
        suited.sort_by(|a, b| a.value.cmp(&b.value));
        suited
    };
    for (key, names, help, choices) in [
        ("guard", GUARD, GUARD_HELP, about(source, None)),
        ("offer_guard", OFFER, OFFER_HELP, about(source, None)),
        ("search_guard", SEARCH, SEARCH_HELP, about(target, source)),
    ] {
        all.push(
            Parameter::new(key, names, CONDITIONS, Choice)
                .choices(choices)
                .help(help),
        );
    }
    all.extend(translations.into_iter().chain(translated));
    Ok(all)
}

/// Those of the parameters, in the order shown.
pub fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let mut all = crm_schemas::asked_groups(parameters);
    if parameters.iter().any(|one| one.group == CONDITIONS) {
        let conditions = ParameterGroup {
            key: CONDITIONS,
            names: Names::new(
                "Conditions",
                "Conditions",
                "Condiciones",
                "Bedingungen",
                "Condizioni",
            ),
            help: Some(Names::new(
                "Des guards qui existent déjà.",
                "Guards that are already there.",
                "Guards que ya existen.",
                "Guards, die es schon gibt.",
                "Guard che esistono già.",
            )),
        };
        all.insert(1.min(all.len()), conditions);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_is_only_there_once() {
        let asked = [
            Parameter::new(
                "module",
                MODULE_NAME,
                crm_schemas::GENERAL,
                ParameterKind::Choice,
            ),
            Parameter::new("guard", GUARD, CONDITIONS, ParameterKind::Choice),
        ];
        let keys: Vec<_> = groups(&asked).iter().map(|group| group.key).collect();
        assert_eq!(keys, [crm_schemas::GENERAL, CONDITIONS]);
    }
}
