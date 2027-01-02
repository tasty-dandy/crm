//! What a widget shows, read in the database: only the records asked for, and
//! totals that it works out by itself.

use crm_guards::{Catalogue, Conditions, Kind};
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::measures;
use crm_kernel::structure::Choices;
use crm_kernel::views::Page;
use crm_kernel::{Context, Error, Result, TenantTx, countries};
use serde::Serialize;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::button::ButtonView;
use crate::check;
use crate::component::{Component, Reading, Sorted};
use crate::model::{Calculation, Definition, Plug, Sort, Steps, Widget};
use crate::offer::{self, Offer};
use crate::path::Path;
use crate::rail::{self, StepView};

const SHOWN: u32 = 10;
/// Groups shown, those with the most first.
const MAX_GROUPS: u32 = 20;

#[derive(Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, rename = "WidgetData")]
pub enum Data {
    /// The values of records, of groups, or of a single record or total.
    Rows {
        columns: Vec<Column>,
        /// What the records are in the order of. None for groups, totals and a single one.
        sort: Option<Sort>,
        rows: Vec<Row>,
        /// All of them, shown or not.
        #[ts(type = "number")]
        total: i64,
    },
    /// No step if there is no record.
    Steps { steps: Vec<StepView> },
    /// None if nobody can press it from this record, or not this person.
    Button { button: Option<ButtonView> },
}

/// What a value is.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WidgetColumn")]
pub struct Column {
    /// Key of the place.
    pub place: String,
    /// Name of the information. None for a calculation.
    pub labels: Option<Labels>,
    pub kind: Kind,
    /// What to ask for to have the records in its order. None if it gives none.
    pub sort: Option<String>,
    /// Key of the information, for the program.
    #[serde(skip)]
    pub information: Option<String>,
    /// Key of the list that has the name of the values.
    pub list: Option<String>,
    /// Those of the program.
    choices: Vec<ChoiceView>,
    /// The same, for the program.
    #[serde(skip)]
    pub of_choices: Choices,
    /// What it is made of: see [`crm_kernel::views::Column`].
    #[serde(skip)]
    pub about: Vec<(String, String)>,
    #[serde(skip)]
    pub added: Option<Uuid>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "WidgetChoice")]
pub struct ChoiceView {
    key: String,
    labels: Labels,
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export, rename = "WidgetRow")]
pub struct Row {
    /// Of the record. None for a group or a total.
    pub id: Option<Uuid>,
    /// One for each column, a list if there can be several.
    #[ts(as = "Vec<Value>")]
    pub values: Json<Vec<Value>>,
}

/// All that is needed to read a widget.
pub struct Asked<'a> {
    pub catalogue: &'a Catalogue,
    pub ctx: &'a Context,
    pub component: &'a Component,
    pub widget: &'a Widget,
    pub path: &'a Path<'a>,
    /// The record of the screen.
    pub from: Option<Uuid>,
    pub wanted: Wanted,
}

/// Which lines to read, and in which order, when it is not as the widget says.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    /// Instead of the first ones.
    pub part: Option<Page>,
    /// By one of its columns, or by what it is usually in the order of.
    pub sort: Option<Sort>,
}

/// What goes in a place, with what it is in SQL.
struct Plugged<'a> {
    place: &'a str,
    plug: &'a Plug,
    offer: Option<&'a Offer>,
}

type Broken = crm_guards::Reason;

/// In the order of the places of the component.
fn plugged<'a>(
    component: &'a Component,
    definition: &'a Definition,
    offers: &'a [Offer],
) -> std::result::Result<Vec<Plugged<'a>>, Broken> {
    let mut found = Vec::new();
    for place in &component.places {
        for plug in definition.places.get(&place.key).into_iter().flatten() {
            let key = match plug {
                Plug::Information { key } => Some(key),
                Plug::Calculation { of, .. } => of.as_ref(),
                Plug::Text { .. } => None,
            };
            found.push(Plugged {
                place: &place.key,
                plug,
                offer: key.map(|key| offer::find(offers, key)).transpose()?,
            });
        }
    }
    Ok(found)
}

