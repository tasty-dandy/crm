//! Someone of a team, for a field that names a person: whoever received a record the longest
//! ago, or whoever has the fewest. Those who are away, who cannot see these records or who have
//! enough of them are passed over.
//!
//! One choice at a time in a team: whoever comes next waits for the end of the passage, and then
//! sees who was chosen. A passage that is refused leaves the turns as they were.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use crm_guards::{Catalogue, Conditions, Place};
use crm_kernel::auth::{self, TeamMember};
use crm_kernel::culture::Labels;
use crm_kernel::{Error, Permission, Reason as Common, Result, TenantTx, events};
use crm_presets::{Sharing, Way};
use crm_services::{Field, FieldKind};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::following::ADVANCING;

/// How someone of a team was chosen, as the history tells it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "TeamChoice")]
pub struct Chosen {
    /// Name of the field.
    pub field: Labels,
    /// Name of the team that day. None if it was no longer there.
    pub team: Option<String>,
    pub way: Way,
    /// None if nobody was free.
    pub person: Option<Uuid>,
    /// Nobody was free: it is the person foreseen then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub by_default: bool,
    /// How many records they had that count, when it is what chose them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number", optional)]
    pub count: Option<i64>,
    /// Name of the guard that says which ones count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guard: Option<Labels>,
    /// Those of the team who were passed over, when nobody was free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub passed_over: Option<PassedOver>,
}

/// How many people, by reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PassedOver {
    pub away: u32,
    pub full: u32,
    /// They have no right to see these records.
    pub barred: u32,
}

/// Where someone of a team is.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "TeamTurn")]
pub struct Candidate {
    pub person: Uuid,
    pub name: String,
    /// When they received the last one. None before the first.
    pub received_at: Option<DateTime<Utc>>,
    /// How many records they have that count. None if it does not matter, or if whoever looks
    /// does not see them all.
    #[ts(type = "number | null")]
    pub count: Option<i64>,
    pub away_until: Option<NaiveDate>,
    pub full: bool,
    /// They have no right to see these records.
    pub barred: bool,
    /// The next record is for them.
    pub next: bool,
    #[serde(skip)]
    rank: Option<i64>,
}

impl Candidate {
    fn is_free(&self) -> bool {
        self.away_until.is_none() && !self.full && !self.barred
    }
}

/// Whoever comes next. `all`: in the order that decides between two newcomers.
fn next(all: &[Candidate], way: Way) -> Option<usize> {
    let free = all.iter().enumerate().filter(|(_, one)| one.is_free());
    let next = free.min_by_key(|(_, one)| match way {
        // Without any turn yet, one comes first.
        Way::Turn => (0, one.rank),
        Way::Least => (one.count.unwrap_or_default(), one.rank),
    });
    next.map(|(place, _)| place)
}

fn passed_over(all: &[Candidate]) -> PassedOver {
    let mut passed = PassedOver::default();
    for one in all {
        // Each one once, for what lasts the longest.
        if one.barred {
            passed.barred += 1;
        } else if one.away_until.is_some() {
            passed.away += 1;
        } else if one.full {
            passed.full += 1;
        }
    }
    passed
}

/// Where the records of each person are counted: the type of the records, and their field.
pub type Counted<'a> = (&'a str, &'a str);

