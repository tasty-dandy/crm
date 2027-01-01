//! The keys that the screens make from a name in English, for the programs: the screens do it
//! while someone types (`web/src/modules/schemas/keys.ts`). `keys.json`, beside it, has what
//! both have to make.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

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
}
