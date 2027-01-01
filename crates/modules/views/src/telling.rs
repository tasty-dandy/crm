//! Tells programs what can be done: see [`crate::deeds`].

use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{Asks, Deed, Place};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::{Error, Result, TenantTx};
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::contract::{Action, ActionSummary, FieldType, FilterValue, Parameter, Unavailable};
use crate::requests::Request;
use crate::teller::{Teller, Words};

/// What the screens say above a page that cannot change for now. What is between braces is
/// in the refusal.
fn text_of(reason: &str) -> Option<Names> {
    Some(match reason {
        "records_locked" => Names::new(
            "Saisie en pause",
            "Entry on hold",
            "Introducción de datos en pausa",
            "Eingabe pausiert",
            "Inserimento in pausa",
        ),
        "records_paused" => Names::new(
            "Un changement de réglages est en cours. La saisie revient dans un instant.",
            "The settings are being updated. Entry will be back in a moment.",
            "Se están actualizando los ajustes. La introducción de datos vuelve en un momento.",
            "Die Einstellungen werden gerade aktualisiert. Die Eingabe ist gleich wieder möglich.",
            "Le impostazioni sono in corso di aggiornamento. L'inserimento torna tra un istante.",
        ),
        "settings_locked" => Names::new(
            "Réglages verrouillés",
            "Settings locked",
            "Ajustes bloqueados",
            "Einstellungen gesperrt",
            "Impostazioni bloccate",
        ),
        "copy_behind" => Names::new(
            "Cette copie n'a pas les derniers réglages (version {version}). Reprenez-les d'abord depuis la page de la copie.",
            "This copy does not have the latest settings (version {version}). Take them first, from the page of the copy.",
            "Esta copia no tiene los últimos ajustes (versión {version}). Tómelos primero desde la página de la copia.",
            "Diese Kopie hat nicht die neuesten Einstellungen (Version {version}). Übernehmen Sie sie zuerst auf der Seite der Kopie.",
            "Questa copia non ha le ultime impostazioni (versione {version}). Le prenda prima dalla pagina della copia.",
        ),
        "other_batch_open" => Names::new(
            "Les réglages sont déjà en cours de modification dans « {environment} ». Terminez d'abord là-bas.",
            "The settings are already being changed in “{environment}”. Finish there first.",
            "Los ajustes ya se están modificando en «{environment}». Termine primero allí.",
            "Die Einstellungen werden bereits in „{environment}“ geändert. Schließen Sie es zuerst dort ab.",
            "Le impostazioni sono già in corso di modifica in «{environment}». Finisca prima lì.",
        ),
        "copy_in_progress" => Names::new(
            "Une copie de cet environnement n'est pas terminée. Attendez qu'elle soit prête, ou abandonnez-la.",
            "A copy of this environment is not finished. Wait until it is ready, or give it up.",
            "Una copia de este entorno no está terminada. Espere a que esté lista o abandónela.",
            "Eine Kopie dieser Umgebung ist nicht fertig. Warten Sie, bis sie bereit ist, oder brechen Sie sie ab.",
            "Una copia di questo ambiente non è terminata. Attenda che sia pronta oppure la abbandoni.",
        ),
        "module_circle" => Names::new(
            "Ce module a déjà besoin du vôtre, directement ou par un autre. Deux modules ne peuvent pas avoir besoin l'un de l'autre.",
            "This module already needs yours, directly or through another one. Two modules cannot need each other.",
            "Este módulo ya necesita el suyo, directamente o a través de otro. Dos módulos no pueden necesitarse mutuamente.",
            "Dieses Modul benötigt Ihres bereits, direkt oder über ein anderes. Zwei Module können einander nicht gegenseitig benötigen.",
            "Questo modulo ha già bisogno del suo, direttamente o tramite un altro. Due moduli non possono aver bisogno l'uno dell'altro.",
        ),
        _ => return None,
    })
}

