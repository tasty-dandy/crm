//! What a program does with the events of « Modules »: the same as on their screen, with the
//! fields in lines ([`field_lines`]). Those of the CRM are only there to be read.

use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, KINDS, Kind as Of, Section, fixed_id};
use crm_kernel::parameters::{Parameter, ParameterChoice, ParameterGroup, ParameterKind};
use crm_kernel::uses::Usage;
use crm_kernel::views::{Column, Kind};
use crm_kernel::{Error, Result, TenantTx, auth};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::agreeing::{CONFIRMED, CONFIRMED_NAMES};
use crate::asked::{self, GENERAL};
use crate::building::{LABELS, labels_told, texts};
use crate::business::{self, BusinessEventInput, EVENTS, EventDeed};
use crate::elements::{fields_of_event, line, section};
use crate::field_building::{KEY, Place, text};
use crate::field_lines::{self, FIELDS};
use crate::list_building::{built, kept_in};
use crate::menus::ModuleAction;
use crate::reach::{BASE, block_of};
use crate::{CREATE_MODULES, Table, keys, modules, table_building};

const ADD_EVENT: &str = "add_event";
const UPDATE: &str = "update";
const ADD_FIELD: &str = "add_field";
const DELETE: &str = "delete";

/// Who can send it, and before the id of each role.
const WHO: &str = "who";
const ROLE: &str = "roles.";
/// Key of the workflow that it is made for.
const WORKFLOW: &str = "workflow";

type Given = Map<String, Value>;

/// Told once something has an event leave.
pub const NOBODY: Names = Names::new(
    "Rien n'écoute encore cet évènement : quand il partira, il ne se passera rien. Un workflow ou un automatisme peut l'écouter.",
    "Nothing listens to this event yet: when it leaves, nothing will happen. A workflow or an automation can listen to it.",
    "Nada escucha todavía este evento: cuando salga, no pasará nada. Un workflow o un automatismo puede escucharlo.",
    "Noch reagiert nichts auf dieses Ereignis: Wenn es ausgelöst wird, geschieht nichts. Ein Workflow oder eine Automatisierung kann darauf reagieren.",
    "Nulla ascolta ancora questo evento: quando partirà, non succederà nulla. Un workflow o un automatismo può ascoltarlo.",
);
const GOES_AWAY: Names = Names::new(
    "Rien ne pourra plus le déclencher. Le journal garde ceux qui sont déjà partis.",
    "Nothing will be able to send it any more. The journal keeps those already sent.",
    "Ya nada podrá activarlo. El diario conserva los que ya se han enviado.",
    "Nichts kann es dann noch auslösen. Das Protokoll behält die bereits ausgelösten.",
    "Nulla potrà più attivarlo. Il registro conserva quelli già partiti.",
);
const AGREED_HELP: Names = Names::new(
    "Seulement si la personne est d'accord pour rendre un champ obligatoire alors que des endroits déclenchent l'évènement sans le remplir : ils ne pourront plus le déclencher tant qu'ils ne le remplissent pas.",
    "Only if the person agrees to make a field required while some places send the event without filling it in: they can no longer send it until they do.",
    "Solo si la persona acepta hacer obligatorio un campo que algunos lugares no rellenan al activar el evento: ya no podrán activarlo hasta que lo rellenen.",
    "Nur wenn die Person damit einverstanden ist, dass ein Feld zum Pflichtfeld wird, das manche Stellen beim Auslösen nicht ausfüllen: Sie können das Ereignis erst wieder auslösen, wenn sie es ausfüllen.",
    "Solo se la persona è d'accordo a rendere obbligatorio un campo che alcuni punti non compilano quando attivano l'evento: non potranno più attivarlo finché non lo compilano.",
);
const FULL_NAME: Names = Names::new(
    "Nom à écouter",
    "Name to listen to",
    "Nombre que escuchar",
    "Name zum Reagieren",
    "Nome da ascoltare",
);
const ABOUT: Names = Names::new("Fiche", "Record", "Ficha", "Datensatz", "Scheda");
const SENT_BY: Names = Names::new(
    "Ce qui le déclenche",
    "What triggers it",
    "Lo que lo activa",
    "Was es auslöst",
    "Che cosa lo attiva",
);
const HEARD_BY: Names = Names::new(
    "Ce qui l'écoute",
    "What listens to it",
    "Lo que lo escucha",
    "Was darauf reagiert",
    "Che cosa lo ascolta",
);
pub const USED_BY: Names = Names::new(
    "Utilisé par",
    "Used by",
    "Usado por",
    "Verwendet von",
    "Usato da",
);
const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const TYPE: Names = Names::new("Type", "Type", "Tipo", "Typ", "Tipo");

