//! A file of contours, from when it is sent to when its zones are saved. Until then it is a
//! draft: nothing relies on it, and the zones of the set stay as they are.

use std::collections::{HashMap, HashSet};

use axum::body::Body;
use axum::extract::State;
use axum::http::StatusCode;
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, auth, events, text, uses};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::types::Json as Kept;
use tokio::sync::Semaphore;
use ts_rs::TS;
use uuid::Uuid;

use super::computing::{self, Progress};
use super::contours::{self, Found, converted, told};
use super::maps::{self, Drawn, Painted, Sight};
use super::model::{
    Candidate, Column, ColumnInput, Problem, Role, Sorted, columns, free_key, proposed, sorted,
    with_role,
};
use super::sets::{self, Set};
use crate::{Reason, objects};

/// Files that are read at the same time: each one can take a lot of memory.
static READERS: Semaphore = Semaphore::const_new(1);

const MAX_BYTES: usize = 200 << 20;
/// Contours saved in one go.
const TOGETHER: usize = 500;
/// Zones with a problem, and pairs of them, that are shown.
const SHOWN: usize = 200;
const MAX_NOTE: usize = 1_000;

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum ZoneFileAction {
    Change,
    Save,
    Discard,
}

impl ZoneFileAction {
    const fn names(self) -> Names {
        match self {
            Self::Change => Names::new("Modifier", "Change", "Modificar", "Ändern", "Modifica"),
            Self::Save => Names::new(
                "Enregistrer les zones",
                "Save the zones",
                "Guardar las zonas",
                "Zonen speichern",
                "Salva le zone",
            ),
            Self::Discard => Names::new(
                "Abandonner ce fichier",
                "Discard this file",
                "Descartar este archivo",
                "Diese Datei verwerfen",
                "Scarta questo file",
            ),
        }
    }
}

#[derive(sqlx::FromRow)]
pub struct File {
    id: Uuid,
    set_id: Option<Uuid>,
    state: String,
    file_name: String,
    found: Kept<Vec<Found>>,
    features: i32,
    name: String,
    source: Option<String>,
    notice: Option<String>,
    columns: Kept<Vec<Column>>,
    smallest_wins: bool,
    winners: Kept<Vec<(i32, i32)>>,
}

const FILE: &str = "SELECT id, set_id, state, file_name, found, features, name, source, notice,
                           columns, smallest_wins, winners
                    FROM territories.zone_files";

impl File {
    async fn read(tx: &mut TenantTx, id: Uuid, lock: bool) -> Result<Self> {
        let query = match lock {
            true => format!("{FILE} WHERE id = $1 AND state <> 'gone' FOR UPDATE"),
            false => format!("{FILE} WHERE id = $1 AND state <> 'gone'"),
        };
        let found: Option<Self> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .bind(id)
            .fetch_optional(tx.conn())
            .await?;
        found.ok_or(Error::NotFound)
    }

    /// One that is still a draft, for whoever changes it.
    async fn draft(tx: &mut TenantTx, id: Uuid) -> Result<Self> {
        let file = Self::read(tx, id, true).await?;
        match file.state.as_str() {
            "draft" => Ok(file),
            _ => Err(Error::conflict(Reason::ZoneFileChanged)),
        }
    }

    fn identifier(&self) -> Option<&Column> {
        with_role(&self.columns, Role::Identifier)
    }

    /// The property that says what a zone is called.
    fn label(&self) -> Option<&str> {
        let label = with_role(&self.columns, Role::Title).or_else(|| self.identifier());
        label.map(|one| one.source.as_str())
    }

    async fn set(&self, tx: &mut TenantTx) -> Result<Option<Set>> {
        match self.set_id {
            Some(id) => Ok(Some(Set::read(tx, id).await?)),
            None => Ok(None),
        }
    }
}

/// A file that waits to be saved.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ZoneDraft {
    id: Uuid,
    /// The set that it gives other zones to, or none for a new one.
    set_id: Option<Uuid>,
    name: String,
    file_name: String,
}