impl Plugged<'_> {
    fn column(&self) -> Column {
        let information = self
            .offer
            .filter(|_| matches!(self.plug, Plug::Information { .. }));
        let kind = match self.plug {
            // A total of durations is one.
            Plug::Calculation { .. } => self.offer.map_or(Kind::Number, |offer| offer.kind),
            _ => information.map_or(Kind::Text, |offer| offer.kind),
        };
        let choices = information.map_or(Choices::NONE, |offer| offer.choices.clone());
        Column {
            place: self.place.to_owned(),
            labels: match self.plug {
                Plug::Text { labels } => Some(labels.clone()),
                _ => information.map(|offer| offer.labels.clone()),
            },
            kind,
            sort: information
                .filter(|offer| check::sortable(offer))
                .map(|offer| offer.key.clone()),
            information: information.map(|offer| offer.key.clone()),
            list: information.and_then(|offer| offer.list.clone()),
            about: information.map(Offer::about).unwrap_or_default(),
            added: information.and_then(|offer| Some(offer.property.as_ref()?.id)),
            choices: choices
                .iter()
                .map(|(key, labels)| ChoiceView {
                    key: key.to_owned(),
                    labels,
                })
                .collect(),
            of_choices: choices,
        }
    }

    /// Of all the records found, or of a group of them.
    fn total(&self) -> String {
        let number = self.offer.and_then(|offer| offer.single("t"));
        match (self.plug, number) {
            (Plug::Calculation { calculation, .. }, number) => match (calculation, number) {
                (Calculation::Sum, Some(number)) => format!("sum({number})"),
                (Calculation::Average, Some(number)) => format!("round(avg({number}), 2)"),
                (Calculation::Count, _) => "count(*)".to_owned(),
                // The property can have several numbers since.
                (_, None) => "NULL::numeric".to_owned(),
            },
            // There is a single record.
            _ => format!("(jsonb_agg({})) -> 0", self.json()),
        }
    }

    /// Of the record `t`.
    fn json(&self) -> String {
        match (self.plug, self.offer) {
            (Plug::Information { .. }, Some(offer)) => offer.json("t"),
            _ => "NULL::jsonb".to_owned(),
        }
    }
}

/// The records of a widget, called `t`: those that the person sees at the end of
/// its path, and that meet its guard.
pub fn records(
    path: &Path,
    from: Option<Uuid>,
    widget: &Widget,
    guards: &Conditions,
) -> std::result::Result<Records, Broken> {
    let mut conditions = path.records(from);
    if let Some(key) = &widget.definition.guard {
        let met = guards.sql(key, &widget.object, "t")?;
        conditions = format!("{conditions} AND {met}");
    }
    Ok(Records {
        table: path.table(),
        conditions,
    })
}

pub struct Records {
    table: &'static str,
    conditions: String,
}

impl Records {
    /// What follows FROM.
    fn all(&self) -> String {
        format!("{} t WHERE {}", self.table, self.conditions)
    }
}

/// Whether there is something to show, in SQL.
pub fn filled(
    component: &Component,
    widget: &Widget,
    offers: &[Offer],
    records: &Records,
) -> std::result::Result<String, Broken> {
    let plugged = plugged(component, &widget.definition, offers)?;
    let records = records.all();
    let any_record = format!("EXISTS (SELECT FROM {records})");
    if component.reading != Reading::One
        || (plugged.iter()).any(|one| matches!(one.plug, Plug::Calculation { .. }))
    {
        return Ok(any_record);
    }
    // A record that says nothing of what is shown is as good as none.
    let filled = plugged.iter().filter_map(|one| one.offer);
    let filled: Vec<_> = filled.map(|offer| offer.filled("t")).collect();
    Ok(match filled.is_empty() {
        true => any_record,
        false => format!(
            "EXISTS (SELECT FROM {records} AND ({}))",
            filled.join(" OR ")
        ),
    })
}

/// The record at the end of a path that only leads to one, if the person sees it and it is
/// not archived.
pub async fn single(tx: &mut TenantTx, path: &Path<'_>, from: Uuid) -> Result<Option<Uuid>> {
    let sql = format!(
        "SELECT t.id FROM {} t WHERE t.archived_at IS NULL AND {} LIMIT 1",
        path.table(),
        path.records(Some(from))
    );
    Ok(sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_optional(tx.conn())
        .await?)
}