const WORKFLOW_HELP: Names = Names::new(
    "Si l'évènement est prévu pour un workflow : sa clé le dit alors. Ne change plus ensuite.",
    "If the event is meant for a workflow: its key then says so. It never changes afterwards.",
    "Si el evento está previsto para un workflow: su clave lo indica. Ya no cambia después.",
    "Wenn das Ereignis für einen Workflow gedacht ist: Sein Schlüssel sagt es dann. Ändert sich danach nicht mehr.",
    "Se l'evento è previsto per un workflow: la sua chiave lo dice. Poi non cambia più.",
);
const WHO_NAMES: Names = Names::new(
    "Qui peut le déclencher",
    "Who can send it",
    "Quién puede activarlo",
    "Wer es auslösen kann",
    "Chi può attivarlo",
);
const WHO_HELP: Names = Names::new(
    "Vaut pour les personnes, l'API et les agents, quel que soit le bouton. Sans rôle coché, tous ceux qui peuvent modifier la fiche. Avec des rôles cochés, eux seuls. Il faut toujours pouvoir voir la fiche. Un administrateur peut toujours. Un automatisme, une date ou un webhook n'a besoin d'aucun rôle.",
    "For people, the API and agents, whatever the button. With no role ticked, everyone who can change the record. With roles ticked, only they can. One must always be able to see the record. An administrator always can. An automation, a date or a webhook needs no role.",
    "Vale para las personas, la API y los agentes, sea cual sea el botón. Sin ningún rol marcado, todos los que pueden modificar la ficha. Con roles marcados, solo ellos. Siempre hay que poder ver la ficha. Un administrador siempre puede. Un automatismo, una fecha o un webhook no necesita ningún rol.",
    "Gilt für Personen, die API und Agenten, unabhängig von der Schaltfläche. Ohne angekreuzte Rolle alle, die den Eintrag ändern dürfen. Mit angekreuzten Rollen nur diese. Man muss den Eintrag immer sehen dürfen. Ein Administrator darf immer. Eine Automatisierung, ein Datum oder ein Webhook braucht keine Rolle.",
    "Vale per le persone, l'API e gli agenti, qualunque sia il pulsante. Senza ruoli selezionati, tutti quelli che possono modificare la scheda. Con ruoli selezionati, solo loro. Bisogna sempre poter vedere la scheda. Un amministratore può sempre. Un automatismo, una data o un webhook non ha bisogno di alcun ruolo.",
);

/// What happens to any record, in the order of [`business::FACTS`].
const FACT_NAMES: [Names; 4] = [
    Names::new(
        "Fiche créée",
        "Record created",
        "Ficha creada",
        "Eintrag erstellt",
        "Scheda creata",
    ),
    Names::new(
        "Fiche modifiée",
        "Record changed",
        "Ficha modificada",
        "Eintrag geändert",
        "Scheda modificata",
    ),
    Names::new(
        "Fiche archivée",
        "Record archived",
        "Ficha archivada",
        "Eintrag archiviert",
        "Scheda archiviata",
    ),
    Names::new(
        "Fiche restaurée",
        "Record restored",
        "Ficha restaurada",
        "Eintrag wiederhergestellt",
        "Scheda ripristinata",
    ),
];

