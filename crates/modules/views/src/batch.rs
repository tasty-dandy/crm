//! Changing what the CRM is built from, by the programs: they see whether it can be changed,
//! and start. They never say that it is over, nor give it up: a person does, on the screen,
//! after they looked at what was done.

use axum::http::HeaderMap;
use crm_kernel::culture::Names;
use crm_kernel::deeds::Deed;
use crm_kernel::structure::Choice;
use crm_kernel::views::{Column, Kind, Line, Page, Table};
use crm_kernel::{
    Batch, CHANGE_SETTINGS, Context, Db, Error, Result, SettingChange, TenantTx, batch, start_batch,
};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::calls::{Chosen, begin};
use crate::contract::{self, Action, ActionSummary, Done, Record, Section};
use crate::modules::{VIEW, map, page_of};
use crate::requests::Request;
use crate::sheet::{Named, Wanted};
use crate::teller::Teller;
use crate::{listing, reason, telling};

const CHANGES: &str = "changes";
const CHANGES_NAMES: Names = Names::new(
    "Changements",
    "Changes",
    "Cambios",
    "Änderungen",
    "Modifiche",
);

/// The same order as [`crm_kernel::SettingAction`].
static ACTIONS: [Choice; 4] = [
    Choice {
        key: "added",
        names: Names::new("Ajouté", "Added", "Añadido", "Hinzugefügt", "Aggiunto"),
    },
    Choice {
        key: "changed",
        names: Names::new("Modifié", "Changed", "Modificado", "Geändert", "Modificato"),
    },
    Choice {
        key: "removed",
        names: Names::new("Retiré", "Removed", "Retirado", "Entfernt", "Rimosso"),
    },
    Choice {
        key: "reordered",
        names: Names::new(
            "Réordonné",
            "Reordered",
            "Reordenado",
            "Neu geordnet",
            "Riordinato",
        ),
    },
];

/// What to do, which depends on where this is.
fn note(batch: Option<&Batch>) -> Names {
    match batch {
        None => Names::new(
            "Ici, c'est la production : rien de tout cela ne s'y modifie. Il faut une connexion à une copie de test. S'il n'y en a pas, une personne doit la créer à l'écran.",
            "This is the production: none of this is changed here. It takes a connection to a test copy. If there is none, a person has to make it on the screen.",
            "Esto es la producción: nada de esto se modifica aquí. Hace falta una conexión a una copia de prueba. Si no hay ninguna, una persona debe crearla en la pantalla.",
            "Dies ist die Produktion: Nichts davon wird hier geändert. Es braucht eine Verbindung zu einer Testkopie. Gibt es keine, muss eine Person sie am Bildschirm anlegen.",
            "Questa è la produzione: niente di tutto ciò si modifica qui. Serve una connessione a una copia di prova. Se non ce n'è, una persona deve crearla sullo schermo.",
        ),
        Some(Batch::Closed(_)) => Names::new(
            "Pour modifier, commencez par l'action « Modifier les réglages ». Les fiches de cette copie attendront jusqu'à ce qu'une personne dise, à l'écran, que c'est fini.",
            "To change anything, start with the action “Change the settings”. The records of this copy then wait until a person says, on the screen, that it is over.",
            "Para modificar, empiece por la acción «Modificar los ajustes». Las fichas de esta copia esperarán hasta que una persona diga, en la pantalla, que ha terminado.",
            "Beginnen Sie mit der Aktion „Einstellungen ändern“. Die Einträge dieser Kopie warten dann, bis eine Person am Bildschirm sagt, dass es fertig ist.",
            "Per modificare, cominci con l'azione «Modificare le impostazioni». Le schede di questa copia attenderanno finché una persona dirà, sullo schermo, che è finito.",
        ),
        Some(Batch::Open(..)) => Names::new(
            "Les réglages peuvent être modifiés. Quand le travail est prêt, dites-le : seule une personne peut le terminer ou l'abandonner, à l'écran.",
            "The settings can be changed. When the work is ready, say so: only a person can end it or give it up, on the screen.",
            "Los ajustes se pueden modificar. Cuando el trabajo esté listo, dígalo: solo una persona puede terminarlo o abandonarlo, en la pantalla.",
            "Die Einstellungen können geändert werden. Sagen Sie es, wenn die Arbeit bereit ist: Nur eine Person kann sie am Bildschirm beenden oder verwerfen.",
            "Le impostazioni possono essere modificate. Quando il lavoro è pronto, lo dica: solo una persona può terminarlo o abbandonarlo, sullo schermo.",
        ),
    }
}

/// « Modifier les réglages », when there is something to start.
fn start_of(batch: Option<Batch>) -> Option<Deed> {
    let Some(Batch::Closed(refused)) = batch else {
        return None;
    };
    let deed = Deed::new(CHANGE_SETTINGS.key, CHANGE_SETTINGS.names, None);
    Some(Deed {
        off: refused,
        ..deed
    })
}

pub fn actions(teller: &Teller, batch: Option<Batch>) -> Vec<ActionSummary> {
    let start = start_of(batch);
    telling::summaries(&teller.words, start.as_slice())
}

