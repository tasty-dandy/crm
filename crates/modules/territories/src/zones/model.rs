//! What is chosen about a file of contours, and which of its zones are ready.

use std::collections::{HashMap, HashSet};

use crm_kernel::{Error, Result, text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::contours::{Found, Kind};
use crate::Reason;

/// What a property is for its zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ZonePropertyRole")]
pub enum Role {
    /// Tells it from the others, and finds it again in the next file.
    Identifier,
    /// What it is called. Otherwise, it is by its identifier.
    Title,
    Property,
}

/// A property of the file that the zones keep.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ZoneProperty")]
pub struct Column {
    /// Its name in the file.
    pub source: String,
    /// Never changes, as long as the files have it.
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub role: Role,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ZonePropertyInput")]
pub struct ColumnInput {
    pub source: String,
    pub name: String,
    pub kind: Kind,
    pub role: Role,
}

const MAX_KEY: usize = 40;

/// One that none of these has.
pub fn free_key(name: &str, joint: char, taken: &HashSet<&str>) -> String {
    let base = text::key_of(name, joint, MAX_KEY).unwrap_or_else(|| "zones".to_owned());
    let mut others = (2..).map(|rank| format!("{base}{joint}{rank}"));
    match taken.contains(base.as_str()) {
        false => base,
        true => others
            .find(|one| !taken.contains(one.as_str()))
            .unwrap_or(base),
    }
}

/// With the keys that the set already gave to them.
pub fn columns(
    wanted: Vec<ColumnInput>,
    found: &[Found],
    before: &[Column],
) -> Result<Vec<Column>> {
    let mut columns: Vec<Column> = Vec::new();
    for (rank, one) in wanted.into_iter().enumerate() {
        let on = |error: Error, what: &str| error.on(format!("columns.{rank}.{what}"));
        if !found.iter().any(|known| known.source == one.source) {
            let missing = Reason::PropertyMissing { name: one.source };
            return Err(on(Error::invalid(missing), "source"));
        }
        let name = text::required("name", one.name).map_err(|error| on(error, "name"))?;
        let same = |known: &Column| known.name.to_lowercase() == name.to_lowercase();
        if columns.iter().any(same) {
            return Err(on(Error::invalid(Reason::PropertyNameTaken), "name"));
        }
        if one.role != Role::Property && columns.iter().any(|known| known.role == one.role) {
            return Err(on(Error::invalid(Reason::RoleTaken), "role"));
        }
        let known = before.iter().find(|known| known.source == one.source);
        let key = known.map_or_else(
            || {
                let others = before.iter().chain(&columns);
                free_key(
                    &one.source,
                    '_',
                    &others.map(|one| one.key.as_str()).collect(),
                )
            },
            |known| known.key.clone(),
        );
        columns.push(Column {
            key,
            name,
            source: one.source,
            kind: one.kind,
            role: one.role,
        });
    }
    Ok(columns)
}

/// What is proposed first: as the set had it, or after what the properties look like.
pub fn proposed(found: &[Found], features: usize, before: &[Column]) -> Vec<Column> {
    if !before.is_empty() {
        let there = |one: &&Column| found.iter().any(|known| known.source == one.source);
        return before.iter().filter(there).cloned().collect();
    }
    let named = |one: &Found, words: &[&str]| {
        let name = one.source.to_lowercase();
        words.iter().any(|word| name.contains(word))
    };
    let tells = |one: &&Found| one.distinct && one.filled == features;
    let identifier = found
        .iter()
        .filter(tells)
        .find(|one| named(one, &["code", "insee", "post", "zip", "plz", "cap", "id"]))
        .or_else(|| found.iter().find(tells))
        .map(|one| &one.source);
    let title = found.iter().find(|one| {
        Some(&one.source) != identifier
            && named(one, &["nom", "name", "lib", "label", "titre", "title"])
    });
    let title = title.map(|one| &one.source);
    let mut columns: Vec<Column> = Vec::new();
    for one in found {
        let role = match Some(&one.source) {
            source if source == identifier => Role::Identifier,
            source if source == title => Role::Title,
            _ => Role::Property,
        };
        let taken = columns.iter().map(|one| one.key.as_str()).collect();
        columns.push(Column {
            key: free_key(&one.source, '_', &taken),
            source: one.source.clone(),
            name: one.source.clone(),
            // « 44000 » is not a number of anything.
            kind: if role == Role::Property {
                one.kind
            } else {
                Kind::Text
            },
            role,
        });
    }
    columns
}

pub fn with_role(columns: &[Column], role: Role) -> Option<&Column> {
    columns.iter().find(|one| one.role == role)
}

/// Why a contour does not become a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "ZoneProblem")]
pub enum Problem {
    /// It has nothing with a surface.
    NoContour,
    NoIdentifier,
    /// Another one has the same.
    SameIdentifier,
    /// No centre of a cell is inside.
    TooSmall,
    /// It shares cells with another, and nobody said which one has them.
    Overlapping,
}

/// What is known of a contour once its cells are.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub number: i32,
    pub code: Option<String>,
    pub has_surface: bool,
    /// The smallest ones.
    pub cells: i64,
}

#[derive(Clone, Copy, Debug, sqlx::FromRow)]
pub struct Overlap {
    pub first: i32,
    pub second: i32,
    pub cells: i64,
}

/// Who has the shared cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settled {
    pub wins: i32,
    pub loses: i32,
    pub cells: i64,
}

