//! What a field that is worked out is made of: a sequence of pieces, as people put them one
//! after the other. Here it is read, checked, and turned into SQL. Where it is used is in
//! [`crate::calculated`].
//!
//! Anything missing gives nothing: no value is ever made up. The only exception is a field
//! that counts for zero when it is empty, because someone said so.

use crm_kernel::{Error, Reason as Common, Result, quoted};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::rules;
use crate::{MAX_TEXT, Reason};

/// Pieces of a formula at most, those inside others included.
const MAX_PIECES: usize = 200;
/// Conditions and functions inside others.
const MAX_DEPTH: usize = 6;
/// Decimals that a rounding can leave.
const MAX_DECIMALS: usize = 10;
/// Of the texts typed in a formula.
const MAX_LITERAL: usize = 500;

/// What a value is, for the signs and the functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormulaKind")]
pub enum Kind {
    Text,
    Number,
    Date,
    YesNo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormulaSign")]
pub enum Sign {
    Plus,
    Minus,
    Times,
    Divided,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormulaFunctionName")]
pub enum Function {
    /// A number, then how many decimals are left.
    Round,
    Smallest,
    Largest,
    /// Texts and numbers, one after the other.
    Join,
    AddDays,
    AddMonths,
    /// From the first date to the second one.
    DaysBetween,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormulaComparison")]
pub enum Comparison {
    Is,
    IsNot,
    Above,
    AtLeast,
    Below,
    AtMost,
    Empty,
    Filled,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "FormulaCondition")]
pub enum When {
    Guard {
        guard: String,
    },
    Compare {
        left: Vec<Piece>,
        is: Comparison,
        /// Nothing for `empty` and `filled`.
        #[serde(default)]
        right: Vec<Piece>,
    },
}

/// What the records that lead here are worth together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormulaGathering")]
pub enum Gathering {
    Count,
    Sum,
    Average,
    Smallest,
    Largest,
    /// The first date.
    First,
    Last,
}

/// The records that lead here, and what to do with them. Alone in its formula.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "FormulaRelated")]
pub struct Related {
    /// Their table: `m_sales.order`, or `m_sales.order.lines`.
    pub from: String,
    /// Their link that leads here, or `record` for the rows of the record itself.
    pub link: String,
    /// Only those that meet it.
    #[serde(default)]
    pub guard: Option<String>,
    pub gathering: Gathering,
    /// What is read there. Nothing when they are counted.
    #[serde(default)]
    pub of: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, rename = "FormulaPiece")]
pub enum Piece {
    Field {
        /// The link that leads to the record that has it. None for the record itself.
        #[serde(default)]
        link: Option<String>,
        /// `name`, or `extended.size` for a property.
        key: String,
        /// Empty, it counts for zero, or for no letter. Otherwise there is no result.
        #[serde(default)]
        empty_is_zero: bool,
    },
    /// As it was typed: `0.1` is one tenth, and nothing else.
    Number {
        value: String,
    },
    Text {
        value: String,
    },
    Date {
        value: String,
    },
    Today,
    YesNo {
        value: bool,
    },
    Sign {
        sign: Sign,
    },
    Open,
    Close,
    If {
        when: When,
        then: Vec<Self>,
        otherwise: Vec<Self>,
    },
    Function {
        name: Function,
        of: Vec<Vec<Self>>,
    },
    Related(Related),
}

/// A field that a formula reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Read {
    pub link: Option<String>,
    pub key: String,
}

/// What a formula finds around it.
pub trait Around {
    /// The kind of a field, and where its value is in SQL.
    fn field(&self, read: &Read) -> Option<(Kind, String)>;
    /// The condition of a guard, in SQL. Never NULL.
    fn guard(&self, key: &str) -> Option<String>;
    /// The records that lead here. None when there is no such link.
    fn related(&self, related: &Related) -> Option<Rows>;
}

/// Rows of somewhere else, in SQL.
pub struct Rows {
    /// What follows FROM, with what they have to be.
    pub from: String,
    /// What is read of each one, if it is there.
    pub value: Option<(Kind, String)>,
}

/// The day it is where the company is.
pub const TODAY: &str = "(now() AT TIME ZONE (SELECT timezone FROM kernel.settings))::date";