pub async fn drafts(tx: &mut TenantTx) -> Result<Vec<ZoneDraft>> {
    let drafts = sqlx::query_as(
        "SELECT id, set_id, name, file_name FROM territories.zone_files
         WHERE state = 'draft' ORDER BY sent_at DESC",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(drafts)
}

#[derive(Deserialize)]
pub(super) struct Sending {
    /// Of the file.
    name: String,
    /// The one whose zones it replaces.
    set: Option<Uuid>,
}

async fn bytes(body: Body) -> Result<Vec<u8>> {
    let mut parts = body.into_data_stream();
    let mut bytes = Vec::new();
    while let Some(part) = parts.next().await {
        let part = part.map_err(|error| Error::BadRequest {
            status: StatusCode::BAD_REQUEST,
            detail: error.to_string(),
        })?;
        if bytes.len() + part.len() > MAX_BYTES {
            let megabytes = MAX_BYTES >> 20;
            return Err(Error::invalid(Reason::FileTooBig { megabytes }).on("file"));
        }
        bytes.extend_from_slice(&part);
    }
    Ok(bytes)
}

type Read = (Vec<Found>, Vec<(Map<String, Value>, contours::Kept)>);

fn read(bytes: &[u8]) -> Result<Read> {
    let file = contours::read(bytes)?;
    let features = file.features.into_iter();
    let kept = features.map(|one| (one.properties, contours::Kept::of(&one.contour)));
    Ok((file.found, kept.collect()))
}

fn code_of(properties: &Map<String, Value>, identifier: &Column) -> Option<String> {
    told(properties.get(&identifier.source)?)
}

/// Those that were chosen about the file before, for the zones that are still there.
async fn same_winners(
    tx: &mut TenantTx,
    set: &Set,
    codes: &HashMap<String, i32>,
) -> Result<Vec<(i32, i32)>> {
    let pairs: Vec<(String, String)> = sqlx::query_as(
        "SELECT w.code, l.code
         FROM territories.zone_files f
              CROSS JOIN LATERAL jsonb_array_elements(f.winners) pair
              JOIN territories.zones w ON w.set_id = f.set_id AND w.number = (pair ->> 0)::int
              JOIN territories.zones l ON l.set_id = f.set_id AND l.number = (pair ->> 1)::int
         WHERE f.set_id = $1 AND f.state = 'current'",
    )
    .bind(set.id)
    .fetch_all(tx.conn())
    .await?;
    let pairs = pairs
        .iter()
        .filter_map(|(wins, loses)| Some((*codes.get(wins)?, *codes.get(loses)?)));
    Ok(pairs.collect())
}

/// Receives a file, and proposes what to do with it. Any other draft of the same set goes.
pub(super) async fn receive(
    State(db): State<Db>,
    ctx: Context,
    Query(sending): Query<Sending>,
    body: Body,
) -> Result<(StatusCode, Json<FileView>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    if let Some(id) = sending.set {
        Set::read(&mut tx, id).await?;
    }
    drop(tx);
    let file_name = text::required("name", sending.name)?;
    // First: who sends slowly keeps nobody waiting.
    let bytes = bytes(body).await?;
    let left = auth::space_left(&db, &ctx).await?;
    if left.is_some_and(|left| i64::try_from(bytes.len()).is_ok_and(|size| size > left)) {
        return Err(Error::conflict(Reason::NoSpaceForZones).on("file"));
    }
    let turn = READERS.acquire().await.map_err(|_| Error::Unavailable)?;
    let read = tokio::task::spawn_blocking(move || read(&bytes)).await;
    drop(turn);
    let (found, features) = read.map_err(|error| Error::Internal(error.to_string()))??;

    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let set = match sending.set {
        Some(id) => Some(Set::read(&mut tx, id).await?),
        None => None,
    };
    let before = set.as_ref().map_or(&[][..], |set| &set.columns);
    let columns = proposed(&found, features.len(), before);
    let mut winners = Vec::new();
    if let (Some(set), Some(identifier)) = (&set, with_role(&columns, Role::Identifier)) {
        let codes = features
            .iter()
            .zip(1..)
            .filter_map(|((properties, _), number)| {
                Some((code_of(properties, identifier)?, number))
            });
        winners = same_winners(&mut tx, set, &codes.collect()).await?;
    }
    let plain = file_name
        .rsplit_once('.')
        .map_or(&*file_name, |(name, _)| name);
    let id = Uuid::now_v7();
    sqlx::query(
        "UPDATE territories.zone_files SET state = 'gone' WHERE state = 'draft' AND set_id = $1",
    )
    .bind(sending.set)
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "INSERT INTO territories.zone_files
             (id, set_id, state, file_name, found, features, name, source, notice, columns,
              winners, smallest_wins)
         VALUES ($1, $2, 'draft', $3, $4, $5, $6, $7, $8, $9, $10,
                 COALESCE((SELECT smallest_wins FROM territories.zone_files
                           WHERE set_id = $2 AND state = 'current'), false))",
    )
    .bind(id)
    .bind(sending.set)
    .bind(&file_name)
    .bind(Kept(&found))
    .bind(i32::try_from(features.len()).unwrap_or(i32::MAX))
    .bind(set.as_ref().map_or(plain, |set| &set.name))
    .bind(set.as_ref().and_then(|set| set.source.as_deref()))
    .bind(set.as_ref().and_then(|set| set.notice.as_deref()))
    .bind(Kept(&columns))
    .bind(Kept(&winners))
    .execute(tx.conn())
    .await?;
    for (rank, part) in features.chunks(TOGETHER).enumerate() {
        computing::add(&mut tx, id, rank * TOGETHER + 1, part).await?;
    }
    let view = view(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view)))
}