pub fn unavailable(words: &Words, error: &Error) -> Unavailable {
    let reason = error.reason().and_then(|told| told["reason"].as_str());
    let reason = reason.unwrap_or_default();
    // What whoever set it wrote for the people.
    let said = error.reason().and_then(|told| told.get("otherwise"));
    let said = said.and_then(|said| Labels::deserialize(said).ok());
    let text = text_of(reason).map(|names| {
        let text = names.get(words.language).to_owned();
        let told = error.reason().into_iter().flatten();
        told.fold(text, |text, (key, value)| {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            text.replace(&format!("{{{key}}}"), &value)
        })
    });
    Unavailable {
        text: text.or_else(|| said.map(|said| words.text(&said))),
        reason: reason.to_owned(),
    }
}

pub fn summary(words: &Words, deed: &Deed) -> ActionSummary {
    ActionSummary {
        name: deed.key.clone(),
        label: words.text(&deed.names),
        unavailable: deed.off.as_ref().map(|error| unavailable(words, error)),
    }
}

/// Those that the person may do. The others are not there, as if they did not exist.
pub fn summaries(words: &Words, deeds: &[Deed]) -> Vec<ActionSummary> {
    let allowed = deeds.iter().filter(|deed| deed.is_allowed);
    allowed.map(|deed| summary(words, deed)).collect()
}

pub async fn action(
    tx: &mut TenantTx,
    teller: &mut Teller,
    place: &Place,
    deed: &Deed,
    asks: &Asks,
) -> Result<Action> {
    let parameters = parameters(tx, teller, place, &asks.fields, &asks.start).await?;
    Ok(Action {
        summary: summary(&teller.words, deed),
        parameters,
        confirmation: asks
            .confirmation
            .as_ref()
            .map(|labels| teller.words.text(labels)),
        request: Request::new(asks.version.clone()).text(),
    })
}

async fn parameters(
    tx: &mut TenantTx,
    teller: &mut Teller,
    place: &Place,
    fields: &[Field],
    start: &Map<String, Value>,
) -> Result<Vec<Parameter>> {
    let mut told = Vec::new();
    for field in fields {
        let inside = match field.kind {
            Kind::Group => {
                let nothing = Map::new();
                let inside = parameters(tx, teller, place, &field.fields, &nothing);
                Some(Box::pin(inside).await?)
            }
            _ => None,
        };
        told.push(Parameter {
            name: field.key.clone(),
            label: teller.words.text(&field.labels),
            kind: FieldType::of_field(field.kind),
            multiple: field.multiple,
            required: field.required,
            value: start.get(&field.key).cloned().unwrap_or_default(),
            values: values_of(tx, teller, place, field).await?,
            view: (field.object.as_ref()).and_then(|object| teller.view_of(object)),
            fields: inside,
            group: None,
            help: None,
            detail: Vec::new(),
            read_only: false,
            unavailable: None,
        });
    }
    Ok(told)
}

async fn values_of(
    tx: &mut TenantTx,
    teller: &mut Teller,
    place: &Place,
    field: &Field,
) -> Result<Option<Vec<FilterValue>>> {
    Ok(Some(match (field.kind, &field.list) {
        (Kind::Choice, _) => {
            let choices = field.choices.iter().map(|choice| FilterValue {
                key: choice.key.clone(),
                text: teller.words.text(&choice.labels),
                parent: None,
            });
            choices.collect()
        }
        (Kind::List, Some(list)) => teller.active(tx, list).await?,
        (Kind::Member, _) => {
            let seen = tx.owners_seen(place.record.table.read);
            let people: Vec<(Uuid, String)> = sqlx::query_as(
                "SELECT user_id, name FROM kernel.members
                 WHERE active AND ($1::uuid[] IS NULL OR user_id = ANY ($1))
                 ORDER BY lower(name), user_id",
            )
            .bind(seen)
            .fetch_all(tx.conn())
            .await?;
            let people = people.into_iter().map(|(id, name)| FilterValue {
                key: id.to_string(),
                text: name,
                parent: None,
            });
            people.collect()
        }
        _ => return Ok(None),
    }))
}
