//! The SQL of a filter. Every value is a parameter; only names of columns that the program
//! may read are in the text.

use odata_params::filters::{CompareOperator, Expr, Value, parse_str};

use crate::refused::{Result, invalid, no_column, unsupported};
use crate::tables::{Table, Type};

/// The values of a query, all given as texts that the SQL reads as what they are.
#[derive(Debug, Default)]
pub struct Values(pub Vec<String>);

impl Values {
    /// How the text names a new one.
    pub fn add(&mut self, value: impl Into<String>, kind: Type) -> String {
        self.0.push(value.into());
        format!("${}::text::{}", self.0.len(), sql_type(kind))
    }
}

pub fn sql_type(kind: Type) -> &'static str {
    match kind {
        Type::Text => "text",
        Type::Number => "numeric",
        Type::Integer => "integer",
        Type::Boolean => "boolean",
        Type::Date => "date",
        Type::Moment => "timestamptz",
        Type::Id => "uuid",
    }
}

/// What an expression gives.
struct Operand {
    sql: String,
    /// None for `null`.
    kind: Option<Type>,
    /// A literal text can be the identifier that it is compared with.
    literal: Option<String>,
}

impl Operand {
    fn new(sql: String, kind: Type) -> Self {
        Self {
            sql,
            kind: Some(kind),
            literal: None,
        }
    }
}

/// The condition for the rows of a table, whose names start with `prefix` in the query.
pub fn condition(table: &Table, prefix: &str, filter: &str, values: &mut Values) -> Result<String> {
    let parsed =
        parse_str(filter).map_err(|error| invalid(format!("$filter cannot be read: {error}")))?;
    let mut writer = Writer {
        table,
        prefix,
        values,
    };
    writer.test(&parsed)
}

struct Writer<'a> {
    table: &'a Table,
    prefix: &'a str,
    values: &'a mut Values,
}

