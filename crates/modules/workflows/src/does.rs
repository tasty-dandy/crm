//! What can be done about the workflows and the automations of a record, as its page shows
//! it: see [`crm_kernel::deeds`]. Each one names what it is about, and the step where it is
//! shown: once the record is elsewhere, it is refused and told where the record is now.

use std::collections::HashMap;

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::fields::{Choice, Field, Kind};
use crm_kernel::records::{self, Values};
use crm_kernel::{Error, Permission, Reason as Common, Result, TenantTx, views};
use crm_schemas::{new_record, record_values};
use serde_json::{Value, json};
use sqlx::types::Json;
use uuid::Uuid;

use crate::following::{self, Added, Followed, InstanceView, Press, StepView};
use crate::forcing::{self, Force, WayView};
use crate::moving::{self, Move};
use crate::{Reason, automations};

const PRESS: &str = "press";
const FORCE: &str = "force";
const ADD: &str = "add_record";
const CHANGE_VERSION: &str = "change_version";
const RETRY: &str = "retry";
const CALL_AGAIN: &str = "call_again";
const STOP: &str = "stop";

const REASON: &str = "reason";
const TO: &str = "to";

const WHY: Names = Names::new("Raison", "Reason", "Motivo", "Grund", "Motivo");
const ARRIVAL: Names = Names::new(
    "Étape d'arrivée",
    "Step to go to",
    "Etapa de llegada",
    "Zielschritt",
    "Fase di arrivo",
);
const FORCES_SOME: Names = Names::new(
    "Forcer le passage",
    "Force the move",
    "Forzar el paso",
    "Übergang erzwingen",
    "Forza il passaggio",
);
const STOPS_THERE: Names = Names::new(
    "Les cases qui restent ne se feront pas. Ce qui est déjà fait reste fait. Si un service est en train d'être appelé, l'appel peut aboutir quand même.",
    "The boxes that are left will not be done. What is done stays done. If a service is being called, the call may still go through.",
    "Las casillas que quedan no se harán. Lo que ya está hecho se conserva. Si se está llamando a un servicio, la llamada puede llegar a su fin.",
    "Die übrigen Kästchen werden nicht ausgeführt. Was bereits getan ist, bleibt. Wird gerade ein Dienst aufgerufen, kann der Aufruf trotzdem gelingen.",
    "Le caselle rimaste non saranno eseguite. Ciò che è già fatto resta. Se un servizio sta per essere chiamato, la chiamata può comunque riuscire.",
);

/// A record in a workflow, the key of its step, and the rank of a way out of it.
type At<'a> = (Uuid, &'a str, usize);

/// `pattern` with each name in place of `{}`, in order, in every language.
fn with(pattern: Names, names: &[&Labels]) -> Labels {
    Labels::in_each(|language| {
        names
            .iter()
            .fold(pattern.get(language).to_owned(), |text, name| {
                text.replacen("{}", said(name, language), 1)
            })
    })
}

fn said(name: &Labels, language: Language) -> &str {
    let any = || name.iter().next().map(|(_, name)| name);
    name.get(language).or_else(any).unwrap_or_default()
}

fn key_at(does: &str, (instance, step, rank): At<'_>) -> String {
    format!("{does}_{rank}_{step}_{}", instance.simple())
}

fn key_of(does: &str, id: Uuid) -> String {
    format!("{does}_{}", id.simple())
}

/// What a key names, if it is one of ours.
#[derive(Debug, PartialEq)]
struct Named<'a> {
    does: &'static str,
    id: Uuid,
    step: &'a str,
    rank: usize,
}

fn read(key: &str) -> Option<Named<'_>> {
    let (start, id) = key.rsplit_once('_')?;
    let id = id.parse().ok().filter(|_| id.len() == 32)?;
    for does in [CHANGE_VERSION, RETRY, CALL_AGAIN, STOP] {
        if start == does {
            let (step, rank) = ("", 0);
            return Some(Named {
                does,
                id,
                step,
                rank,
            });
        }
    }
    for does in [PRESS, FORCE, ADD] {
        let rest = start.strip_prefix(does).and_then(|at| at.strip_prefix('_'));
        let Some((rank, step)) = rest.and_then(|rest| rest.split_once('_')) else {
            continue;
        };
        let rank = rank.parse().ok()?;
        return Some(Named {
            does,
            id,
            step,
            rank,
        });
    }
    None
}