/// Those that the CRM sends by itself.
pub async fn of_program(tx: &mut TenantTx) -> Result<Vec<Element>> {
    let all = business::standard(tx).await?.into_iter();
    let all = all.map(|(name, about)| {
        let labels = match about {
            Some((object, event)) => Labels::in_each(|language| {
                format!("{} · {}", object.get(language), event.get(language))
            }),
            None => {
                let mut facts = business::FACTS.iter().zip(FACT_NAMES);
                let fact = facts.find(|(fact, _)| **fact == name);
                fact.map(|(_, names)| names.into()).unwrap_or_default()
            }
        };
        let object = name.split_once('.').map(|(object, _)| object);
        Element {
            id: fixed_id(Of::Event.told().key, name),
            table: None,
            kind: Of::Event,
            key: Some(name.to_owned()),
            labels,
            module: Some(object.map_or(BASE, block_of).to_owned()),
            supplied: true,
            archived_at: None,
        }
    });
    Ok(all.collect())
}

// ---- Opening one

/// What each of them is, when it is something of « Modules ».
async fn known_as(tx: &mut TenantTx, used_by: Vec<Usage>) -> Result<Vec<(Usage, Option<Element>)>> {
    if used_by.is_empty() {
        return Ok(Vec::new());
    }
    let all = elements::all(tx).await?;
    let mut known = Vec::with_capacity(used_by.len());
    for one in used_by {
        let found = match all.iter().find(|element| element.id == one.id) {
            Some(element) => Some(element.clone()),
            None => elements::inner(tx, one.id).await?,
        };
        known.push((one, found));
    }
    Ok(known)
}

/// The same, each with the name that it has in « Modules »: two dates of the same field are
/// told apart.
pub async fn fully_named(tx: &mut TenantTx, used_by: Vec<Usage>) -> Result<Vec<Usage>> {
    let known = known_as(tx, used_by).await?.into_iter();
    let named = known.map(|(one, found)| Usage {
        labels: found.map_or(one.labels, |element| element.labels),
        ..one
    });
    Ok(named.collect())
}

/// What uses something. Each leads to what it is, when it is something of « Modules ».
pub async fn users(
    tx: &mut TenantTx,
    (key, names): (&str, Names),
    used_by: Vec<Usage>,
) -> Result<Section> {
    let mut lines = Vec::new();
    for (one, found) in known_as(tx, used_by).await? {
        let kind = found.as_ref().map(|element| element.kind.told().key);
        let id = found.as_ref().map(|element| element.id);
        let name = found.map_or(one.labels, |element| element.labels);
        lines.push(line(id, json!({ "name": name, "type": kind })));
    }
    let columns = vec![
        Column::new("name", NAME, Kind::Labels),
        Column::new("type", TYPE, Kind::Choice((&KINDS).into())),
    ];
    Ok(section(key, names, columns, lines).opening())
}

pub async fn detail(tx: &mut TenantTx, element: &Element) -> Result<Detail> {
    let key = element.key.as_deref().unwrap_or_default();
    let mut columns = vec![Column::new("event", FULL_NAME, Kind::Text)];
    if element.table.is_none() {
        let mut all = business::standard(tx).await?.into_iter();
        let about = all.find(|(name, _)| *name == key);
        let about = about.and_then(|(_, about)| about).map(|(object, _)| object);
        columns.push(Column::new("object", ABOUT, Kind::Labels));
        let heard_by = business::listening_to_standard(tx, key).await?;
        // What happens to any record is listened to for one type of them.
        let full = match about {
            Some(_) => key.to_owned(),
            None => format!("{{type}}.{key}"),
        };
        let about = about.map(Labels::from);
        return Ok(Detail {
            columns,
            values: line(None, json!({ "event": full, "object": about })).values,
            sections: vec![users(tx, ("heard_by", HEARD_BY), heard_by).await?],
            rows: Vec::new(),
        });
    }
    let module = element.module.clone().unwrap_or_default();
    let event = business::BusinessEvent {
        id: element.id,
        module,
        key: key.to_owned(),
        labels: element.labels.clone(),
        roles: Vec::new(),
    };
    let (fields, rows) = fields_of_event(tx, &event.target()).await?;
    let sent_by = business::sending(tx, key).await?;
    let heard_by = business::listening_to(tx, key).await?;
    Ok(Detail {
        columns,
        values: line(None, json!({ "event": event.name() })).values,
        sections: vec![
            fields,
            users(tx, ("sent_by", SENT_BY), sent_by).await?,
            users(tx, ("heard_by", HEARD_BY), heard_by).await?,
        ],
        rows,
    })
}