fn walk<'a>(pieces: &'a [Piece], see: &mut dyn FnMut(&'a Piece)) {
    for piece in pieces {
        see(piece);
        match piece {
            Piece::If {
                when,
                then,
                otherwise,
            } => {
                if let When::Compare { left, right, .. } = when {
                    walk(left, see);
                    walk(right, see);
                }
                walk(then, see);
                walk(otherwise, see);
            }
            Piece::Function { of, .. } => of.iter().for_each(|one| walk(one, see)),
            _ => {}
        }
    }
}

/// The fields that it reads, each one once, in order.
pub fn reads(pieces: &[Piece]) -> Vec<Read> {
    let mut all: Vec<Read> = Vec::new();
    walk(pieces, &mut |piece| {
        if let Piece::Field { link, key, .. } = piece {
            let read = Read {
                link: link.clone(),
                key: key.clone(),
            };
            if !all.contains(&read) {
                all.push(read);
            }
        }
    });
    all
}

/// Those that count for zero each time they are read: they are never missing.
pub fn never_missing(pieces: &[Piece], read: &Read) -> bool {
    let mut all = true;
    walk(pieces, &mut |piece| {
        if let Piece::Field {
            link,
            key,
            empty_is_zero,
        } = piece
            && (link, key) == (&read.link, &read.key)
        {
            all &= empty_is_zero;
        }
    });
    all
}

/// The records that lead here, when this is what it is about.
pub fn related(pieces: &[Piece]) -> Option<&Related> {
    match pieces {
        [Piece::Related(related)] => Some(related),
        _ => None,
    }
}

/// The guards that it asks of its own record.
pub fn guards(pieces: &[Piece]) -> Vec<&str> {
    let mut all: Vec<&str> = Vec::new();
    walk(pieces, &mut |piece| {
        if let Piece::If {
            when: When::Guard { guard },
            ..
        } = piece
            && !all.contains(&guard.as_str())
        {
            all.push(guard);
        }
    });
    all
}

/// Whether the result changes with the day.
pub fn is_daily(pieces: &[Piece]) -> bool {
    let mut daily = false;
    walk(pieces, &mut |piece| daily |= *piece == Piece::Today);
    daily
}

/// What a formula gives, in SQL. What is refused tells the piece: `formula[2].then[0]`.
pub fn compile(pieces: &[Piece], path: &str, around: &dyn Around) -> Result<(Kind, String)> {
    let mut count = 0;
    walk(pieces, &mut |_| count += 1);
    if count > MAX_PIECES {
        return Err(Error::invalid(Reason::TooManyItems { max: MAX_PIECES }).on(path));
    }
    if pieces.is_empty() {
        return Err(Error::invalid(Common::Required).on(path));
    }
    let Value { kind, sql } = Reader::read(pieces, path, 0, around)?;
    // Always within what a field can have, so that saving a record never fails for it.
    let kept = match kind {
        Kind::Number => "CASE WHEN abs(v) < 1e300 THEN trim_scale(round(v, 30)) END".to_owned(),
        Kind::Text => format!("NULLIF(btrim(left(v, {MAX_TEXT})), '')"),
        Kind::Date | Kind::YesNo => "v".to_owned(),
    };
    // `OFFSET 0`: PostgreSQL would work it out again at each place that has `v`.
    Ok((
        kind,
        format!("(SELECT {kept} FROM (SELECT {sql} AS v OFFSET 0) q)"),
    ))
}

struct Value {
    kind: Kind,
    sql: String,
}

impl Value {
    fn new(kind: Kind, sql: String) -> Self {
        Self { kind, sql }
    }
}

/// Reads a sequence from left to right: × and ÷ come before + and −.
struct Reader<'a> {
    pieces: &'a [Piece],
    path: &'a str,
    depth: usize,
    around: &'a dyn Around,
    at: usize,
}

impl<'a> Reader<'a> {
    fn read(
        pieces: &'a [Piece],
        path: &'a str,
        depth: usize,
        around: &'a dyn Around,
    ) -> Result<Value> {
        if depth > MAX_DEPTH {
            return Err(Error::invalid(Reason::FormulaTooDeep).on(path));
        }
        let mut reader = Self {
            pieces,
            path,
            depth,
            around,
            at: 0,
        };
        let value = reader.sum()?;
        match reader.next() {
            None => Ok(value),
            Some(Piece::Close) => Err(reader.refused(Reason::FormulaParenthesis)),
            Some(_) => Err(reader.refused(Reason::FormulaSignMissing)),
        }
    }