pub fn press(at: At<'_>, button: &Labels, pause: Option<&Common>) -> Deed {
    Deed::new(key_at(PRESS, at), button.clone(), pause)
}

pub fn add(at: At<'_>, one: &Labels, pause: Option<&Common>) -> Deed {
    let adds = Names::new(
        "Ajouter une fiche « {} »",
        "Add a record “{}”",
        "Añadir una ficha «{}»",
        "Eintrag „{}“ hinzufügen",
        "Aggiungere una scheda «{}»",
    );
    Deed::new(key_at(ADD, at), with(adds, &[one]), pause)
}

/// See [`name_forced`]. `at`: its rank is that of the first case.
pub fn force(at: At<'_>, pause: Option<&Common>) -> Deed {
    Deed::new(key_at(FORCE, at), FORCES_SOME, pause)
}

/// Those that go together are a single deed: where it leads is chosen then.
pub fn name_forced(ways: &mut [WayView]) {
    let mut cases: HashMap<usize, usize> = HashMap::new();
    for way in ways.iter() {
        *cases.entry(way.lead).or_default() += 1;
    }
    for way in ways {
        let name = match &way.button {
            Some(button) => with(
                Names::new(
                    "Forcer « {} »",
                    "Force “{}”",
                    "Forzar «{}»",
                    "„{}“ erzwingen",
                    "Forzare «{}»",
                ),
                &[button],
            ),
            None if cases[&way.lead] > 1 => continue,
            None => with(
                Names::new(
                    "Forcer le passage vers « {} »",
                    "Force the move to “{}”",
                    "Forzar el paso a «{}»",
                    "Wechsel zu „{}“ erzwingen",
                    "Forzare il passaggio a «{}»",
                ),
                &[&way.to],
            ),
        };
        way.action.names = name;
    }
}

pub fn change_version(instance: Uuid, version: i32, pause: Option<&Common>) -> Deed {
    let names = Names::new(
        "Déplacer vers la version {}",
        "Move to version {}",
        "Pasar a la versión {}",
        "In Version {} verschieben",
        "Spostare alla versione {}",
    );
    let version = Labels::in_every_language(&version.to_string());
    Deed::new(
        key_of(CHANGE_VERSION, instance),
        with(names, &[&version]),
        pause,
    )
}

/// `workflow`: its name.
pub fn retry(failure: Uuid, workflow: &Labels, pause: Option<&Common>) -> Deed {
    let names = Names::new(
        "Réessayer « {} »",
        "Try “{}” again",
        "Reintentar «{}»",
        "„{}“ erneut versuchen",
        "Riprova «{}»",
    );
    Deed::new(key_of(RETRY, failure), with(names, &[workflow]), pause)
}

pub fn call_again(call: Uuid, service: &Labels, pause: Option<&Common>) -> Deed {
    let names = Names::new(
        "Rappeler « {} »",
        "Call “{}” again",
        "Volver a llamar a «{}»",
        "„{}“ erneut aufrufen",
        "Richiama «{}»",
    );
    Deed::new(key_of(CALL_AGAIN, call), with(names, &[service]), pause)
}

pub fn stop(run: Uuid, automation: &Labels, pause: Option<&Common>) -> Deed {
    let names = Names::new(
        "Arrêter « {} »",
        "Stop “{}”",
        "Detener «{}»",
        "„{}“ stoppen",
        "Fermare «{}»",
    );
    Deed::new(key_of(STOP, run), with(names, &[automation]), pause)
}