/// A contour that does not become a zone, and why.
#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneAside")]
struct Aside {
    number: i32,
    label: String,
    problem: Problem,
    /// West, south, east, north.
    around: Option<[f64; 4]>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneOverlap")]
struct OverlapView {
    first: i32,
    second: i32,
    labels: [String; 2],
    /// Of the first one: west, south, east, north.
    around: Option<[f64; 4]>,
    /// How many of the smallest cells both have.
    #[ts(type = "number")]
    cells: i64,
    /// Number of the one that someone chose.
    wins: Option<i32>,
}

/// What saving the file does to the zones that the set has.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export, rename = "ZoneChanges")]
struct Changes {
    added: usize,
    changed: usize,
    gone: usize,
    /// Some of those that go.
    gone_labels: Vec<String>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "ZoneFile")]
pub(super) struct FileView {
    id: Uuid,
    set_id: Option<Uuid>,
    file_name: String,
    found: Vec<Found>,
    /// How many contours it has.
    contours: i32,
    name: String,
    source: Option<String>,
    notice: Option<String>,
    columns: Vec<Column>,
    smallest_wins: bool,
    /// How far its cells are. `None` once they are there, with what follows.
    computing: Option<Progress>,
    ready: usize,
    problems: HashMap<Problem, usize>,
    /// The first ones.
    aside: Vec<Aside>,
    overlaps: Vec<OverlapView>,
    /// Pairs of zones with the same cells, shown or not.
    overlapping: usize,
    changes: Option<Changes>,
    /// West, south, east, north.
    around: Option<[f64; 4]>,
    change: Action<ZoneFileAction>,
    save: Action<ZoneFileAction>,
    discard: Action<ZoneFileAction>,
}

/// What is known of each contour.
struct Known {
    candidates: Vec<Candidate>,
    marks: HashMap<i32, String>,
    sorted: Sorted,
}