#[derive(Debug, Default)]
pub struct Sorted {
    pub ready: Vec<i32>,
    pub aside: Vec<(i32, Problem)>,
    pub settled: Vec<Settled>,
    /// Nobody said.
    pub open: Vec<(i32, i32)>,
}

/// Which contours are ready. `winners`: first the one that wins. `smallest_wins`: for the pairs
/// that are not there.
pub fn sorted(
    candidates: &[Candidate],
    overlaps: &[Overlap],
    winners: &[(i32, i32)],
    smallest_wins: bool,
) -> Sorted {
    let mut known: HashMap<&str, usize> = HashMap::new();
    for code in candidates.iter().filter_map(|one| one.code.as_deref()) {
        *known.entry(code).or_default() += 1;
    }
    let mut problems: HashMap<i32, Problem> = HashMap::new();
    for one in candidates {
        let code = one.code.as_deref();
        let problem = match code {
            _ if !one.has_surface => Problem::NoContour,
            None => Problem::NoIdentifier,
            Some(code) if known[code] > 1 => Problem::SameIdentifier,
            _ if one.cells == 0 => Problem::TooSmall,
            _ => continue,
        };
        problems.insert(one.number, problem);
    }
    let sizes: HashMap<i32, i64> = candidates
        .iter()
        .map(|one| (one.number, one.cells))
        .collect();
    let mut all = Sorted::default();
    for &Overlap {
        first,
        second,
        cells,
    } in overlaps
    {
        if problems.contains_key(&first) || problems.contains_key(&second) {
            continue;
        }
        let (one, other) = ((first, second), (second, first));
        let wins = match (winners.contains(&one), winners.contains(&other)) {
            (true, _) => Some(one),
            (_, true) => Some(other),
            _ if smallest_wins && sizes[&second] < sizes[&first] => Some(other),
            _ if smallest_wins => Some(one),
            _ => None,
        };
        match wins {
            Some((wins, loses)) => all.settled.push(Settled { wins, loses, cells }),
            None => all.open.push(one),
        }
    }
    for number in all.open.iter().flat_map(|(one, other)| [one, other]) {
        problems.insert(*number, Problem::Overlapping);
    }
    let mut left = sizes;
    for one in &all.settled {
        // One that stays aside takes nothing.
        if !problems.contains_key(&one.wins) {
            *left.entry(one.loses).or_default() -= one.cells;
        }
    }
    for one in candidates {
        let number = one.number;
        match problems.get(&number) {
            Some(problem) => all.aside.push((number, *problem)),
            None if left[&number] <= 0 => all.aside.push((number, Problem::TooSmall)),
            None => all.ready.push(number),
        }
    }
    let aside: HashSet<i32> = all.aside.iter().map(|(number, _)| *number).collect();
    (all.settled).retain(|one| !aside.contains(&one.wins) && !aside.contains(&one.loses));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(number: i32, code: &str, cells: i64) -> Candidate {
        Candidate {
            number,
            code: (!code.is_empty()).then(|| code.to_owned()),
            has_surface: true,
            cells,
        }
    }

    fn property(source: &str, kind: Kind, distinct: bool, filled: usize) -> Found {
        Found {
            source: source.to_owned(),
            kind,
            samples: Vec::new(),
            filled,
            distinct,
        }
    }

    #[test]
    fn what_has_a_problem_is_aside_and_never_lost() {
        let mut all = vec![
            candidate(1, "A", 10),
            candidate(2, "", 10),
            candidate(3, "B", 10),
            candidate(4, "B", 10),
            candidate(5, "C", 0),
            candidate(6, "D", 10),
        ];
        all[5].has_surface = false;
        let found = sorted(&all, &[], &[], false);
        assert_eq!(found.ready, [1]);
        assert_eq!(
            found.aside,
            [
                (2, Problem::NoIdentifier),
                (3, Problem::SameIdentifier),
                (4, Problem::SameIdentifier),
                (5, Problem::TooSmall),
                (6, Problem::NoContour),
            ]
        );
    }

    #[test]
    fn shared_cells_go_to_the_one_that_is_chosen() {
        let all = [
            candidate(1, "A", 10),
            candidate(2, "B", 4),
            candidate(3, "C", 9),
        ];
        let shared = |first, second, cells| Overlap {
            first,
            second,
            cells,
        };
        let overlaps = [shared(1, 2, 4), shared(1, 3, 1)];
        let nobody = sorted(&all, &overlaps, &[], false);
        assert!(nobody.ready.is_empty());
        assert_eq!(nobody.open, [(1, 2), (1, 3)]);
        // Nothing is left of B.
        let first = sorted(&all, &overlaps, &[(1, 2), (1, 3)], false);
        assert_eq!(first.ready, [1, 3]);
        assert_eq!(first.aside, [(2, Problem::TooSmall)]);
        let smallest = sorted(&all, &overlaps, &[(1, 3)], true);
        assert_eq!(smallest.ready, [1, 2, 3]);
        let wins: Vec<_> = smallest.settled.iter().map(|one| one.wins).collect();
        assert_eq!(wins, [2, 1]);
    }

    #[test]
    fn a_new_file_proposes_what_its_properties_look_like() {
        let found = [
            property("nom_com", Kind::Text, false, 3),
            property("population", Kind::Number, true, 3),
            property("code_postal", Kind::Number, true, 3),
        ];
        let columns = proposed(&found, 3, &[]);
        let roles: Vec<_> = columns.iter().map(|one| one.role).collect();
        assert_eq!(roles, [Role::Title, Role::Property, Role::Identifier]);
        assert_eq!(columns[2].kind, Kind::Text);
        // The next one keeps what was chosen.
        let mut chosen = columns;
        chosen[0].name = "Commune".to_owned();
        assert_eq!(proposed(&found[1..], 3, &chosen), chosen[1..]);
        assert_eq!(proposed(&found, 3, &chosen)[0].name, "Commune");
    }

    #[test]
    fn a_property_keeps_its_key() {
        let found = [
            property("Code Postal", Kind::Text, true, 1),
            property("code-postal", Kind::Text, true, 1),
        ];
        let input = |source: &str, name: &str, role| ColumnInput {
            source: source.to_owned(),
            name: name.to_owned(),
            kind: Kind::Text,
            role,
        };
        let wanted = vec![
            input("Code Postal", "Code", Role::Identifier),
            input("code-postal", "Autre", Role::Property),
        ];
        let first = columns(wanted.clone(), &found, &[]).unwrap();
        assert_eq!(first[0].key, "code_postal");
        assert_eq!(first[1].key, "code_postal_2");
        let again = columns(wanted[1..].to_vec(), &found, &first).unwrap();
        assert_eq!(again[0].key, "code_postal_2");
        let refused = |wanted| columns(wanted, &found, &[]).unwrap_err();
        let twice = refused(vec![wanted[0].clone(), {
            let mut other = wanted[1].clone();
            other.role = Role::Identifier;
            other
        }]);
        assert_eq!(twice.field(), Some("columns.1.role"));
        let unknown = refused(vec![input("gone", "x", Role::Property)]);
        assert_eq!(unknown.field(), Some("columns.0.source"));
    }
}