/// Those of the page of a record, in the order that it shows them.
pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let Some(id) = place.open() else {
        return Ok(Vec::new());
    };
    let Followed {
        workflows,
        failures,
        calls,
        ..
    } = following::followed(tx, place.object(), id).await?;
    let failures = failures.into_iter().filter_map(|one| one.retry);
    let calls = calls.into_iter().filter_map(|one| one.again);
    let mut all: Vec<Deed> = failures.chain(calls).collect();
    for one in workflows {
        all.extend(one.change_version);
        all.extend(one.records.into_iter().filter_map(|one| one.add));
        for button in one.buttons {
            let otherwise = button.otherwise;
            let unmet = || Error::conflict(Reason::ConditionUnmet { otherwise });
            let mut deed = button.action;
            if !button.met && deed.off.is_none() {
                deed.off = Some(unmet());
            }
            all.push(deed);
        }
        for way in one.forced {
            if all.iter().all(|deed| deed.key != way.action.key) {
                all.push(way.action);
            }
        }
    }
    if tx.allows(Permission::Admin) {
        let sql = "SELECT id, labels FROM workflows.runs
                   WHERE object = $1 AND record_id = $2 AND ended_at IS NULL ORDER BY id DESC";
        let open: Vec<(Uuid, Json<Labels>)> = sqlx::query_as(sql)
            .bind(place.object())
            .bind(id)
            .fetch_all(tx.conn())
            .await?;
        let pause = place.pause.as_ref();
        all.extend((open.into_iter()).map(|(id, Json(labels))| stop(id, &labels, pause)));
    }
    Ok(all)
}

/// The record that is in a workflow, as its page shows it.
async fn shown(tx: &mut TenantTx, place: &Place, id: Uuid) -> Result<InstanceView> {
    let record = place.open().ok_or(Error::NotFound)?;
    let followed = following::followed(tx, place.object(), record).await?;
    let mut workflows = followed.workflows.into_iter();
    workflows.find(|one| one.id == id).ok_or(Error::NotFound)
}

fn step_of(one: &InstanceView) -> Option<&StepView> {
    one.steps.iter().find(|step| step.key == one.step)
}