    fn next(&self) -> Option<&'a Piece> {
        self.pieces.get(self.at)
    }

    fn place(&self, at: usize) -> String {
        format!("{}[{at}]", self.path)
    }

    /// About the piece that comes next, or the last one.
    fn refused(&self, reason: Reason) -> Error {
        let last = self.pieces.len().saturating_sub(1);
        Error::invalid(reason).on(self.place(self.at.min(last)))
    }

    fn inside(&self, pieces: &'a [Piece], at: usize, name: &str) -> Result<Value> {
        let path = format!("{}.{name}", self.place(at));
        if pieces.is_empty() {
            return Err(Error::invalid(Reason::FormulaValueMissing).on(path));
        }
        // What is inside says where it is by itself.
        Reader::read(pieces, &path, self.depth + 1, self.around)
    }

    fn sum(&mut self) -> Result<Value> {
        let mut value = self.product()?;
        while let Some(Piece::Sign { sign }) = self.next()
            && matches!(sign, Sign::Plus | Sign::Minus)
        {
            let at = self.at;
            self.at += 1;
            let other = self.product()?;
            value = self.signed(at, *sign, value, other)?;
        }
        Ok(value)
    }

    fn product(&mut self) -> Result<Value> {
        let mut value = self.one()?;
        while let Some(Piece::Sign { sign }) = self.next()
            && matches!(sign, Sign::Times | Sign::Divided)
        {
            let at = self.at;
            self.at += 1;
            let other = self.one()?;
            value = self.signed(at, *sign, value, other)?;
        }
        Ok(value)
    }

    fn signed(&self, at: usize, sign: Sign, left: Value, right: Value) -> Result<Value> {
        if (left.kind, right.kind) != (Kind::Number, Kind::Number) {
            let (left, right) = (left.kind, right.kind);
            let reason = Reason::FormulaNotNumbers { left, right };
            return Err(Error::invalid(reason).on(self.place(at)));
        }
        let (left, right) = (left.sql, right.sql);
        let sql = match sign {
            Sign::Plus => format!("({left} + {right})"),
            Sign::Minus => format!("({left} - {right})"),
            Sign::Times => format!("({left} * {right})"),
            Sign::Divided => format!("({left} / NULLIF({right}, 0))"),
        };
        Ok(Value::new(Kind::Number, sql))
    }

    fn one(&mut self) -> Result<Value> {
        let at = self.at;
        let Some(piece) = self.next() else {
            return Err(self.refused(Reason::FormulaValueMissing));
        };
        if matches!(
            piece,
            Piece::Close
                | Piece::Sign {
                    sign: Sign::Plus | Sign::Times | Sign::Divided
                }
        ) {
            return Err(self.refused(Reason::FormulaValueMissing));
        }
        self.at += 1;
        let place = self.place(at);
        let refused = |reason: Reason| Error::invalid(reason).on(place.as_str());
        Ok(match piece {
            Piece::Sign { .. } => {
                let of = self.one()?;
                if of.kind != Kind::Number {
                    let (expected, found) = (Kind::Number, of.kind);
                    let reason = Reason::FormulaKind { expected, found };
                    return Err(Error::invalid(reason).on(self.place(at + 1)));
                }
                Value::new(Kind::Number, format!("(- {})", of.sql))
            }
            Piece::Open => {
                let value = self.sum()?;
                match self.next() {
                    Some(Piece::Close) => self.at += 1,
                    Some(_) => return Err(self.refused(Reason::FormulaSignMissing)),
                    None => return Err(refused(Reason::FormulaParenthesis)),
                }
                value
            }
            Piece::Field {
                link,
                key,
                empty_is_zero,
            } => {
                let read = Read {
                    link: link.clone(),
                    key: key.clone(),
                };
                let (kind, sql) =
                    (self.around.field(&read)).ok_or_else(|| refused(Reason::UnknownProperty))?;
                let sql = match (empty_is_zero, kind) {
                    (false, _) => sql,
                    (true, Kind::Number) => format!("COALESCE({sql}, 0)"),
                    (true, Kind::Text) => format!("COALESCE({sql}, '')"),
                    (true, found) => {
                        let expected = Kind::Number;
                        return Err(refused(Reason::FormulaKind { expected, found }));
                    }
                };
                Value::new(kind, sql)
            }
            Piece::Number { value } => {
                let number = number(value).ok_or_else(|| refused(Reason::NumberExpected))?;
                Value::new(Kind::Number, format!("'{number}'::numeric"))
            }
            Piece::Text { value } => {
                if value.chars().count() > MAX_LITERAL {
                    let max = MAX_LITERAL;
                    return Err(Error::invalid(Common::TooLong { max }).on(self.place(at)));
                }
                if value.chars().any(char::is_control) {
                    return Err(Error::invalid(Common::ForbiddenCharacter).on(self.place(at)));
                }
                Value::new(Kind::Text, format!("{}::text", quoted(value)))
            }
            Piece::Date { value } => {
                let date = rules::date(&value.as_str().into());
                let date = date.ok_or_else(|| refused(Reason::DateExpected))?;
                Value::new(Kind::Date, format!("'{date}'::date"))
            }
            Piece::Today => Value::new(Kind::Date, TODAY.to_owned()),
            Piece::YesNo { value } => Value::new(Kind::YesNo, value.to_string()),
            Piece::If {
                when,
                then,
                otherwise,
            } => self.choice(at, when, then, otherwise)?,
            Piece::Function { name, of } => self.call(at, *name, of)?,
            Piece::Related(related) => self.gathered(at, related)?,
            Piece::Close => return Err(refused(Reason::FormulaValueMissing)),
        })
    }

    fn gathered(&self, at: usize, related: &Related) -> Result<Value> {
        let place = self.place(at);
        if self.depth > 0 || self.pieces.len() > 1 {
            return Err(Error::invalid(Reason::FormulaPieces).on(place));
        }
        let unknown = |name: &str| Error::invalid(Reason::UnknownProperty).on(name);
        let rows = self.around.related(related);
        let rows = rows.ok_or_else(|| unknown(&format!("{place}.from")))?;
        let select = |what: &str| format!("(SELECT {what} FROM {})", rows.from);
        let (expected, sql) = match related.gathering {
            Gathering::Count => {
                return Ok(Value::new(Kind::Number, select("count(*)::numeric")));
            }
            Gathering::Sum => (Kind::Number, "COALESCE(sum({}), 0)"),
            Gathering::Average => (Kind::Number, "avg({})"),
            Gathering::Smallest => (Kind::Number, "min({})"),
            Gathering::Largest => (Kind::Number, "max({})"),
            Gathering::First => (Kind::Date, "min({})"),
            Gathering::Last => (Kind::Date, "max({})"),
        };
        let of = format!("{place}.of");
        if related.of.is_none() {
            return Err(Error::invalid(Common::Required).on(of));
        }
        let (found, value) = rows.value.as_ref().ok_or_else(|| unknown(&of))?;
        if *found != expected {
            let found = *found;
            return Err(Error::invalid(Reason::FormulaKind { expected, found }).on(of));
        }
        Ok(Value::new(expected, select(&sql.replace("{}", value))))
    }

    fn choice(
        &self,
        at: usize,
        when: &'a When,
        then: &'a [Piece],
        otherwise: &'a [Piece],
    ) -> Result<Value> {
        let when = match when {
            When::Guard { guard } => (self.around.guard(guard))
                .ok_or_else(|| Error::invalid(Reason::UnknownGuard))
                .map_err(|error| error.on(format!("{}.when.guard", self.place(at))))?,
            When::Compare { left, is, right } => self.compared(at, left, *is, right)?,
        };
        let then = self.inside(then, at, "then")?;
        let other = self.inside(otherwise, at, "otherwise")?;
        if then.kind != other.kind {
            let (expected, found) = (then.kind, other.kind);
            let place = format!("{}.otherwise", self.place(at));
            return Err(Error::invalid(Reason::FormulaKind { expected, found }).on(place));
        }
        let sql = format!(
            "(CASE WHEN {when} THEN {} ELSE {} END)",
            then.sql, other.sql
        );
        Ok(Value::new(then.kind, sql))
    }

    /// As for the guards, what is empty is neither the same as anything, nor different.
    fn compared(
        &self,
        at: usize,
        left: &'a [Piece],
        is: Comparison,
        right: &'a [Piece],
    ) -> Result<String> {
        let left = self.inside(left, at, "when.left")?;
        let place = |name: &str| format!("{}.when.{name}", self.place(at));
        let sign = match is {
            Comparison::Empty => return Ok(format!("({} IS NULL)", left.sql)),
            Comparison::Filled => return Ok(format!("({} IS NOT NULL)", left.sql)),
            Comparison::Is => "=",
            Comparison::IsNot => "<>",
            Comparison::Above => ">",
            Comparison::AtLeast => ">=",
            Comparison::Below => "<",
            Comparison::AtMost => "<=",
        };
        let ordered = matches!(left.kind, Kind::Number | Kind::Date);
        if !ordered && !matches!(is, Comparison::Is | Comparison::IsNot) {
            let (expected, found) = (Kind::Number, left.kind);
            return Err(Error::invalid(Reason::FormulaKind { expected, found }).on(place("left")));
        }
        let right = self.inside(right, at, "when.right")?;
        if left.kind != right.kind {
            let (expected, found) = (left.kind, right.kind);
            return Err(Error::invalid(Reason::FormulaKind { expected, found }).on(place("right")));
        }
        // Capitals and accents make no difference, as for the guards.
        let plain = |sql: String| match left.kind {
            Kind::Text => format!("schemas.plain_label({sql})"),
            _ => sql,
        };
        let (left, right) = (plain(left.sql), plain(right.sql));
        Ok(format!("COALESCE({left} {sign} {right}, false)"))
    }

    fn call(&self, at: usize, name: Function, of: &'a [Vec<Piece>]) -> Result<Value> {
        let (least, most) = match name {
            Function::Round | Function::AddDays | Function::AddMonths | Function::DaysBetween => {
                (2, 2)
            }
            Function::Smallest | Function::Largest => (2, MAX_PIECES),
            Function::Join => (1, MAX_PIECES),
        };
        if !(least..=most).contains(&of.len()) {
            return Err(Error::invalid(Reason::FormulaValueMissing).on(self.place(at)));
        }
        let given = of.iter().enumerate();
        let given = given.map(|(rank, one)| self.inside(one, at, &format!("of[{rank}]")));
        let given: Vec<Value> = given.collect::<Result<_>>()?;
        let expect = |rank: usize, kinds: &[Kind]| {
            let found = given[rank].kind;
            match kinds.contains(&found) {
                true => Ok(given[rank].sql.as_str()),
                false => {
                    let place = format!("{}.of[{rank}]", self.place(at));
                    let expected = kinds[0];
                    Err(Error::invalid(Reason::FormulaKind { expected, found }).on(place))
                }
            }
        };
        Ok(match name {
            Function::Round => {
                let decimals = match of[1].as_slice() {
                    [Piece::Number { value }] => value.parse().ok(),
                    _ => None,
                };
                let decimals = decimals.filter(|decimals: &usize| *decimals <= MAX_DECIMALS);
                let Some(decimals) = decimals else {
                    let max = MAX_DECIMALS.try_into().unwrap_or(i64::MAX);
                    let place = format!("{}.of[1]", self.place(at));
                    return Err(Error::invalid(Common::OutOfRange { min: 0, max }).on(place));
                };
                let number = expect(0, &[Kind::Number])?;
                Value::new(Kind::Number, format!("round({number}, {decimals})"))
            }
            Function::Smallest | Function::Largest => {
                let first = given[0].kind;
                let kind = match first {
                    Kind::Date => Kind::Date,
                    _ => Kind::Number,
                };
                let all = (0..given.len()).map(|rank| expect(rank, &[kind]));
                let all: Vec<_> = all
                    .map(|one| Ok(format!("({})", one?)))
                    .collect::<Result<_>>()?;
                let least = match name {
                    Function::Smallest => "min",
                    _ => "max",
                };
                // Without one of them, nobody knows.
                let sql = format!(
                    "(SELECT CASE WHEN count(x.v) = {} THEN {least}(x.v) END FROM (VALUES {}) x (v))",
                    all.len(),
                    all.join(", ")
                );
                Value::new(kind, sql)
            }
            Function::Join => {
                let all = (0..given.len()).map(|rank| {
                    let sql = expect(rank, &[Kind::Text, Kind::Number])?;
                    Ok(match given[rank].kind {
                        Kind::Number => format!("trim_scale({sql})::text"),
                        _ => sql.to_owned(),
                    })
                });
                let all: Vec<_> = all.collect::<Result<_>>()?;
                Value::new(Kind::Text, format!("({})", all.join(" || ")))
            }
            Function::AddDays | Function::AddMonths => {
                let date = expect(0, &[Kind::Date])?;
                let count = expect(1, &[Kind::Number])?;
                let (most, added) = match name {
                    Function::AddDays => (1_000_000, "p.d + trunc(p.n)::int"),
                    _ => (
                        12_000,
                        "(p.d + make_interval(months => trunc(p.n)::int))::date",
                    ),
                };
                // Out of these years, no field takes it.
                let sql = format!(
                    "(SELECT CASE WHEN m.d BETWEEN '0001-01-01' AND '9999-12-31' THEN m.d END
                      FROM (SELECT CASE WHEN abs(p.n) <= {most} THEN {added} END AS d
                            FROM (SELECT {date} AS d, {count} AS n) p) m)"
                );
                Value::new(Kind::Date, sql)
            }
            Function::DaysBetween => {
                let from = expect(0, &[Kind::Date])?;
                let to = expect(1, &[Kind::Date])?;
                Value::new(Kind::Number, format!("({to} - {from})::numeric"))
            }
        })
    }
}