pub async fn read(tx: &mut TenantTx, asked: &Asked<'_>) -> Result<Data> {
    let definition = &asked.widget.definition.0;
    let offers = offer::along(asked.catalogue, asked.path, asked.from);
    let guard: Vec<_> = definition.guard.iter().cloned().collect();
    let (from, input) = {
        let conditions = Conditions::load(tx, asked.ctx, asked.catalogue, &guard, 1).await?;
        let records = records(asked.path, asked.from, asked.widget, &conditions);
        let mut records = records.map_err(Error::conflict)?;
        // Always there, for the parameter to be used.
        records.conditions += " AND $1::jsonb IS NOT NULL";
        (records, conditions.input())
    };
    if asked.component.reading == Reading::Steps {
        let steps = steps(tx, asked, &offers, &from.all(), input).await?;
        return Ok(Data::Steps { steps });
    }
    let plugged = plugged(asked.component, definition, &offers).map_err(Error::conflict)?;
    let mut columns: Vec<_> = plugged.iter().map(Plugged::column).collect();
    let mut ranks = None;
    let mut sort = None;
    let sql = match asked.component.reading {
        Reading::Many => {
            let (offer, descending) = sorting(asked, definition, &plugged, &offers)?;
            sort = offer.map(|offer| Sort {
                information: offer.key.clone(),
                descending,
            });
            let order = match offer {
                Some(offer) => order(tx, offer, &mut ranks).await?,
                None => None,
            };
            {
                let usual = definition.limit.unwrap_or(SHOWN);
                let order = (order, descending);
                many(order, limited(asked.wanted.part, usual), &plugged, &from)
            }
        }
        Reading::Groups => groups(&plugged, limited(asked.wanted.part, MAX_GROUPS), &from)?,
        Reading::Times => {
            // They are all there, in the order of the workflow.
            for column in &mut columns {
                column.sort = None;
            }
            columns.extend([AVERAGE, LONGEST].map(|(key, names)| duration(key, names)));
            let step = plugged.first().and_then(|one| one.offer);
            times(step, &offers, &from)
        }
        _ => one(&plugged, &from.all()),
    };
    #[derive(sqlx::FromRow)]
    struct Found {
        #[sqlx(flatten)]
        row: Row,
        total: i64,
    }
    let mut query = sqlx::query_as(AssertSqlSafe(sql)).bind(input);
    if let Some(ranks) = ranks {
        query = query.bind(ranks);
    }
    let found: Vec<Found> = query.fetch_all(tx.conn()).await?;
    Ok(Data::Rows {
        columns,
        sort,
        total: found.first().map_or(0, |found| found.total),
        rows: found.into_iter().map(|found| found.row).collect(),
    })
}

/// Which lines to read, in SQL.
fn limited(part: Option<Page>, usual: u32) -> String {
    let usual = Page {
        limit: usual.into(),
        offset: 0,
    };
    let Page { limit, offset } = part.unwrap_or(usual);
    format!("LIMIT {limit} OFFSET {offset}")
}