async fn known(tx: &mut TenantTx, file: &File) -> Result<Option<(computing::Computation, Known)>> {
    let Some(now) = computing::of(tx, file.id).await?.filter(|one| one.done) else {
        return Ok(None);
    };
    let identifier = file.identifier().map(|one| one.source.as_str());
    let rows: Vec<(i32, Option<Value>, bool, i64, String)> = sqlx::query_as(
        "SELECT c.number, c.properties -> $3, c.west IS NOT NULL, COALESCE(s.cells, 0), c.mark
         FROM territories.contours c
              LEFT JOIN territories.zone_sizes s ON s.computation = $2 AND s.number = c.number
         WHERE c.file_id = $1 ORDER BY c.number",
    )
    .bind(file.id)
    .bind(now.id)
    .bind(identifier)
    .fetch_all(tx.conn())
    .await?;
    let mut marks = HashMap::new();
    let mut candidates = Vec::new();
    for (number, code, has_surface, cells, mark) in rows {
        marks.insert(number, mark);
        candidates.push(Candidate {
            number,
            code: code.as_ref().and_then(told),
            has_surface,
            cells,
        });
    }
    let overlaps = computing::overlaps(tx, now.id).await?;
    let sorted = sorted(&candidates, &overlaps, &file.winners, file.smallest_wins);
    Ok(Some((
        now,
        Known {
            candidates,
            marks,
            sorted,
        },
    )))
}

#[derive(sqlx::FromRow)]
struct Before {
    code: String,
    title: String,
    mark: Option<String>,
    properties: Value,
}

async fn before(tx: &mut TenantTx, set: Uuid) -> Result<Vec<Before>> {
    let zones = sqlx::query_as(
        "SELECT z.code, z.title, z.properties, c.mark
         FROM territories.zones z
              LEFT JOIN territories.zone_files f ON f.set_id = z.set_id AND f.state = 'current'
              LEFT JOIN territories.contours c ON c.file_id = f.id AND c.number = z.number
         WHERE z.set_id = $1 ORDER BY z.code",
    )
    .bind(set)
    .fetch_all(tx.conn())
    .await?;
    Ok(zones)
}

/// What becomes a zone.
struct Zone {
    code: String,
    title: String,
    number: i32,
    properties: Value,
}

async fn zones(tx: &mut TenantTx, file: &File, known: &Known) -> Result<Vec<Zone>> {
    let all: Vec<(i32, Kept<Map<String, Value>>)> = sqlx::query_as(
        "SELECT number, properties FROM territories.contours
         WHERE file_id = $1 AND number = ANY ($2) ORDER BY number",
    )
    .bind(file.id)
    .bind(&known.sorted.ready)
    .fetch_all(tx.conn())
    .await?;
    let Some(identifier) = file.identifier() else {
        return Ok(Vec::new());
    };
    let title = with_role(&file.columns, Role::Title);
    let zones = all.into_iter().filter_map(|(number, Kept(properties))| {
        let code = code_of(&properties, identifier)?;
        let title = title.and_then(|one| told(properties.get(&one.source)?));
        let kept = file.columns.iter().filter_map(|column| {
            let value = converted(properties.get(&column.source)?, column.kind)?;
            Some((column.key.clone(), value))
        });
        Some(Zone {
            title: title.unwrap_or_else(|| code.clone()),
            number,
            properties: Value::Object(kept.collect()),
            code,
        })
    });
    Ok(zones.collect())
}

fn changes(before: &[Before], zones: &[Zone], known: &Known) -> Changes {
    let there: HashMap<&str, &Before> = before.iter().map(|one| (&*one.code, one)).collect();
    let mut all = Changes::default();
    for zone in zones {
        match there.get(zone.code.as_str()) {
            None => all.added += 1,
            Some(before) => {
                let same = before.mark.as_ref() == known.marks.get(&zone.number)
                    && before.title == zone.title
                    && before.properties == zone.properties;
                all.changed += usize::from(!same);
            }
        }
    }
    let codes: HashSet<&str> = zones.iter().map(|one| one.code.as_str()).collect();
    let gone = before.iter().filter(|one| !codes.contains(&*one.code));
    let gone: Vec<_> = gone.map(|one| one.title.clone()).collect();
    all.gone = gone.len();
    all.gone_labels = gone.into_iter().take(20).collect();
    all
}

