//! What a program does with a whole module: taking it away, and having back what is archived,
//! be it a module, an object or a linked table. Nothing here deletes for good: that is for a
//! person, on the screen.

use crm_kernel::building::{Built, Form, Site};
use crm_kernel::culture::{Labels, Names};
use crm_kernel::deeds::Deed;
use crm_kernel::elements::Kind;
use crm_kernel::{Error, HeldRows, Result, SettingsState, TenantTx, settings_now};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::agreeing::{check_confirmed, confirmed, naming, together};
use crate::building::{DELETE, LATER, deed_of, going};
use crate::linked::LINKED;
use crate::menus::{self, ModuleAction};
use crate::modules::{self, MODULES};
use crate::own::OBJECTS;
use crate::wholes::{self, Root};
use crate::wholes_routes::{self, Restoration};

const BRING_BACK: &str = "bring_back";

/// Something of the tenant that can be archived whole.
struct Found {
    id: Uuid,
    root: Root,
    archived: bool,
}

async fn found(tx: &mut TenantTx, site: &Site) -> Result<Option<Found>> {
    Ok(match site {
        Site::Modules => None,
        Site::Module { id, .. } => {
            let all = modules::every(tx).await?;
            let module = all.into_iter().find(|one| one.id == *id);
            module.map(|module| Found {
                id: *id,
                root: root_of(MODULES, *id),
                archived: module.archived_at.is_some(),
            })
        }
        Site::Element(element) => {
            let table = match element.kind {
                Kind::Object => OBJECTS,
                Kind::LinkedTable => LINKED,
                _ => return Ok(None),
            };
            (!element.supplied).then(|| Found {
                id: element.id,
                root: root_of(table, element.id),
                archived: element.archived_at.is_some(),
            })
        }
    })
}

fn root_of(table: &'static str, id: Uuid) -> Root {
    let id = id.to_string();
    Root { table, id }
}

/// Of what is archived. None for what is only in something archived.
pub async fn deeds(tx: &mut TenantTx, site: &Site) -> Result<Vec<Deed>> {
    let Some(found) = found(tx, site).await?.filter(|found| found.archived) else {
        return Ok(Vec::new());
    };
    let state = settings_now(tx).await?;
    let row = wholes::row(&state, &found.root);
    let Some(row) = row.filter(|row| wholes::is_archived(row)) else {
        return Ok(Vec::new());
    };
    let within = found.root.table != MODULES && wholes_routes::is_within_archived(&state, row);
    let lock = modules::lock(tx).await?;
    let all = menus::of_archive(within, lock.as_ref()).into_iter();
    // Production would lose its records: no program is ever told that it can be done.
    let all = all.filter(|told| told.key != ModuleAction::Erase);
    Ok(all.map(deed_of).collect())
}