/// Refuses a field that goes to no single person, a team or a person that is not there.
pub async fn check(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    (field, counted): (&Field, Option<Counted<'_>>),
    sharing: &Sharing,
) -> Result<()> {
    let (object, key) = counted
        .filter(|_| field.kind == FieldKind::Member)
        .ok_or_else(|| Error::invalid(Reason::UnsuitedSource))?;
    crm_guards::find(catalogue.all_of(object), key)
        .map_err(|_| Error::invalid(Reason::UnsuitedSource))?;
    auth::check_team(tx, sharing.team, "team").await?;
    if let Some(person) = sharing.otherwise
        && !auth::is_active_member(tx, person).await?
    {
        return Err(Error::invalid(Common::UnknownMember).on("otherwise"));
    }
    Ok(())
}

/// How many records that count each of these people has, and the name of the guard that says so.
async fn count(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    (object, key): Counted<'_>,
    guard: Option<&str>,
    people: &[Uuid],
) -> Result<(HashMap<Uuid, i64>, Option<Labels>)> {
    let ctx = tx.context().clone();
    let keys: Vec<_> = guard.map(str::to_owned).into_iter().collect();
    let conditions = Conditions::load(tx, &ctx, catalogue, &keys, 1).await?;
    let met = match guard {
        Some(key) => conditions.sql(key, object, "t").map_err(Error::conflict)?,
        None => "true".to_owned(),
    };
    let site = catalogue.site(object).map_err(Error::conflict)?;
    let field = crm_guards::find(catalogue.all_of(object), key).map_err(Error::conflict)?;
    let (join, person) = match &field.place {
        Place::Column(column) => (String::new(), format!("t.\"{column}\"")),
        Place::Rows {
            table,
            owner,
            column,
        } => (
            format!("JOIN {table} held ON held.{owner} = t.id"),
            format!("held.{column}"),
        ),
        // Nobody is worked out.
        Place::Measure(..) => return Err(Error::conflict(Reason::UnsuitedSource)),
    };
    let sql = format!(
        "SELECT {person}, count(DISTINCT t.id) FROM {} t {join}
         WHERE $1::jsonb IS NOT NULL AND {person} = ANY ($2) AND {} AND COALESCE(({met}), false)
         GROUP BY 1",
        site.table, site.open,
    );
    let all: Vec<(Uuid, i64)> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(conditions.input())
        .bind(people)
        .fetch_all(tx.conn())
        .await?;
    let guard = guard.and_then(|key| conditions.labels(key)).cloned();
    Ok((all.into_iter().collect(), guard))
}

/// Everyone in the team, and the name of the guard that says what counts.
async fn candidates(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    counted: Counted<'_>,
    sharing: &Sharing,
) -> Result<(Vec<Candidate>, Option<Labels>)> {
    let read = read_of(catalogue, counted.0)?;
    let people = auth::team_members(tx, sharing.team, read).await?;
    let turns: Vec<(Uuid, i64, DateTime<Utc>)> = sqlx::query_as(
        "SELECT person_id, rank, received_at FROM workflows.turns WHERE team_id = $1",
    )
    .bind(sharing.team)
    .fetch_all(tx.conn())
    .await?;
    let turns: HashMap<_, _> = (turns.into_iter())
        .map(|(person, rank, at)| (person, (rank, at)))
        .collect();
    let matters = sharing.way == Way::Least || sharing.most.is_some();
    let (counts, guard) = match matters {
        true => {
            let ids: Vec<_> = people.iter().map(|one| one.id).collect();
            count(tx, catalogue, counted, sharing.guard.as_deref(), &ids).await?
        }
        false => Default::default(),
    };
    let all = people.into_iter().map(|one| {
        let TeamMember {
            id,
            name,
            away_until,
            allowed,
        } = one;
        let turn = turns.get(&id);
        let count = counts.get(&id).copied().unwrap_or_default();
        Candidate {
            person: id,
            name,
            received_at: turn.map(|(_, at)| *at),
            count: matters.then_some(count),
            away_until,
            full: sharing.most.is_some_and(|most| count >= most.into()),
            barred: !allowed,
            next: false,
            rank: turn.map(|(rank, _)| *rank),
        }
    });
    Ok((all.collect(), guard))
}

fn read_of(catalogue: &Catalogue, object: &str) -> Result<Permission> {
    let record = catalogue.record(object).map_err(Error::conflict)?;
    Ok(record.table.read)
}

/// A turn that was just taken, to give it back if it was for nothing.
pub struct Taken {
    team: Uuid,
    person: Uuid,
    before: Option<(i64, DateTime<Utc>)>,
}

/// Chooses someone, and counts their turn. Whoever asks goes on with it until the end of the
/// transaction: nobody else chooses in this team before.
pub async fn choose(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    (field, counted): (&Labels, Counted<'_>),
    sharing: &Sharing,
) -> Result<(Chosen, Option<Taken>)> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('workflows.turns.' || $1, 0))")
        .bind(sharing.team.to_string())
        .execute(tx.conn())
        .await?;
    let teams = auth::team_names(tx).await?;
    let team = teams.into_iter().find(|(id, _)| *id == sharing.team);
    let (all, guard) = candidates(tx, catalogue, counted, sharing).await?;
    let mut chosen = Chosen {
        field: field.clone(),
        team: team.map(|(_, name)| name),
        way: sharing.way,
        person: None,
        by_default: false,
        count: None,
        guard: None,
        passed_over: None,
    };
    if let Some(place) = next(&all, sharing.way) {
        let one = &all[place];
        chosen.person = Some(one.person);
        if sharing.way == Way::Least {
            (chosen.count, chosen.guard) = (one.count, guard);
        }
        sqlx::query(
            "INSERT INTO workflows.turns (team_id, person_id, rank, received_at)
             SELECT $1, $2, COALESCE(max(rank), 0) + 1, now()
             FROM workflows.turns WHERE team_id = $1
             ON CONFLICT (team_id, person_id)
             DO UPDATE SET rank = EXCLUDED.rank, received_at = EXCLUDED.received_at",
        )
        .bind(sharing.team)
        .bind(one.person)
        .execute(tx.conn())
        .await?;
        let taken = Taken {
            team: sharing.team,
            person: one.person,
            before: one.rank.zip(one.received_at),
        };
        return Ok((chosen, Some(taken)));
    }
    chosen.passed_over = Some(passed_over(&all));
    if let Some(person) = sharing.otherwise {
        let read = read_of(catalogue, counted.0)?;
        // Someone who is away said that they receive nothing new.
        let there = auth::team_member(tx, person, read).await?;
        if there.is_some_and(|one| one.allowed && one.away_until.is_none()) {
            (chosen.person, chosen.by_default) = (Some(person), true);
        }
    }
    Ok((chosen, None))
}