async fn view(tx: &mut TenantTx, ctx: &Context, id: Uuid) -> Result<FileView> {
    let file = File::read(tx, id, false).await?;
    let computing = computing::progress(tx, id, file.features).await?;
    let known = known(tx, &file).await?.map(|(_, known)| known);
    let mut problems: HashMap<Problem, usize> = HashMap::new();
    let (mut aside, mut overlaps) = (Vec::new(), Vec::new());
    let (mut ready, mut overlapping, mut change) = (0, 0, None);
    if let Some(known) = &known {
        let sorted = &known.sorted;
        ready = sorted.ready.len();
        for (_, problem) in &sorted.aside {
            *problems.entry(*problem).or_default() += 1;
        }
        // Those that nobody settled come first.
        let settled = sorted.settled.iter().map(|one| {
            let pair = (one.wins.min(one.loses), one.wins.max(one.loses));
            (
                pair,
                file.winners
                    .contains(&(one.wins, one.loses))
                    .then_some(one.wins),
            )
        });
        let open = sorted.open.iter().map(|pair| (*pair, None));
        let pairs: Vec<_> = open.chain(settled).collect();
        overlapping = pairs.len();
        let pairs = &pairs[..pairs.len().min(SHOWN)];
        let first = &sorted.aside[..sorted.aside.len().min(SHOWN)];
        let mut numbers: Vec<i32> = first.iter().map(|(number, _)| *number).collect();
        numbers.extend(pairs.iter().flat_map(|((one, other), _)| [one, other]));
        let labels = maps::labels(tx, id, file.label(), &numbers).await?;
        let boxes = maps::boxes(tx, id, &numbers).await?;
        let label = |number: i32| labels.get(&number).cloned().unwrap_or_default();
        aside.extend(first.iter().map(|(number, problem)| Aside {
            number: *number,
            label: label(*number),
            problem: *problem,
            around: boxes.get(number).copied(),
        }));
        let cells = computing::of(tx, id).await?;
        let cells = match cells {
            Some(now) => computing::overlaps(tx, now.id).await?,
            None => Vec::new(),
        };
        let cells: HashMap<(i32, i32), i64> = cells
            .iter()
            .map(|one| ((one.first, one.second), one.cells))
            .collect();
        overlaps.extend(pairs.iter().map(|&((first, second), wins)| OverlapView {
            first,
            second,
            labels: [label(first), label(second)],
            around: boxes.get(&first).copied(),
            cells: cells.get(&(first, second)).copied().unwrap_or_default(),
            wins,
        }));
        if let Some(set) = file.set_id {
            let zones = zones(tx, &file, known).await?;
            change = Some(changes(&before(tx, set).await?, &zones, known));
        }
    }
    let around: (Option<f64>, Option<f64>, Option<f64>, Option<f64>) = sqlx::query_as(
        "SELECT min(west), min(south), max(east), max(north)
         FROM territories.contours WHERE file_id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    let around = match around {
        (Some(west), Some(south), Some(east), Some(north)) => Some([west, south, east, north]),
        _ => None,
    };
    let missing = ctx.require(Permission::Admin).err();
    let off = check_saved(&file, known.as_ref()).err();
    let action = |one: ZoneFileAction, off| Action::new(one, one.names(), off);
    Ok(FileView {
        change: action(ZoneFileAction::Change, missing.as_ref()),
        discard: action(ZoneFileAction::Discard, missing.as_ref()),
        save: action(ZoneFileAction::Save, missing.as_ref().or(off.as_ref())),
        id,
        set_id: file.set_id,
        file_name: file.file_name,
        found: file.found.0,
        contours: file.features,
        name: file.name,
        source: file.source,
        notice: file.notice,
        columns: file.columns.0,
        smallest_wins: file.smallest_wins,
        computing,
        ready,
        problems,
        aside,
        overlaps,
        overlapping,
        changes: change,
        around,
    })
}

/// Refuses a file whose zones cannot be saved yet.
fn check_saved(file: &File, known: Option<&Known>) -> Result<()> {
    if file.identifier().is_none() {
        return Err(Error::conflict(Reason::IdentifierMissing));
    }
    match known {
        None => Err(Error::conflict(Reason::ZonesNotReady)),
        Some(known) if known.sorted.ready.is_empty() => Err(Error::conflict(Reason::NoZoneReady)),
        Some(_) => Ok(()),
    }
}

pub(super) async fn show(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<FileView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    Ok(Json(view(&mut tx, &ctx, id).await?))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub(super) struct ZoneFileInput {
    name: String,
    source: Option<String>,
    notice: Option<String>,
    columns: Vec<ColumnInput>,
    smallest_wins: bool,
    /// Numbers of two contours with the same cells: first the one that has them. Those that
    /// are not there stay as they were.
    #[serde(default)]
    winners: Vec<(i32, i32)>,
}

pub fn note(field: &str, value: Option<String>) -> Result<Option<String>> {
    let value = value.map(|value| value.trim().to_owned());
    let value = value.filter(|value| !value.is_empty());
    let too_long = (value.as_ref()).is_some_and(|value| value.chars().count() > MAX_NOTE);
    match too_long {
        true => {
            let reason = crm_kernel::Reason::TooLong { max: MAX_NOTE };
            Err(Error::invalid(reason).on(field))
        }
        false => Ok(value),
    }
}

pub(super) async fn change(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<ZoneFileInput>,
) -> Result<Json<FileView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let file = File::draft(&mut tx, id).await?;
    let set = file.set(&mut tx).await?;
    // A key that the draft gave is not one that the set has.
    let before = set.as_ref().map_or(&[][..], |set| &set.columns);
    let columns = columns(input.columns, &file.found, before)?;
    let mut winners = file.winners.0;
    for (wins, loses) in input.winners {
        let same = |pair: &(i32, i32)| *pair == (wins, loses) || *pair == (loses, wins);
        winners.retain(|pair| !same(pair));
        winners.push((wins, loses));
    }
    sqlx::query(
        "UPDATE territories.zone_files
         SET name = $2, source = $3, notice = $4, columns = $5, smallest_wins = $6, winners = $7
         WHERE id = $1",
    )
    .bind(id)
    .bind(text::required("name", input.name)?)
    .bind(text::optional("source", input.source)?)
    .bind(note("notice", input.notice)?)
    .bind(Kept(&columns))
    .bind(input.smallest_wins)
    .bind(Kept(&winners))
    .execute(tx.conn())
    .await?;
    let view = view(&mut tx, &ctx, id).await?;
    tx.commit().await?;
    Ok(Json(view))
}

pub(super) async fn discard(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    File::draft(&mut tx, id).await?;
    sqlx::query("UPDATE territories.zone_files SET state = 'gone' WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives its zones to the set: those with the same identifier stay the same ones.
pub(super) async fn save(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<sets::SetView>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    uses::lock(&mut tx).await?;
    let file = File::draft(&mut tx, id).await?;
    let found = known(&mut tx, &file).await?;
    check_saved(&file, found.as_ref().map(|(_, known)| known))?;
    let Some((now, known)) = found else {
        return Err(Error::conflict(Reason::ZonesNotReady));
    };
    let zones = zones(&mut tx, &file, &known).await?;
    let count = i32::try_from(zones.len()).unwrap_or(i32::MAX);
    let set = match file.set(&mut tx).await? {
        Some(set) => {
            for column in set.columns.iter() {
                if !file.columns.iter().any(|one| one.key == column.key) {
                    sets::check_unused(&mut tx, &set, Some(&column.key)).await?;
                }
            }
            sqlx::query(
                "UPDATE territories.zone_sets
                 SET name = $2, source = $3, notice = $4, columns = $5, zones = $6, file_name = $7,
                     version = version + 1
                 WHERE id = $1",
            )
            .bind(set.id)
            .bind(&file.name)
            .bind(&file.source)
            .bind(&file.notice)
            .bind(&file.columns)
            .bind(count)
            .bind(&file.file_name)
            .execute(tx.conn())
            .await
            .map_err(sets::name_taken)?;
            sqlx::query(
                "UPDATE territories.zone_files SET state = 'gone'
                 WHERE set_id = $1 AND state = 'current'",
            )
            .bind(set.id)
            .execute(tx.conn())
            .await?;
            events::record(&mut tx, objects::ZONE_SET_UPDATED, set.id).await?;
            set.id
        }
        None => create(&mut tx, &file, count).await?,
    };
    sqlx::query("UPDATE territories.zone_files SET state = 'current', set_id = $2 WHERE id = $1")
        .bind(id)
        .bind(set)
        .execute(tx.conn())
        .await?;
    replace(&mut tx, set, &zones).await?;
    computing::activate(&mut tx, id, now, set, &known.sorted.settled).await?;
    debug_assert!(known.candidates.len() >= zones.len());
    let view = sets::view(&mut tx, &ctx, set).await?;
    tx.commit().await?;
    Ok(Json(view))
}

async fn create(tx: &mut TenantTx, file: &File, zones: i32) -> Result<Uuid> {
    let taken: Vec<String> = sqlx::query_scalar("SELECT key FROM territories.zone_sets")
        .fetch_all(tx.conn())
        .await?;
    let key = free_key(&file.name, '_', &taken.iter().map(String::as_str).collect());
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO territories.zone_sets
             (id, key, name, source, notice, columns, zones, file_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(key)
    .bind(&file.name)
    .bind(&file.source)
    .bind(&file.notice)
    .bind(&file.columns)
    .bind(zones)
    .bind(&file.file_name)
    .execute(tx.conn())
    .await
    .map_err(sets::name_taken)?;
    events::record(tx, objects::ZONE_SET_CREATED, id).await?;
    Ok(id)
}

async fn replace(tx: &mut TenantTx, set: Uuid, zones: &[Zone]) -> Result<()> {
    let codes: Vec<&str> = zones.iter().map(|one| one.code.as_str()).collect();
    sqlx::query("DELETE FROM territories.zones WHERE set_id = $1 AND code <> ALL ($2)")
        .bind(set)
        .bind(&codes)
        .execute(tx.conn())
        .await?;
    let ids: Vec<Uuid> = zones.iter().map(|_| Uuid::now_v7()).collect();
    let titles: Vec<&str> = zones.iter().map(|one| one.title.as_str()).collect();
    let properties: Vec<&Value> = zones.iter().map(|one| &one.properties).collect();
    let numbers: Vec<i32> = zones.iter().map(|one| one.number).collect();
    sqlx::query(
        "INSERT INTO territories.zones (id, set_id, code, title, properties, number)
         SELECT id, $1, code, title, properties, number
         FROM unnest($2::uuid[], $3::text[], $4::text[], $5::jsonb[], $6::int[])
              AS one (id, code, title, properties, number)
         ON CONFLICT (set_id, code) DO UPDATE
         SET title = excluded.title, properties = excluded.properties, number = excluded.number",
    )
    .bind(set)
    .bind(ids)
    .bind(codes)
    .bind(titles)
    .bind(properties)
    .bind(numbers)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Every member sees the zones of a set, and only administrators a draft.
async fn to_draw(tx: &mut TenantTx, ctx: &Context, id: Uuid) -> Result<File> {
    let file = File::read(tx, id, false).await?;
    if file.state != "current" {
        ctx.require(Permission::Admin)?;
    }
    Ok(file)
}

pub(super) async fn cells(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(sight): Query<Sight>,
) -> Result<Json<Option<Painted>>> {
    let sight = sight.check()?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let file = to_draw(&mut tx, &ctx, id).await?;
    Ok(Json(maps::cells(&mut tx, id, file.label(), sight).await?))
}

pub(super) async fn drawn(
    State(db): State<Db>,
    ctx: Context,
    Path(id): Path<Uuid>,
    Query(sight): Query<Sight>,
) -> Result<Json<Drawn>> {
    let sight = sight.check()?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let file = to_draw(&mut tx, &ctx, id).await?;
    Ok(Json(
        maps::contours(&mut tx, id, file.label(), sight).await?,
    ))
}