pub async fn form(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Form>> {
    let consequences = match (key, site) {
        (DELETE, Site::Module { .. }) => vec![LATER.into()],
        (BRING_BACK, _) => {
            let Some(found) = found(tx, site).await? else {
                return Ok(None);
            };
            let state = settings_now(tx).await?;
            too(&state, &found.root)?.into_iter().collect()
        }
        _ => return Ok(None),
    };
    Ok(Some(Form {
        parameters: confirmed(&consequences).into_iter().collect(),
        ..Form::default()
    }))
}

/// That what it needs comes back with it, if something does.
fn too(state: &SettingsState, root: &Root) -> Result<Option<Labels>> {
    let restoration = wholes_routes::restoration_of(state, root.clone())?;
    if restoration.with.is_empty() {
        return Ok(None);
    }
    Ok(Some(naming(NEEDS_TOO, &restoration.with)))
}

/// Tried in this transaction, which whoever calls undoes: what refuses it is told now.
pub async fn confirmation(tx: &mut TenantTx, site: &Site, key: &str) -> Result<Option<Labels>> {
    match (key, site) {
        (DELETE, Site::Module { .. }) => {
            let Some(found) = found(tx, site).await? else {
                return Ok(None);
            };
            modules::enter(tx).await?;
            let changes = wholes_routes::delete(tx, |_| Ok(found.root)).await?;
            Ok(Some(Labels::in_each(|language| going(&changes, language))))
        }
        (BRING_BACK, _) => {
            let Some(found) = found(tx, site).await? else {
                return Ok(None);
            };
            modules::enter(tx).await?;
            let back = wholes_routes::bring_back(tx, |_| Ok(found.root)).await?;
            let mut all = Vec::new();
            if !back.with.is_empty() {
                all.push(naming(NEEDS_TOO, &back.with));
            }
            all.push(naming(COMES_BACK, &back.names));
            all.extend(returning(&back));
            Ok(Some(together(&all)))
        }
        _ => Ok(None),
    }
}

pub async fn build(
    tx: &mut TenantTx,
    site: &Site,
    key: &str,
    values: &Map<String, Value>,
) -> Result<Option<Built>> {
    let is_whole = matches!((key, site), (DELETE, Site::Module { .. }) | (BRING_BACK, _));
    if !is_whole {
        return Ok(None);
    }
    let Some(Found { id, root, archived }) = found(tx, site).await? else {
        return Ok(None);
    };
    modules::enter(tx).await?;
    if key == BRING_BACK {
        let state = settings_now(tx).await?;
        let consequences: Vec<_> = too(&state, &root)?.into_iter().collect();
        if let Some(wrong) = check_confirmed(&consequences, values) {
            return Ok(Some(wrong));
        }
        let back = wholes_routes::bring_back(tx, |_| Ok(root)).await?;
        return Ok(Some(done(id, returning(&back))));
    }
    if archived {
        // That would be for good.
        return Err(Error::NotFound);
    }
    if let Some(wrong) = check_confirmed(&[LATER.into()], values) {
        return Ok(Some(wrong));
    }
    wholes_routes::delete(tx, |_| Ok(root)).await?;
    Ok(Some(done(id, Some(LATER.into()))))
}

fn done(id: Uuid, note: Option<Labels>) -> Built {
    Built::Done {
        id,
        parts: None,
        note,
    }
}

/// What production will have again, if it kept something.
fn returning(back: &Restoration) -> Option<Labels> {
    let counted = |held: &HeldRows| {
        let all = held.labels.iter();
        all.map(|(language, name)| (language, format!("{name} ({})", held.count)))
            .collect::<Labels>()
    };
    let held: Vec<_> = back.held.iter().map(counted).collect();
    (!held.is_empty()).then(|| naming(PRODUCTION, &held))
}

/// The same as on the screen: see `web/src/i18n/fr/removal.ts`.
const COMES_BACK: Names = Names::new(
    "Dans cet environnement, voici ce qui revient, sans aucune fiche : {names}.",
    "This comes back in this environment, without any record: {names}.",
    "Esto vuelve a este entorno, sin ninguna ficha: {names}.",
    "Das kommt in diese Umgebung zurück, ohne Einträge: {names}.",
    "Ecco che cosa torna in questo ambiente, senza alcuna scheda: {names}.",
);
const NEEDS_TOO: Names = Names::new(
    "Il a besoin de ce qui suit, archivé aussi : {names}. Tout sera rétabli ensemble.",
    "It needs the following, archived too: {names}. All of it will be restored together.",
    "Necesita lo siguiente, también archivado: {names}. Todo se restablecerá a la vez.",
    "Es benötigt Folgendes, ebenfalls archiviert: {names}. Alles wird zusammen wiederhergestellt.",
    "Ha bisogno di quanto segue, anch'esso archiviato: {names}. Tutto sarà ripristinato insieme.",
);
const PRODUCTION: Names = Names::new(
    "Ce que la production retrouvera quand une personne l'appliquera : {names}.",
    "What production will get back when a person applies this: {names}.",
    "Lo que la producción recuperará cuando una persona lo aplique: {names}.",
    "Was die Produktion zurückerhält, wenn eine Person das übernimmt: {names}.",
    "Che cosa ritroverà la produzione quando una persona lo applicherà: {names}.",
);