fn joined(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

/// What puts the records in order, and whether it is backwards.
fn sorting<'a>(
    asked: &Asked<'_>,
    definition: &Definition,
    plugged: &[Plugged<'a>],
    offers: &'a [Offer],
) -> Result<(Option<&'a Offer>, bool)> {
    let usual = definition.sort.as_ref();
    if let Some(sort) = &asked.wanted.sort {
        let is_usual = usual.is_some_and(|usual| usual.information == sort.information);
        let of_plugs = plugged
            .iter()
            .filter(|one| matches!(one.plug, Plug::Information { .. }));
        let mut shown = of_plugs.filter_map(|one| one.offer);
        let offer = match is_usual {
            true => offer::find(offers, &sort.information).ok(),
            false => shown.find(|offer| offer.key == sort.information),
        };
        let offer = offer.filter(|offer| check::sortable(offer));
        let refused = || Error::invalid(Reason::UnsuitedOrder).on("sort");
        return Ok((Some(offer.ok_or_else(refused)?), sort.descending));
    }
    if let Some(sort) = usual {
        let offer = offer::find(offers, &sort.information).map_err(Error::conflict)?;
        return Ok((Some(offer), sort.descending));
    }
    let by_default = || {
        let sorted: Sorted = asked.component.sorted?;
        let one = plugged.iter().find(|one| one.place == sorted.place)?;
        Some((Some(one.offer?), sorted.descending))
    };
    // By its name: the first information of a type of record tells it.
    Ok(by_default().unwrap_or((offers.first(), false)))
}

/// What a value of the record `t` is sorted by: what people read, not the key that is kept.
/// `ranks`: the keys in order, for the parameter `$2`, when this is what it needs.
async fn order(
    tx: &mut TenantTx,
    offer: &Offer,
    ranks: &mut Option<Vec<String>>,
) -> Result<Option<String>> {
    let Some(value) = offer.single("t") else {
        return Ok(None);
    };
    let keys = match offer.kind {
        Kind::Text => return Ok(Some(format!("lower({value})"))),
        Kind::Person => {
            return Ok(Some(format!(
                "(SELECT lower(m.name) FROM kernel.members m WHERE m.user_id = {value})"
            )));
        }
        Kind::Team => {
            return Ok(Some(format!(
                "(SELECT lower(g.name) FROM kernel.teams g WHERE g.id = {value})"
            )));
        }
        Kind::Number | Kind::Duration | Kind::Date | Kind::Boolean | Kind::Rows | Kind::File => {
            return Ok(Some(value));
        }
        Kind::Choice => offer.choices.keys().map(str::to_owned).collect(),
        Kind::Country => {
            let language = culture::reference(tx).await?.language();
            countries::by_name(tx, language).await?
        }
        Kind::List | Kind::Tree => {
            let list = offer.list.as_deref().unwrap_or_default();
            let mut listed = crm_schemas::listed(tx, list).await?;
            // The place of a value is among those of the same branch: it says nothing here.
            if offer.kind == Kind::Tree {
                let language = culture::reference(tx).await?.language();
                listed.sort_by_cached_key(|one| one.labels.get(language).map(str::to_lowercase));
            }
            listed.into_iter().map(|one| one.key).collect()
        }
    };
    *ranks = Some(keys);
    Ok(Some(format!("array_position($2::text[], ({value})::text)")))
}

/// Several records, in order. The other values are only read for those shown.
fn many(
    (order, descending): (Option<String>, bool),
    limited: String,
    plugged: &[Plugged],
    records: &Records,
) -> String {
    let order = order.unwrap_or("NULL::text".to_owned());
    let descending = if descending { "DESC" } else { "ASC" };
    let values = joined(plugged.iter().map(Plugged::json));
    let (table, from) = (records.table, records.all());
    format!(
        "SELECT t.id, jsonb_build_array({values}) AS values, p.total
         FROM (SELECT t.id, {order} AS place, count(*) OVER () AS total FROM {from}
               ORDER BY place {descending} NULLS LAST, t.id {limited}) p
         JOIN {table} t ON t.id = p.id
         ORDER BY p.place {descending} NULLS LAST, t.id"
    )
}

/// One record, or totals of several.
fn one(plugged: &[Plugged], from: &str) -> String {
    let is_total = |one: &Plugged| matches!(one.plug, Plug::Calculation { .. });
    if plugged.iter().any(is_total) {
        let totals = joined(
            plugged
                .iter()
                .map(|one| format!("to_jsonb({})", one.total())),
        );
        return format!(
            "SELECT NULL::uuid AS id, jsonb_build_array({totals}) AS values, count(*) AS total
             FROM {from}"
        );
    }
    let values = joined(plugged.iter().map(Plugged::json));
    format!(
        "SELECT t.id, jsonb_build_array({values}) AS values, 1::bigint AS total
         FROM {from} LIMIT 1"
    )
}

/// The records by value of the first place.
fn groups(plugged: &[Plugged], limited: String, records: &Records) -> Result<String> {
    let [group, value] = plugged else {
        return Err(Error::Internal("groups need two places".to_owned()));
    };
    let offer = group.offer.ok_or(Error::Internal("no group".to_owned()))?;
    // « Achats » and « achats » are the same.
    let same = match offer.kind {
        Kind::Text => "schemas.plain_label(g.v)",
        _ => "g.v",
    };
    let Records { table, conditions } = records;
    Ok(format!(
        "SELECT NULL::uuid AS id, jsonb_build_array(name, value) AS values,
                count(*) OVER () AS total
         FROM (SELECT min(g.v) AS name, {} AS value FROM {table} t {}
               WHERE {conditions} GROUP BY {same}) found
         ORDER BY value DESC NULLS LAST, name NULLS LAST {limited}",
        value.total(),
        offer.each("t"),
    ))
}

const AVERAGE: (&str, Names) = (
    "average",
    Names::new(
        "En moyenne",
        "On average",
        "De media",
        "Im Durchschnitt",
        "In media",
    ),
);
const LONGEST: (&str, Names) = (
    "longest",
    Names::new(
        "La plus longue",
        "The longest",
        "La más larga",
        "Am längsten",
        "La più lunga",
    ),
);

/// A column that the component adds by itself.
fn duration(key: &str, names: Names) -> Column {
    Column {
        place: key.to_owned(),
        labels: Some(names.into()),
        kind: Kind::Duration,
        sort: None,
        information: None,
        list: None,
        choices: Vec::new(),
        of_choices: Choices::NONE,
        about: Vec::new(),
        added: None,
    }
}

/// Each step of a workflow where time is spent, with that of the records: what each one
/// spent there in all, the time of those that are still there included.
fn times(step: Option<&Offer>, offers: &[Offer], records: &Records) -> String {
    let steps = step.into_iter().flat_map(|step| {
        step.choices.keys().filter_map(|key| {
            let time = measures::beside(&step.key, &format!("{}{key}", measures::TIME))?;
            let time = offer::find(offers, &time).ok()?.single("t")?;
            Some((crm_kernel::quoted(key), time))
        })
    });
    let steps: Vec<_> = steps.collect();
    if steps.is_empty() {
        return format!(
            "SELECT NULL::uuid AS id, '[]'::jsonb AS values, 0::bigint AS total
             FROM {} AND false",
            records.all()
        );
    }
    let numbered = || steps.iter().enumerate();
    let each = joined(numbered().map(|(i, (_, time))| format!("{time} AS t{i}")));
    let totals =
        joined(numbered().map(|(i, _)| format!("round(avg(t{i}), 2) AS a{i}, max(t{i}) AS m{i}")));
    let lines = joined(numbered().map(|(i, (key, _))| format!("({i}, {key}, a{i}, m{i})")));
    format!(
        "SELECT NULL::uuid AS id, jsonb_build_array(s.key, s.average, s.longest) AS values,
                count(*) OVER () AS total
         FROM (SELECT {totals} FROM (SELECT {each} FROM {}) spent) found
             CROSS JOIN LATERAL (VALUES {lines}) s (place, key, average, longest)
         ORDER BY s.place",
        records.all()
    )
}

async fn steps(
    tx: &mut TenantTx,
    asked: &Asked<'_>,
    offers: &[Offer],
    from: &str,
    input: Json<Value>,
) -> Result<Vec<StepView>> {
    let view = |(key, labels): (String, Labels), state| StepView { key, labels, state };
    match &asked.widget.definition.steps {
        None => Ok(Vec::new()),
        Some(Steps::Guards { in_order, steps }) => {
            let guards: Vec<_> = steps.iter().map(|step| step.guard.clone()).collect();
            let (met, theirs) = {
                let conditions =
                    Conditions::load(tx, asked.ctx, asked.catalogue, &guards, 2).await?;
                let object = &asked.widget.object;
                let met: std::result::Result<Vec<_>, _> = guards
                    .iter()
                    .map(|guard| conditions.sql(guard, object, "t"))
                    .collect();
                (met.map_err(Error::conflict)?, conditions.input())
            };
            let sql = format!("SELECT ARRAY[{}] FROM {from} LIMIT 1", met.join(", "));
            let met: Option<Vec<bool>> = sqlx::query_scalar(AssertSqlSafe(sql))
                .bind(input)
                .bind(theirs)
                .fetch_optional(tx.conn())
                .await?;
            let Some(met) = met else {
                return Ok(Vec::new());
            };
            let states = rail::of_conditions(&met, *in_order);
            let steps = steps
                .iter()
                .map(|step| (step.key.clone(), step.labels.clone()));
            Ok(steps
                .zip(states)
                .map(|(step, state)| view(step, state))
                .collect())
        }
        Some(Steps::Choice { information }) => {
            let offer = offer::find(offers, information).map_err(Error::conflict)?;
            let value = offer.single("t").unwrap_or("NULL".to_owned());
            let sql = format!("SELECT ({value})::text FROM {from} LIMIT 1");
            let found: Option<Option<String>> = sqlx::query_scalar(AssertSqlSafe(sql))
                .bind(input)
                .fetch_optional(tx.conn())
                .await?;
            let Some(value) = found else {
                return Ok(Vec::new());
            };
            let steps: Vec<(String, Labels)> = match &offer.list {
                Some(list) => {
                    let listed = crm_schemas::listed(tx, list).await?.into_iter();
                    // One put away only stays where it is used.
                    listed
                        .filter(|one| !one.archived || value.as_ref() == Some(&one.key))
                        .map(|one| (one.key, one.labels))
                        .collect()
                }
                None => (offer.choices.iter())
                    .map(|(key, labels)| (key.to_owned(), labels))
                    .collect(),
            };
            let current = steps
                .iter()
                .position(|(key, _)| value.as_ref() == Some(key));
            let states = rail::of_value(current, steps.len());
            Ok(steps
                .into_iter()
                .zip(states)
                .map(|(step, state)| view(step, state))
                .collect())
        }
    }
}
