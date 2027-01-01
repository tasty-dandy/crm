//! What the original got wrong: see the README.

use odata_params::filters::{
    CompareOperator, Expr, MAX_LOGICAL_OPERATORS, MAX_NESTING, Value, parse_str,
};

fn name(name: &str) -> Box<Expr> {
    Box::new(Expr::Identifier(name.to_owned()))
}

fn text(text: &str) -> Box<Expr> {
    Box::new(Expr::Value(Value::String(text.to_owned())))
}

fn is(one: &str, value: &str) -> Box<Expr> {
    Box::new(Expr::Compare(
        name(one),
        CompareOperator::Equal,
        text(value),
    ))
}

#[test]
fn a_quote_is_doubled_and_a_backslash_is_itself() {
    assert_eq!(parse_str("a eq 'L''Oréal'"), Ok(*is("a", "L'Oréal")));
    assert_eq!(parse_str(r"a eq 'C:\new'"), Ok(*is("a", r"C:\new")));
    assert!(parse_str("a eq 'L'Oréal'").is_err());
}

#[test]
fn and_goes_before_or_and_not_before_both() {
    let found = parse_str("a eq '1' or b eq '2' and c eq '3'");
    let both = Expr::And(is("b", "2"), is("c", "3"));
    assert_eq!(found, Ok(Expr::Or(is("a", "1"), Box::new(both))));
    let found = parse_str("not (a eq '1') and b eq '2'");
    let not = Expr::Not(is("a", "1"));
    assert_eq!(found, Ok(Expr::And(Box::new(not), is("b", "2"))));
}

#[test]
fn a_keyword_inside_a_name_is_a_part_of_it() {
    for one in ["nullable", "notes", "order", "android", "true_cost", "x"] {
        assert_eq!(
            parse_str(format!("{one} eq 'y'")),
            Ok(*is(one, "y")),
            "{one}"
        );
    }
}

/// An overflow would stop the whole program.
#[test]
fn what_is_too_deep_or_too_long_is_refused() {
    let nested = |depth| format!("{}a eq 1{}", "(".repeat(depth), ")".repeat(depth));
    assert!(parse_str(nested(MAX_NESTING)).is_ok());
    assert!(parse_str(nested(MAX_NESTING + 1)).is_err());
    assert!(parse_str(nested(100_000)).is_err());
    assert!(parse_str("not ".repeat(10_000) + "a").is_err());
    let chain = |operators| vec!["a eq 1"; operators + 1].join(" or ");
    assert!(parse_str(chain(MAX_LOGICAL_OPERATORS)).is_ok());
    assert!(parse_str(chain(MAX_LOGICAL_OPERATORS + 1)).is_err());
}
