//! Tells programs what can be done: see [`crate::deeds`].

use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::{Asks, Deed, Place};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::{Error, Result, TenantTx};
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::contract::{
    Action, ActionSummary, FieldType, FilterValue, Parameter, Unavailable, Upload,
};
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
        "first_step" => Names::new(
            "Le workflow commence ici : cette étape ne se supprime pas.",
            "The workflow begins here: this step cannot be deleted.",
            "El workflow empieza aquí: esta etapa no se puede eliminar.",
            "Der Workflow beginnt hier: Dieser Schritt lässt sich nicht löschen.",
            "Il workflow comincia qui: questa fase non si può eliminare.",
        ),
        "start_missing" => Names::new(
            "Ajoutez au moins un départ.",
            "Add at least one start.",
            "Añada al menos un inicio.",
            "Fügen Sie mindestens einen Start hinzu.",
            "Aggiunga almeno un avvio.",
        ),
        "workflow_out_of_reach" | "date_out_of_reach" => Names::new(
            "Ce module n'a pas besoin de « {module} ». Ajoutez-le d'abord avec « Modifier le module », dans « A besoin de ».",
            "This module does not need “{module}”. Add it first with “Change the module”, in “Needs”.",
            "Este módulo no necesita «{module}». Añádalo primero con «Modificar el módulo», en «Necesita».",
            "Dieses Modul benötigt „{module}“ nicht. Fügen Sie es zuerst mit „Modul ändern“ unter „Benötigt“ hinzu.",
            "Questo modulo non ha bisogno di «{module}». Lo aggiunga prima con «Modifica il modulo», in «Ha bisogno di».",
        ),
        "box_missing" => Names::new(
            "Il faut au moins une case.",
            "At least one box is needed.",
            "Hace falta al menos una casilla.",
            "Mindestens ein Kästchen ist nötig.",
            "Serve almeno una casella.",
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
        "supplied_by_crm" => Names::new(
            "Fourni par le CRM : il ne se supprime pas.",
            "Supplied by the CRM: it cannot be deleted.",
            "Incluido en el CRM: no se puede eliminar.",
            "Vom CRM vorgegeben: Es lässt sich nicht löschen.",
            "Fornito dal CRM: non si può eliminare.",
        ),
        "field_has_values" => Names::new(
            "Des fiches ont déjà une valeur : ce champ s'archive, il ne se supprime pas.",
            "Some records already have a value: this field is archived, not deleted.",
            "Hay fichas que ya tienen un valor: este campo se archiva, no se elimina.",
            "Einige Einträge haben schon einen Wert: Dieses Feld wird archiviert, nicht gelöscht.",
            "Alcune schede hanno già un valore: questo campo si archivia, non si elimina.",
        ),
        "type_in_use" => Names::new(
            "Des fiches ont déjà une valeur dans ce champ : elle serait perdue avec un autre type. Archivez ce champ et créez-en un autre.",
            "Some records already have a value for this field: another type would lose it. Archive this field and create another one.",
            "Hay fichas que ya tienen un valor en este campo: se perdería con otro tipo. Archive este campo y cree otro.",
            "Einträge haben bereits einen Wert in diesem Feld: Mit einem anderen Typ ginge er verloren. Archivieren Sie dieses Feld und erstellen Sie ein neues.",
            "Alcune schede hanno già un valore in questo campo: con un altro tipo andrebbe perso. Archivi questo campo e ne crei un altro.",
        ),
        "group_stays" => Names::new(
            "Un groupe de champs ne change pas de type, et aucun autre champ ne devient un groupe.",
            "A group of fields keeps its type, and no other field becomes a group.",
            "Un grupo de campos no cambia de tipo, y ningún otro campo se convierte en grupo.",
            "Eine Feldgruppe behält ihren Typ, und kein anderes Feld wird zu einer Gruppe.",
            "Un gruppo di campi non cambia tipo, e nessun altro campo diventa un gruppo.",
        ),
        "last_value" => Names::new(
            "Il faut garder au moins une valeur.",
            "At least one value must remain.",
            "Debe quedar al menos un valor.",
            "Mindestens ein Wert muss bleiben.",
            "Deve restare almeno un valore.",
        ),
        "list_has_fields" => Names::new(
            "La liste reste tant que des champs l'utilisent, même archivés. Champs : {count}.",
            "The list stays as long as fields use it, even archived. Fields: {count}.",
            "La lista se conserva mientras la usen campos, aunque estén archivados. Campos: {count}.",
            "Die Liste bleibt, solange Felder sie verwenden, auch archivierte. Felder: {count}.",
            "L'elenco resta finché dei campi lo usano, anche archiviati. Campi: {count}.",
        ),
        "only_on_screen" => Names::new(
            "Pour l'instant, seule une personne peut le faire, à l'écran.",
            "For now, only a person can do this, on the screen.",
            "Por ahora, solo una persona puede hacerlo, en la pantalla.",
            "Das kann vorerst nur eine Person am Bildschirm tun.",
            "Per ora può farlo solo una persona, sullo schermo.",
        ),
        "object_kept" => Names::new(
            "Il est placé sur une fiche : il garde son objet.",
            "It is placed on a page, so it keeps its object.",
            "Está colocado en una ficha: conserva su objeto.",
            "Es steht auf einer Seite und behält deshalb sein Objekt.",
            "È su una scheda: mantiene il suo oggetto.",
        ),
        "module_needed" => Names::new(
            "Le module « {by} » a besoin de celui-ci.",
            "The module “{by}” needs this one.",
            "El módulo «{by}» necesita este.",
            "Das Modul „{by}“ benötigt dieses.",
            "Il modulo «{by}» ha bisogno di questo.",
        ),
        "module_archived" => Names::new(
            "Son module est archivé : rétablissez-le d'abord.",
            "Its module is archived: restore it first.",
            "Su módulo está archivado: restablézcalo primero.",
            "Das zugehörige Modul ist archiviert: Stellen Sie es zuerst wieder her.",
            "Il suo modulo è archiviato: prima lo ripristini.",
        ),
        "setting_used" => Names::new(
            "Encore utilisé par : {used_by}.",
            "Still used by: {used_by}.",
            "Todavía lo usa: {used_by}.",
            "Wird noch verwendet von: {used_by}.",
            "Ancora usato da: {used_by}.",
        ),
        _ => return None,
    })
}