// ---- What can be done

/// That of this place, unless it is one of the CRM.
fn own(site: &Site) -> Option<&Element> {
    match site {
        Site::Element(element) if element.kind == Of::Event && element.table.is_some() => {
            Some(element)
        }
        _ => None,
    }
}

fn deed(key: &str, names: Names, is_allowed: bool, lock: Option<&Error>) -> Deed {
    Deed {
        is_allowed,
        off: lock.map(|lock| Error::conflict(lock.told())),
        ..Deed::new(key, names, None)
    }
}

/// What a module of the tenant has besides its menu in the diagram.
pub async fn of_module(tx: &mut TenantTx) -> Result<Deed> {
    let lock = modules::lock(tx).await?;
    let is_allowed = tx.context().allows(CREATE_MODULES);
    let names = EventDeed::Add.names();
    Ok(deed(ADD_EVENT, names, is_allowed, lock.as_ref()))
}

/// `None` for what is not an event.
pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Option<Vec<Deed>>> {
    let is_event = matches!(site, Site::Element(element) if element.kind == Of::Event);
    let Some(event) = own(site) else {
        return Ok(is_event.then(Vec::new));
    };
    if event.archived_at.is_some() {
        return Ok(Some(Vec::new()));
    }
    let lock = modules::lock(tx).await?;
    let is_allowed = tx.context().allows(CREATE_MODULES);
    let all = [
        (UPDATE, EventDeed::Change.names()),
        (ADD_FIELD, ModuleAction::AddField.names()),
        (DELETE, EventDeed::Delete.names()),
    ];
    let all = all.map(|(key, names)| deed(key, names, is_allowed, lock.as_ref()));
    Ok(Some(all.into()))
}

/// To make a field required all the same.
pub fn agreed() -> Parameter {
    Parameter::new(CONFIRMED, CONFIRMED_NAMES, GENERAL, ParameterKind::YesNo).help(AGREED_HELP)
}

pub async fn form(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    given: &Given,
) -> Result<Option<Form>> {
    let languages = culture::languages(tx).await?;
    let mut start = Given::new();
    let (mut parameters, place, row) = match (key, site, own(site)) {
        (ADD_EVENT, Site::Module { key, .. }, _) => {
            let mut parameters = asked::names(&languages, true);
            parameters.push(asked::key(true));
            parameters.push(workflow_choice(tx, key).await?);
            let own = text(given, "labels.en").map(keys::of_object);
            let made = own.map(|own| business::full_key(key, text(given, WORKFLOW), &own));
            start.insert(KEY.to_owned(), json!(made));
            parameters.extend(who(tx, &[], &mut start).await?);
            (parameters, Place::of_new_event(key), None)
        }
        (UPDATE, _, Some(event)) => {
            let event = business::find(tx, event.id).await?;
            let mut parameters = asked::names(&languages, false);
            parameters.push(asked::key(false));
            start.extend(labels_told(&event.labels));
            start.insert(KEY.to_owned(), json!(event.key));
            parameters.extend(who(tx, &event.roles, &mut start).await?);
            let place = Place::at(tx, known, &event.target(), None).await?;
            (parameters, place, Some((EVENTS, event.id)))
        }
        (DELETE, _, Some(_)) => return Ok(Some(Form::default())),
        _ => return Ok(None),
    };
    let (fields, told) = field_lines::parameter(tx, known, &place, given).await?;
    start.insert(FIELDS.to_owned(), told);
    parameters.push(fields);
    let version = match row {
        Some(row) => {
            parameters.push(agreed());
            Some(table_building::version(tx, row, &place).await?)
        }
        None => None,
    };
    start.retain(|key, _| parameters.iter().any(|one| one.key == *key));
    Ok(Some(Form {
        groups: groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }))
}

/// Which workflow of this module it is for, if it is for one.
async fn workflow_choice(tx: &mut TenantTx, module: &str) -> Result<Parameter> {
    let all = business::workflows_of(tx, module).await?.into_iter();
    let all = all.filter_map(|one| Some(ParameterChoice::new(one.key?, one.labels)));
    let names = Of::Workflow.told().names;
    let asked = Parameter::new(WORKFLOW, names, GENERAL, ParameterKind::Choice);
    Ok(asked.choices(all.collect()).help(WORKFLOW_HELP))
}

