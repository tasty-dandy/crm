//! What a program does with the events of « Modules »: the same as on their screen, with the
//! fields in lines ([`field_lines`]). Those of the CRM are only there to be read.

use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::{self, Detail, Element, KINDS, Kind as Of, Section, fixed_id};
use crm_kernel::parameters::{Parameter, ParameterKind};
use crm_kernel::uses::Usage;
use crm_kernel::views::{Column, Kind};
use crm_kernel::{Error, Result, TenantTx};
use serde_json::{Map, Value, json};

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
            let made = text(given, "labels.en").map(keys::of_object);
            start.insert(KEY.to_owned(), json!(made));
            (parameters, Place::of_new_event(key), None)
        }
        (UPDATE, _, Some(event)) => {
            let event = business::find(tx, event.id).await?;
            let mut parameters = asked::names(&languages, false);
            parameters.push(asked::key(false));
            start.extend(labels_told(&event.labels));
            start.insert(KEY.to_owned(), json!(event.key));
            let place = Place::at(tx, known, &event.target(), None).await?;
            (parameters, place, Some((EVENTS, event.id)))
        }
        (DELETE, _, Some(_)) => return Ok(Some(Form::default())),
        _ => return Ok(None),
    };
    let (fields, told) = field_lines::parameter(tx, &place, given).await?;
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
        groups: asked::groups(&parameters),
        parameters,
        start,
        version,
        ..Form::default()
    }))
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
                key: keys::of_object(text(values, "labels.en").unwrap_or_default()),
                labels: texts(values, LABELS, &languages),
            };
            let event = business::make(tx, input).await?;
            let merged = field_lines::merge(tx, known, &event.target(), &lines, false).await?;
            Ok(Some(built(event.id, merged)))
        }
        (UPDATE, _, Some(event)) => {
            modules::enter(tx).await?;
            let event = business::find(tx, event.id).await?;
            let labels = texts(values, LABELS, &Language::ALL);
            let mut wrong = Vec::new();
            if labels != event.labels {
                let done = business::rename(tx, event.id, labels).await;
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