/// The names of what uses it, whose reason gives them in every language.
fn used_by(words: &Words, all: &[Value]) -> String {
    let labels = all.iter().map(|one| Labels::deserialize(&one["labels"]));
    let names = labels.flatten().map(|labels| words.text(&labels));
    names.collect::<Vec<_>>().join(", ")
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
            let value = match value {
                Value::String(text) => text.clone(),
                Value::Array(all) if key == "used_by" => used_by(words, all),
                Value::Object(_) => Labels::deserialize(value)
                    .map(|labels| words.text(&labels))
                    .unwrap_or_default(),
                value => value.to_string(),
            };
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
    let parameters = parameters(tx, teller, Some(place), &asks.fields, &asks.start).await?;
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

/// `place`: none for what comes with a module.
pub async fn parameters(
    tx: &mut TenantTx,
    teller: &mut Teller,
    place: Option<&Place>,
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
            upload: field.file.map(Upload::from),
            fields: inside,
            group: None,
            help: (field.help.as_ref())
                .and_then(|help| help.get(teller.words.language))
                .map(str::to_owned),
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
    place: Option<&Place>,
    field: &Field,
) -> Result<Option<Vec<FilterValue>>> {
    Ok(Some(match (field.kind, &field.list) {
        (Kind::Choice, _) => {
            let choices = field.choices.iter().map(|choice| FilterValue {
                key: choice.key.clone(),
                text: teller.words.text(&choice.labels),
                parent: None,
                unavailable: None,
            });
            choices.collect()
        }
        (Kind::List, Some(list)) => teller.active(tx, list).await?,
        (Kind::Member, _) => {
            let Some(place) = place else {
                return Ok(None);
            };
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
                unavailable: None,
            });
            people.collect()
        }
        _ => return Ok(None),
    }))
}