pub async fn asks(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Asks>> {
    let Some(named) = read(key) else {
        return Ok(None);
    };
    let why = || Field::new(REASON, WHY, Kind::Text).required();
    Ok(Some(match named.does {
        PRESS => {
            let one = shown(tx, place, named.id).await?;
            let mut buttons = one.buttons.into_iter();
            let button = buttons.find(|one| one.action.key == key);
            let button = button.ok_or(Error::NotFound)?;
            let sure = || match &button.question {
                Some(question) => Labels::in_every_language(question),
                None => with(
                    Names::new(
                        "« {} » fait changer d'étape dans le workflow « {} ».",
                        "“{}” changes the step in the workflow “{}”.",
                        "«{}» cambia de etapa en el workflow «{}».",
                        "„{}“ wechselt den Schritt im Workflow „{}“.",
                        "«{}» cambia fase nel workflow «{}».",
                    ),
                    &[&button.action.names, &one.labels],
                ),
            };
            Asks {
                confirmation: button.confirm.then(sure),
                fields: button.asks,
                start: button.start,
                ..Asks::default()
            }
        }
        FORCE => {
            let one = shown(tx, place, named.id).await?;
            let ways = one.forced.iter().filter(|way| way.action.key == key);
            let choices: Vec<_> = ways
                .map(|way| Choice {
                    key: way.transition.to_string(),
                    labels: way.to.clone(),
                })
                .collect();
            let several = choices.len() > 1;
            let to = several.then(|| Field {
                choices,
                ..Field::new(TO, ARRIVAL, Kind::Choice).required()
            });
            Asks {
                fields: to.into_iter().chain([why()]).collect(),
                ..Asks::default()
            }
        }
        CHANGE_VERSION => {
            let choices = moving::choices(tx, named.id).await?;
            let steps = choices.steps.into_iter().map(|step| Choice {
                key: step.key,
                labels: step.labels,
            });
            let to = Field {
                choices: steps.collect(),
                ..Field::new(TO, ARRIVAL, Kind::Choice).required()
            };
            let start = choices.proposed.map(|step| (TO.to_owned(), json!(step)));
            Asks {
                fields: vec![to, why()],
                start: start.into_iter().collect(),
                ..Asks::default()
            }
        }
        ADD => {
            let object = expected(tx, place, key, named.id).await?;
            let record = views::record(tx, &object).await?;
            new_record(tx, &record).await?
        }
        STOP => Asks {
            confirmation: Some(STOPS_THERE.into()),
            ..Asks::default()
        },
        _ => Asks::default(),
    }))
}

/// The type of the records that one of them adds.
async fn expected(tx: &mut TenantTx, place: &Place, key: &str, id: Uuid) -> Result<String> {
    let one = shown(tx, place, id).await?;
    let mut records = one.records.into_iter();
    let adds = |add: &Option<Deed>| add.as_ref().is_some_and(|deed| deed.key == key);
    let found = records.find(|one| adds(&one.add));
    found.map(|one| one.object).ok_or(Error::NotFound)
}

fn text(values: &Values, key: &str) -> String {
    let value = values.get(key).and_then(Value::as_str);
    value.unwrap_or_default().to_owned()
}

/// Whoever calls this read the record just before, and nobody has it advance since: see
/// [`crm_kernel::Module::hold`].
pub async fn act(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let Some(Named { does, id, rank, .. }) = read(key) else {
        return Ok(None);
    };
    let here = Done::new(place.object(), place.open().ok_or(Error::NotFound)?);
    match does {
        PRESS => {
            let InstanceView {
                step, entered_at, ..
            } = shown(tx, place, id).await?;
            let press = Press {
                step,
                entered_at,
                transition: rank,
                values: values.clone(),
                // Nobody looks at a window: what looks like a record is told afterwards.
                ask: false,
                settled: None,
            };
            following::press(tx, id, press).await?;
        }
        FORCE => {
            let one = shown(tx, place, id).await?;
            let chosen: Option<usize> = text(values, TO).parse().ok();
            let mut ways = one.forced.iter().filter(|way| way.action.key == key);
            let way = ways.find(|way| chosen.is_none_or(|chosen| way.transition == chosen));
            let force = Force {
                transition: way.ok_or(Error::NotFound)?.transition,
                step: one.step,
                entered_at: one.entered_at,
                reason: text(values, REASON),
            };
            forcing::force(tx, id, force).await?;
        }
        CHANGE_VERSION => {
            let version = moving::choices(tx, id).await?.version;
            let one = shown(tx, place, id).await?;
            let asked = Move {
                step: one.step,
                entered_at: one.entered_at,
                version,
                to: text(values, TO),
                reason: text(values, REASON),
            };
            moving::change_version(tx, id, asked).await?;
        }
        ADD => {
            let object = expected(tx, place, key, id).await?;
            let made = records::create(tx, &object, &record_values(values)).await?;
            let added = Added {
                object: object.clone(),
                id: made,
            };
            following::add_record(tx, id, added).await?;
            return Ok(Some(Done::new(object, made)));
        }
        RETRY => following::retry(tx, id).await?,
        CALL_AGAIN => following::call_again(tx, id).await?,
        STOP => {
            tx.context().require(Permission::Admin)?;
            automations::stop(tx, id).await?;
        }
        _ => return Ok(None),
    }
    Ok(Some(here))
}

/// The record left the step where it was: where it is now.
pub async fn gone(tx: &mut TenantTx, place: &Place, key: &str) -> Result<Option<Error>> {
    let Some(named) = read(key).filter(|one| !one.step.is_empty()) else {
        return Ok(None);
    };
    if place.open().is_none() {
        return Ok(None);
    }
    let one = match shown(tx, place, named.id).await {
        Ok(one) => one,
        Err(Error::NotFound) => return Ok(None),
        Err(error) => return Err(error),
    };
    if one.ended_at.is_none() && one.step == named.step {
        return Ok(None);
    }
    let step = step_of(&one).map(|step| step.labels.clone());
    Ok(Some(Error::conflict(Reason::StepChanged { step })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_says_what_it_is_about() {
        let id = Uuid::from_u128(7);
        let key = key_at(PRESS, (id, "to_sign_2", 3));
        let read_back = Named {
            does: PRESS,
            id,
            step: "to_sign_2",
            rank: 3,
        };
        assert_eq!(read(&key), Some(read_back));
        let key = key_of(CALL_AGAIN, id);
        assert_eq!(
            read(&key).map(|one| (one.does, one.id)),
            Some((CALL_AGAIN, id))
        );
        for other in [
            "archive",
            "add_address",
            "press_x",
            "retry_7",
            "press_a_b_7",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
    }

    #[test]
    fn a_name_is_told_in_every_language() {
        let pattern = Names::new("A {} B {}", "{} {}", "{}", "{}", "{}");
        let one = Labels::in_every_language("x");
        let only = [(Language::Fr, "y".to_owned())].into_iter().collect();
        let told = with(pattern, &[&one, &only]);
        assert_eq!(told.get(Language::Fr), Some("A x B y"));
        assert_eq!(told.get(Language::En), Some("x y"));
    }
}