impl Writer<'_> {
    /// True or false, never NULL: `not` would leave out what has no value.
    fn test(&mut self, expression: &Expr) -> Result<String> {
        Ok(match expression {
            Expr::Or(one, other) => format!("({} OR {})", self.test(one)?, self.test(other)?),
            Expr::And(one, other) => format!("({} AND {})", self.test(one)?, self.test(other)?),
            Expr::Not(one) => format!("(NOT {})", self.test(one)?),
            Expr::Compare(one, operator, other) => self.comparison(one, *operator, other)?,
            Expr::In(one, among) => {
                if among.is_empty() {
                    return Err(invalid("'in' needs at least one value."));
                }
                let tests = among.iter().map(|other| {
                    let equal = CompareOperator::Equal;
                    self.comparison(one, equal, other)
                });
                let tests = tests.collect::<Result<Vec<_>>>()?;
                format!("({})", tests.join(" OR "))
            }
            one => {
                let operand = self.operand(one)?;
                if operand.kind != Some(Type::Boolean) {
                    return Err(invalid("A condition of $filter is neither true nor false."));
                }
                format!("COALESCE({}, false)", operand.sql)
            }
        })
    }

    fn comparison(
        &mut self,
        one: &Expr,
        operator: CompareOperator,
        other: &Expr,
    ) -> Result<String> {
        let (one, other) = (self.operand(one)?, self.operand(other)?);
        let (one, other) = self.suited(one, other)?;
        let (a, b) = (&one.sql, &other.sql);
        Ok(match (operator, one.kind, other.kind) {
            (CompareOperator::Equal, Some(_), None) => format!("({a} IS NULL)"),
            (CompareOperator::Equal, None, Some(_)) => format!("({b} IS NULL)"),
            (CompareOperator::NotEqual, Some(_), None) => format!("({a} IS NOT NULL)"),
            (CompareOperator::NotEqual, None, Some(_)) => format!("({b} IS NOT NULL)"),
            (CompareOperator::Equal, ..) => format!("({a} IS NOT DISTINCT FROM {b})"),
            (CompareOperator::NotEqual, ..) => format!("({a} IS DISTINCT FROM {b})"),
            (order, ..) => {
                let sign = match order {
                    CompareOperator::GreaterThan => ">",
                    CompareOperator::GreaterOrEqual => ">=",
                    CompareOperator::LessThan => "<",
                    _ => "<=",
                };
                format!("COALESCE({a} {sign} {b}, false)")
            }
        })
    }

    /// Refuses to compare what is not of the same kind.
    fn suited(&mut self, one: Operand, other: Operand) -> Result<(Operand, Operand)> {
        let number = |kind| matches!(kind, Type::Number | Type::Integer);
        let (Some(a), Some(b)) = (one.kind, other.kind) else {
            return Ok((one, other));
        };
        if a == b || (number(a) && number(b)) {
            return Ok((one, other));
        }
        // Many programs put an identifier between quotes.
        match (a, b, &one.literal, &other.literal) {
            (Type::Id, Type::Text, _, Some(text)) => {
                let same = Operand::new(self.id(text)?, Type::Id);
                Ok((one, same))
            }
            (Type::Text, Type::Id, Some(text), _) => {
                let same = Operand::new(self.id(text)?, Type::Id);
                Ok((same, other))
            }
            _ => Err(invalid("$filter compares values of different types.")),
        }
    }

    fn id(&mut self, text: &str) -> Result<String> {
        let id: uuid::Uuid =
            (text.parse()).map_err(|_| invalid(format!("'{text}' is not an identifier.")))?;
        Ok(self.values.add(id.to_string(), Type::Id))
    }

    fn operand(&mut self, expression: &Expr) -> Result<Operand> {
        match expression {
            Expr::Identifier(name) => {
                if name.contains('/') {
                    return Err(unsupported("A condition on a linked row"));
                }
                let column = self.table.column(name);
                let column = column.ok_or_else(|| no_column(&self.table.name, name))?;
                let sql = column.sql.replace('#', self.prefix);
                Ok(Operand::new(sql, column.kind))
            }
            Expr::Value(value) => self.value(value),
            Expr::Function(name, arguments) => self.function(name, arguments),
            test => Ok(Operand::new(self.test(test)?, Type::Boolean)),
        }
    }

    fn value(&mut self, value: &Value) -> Result<Operand> {
        let (text, kind) = match value {
            Value::Null => {
                return Ok(Operand {
                    sql: "NULL".to_owned(),
                    kind: None,
                    literal: None,
                });
            }
            Value::Bool(value) => (value.to_string(), Type::Boolean),
            Value::Number(value) => (value.to_string(), Type::Number),
            Value::Uuid(value) => (value.to_string(), Type::Id),
            Value::DateTime(value) => (value.to_rfc3339(), Type::Moment),
            Value::Date(value) => (value.to_string(), Type::Date),
            Value::Time(_) => return Err(unsupported("A time without a date")),
            Value::String(value) => {
                if value.contains('\0') {
                    return Err(invalid("$filter has a forbidden character."));
                }
                (value.clone(), Type::Text)
            }
        };
        Ok(Operand {
            sql: self.values.add(text.clone(), kind),
            kind: Some(kind),
            literal: (kind == Type::Text).then_some(text),
        })
    }

    fn function(&mut self, name: &str, arguments: &[Expr]) -> Result<Operand> {
        use Type::{Boolean, Date, Integer, Moment, Number, Text};
        let given = arguments.iter().map(|one| self.operand(one));
        let given = given.collect::<Result<Vec<_>>>()?;
        let wrong = || invalid(format!("'{name}' does not go with what it is given."));
        // NULL goes with everything, and gives nothing.
        let kinds: Vec<_> = given.iter().map(|one| one.kind).collect();
        let are = |expected: &[Type]| {
            kinds.len() == expected.len()
                && (kinds.iter().zip(expected)).all(|(kind, expected)| match (kind, expected) {
                    (None, _) | (Some(Integer), Number) => true,
                    (Some(kind), expected) => kind == expected,
                })
        };
        let sql = |at: usize| given.get(at).map_or("NULL", |one| one.sql.as_str());
        let (a, b) = (sql(0), sql(1));
        let part = |what: &str| match kinds.as_slice() {
            [Some(Moment)] => Ok(format!("EXTRACT({what} FROM {a} AT TIME ZONE 'UTC')")),
            [Some(Date)] if matches!(what, "YEAR" | "MONTH" | "DAY") => {
                Ok(format!("EXTRACT({what} FROM {a})"))
            }
            _ => Err(wrong()),
        };
        let checked = |fits: bool, sql: String, kind: Type| match fits {
            true => Ok(Operand::new(sql, kind)),
            false => Err(wrong()),
        };
        let texts = are(&[Text, Text]);
        let text = are(&[Text]);
        let number = are(&[Number]);
        match name {
            "contains" => checked(texts, format!("(strpos({a}, {b}) > 0)"), Boolean),
            "startswith" => checked(texts, format!("starts_with({a}, {b})"), Boolean),
            "endswith" => checked(texts, format!("(right({a}, length({b})) = {b})"), Boolean),
            "concat" => checked(texts, format!("({a} || {b})"), Text),
            "indexof" => checked(texts, format!("(strpos({a}, {b}) - 1)::numeric"), Number),
            "length" => checked(text, format!("length({a})::numeric"), Number),
            "tolower" => checked(text, format!("lower({a})"), Text),
            "toupper" => checked(text, format!("upper({a})"), Text),
            "trim" => checked(text, format!("btrim({a})"), Text),
            "round" => checked(number, format!("round({a})"), Number),
            "floor" => checked(number, format!("floor({a})"), Number),
            "ceiling" => checked(number, format!("ceil({a})"), Number),
            "year" => Ok(Operand::new(part("YEAR")?, Number)),
            "month" => Ok(Operand::new(part("MONTH")?, Number)),
            "day" => Ok(Operand::new(part("DAY")?, Number)),
            "hour" => Ok(Operand::new(part("HOUR")?, Number)),
            "minute" => Ok(Operand::new(part("MINUTE")?, Number)),
            "second" => Ok(Operand::new(format!("floor({})", part("SECOND")?), Number)),
            "date" => checked(
                are(&[Moment]),
                format!("({a} AT TIME ZONE 'UTC')::date"),
                Date,
            ),
            "now" => checked(are(&[]), "now()".to_owned(), Moment),
            _ => Err(unsupported(&format!("The function '{name}'"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refused::Refused;
    use crate::tables::sample;

    fn sql(filter: &str) -> Result<(String, Vec<String>)> {
        let mut values = Values::default();
        let sql = condition(&sample(), "t0_", filter, &mut values)?;
        Ok((sql, values.0))
    }

    fn refusal(filter: &str) -> String {
        match sql(filter) {
            Err(Refused::Told { message, .. }) => message,
            other => panic!("{filter}: {other:?}"),
        }
    }

    #[test]
    fn a_value_is_never_in_the_text() {
        let (text, values) = sql("name eq 'L''Oréal; DROP'").unwrap();
        assert_eq!(text, "(t0_r.\"name\" IS NOT DISTINCT FROM $1::text::text)");
        assert_eq!(values, ["L'Oréal; DROP"]);
    }

    #[test]
    fn what_has_no_value_is_neither_more_nor_less() {
        let (text, _) = sql("not (size gt 5)").unwrap();
        assert_eq!(
            text,
            "(NOT COALESCE(t0_r.\"size\" > $1::text::numeric, false))"
        );
        assert_eq!(sql("size eq null").unwrap().0, "(t0_r.\"size\" IS NULL)");
        assert_eq!(
            sql("null ne size").unwrap().0,
            "(t0_r.\"size\" IS NOT NULL)"
        );
    }

    #[test]
    fn an_identifier_can_be_between_quotes() {
        let id = "0190e5a0-0000-7000-8000-000000000000";
        for filter in [format!("id eq {id}"), format!("'{id}' eq id")] {
            let (text, values) = sql(&filter).unwrap();
            assert!(text.contains("$1::text::uuid") || text.contains("$2::text::uuid"));
            assert!(values.contains(&id.to_owned()));
        }
        assert!(refusal("id eq 'x'").contains("not an identifier"));
    }

    #[test]
    fn what_cannot_be_read_says_the_same_as_what_is_not_there() {
        let (hidden, missing) = (refusal("secret eq 'x'"), refusal("nothing eq 'x'"));
        assert_eq!(hidden.replace("secret", "nothing"), missing);
        for filter in [
            "contains(secret,'x')",
            "secret in ('x')",
            "length(secret) gt 1",
        ] {
            assert_eq!(refusal(filter), hidden);
        }
    }

    #[test]
    fn kinds_are_not_mixed() {
        for filter in [
            "name gt 5",
            "size eq 'x'",
            "contains(size, 'x')",
            "updated_at ge 2026-01-01",
            "name",
            "length(name, name) eq 1",
        ] {
            refusal(filter);
        }
        for filter in [
            "updated_at ge 2026-01-01T00:00:00Z",
            "year(updated_at) eq 2026 and size in (1, 2.5)",
            "contains(tolower(name), 'x') eq true",
            "contains(name, null)",
        ] {
            assert!(sql(filter).is_ok(), "{filter}");
        }
    }
}
