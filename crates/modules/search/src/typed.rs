//! What someone types, as it is searched: see [`Typed`].

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Nobody types more than that, and each word takes time.
const MAX_WORDS: usize = 8;
const MAX_LETTERS: usize = 200;

/// How many letters are told of a long text.
const TOLD: usize = 90;
/// How many of them come before what is found.
const BEFORE: usize = 30;

/// Small letters without accents, as `schemas.plain_label` has them.
pub fn plain(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().flat_map(letters).collect()
}

fn letters(one: char) -> impl Iterator<Item = char> {
    let mut plain = String::from(one).nfd().collect::<String>();
    plain.retain(|one| !is_combining_mark(one));
    let lower: Vec<char> = plain.chars().flat_map(char::to_lowercase).collect();
    lower.into_iter()
}

/// Something that a record has to have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// Any of these is enough, and each has all its parts.
    pub ways: Vec<Vec<String>>,
}

impl Word {
    fn of(word: &str) -> Self {
        Self {
            ways: vec![vec![word.to_owned()]],
        }
    }

    /// Whether a text has it, alone.
    pub fn is_in(&self, plain: &str) -> bool {
        let mut ways = self.ways.iter();
        ways.any(|parts| parts.iter().all(|part| plain.contains(part.as_str())))
    }

    /// Every part of every way.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.ways.iter().flatten().map(String::as_str)
    }
}

/// What someone types.
#[derive(Debug)]
pub struct Typed {
    /// All of it.
    pub plain: String,
    /// A record has them all, in any order.
    pub words: Vec<Word>,
}

impl Typed {
    pub fn read(text: &str) -> Self {
        let text: String = text.chars().take(MAX_LETTERS).collect();
        let plain = plain(&text);
        let mut words = Vec::new();
        let mut numbers: Vec<&str> = Vec::new();
        for one in plain.split(' ').filter(|one| !one.is_empty()) {
            if is_number(one) {
                numbers.push(one);
                continue;
            }
            words.extend(together(&numbers));
            numbers.clear();
            words.push(Word::of(one));
        }
        words.extend(together(&numbers));
        words.truncate(MAX_WORDS);
        Self { plain, words }
    }
}

fn is_number(word: &str) -> bool {
    word.chars().any(|one| one.is_ascii_digit())
        && word
            .chars()
            .all(|one| one.is_ascii_digit() || "+().-/".contains(one))
}

/// What is written in several parts can be one number, a phone for instance: it is found
/// however it was written.
fn together(numbers: &[&str]) -> Vec<Word> {
    let parts: Vec<String> = numbers.iter().map(|one| (*one).to_owned()).collect();
    let apart = || parts.iter().map(|one| Word::of(one)).collect();
    let all = numbers.concat();
    let digits: String = all.chars().filter(char::is_ascii_digit).collect();
    let abroad = all.starts_with('+') || all.starts_with("00");
    let is_phone = abroad || all.starts_with('0');
    if digits.len() < if is_phone { 4 } else { 6 } {
        return apart();
    }
    let mut ways = vec![parts.clone()];
    let mut add = |digits: &str| {
        let way = vec![digits.to_owned()];
        if !ways.contains(&way) {
            ways.push(way);
        }
    };
    add(&digits);
    if abroad && digits.len() >= 11 {
        // Whatever the code of the country, and the zero that it replaces.
        add(&digits[digits.len() - 9..]);
        add(digits.trim_start_matches('0'));
    }
    vec![Word { ways }]
}

/// The part of a text where one of these words is, or its beginning.
pub fn around(text: &str, words: &[&Word]) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let all: Vec<char> = text.chars().collect();
    if all.len() <= TOLD {
        return text;
    }
    // Each plain letter, with the place of the one that it comes from.
    let mut folded = String::new();
    let mut from = Vec::new();
    for (at, one) in all.iter().enumerate() {
        for letter in letters(*one) {
            folded.push(letter);
            from.extend(std::iter::repeat_n(at, letter.len_utf8()));
        }
    }
    let parts = words.iter().flat_map(|word| word.parts());
    let first = parts.filter_map(|part| folded.find(part)).min();
    let found = first.and_then(|at| from.get(at)).copied().unwrap_or(0);
    let start = found.saturating_sub(BEFORE);
    let end = (start + TOLD).min(all.len());
    let told: String = all[start..end].iter().collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < all.len() { "…" } else { "" };
    format!("{before}{}{after}", told.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ways(text: &str) -> Vec<Vec<Vec<String>>> {
        let words = Typed::read(text).words.into_iter();
        words.map(|word| word.ways).collect()
    }

    fn one(word: &str) -> Vec<Vec<String>> {
        vec![vec![word.to_owned()]]
    }

    #[test]
    fn case_and_accents_do_not_count() {
        assert_eq!(plain("  Morél   ÉLODIE "), "morel elodie");
        assert_eq!(ways("Claire MORÉL"), [one("claire"), one("morel")]);
        assert!(Typed::read("   ").words.is_empty());
    }

    #[test]
    fn a_phone_is_found_however_it_is_written() {
        for typed in ["06 12 34 56 78", "0612345678", "06.12.34.56.78"] {
            let words = Typed::read(typed).words;
            assert_eq!(words.len(), 1, "{typed}");
            assert!(words[0].is_in("+33 6 12 34 56 78 33612345678 0612345678"));
        }
        for typed in ["+33 6 12 34 56 78", "0033612345678"] {
            let words = Typed::read(typed).words;
            assert!(words[0].is_in("06 12 34 56 78 0612345678"), "{typed}");
            assert!(words[0].is_in("+33612345678 33612345678"), "{typed}");
        }
        // Two numbers that have nothing to do with each other are found too.
        let words = Typed::read("2024 1250").words;
        assert!(words[0].is_in("contrat 2024 lot 1250"));
        assert_eq!(ways("lot 12"), [one("lot"), one("12")]);
    }

    #[test]
    fn a_long_text_is_told_around_what_is_found() {
        let long = format!(
            "{} Été à Nîmes {}",
            "avant ".repeat(40),
            "après ".repeat(40)
        );
        let typed = Typed::read("nimes");
        let told = around(&long, &typed.words.iter().collect::<Vec<_>>());
        assert!(told.contains("Été à Nîmes"), "{told}");
        assert!(told.starts_with('…') && told.ends_with('…'), "{told}");
        assert_eq!(around("Nîmes", &[]), "Nîmes");
    }
}