/// The person received nothing after all: they are where they were.
pub async fn give_back(tx: &mut TenantTx, taken: Taken) -> Result<()> {
    let Taken {
        team,
        person,
        before,
    } = taken;
    let (rank, at) = before.unzip();
    sqlx::query(match rank {
        Some(_) => {
            "UPDATE workflows.turns SET rank = $3, received_at = $4
             WHERE team_id = $1 AND person_id = $2"
        }
        None => {
            "DELETE FROM workflows.turns
             WHERE team_id = $1 AND person_id = $2
                 AND $3::bigint IS NULL AND $4::timestamptz IS NULL"
        }
    })
    .bind(team)
    .bind(person)
    .bind(rank)
    .bind(at)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Where everyone in the team is now, for who sets this. Nobody is chosen.
pub async fn look(
    tx: &mut TenantTx,
    counted: Counted<'_>,
    sharing: &Sharing,
) -> Result<Vec<Candidate>> {
    let theirs = Catalogue::load(tx).await?;
    let read = theirs.record(counted.0).map_err(Error::invalid)?.table.read;
    let sees_all = tx.allows(read) && tx.owners_seen(read).is_none();
    let looking = events::look(tx, ADVANCING);
    let found = async {
        let catalogue = Catalogue::load(tx).await?;
        candidates(tx, &catalogue, counted, sharing).await
    }
    .await;
    looking.over(tx);
    let (mut all, _) = found?;
    if let Some(place) = next(&all, sharing.way) {
        all[place].next = true;
    }
    if !sees_all {
        for one in &mut all {
            one.count = None;
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(rank: Option<i64>, count: i64) -> Candidate {
        Candidate {
            person: Uuid::nil(),
            name: String::new(),
            received_at: None,
            count: Some(count),
            away_until: None,
            full: false,
            barred: false,
            next: false,
            rank,
        }
    }

    #[test]
    fn the_longest_ago_is_next_and_a_newcomer_goes_first() {
        let mut all = [one(Some(5), 0), one(Some(3), 9), one(Some(4), 0)];
        assert_eq!(next(&all, Way::Turn), Some(1));
        all[2].rank = None;
        assert_eq!(next(&all, Way::Turn), Some(2));
        // Two newcomers: the first one in the list.
        all[0].rank = None;
        assert_eq!(next(&all, Way::Turn), Some(0));
    }

    #[test]
    fn the_fewest_is_next_and_the_turn_decides_between_two() {
        let all = [one(Some(1), 8), one(Some(9), 2), one(Some(3), 2)];
        assert_eq!(next(&all, Way::Least), Some(2));
    }

    #[test]
    fn nobody_is_chosen_among_those_who_receive_nothing() {
        let (mut away, mut full, mut barred) = (one(None, 0), one(None, 0), one(None, 0));
        away.away_until = NaiveDate::from_ymd_opt(2027, 1, 11);
        full.full = true;
        barred.barred = true;
        // Counted once.
        barred.full = true;
        let all = [away, full, barred];
        assert_eq!(next(&all, Way::Turn), None);
        assert_eq!(next(&all, Way::Least), None);
        let each = PassedOver {
            away: 1,
            full: 1,
            barred: 1,
        };
        assert_eq!(passed_over(&all), each);
        assert_eq!(next(&[], Way::Turn), None);
    }
}
