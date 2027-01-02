//! The keys that the screens make from a name in English, for the programs: the screens do it
//! while someone types (`web/src/modules/schemas/keys.ts`). `keys.json`, beside it, has what
//! both have to make.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::own;

const LONGEST: usize = 50;

fn plain(name: &str) -> String {
    let name = name.nfd().filter(|one| !is_combining_mark(*one));
    let name = name.collect::<String>().to_lowercase();
    let name = name.replace('œ', "oe").replace('æ', "ae");
    let words = name.split(|one: char| !one.is_ascii_lowercase() && !one.is_ascii_digit());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    cut(&words.join("_"))
}

/// It only has letters without accents, digits and `_`.
fn cut(key: &str) -> String {
    let key = key.get(..LONGEST).unwrap_or(key);
    key.trim_end_matches('_').to_owned()
}

/// Never made up to be free: the one told is the one it gets.
pub fn of_module(name: &str) -> String {
    let key = plain(name);
    match key.chars().next() {
        None => "module".to_owned(),
        Some('a'..='z') => key,
        Some(_) => cut(&format!("m_{key}")),
    }
}

/// The same for an object of a module or a linked table, whose names are shorter in the
/// database.
pub fn of_object(name: &str) -> String {
    let key = of_module(name);
    let key = key.get(..own::MAX_LENGTH).unwrap_or(&key);
    key.trim_end_matches('_').to_owned()
}

fn free(base: String, taken: &[String]) -> String {
    let is_free = |key: &String| !taken.contains(key);
    if is_free(&base) {
        return base;
    }
    let mut others = (2u32..).map(|n| format!("{base}_{n}"));
    others.find(is_free).unwrap_or(base)
}

fn or(key: String, default: &str) -> String {
    if key.is_empty() {
        default.to_owned()
    } else {
        key
    }
}

pub fn of_field(name: &str, taken: &[String]) -> String {
    let key = plain(name);
    let key = match key.chars().next() {
        Some('a'..='z') => key,
        _ => format!("p_{key}").trim_end_matches('_').to_owned(),
    };
    free(key, taken)
}

pub fn of_list(name: &str, taken: &[String]) -> String {
    free(or(plain(name), "list"), taken)
}

pub fn of_norm(name: &str, taken: &[String]) -> String {
    free(or(plain(name), "norm"), taken)
}

pub fn of_value(name: &str, taken: &[String]) -> String {
    free(or(plain(name), "value"), taken)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn they_are_those_of_the_screens() {
        let known = include_str!("../../../../web/src/modules/schemas/keys.json");
        let known: BTreeMap<String, String> = serde_json::from_str(known).unwrap();
        for (name, key) in known {
            assert_eq!(of_module(&name), key, "{name}");
        }
    }

    #[test]
    fn that_of_an_object_is_short() {
        assert_eq!(of_object("Deal"), "deal");
        let long = "Installation of the equipment on the premises";
        assert_eq!(of_object(long), "installation_of_the_equipment_on_the_pre");
    }

    #[test]
    fn one_that_is_taken_gets_a_number() {
        let taken = ["high".to_owned(), "high_2".to_owned()];
        assert_eq!(of_value("Low", &taken), "low");
        assert_eq!(of_value("High!", &taken), "high_3");
        assert_eq!(of_value("€", &taken), "value");
        assert_eq!(of_list("2027", &taken), "2027");
        assert_eq!(of_norm("€", &taken), "norm");
        assert_eq!(of_field("2027", &taken), "p_2027");
        assert_eq!(of_field("€", &taken), "p");
    }
}