pub async fn tell(
    tx: &mut TenantTx,
    teller: &mut Teller,
    batch: Option<&Batch>,
) -> Result<contract::Batch> {
    let note = note(batch).get(teller.words.language).to_owned();
    let (opening, changes) = match batch {
        Some(Batch::Open(opening, changes)) => (Some(opening), &changes[..]),
        _ => (None, &[][..]),
    };
    let page = listing::page(None, None)?;
    Ok(contract::Batch {
        open: opening.is_some(),
        key: opening.map(|opening| opening.id),
        opened_at: opening.map(|opening| opening.opened_at),
        opened_through: opening.and_then(|opening| opening.connection.clone()),
        opened_by: opening.and_then(|opening| opening.author.clone()),
        changes: section(tx, teller, changes, page).await?,
        note,
    })
}

async fn section(
    tx: &mut TenantTx,
    teller: &mut Teller,
    changes: &[SettingChange],
    page: Page,
) -> Result<Section> {
    let named = Named {
        name: CHANGES.to_owned(),
        label: teller.words.text(&CHANGES_NAMES.into()),
    };
    let lines = changes.iter().map(|change| {
        let told = change.told();
        Line {
            id: None,
            values: map(json!({
                "action": change.action, "type": told.names, "name": told.title,
                "old_name": told.old_title, "owner": told.owner, "fields": told.fields,
            })),
        }
    });
    let columns = vec![
        Column::new(
            "action",
            Names::new("Changement", "Change", "Cambio", "Änderung", "Modifica"),
            Kind::Choice(&ACTIONS),
        ),
        Column::new(
            "type",
            Names::new("Type", "Type", "Tipo", "Typ", "Tipo"),
            Kind::Labels,
        ),
        Column::new(
            "name",
            Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
            Kind::Labels,
        ),
        Column::new(
            "old_name",
            Names::new(
                "Ancien nom",
                "Former name",
                "Nombre anterior",
                "Früherer Name",
                "Nome precedente",
            ),
            Kind::Labels,
        ),
        Column::new(
            "owner",
            Names::new("Dans", "In", "En", "In", "In"),
            Kind::Labels,
        ),
        Column::new(
            "fields",
            Names::new(
                "Avant et après",
                "Before and after",
                "Antes y después",
                "Vorher und nachher",
                "Prima e dopo",
            ),
            Kind::Raw,
        ),
    ];
    let table = Table {
        object: None,
        columns,
        lines: page_of(lines.collect(), page),
    };
    named.lines(tx, teller, table, None).await
}

/// The one that is open, by its key. All that changed can be read there, by pages.
pub async fn open(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    id: Uuid,
    wanted: &Wanted,
) -> Result<Record> {
    let Some(Batch::Open(opening, changes)) = batch(db, ctx).await? else {
        return Err(Error::NotFound);
    };
    if opening.id != id {
        return Err(Error::NotFound);
    }
    if let Some(name) = wanted.section.as_deref().filter(|name| *name != CHANGES) {
        return Err(reason::unknown_section(name, &[CHANGES.to_owned()]));
    }
    let (mut tx, _, mut teller) = begin(db, ctx, headers).await?;
    let author = Column::new(
        "opened_by",
        Names::new(
            "Commencé par",
            "Started by",
            "Empezado por",
            "Begonnen von",
            "Iniziato da",
        ),
        Kind::Text,
    );
    let values = map(json!({ "opened_by": opening.author }));
    Ok(Record {
        view: VIEW.to_owned(),
        key: id,
        name: CHANGE_SETTINGS.names.get(teller.words.language).to_owned(),
        version: i32::try_from(changes.len()).unwrap_or(i32::MAX),
        created_at: opening.opened_at,
        updated_at: opening.opened_at,
        archived_at: None,
        fields: teller.values(&mut tx, &[author], &values).await?,
        sections: vec![section(&mut tx, &mut teller, &changes, wanted.page()?).await?],
        actions: Vec::new(),
    })
}

/// The only action there is for now. Asked for once more, it starts nothing again.
fn check(chosen: &Chosen<'_>, batch: Option<&Batch>) -> Result<()> {
    if chosen.key.is_some() || chosen.action != CHANGE_SETTINGS.key {
        let is_there = chosen.key.is_none() && matches!(batch, Some(Batch::Closed(_)));
        let known: Vec<_> = is_there
            .then(|| CHANGE_SETTINGS.key.to_owned())
            .into_iter()
            .collect();
        return Err(reason::unknown_action(chosen.action, &known));
    }
    match batch {
        None => Err(reason::only_in_copy()),
        Some(_) => Ok(()),
    }
}

pub async fn describe_action(
    db: &Db,
    ctx: &Context,
    headers: &HeaderMap,
    chosen: &Chosen<'_>,
) -> Result<Action> {
    let batch = batch(db, ctx).await?;
    check(chosen, batch.as_ref())?;
    let (_, _, teller) = begin(db, ctx, headers).await?;
    let started = Deed::new(CHANGE_SETTINGS.key, CHANGE_SETTINGS.names, None);
    let deed = start_of(batch).unwrap_or(started);
    Ok(Action {
        summary: telling::summary(&teller.words, &deed),
        parameters: Vec::new(),
        confirmation: None,
        request: Request::new(None).text(),
    })
}

pub async fn act(
    db: &Db,
    ctx: &Context,
    chosen: &Chosen<'_>,
    values: &Map<String, Value>,
) -> Result<Done> {
    check(chosen, batch(db, ctx).await?.as_ref())?;
    if let Some(name) = values.keys().next() {
        return Err(reason::unknown_parameter(&[]).on(name.clone()));
    }
    Ok(Done {
        view: Some(VIEW.to_owned()),
        key: start_batch(db, ctx).await?,
        archived_duplicates: Vec::new(),
    })
}