/// A role each, without the administrators: they always can. `start`: where what each has is
/// told. `roles`: those that can send it.
async fn who(tx: &mut TenantTx, roles: &[Uuid], start: &mut Given) -> Result<Vec<Parameter>> {
    let all = auth::role_names(tx).await?.into_iter();
    let all = all.filter(|role| !role.is_admin).map(|role| {
        let key = format!("{ROLE}{}", role.id);
        start.insert(key.clone(), json!(roles.contains(&role.id)));
        Parameter::new(key, role.labels(), WHO, ParameterKind::Check)
    });
    Ok(all.collect())
}

fn groups(parameters: &[Parameter]) -> Vec<ParameterGroup> {
    let mut all = asked::groups(parameters);
    if parameters.iter().any(|one| one.group == WHO) {
        let who = ParameterGroup {
            key: WHO,
            names: WHO_NAMES,
            help: Some(WHO_HELP),
        };
        all.push(who);
    }
    all
}

/// Those that are ticked. `now`: what it has. One that is not known here stays until someone
/// unticks it on the screen.
async fn ticked(tx: &mut TenantTx, now: &[Uuid], values: &Given) -> Result<Vec<Uuid>> {
    let known = auth::role_names(tx).await?;
    let known = |id: &Uuid| known.iter().any(|role| role.id == *id);
    let ticked = values.iter().filter(|(_, value)| **value == json!(true));
    let ticked = ticked.filter_map(|(key, _)| key.strip_prefix(ROLE)?.parse().ok());
    let unknown = now.iter().filter(|id| !known(id)).copied();
    let mut all: Vec<Uuid> = ticked.chain(unknown).collect();
    all.sort_unstable();
    all.dedup();
    Ok(all)
}

/// What the screen asks before it deletes one. What refuses it is told now.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    let (DELETE, Some(event)) = (key, own(site)) else {
        return Ok(None);
    };
    modules::enter(tx).await?;
    business::remove(tx, event.id).await?;
    Ok(Some(GOES_AWAY.into()))
}

pub async fn build(
    tx: &mut TenantTx,
    known: &'static [Table],
    site: &Site,
    key: &str,
    values: &Given,
) -> Result<Option<Built>> {
    let lines = field_lines::given_in(values);
    match (key, site, own(site)) {
        (ADD_EVENT, Site::Module { key, .. }, _) => {
            modules::enter(tx).await?;
            let languages = culture::languages(tx).await?;
            let input = BusinessEventInput {
                module: key.clone(),
                workflow: text(values, WORKFLOW).map(str::to_owned),
                key: keys::of_object(text(values, "labels.en").unwrap_or_default()),
                labels: texts(values, LABELS, &languages),
                roles: ticked(tx, &[], values).await?,
            };
            let event = business::make(tx, input).await?;
            let merged = field_lines::merge(tx, known, &event.target(), &lines, false).await?;
            Ok(Some(built(event.id, merged)))
        }
        (UPDATE, _, Some(event)) => {
            modules::enter(tx).await?;
            let event = business::find(tx, event.id).await?;
            let labels = texts(values, LABELS, &Language::ALL);
            let roles = ticked(tx, &event.roles, values).await?;
            let mut wrong = Vec::new();
            if labels != event.labels || roles != event.roles {
                let done = business::change(tx, event.id, labels, Some(roles)).await;
                kept_in(&mut wrong, done.map(drop))?;
            }
            let agreed = values.get(CONFIRMED) == Some(&json!(true));
            let target = event.target();
            let (parts, more) = field_lines::merge(tx, known, &target, &lines, agreed).await?;
            wrong.extend(more);
            Ok(Some(built(event.id, (parts, wrong))))
        }
        (DELETE, _, Some(event)) => {
            modules::enter(tx).await?;
            business::remove(tx, event.id).await?;
            Ok(Some(event.id.into()))
        }
        _ => Ok(None),
    }
}