/// A number as someone types it, with a point.
fn number(text: &str) -> Option<&str> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, decimals) = match digits.split_once('.') {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (digits, None),
    };
    let fits =
        |part: &str| (1..=30).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    (fits(whole) && decimals.is_none_or(fits)).then_some(text)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value as Json, json};

    use super::*;

    struct Sheet;

    impl Around for Sheet {
        fn field(&self, read: &Read) -> Option<(Kind, String)> {
            let kind = match read.key.as_str() {
                "extended.quantity" | "extended.price" | "extended.discount" => Kind::Number,
                "name" => Kind::Text,
                "extended.start" | "extended.end" => Kind::Date,
                "extended.paid" => Kind::YesNo,
                _ => return None,
            };
            let key = read.key.replace("extended.", "");
            let link = read.link.as_deref().unwrap_or("r");
            Some((kind, format!("{link}.{key}")))
        }

        fn guard(&self, key: &str) -> Option<String> {
            (key == "big").then(|| "BIG".to_owned())
        }

        fn related(&self, related: &Related) -> Option<Rows> {
            (related.from == "orders").then(|| Rows {
                from: "orders g".to_owned(),
                value: match related.of.as_deref() {
                    Some("total") => Some((Kind::Number, "g.total".to_owned())),
                    Some("day") => Some((Kind::Date, "g.day".to_owned())),
                    _ => None,
                },
            })
        }
    }

    fn gathering(gathering: &str, of: Option<&str>) -> Json {
        json!({ "kind": "related", "from": "orders", "link": "account",
                "gathering": gathering, "of": of })
    }

    #[test]
    fn none_is_zero_for_a_sum_and_nothing_for_an_average() {
        for (name, of, kind, expected) in [
            ("count", None, Kind::Number, "count(*)::numeric"),
            (
                "sum",
                Some("total"),
                Kind::Number,
                "COALESCE(sum(g.total), 0)",
            ),
            ("average", Some("total"), Kind::Number, "avg(g.total)"),
            ("last", Some("day"), Kind::Date, "max(g.day)"),
        ] {
            let found = sql(json!([gathering(name, of)]));
            assert_eq!(found, (kind, format!("(SELECT {expected} FROM orders g)")));
        }
    }

    #[test]
    fn what_is_gathered_is_alone_and_of_the_right_kind() {
        let sum = gathering("sum", Some("total"));
        let mut elsewhere = sum.clone();
        elsewhere["from"] = json!("nowhere");
        for (of, expected) in [
            (
                json!([sum, sign("plus"), number("1")]),
                at("formula[0]", "formula_pieces"),
            ),
            (
                json!([{ "kind": "function", "name": "round", "of": [[sum], [number("2")]] }]),
                at("formula[0].of[0][0]", "formula_pieces"),
            ),
            (
                json!([gathering("sum", None)]),
                at("formula[0].of", "required"),
            ),
            (
                json!([gathering("sum", Some("day"))]),
                at("formula[0].of", "formula_kind"),
            ),
            (
                json!([gathering("first", Some("nothing"))]),
                at("formula[0].of", "unknown_property"),
            ),
            (
                json!([elsewhere]),
                at("formula[0].from", "unknown_property"),
            ),
        ] {
            assert_eq!(refusal(of), expected);
        }
    }

    fn pieces(pieces: Json) -> Vec<Piece> {
        serde_json::from_value(pieces).unwrap()
    }

    fn field(key: &str) -> Json {
        json!({ "kind": "field", "key": key })
    }

    fn sign(sign: &str) -> Json {
        json!({ "kind": "sign", "sign": sign })
    }

    fn number(value: &str) -> Json {
        json!({ "kind": "number", "value": value })
    }

    /// Without what keeps the result within bounds.
    fn sql(of: Json) -> (Kind, String) {
        let pieces = pieces(of);
        let Value { kind, sql } = Reader::read(&pieces, "formula", 0, &Sheet).unwrap();
        (kind, sql)
    }

    fn refusal(of: Json) -> (String, String) {
        let error = compile(&pieces(of), "formula", &Sheet).unwrap_err();
        let field = error.field().unwrap_or_default().to_owned();
        let told = Json::Object(error.told());
        (
            field,
            told["reason"].as_str().unwrap_or_default().to_owned(),
        )
    }

    fn at(place: &str, reason: &str) -> (String, String) {
        (place.to_owned(), reason.to_owned())
    }

    #[test]
    fn times_comes_before_minus() {
        let of = json!([
            field("extended.quantity"),
            sign("times"),
            field("extended.price"),
            sign("minus"),
            field("extended.discount"),
        ]);
        let expected = "((r.quantity * r.price) - r.discount)";
        assert_eq!(sql(of), (Kind::Number, expected.to_owned()));
        let of = json!([
            number("10"),
            sign("minus"),
            number("2"),
            sign("minus"),
            { "kind": "open" },
            number("0.1"),
            sign("plus"),
            sign("minus"),
            number("3"),
            { "kind": "close" },
        ]);
        let expected = "(('10'::numeric - '2'::numeric) - ('0.1'::numeric + (- '3'::numeric)))";
        assert_eq!(sql(of).1, expected);
    }

    #[test]
    fn nothing_is_divided_by_zero() {
        let of = json!([
            field("extended.price"),
            sign("divided"),
            field("extended.quantity")
        ]);
        assert_eq!(sql(of).1, "(r.price / NULLIF(r.quantity, 0))");
    }

    #[test]
    fn an_empty_field_only_counts_for_zero_when_it_is_said() {
        let zero = json!({ "kind": "field", "key": "extended.price", "empty_is_zero": true });
        assert_eq!(sql(json!([zero])).1, "COALESCE(r.price, 0)");
        let of = pieces(json!([zero, sign("plus"), field("extended.discount")]));
        let missing = reads(&of).into_iter().map(|read| never_missing(&of, &read));
        assert_eq!(missing.collect::<Vec<_>>(), [true, false]);
        let of = json!({ "kind": "field", "key": "extended.start", "empty_is_zero": true });
        assert_eq!(refusal(json!([of])), at("formula[0]", "formula_kind"));
    }

    #[test]
    fn what_does_not_hold_tells_where() {
        for (of, expected) in [
            (json!([]), at("formula", "required")),
            (
                json!([field("name"), sign("plus"), field("extended.price")]),
                at("formula[1]", "formula_not_numbers"),
            ),
            (
                json!([field("extended.price"), sign("times")]),
                at("formula[1]", "formula_value_missing"),
            ),
            (
                json!([field("extended.price"), number("2")]),
                at("formula[1]", "formula_sign_missing"),
            ),
            (
                json!([{ "kind": "open" }, number("2")]),
                at("formula[0]", "formula_parenthesis"),
            ),
            (
                json!([number("2"), { "kind": "close" }]),
                at("formula[1]", "formula_parenthesis"),
            ),
            (
                json!([number("2"), sign("plus"), field("extended.gone")]),
                at("formula[2]", "unknown_property"),
            ),
            (json!([number("1e5")]), at("formula[0]", "number_expected")),
            (
                json!([{ "kind": "date", "value": "2026-02-30" }]),
                at("formula[0]", "date_expected"),
            ),
        ] {
            assert_eq!(refusal(of.clone()), expected, "{of}");
        }
    }

    #[test]
    fn a_choice_gives_the_same_kind_either_way() {
        let guard = json!({ "kind": "guard", "guard": "big" });
        let of = |otherwise: Json| {
            json!([{
                "kind": "if", "when": guard, "then": [number("1")], "otherwise": [otherwise],
            }])
        };
        let expected = "(CASE WHEN BIG THEN '1'::numeric ELSE r.price END)";
        assert_eq!(sql(of(field("extended.price"))).1, expected);
        let refused = at("formula[0].otherwise", "formula_kind");
        assert_eq!(refusal(of(field("name"))), refused);
        let refused = at("formula[0].otherwise[0]", "unknown_property");
        assert_eq!(refusal(of(field("other"))), refused);
    }

    #[test]
    fn two_values_are_compared() {
        let of = |left: Json, is: &str, right: Json| {
            json!([{
                "kind": "if",
                "when": { "kind": "compare", "left": left, "is": is, "right": right },
                "then": [{ "kind": "yes_no", "value": true }],
                "otherwise": [{ "kind": "yes_no", "value": false }],
            }])
        };
        let (kind, found) = sql(of(
            json!([field("extended.end")]),
            "below",
            json!([{ "kind": "today" }]),
        ));
        assert_eq!(kind, Kind::YesNo);
        let expected =
            format!("(CASE WHEN COALESCE(r.end < {TODAY}, false) THEN true ELSE false END)");
        assert_eq!(found, expected);
        let text = json!([{ "kind": "text", "value": "l'Été" }]);
        let (_, found) = sql(of(json!([field("name")]), "is", text.clone()));
        assert!(
            found.contains("schemas.plain_label(r.name) = schemas.plain_label('l''Été'::text)")
        );
        let refused = at("formula[0].when.left", "formula_kind");
        assert_eq!(refusal(of(json!([field("name")]), "above", text)), refused);
        let (_, found) = sql(of(json!([field("extended.price")]), "empty", json!([])));
        assert!(found.starts_with("(CASE WHEN (r.price IS NULL)"));
    }

    #[test]
    fn functions_take_what_they_can() {
        let call = |name: &str, of: Json| json!([{ "kind": "function", "name": name, "of": of }]);
        let price = json!([field("extended.price")]);
        let (start, end) = (
            json!([field("extended.start")]),
            json!([field("extended.end")]),
        );
        let found = sql(call("round", json!([price, [number("2")]])));
        assert_eq!(found, (Kind::Number, "round(r.price, 2)".to_owned()));
        let refused = at("formula[0].of[1]", "out_of_range");
        assert_eq!(
            refusal(call("round", json!([price, [number("11")]]))),
            refused
        );
        assert_eq!(refusal(call("round", json!([price, price]))), refused);
        let found = sql(call("days_between", json!([start, end])));
        assert_eq!(
            found,
            (Kind::Number, "(r.end - r.start)::numeric".to_owned())
        );
        assert_eq!(sql(call("smallest", json!([start, end]))).0, Kind::Date);
        let refused = at("formula[0].of[1]", "formula_kind");
        assert_eq!(refusal(call("largest", json!([price, end]))), refused);
        let refused = at("formula[0]", "formula_value_missing");
        assert_eq!(refusal(call("largest", json!([price]))), refused);
        let found = sql(call(
            "join",
            json!([[field("name")], [{ "kind": "text", "value": " n° " }], price]),
        ));
        let expected = "(r.name || ' n° '::text || trim_scale(r.price)::text)";
        assert_eq!(found, (Kind::Text, expected.to_owned()));
        assert_eq!(
            sql(call("add_months", json!([start, [number("1")]]))).0,
            Kind::Date
        );
    }

    #[test]
    fn a_formula_has_an_end() {
        let mut deep = json!([number("1")]);
        for _ in 0..=MAX_DEPTH {
            deep = json!([{ "kind": "function", "name": "round", "of": [deep, [number("0")]] }]);
        }
        assert_eq!(refusal(deep).1, "formula_too_deep");
        let mut long = vec![number("1")];
        for _ in 0..MAX_PIECES {
            long.extend([sign("plus"), number("1")]);
        }
        assert_eq!(refusal(json!(long)), at("formula", "too_many_items"));
    }

    #[test]
    fn what_it_needs_is_told() {
        let of = pieces(json!([
            { "kind": "if", "when": { "kind": "guard", "guard": "big" },
              "then": [{ "kind": "field", "link": "extended.product", "key": "extended.price" }],
              "otherwise": [field("extended.price")] },
            sign("plus"),
            field("extended.price"),
        ]));
        let found = reads(&of);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].link.as_deref(), Some("extended.product"));
        assert_eq!(guards(&of), ["big"]);
        assert!(!is_daily(&of));
        assert!(is_daily(&[Piece::Today]));
    }
}
