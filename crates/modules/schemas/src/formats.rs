//! How each country writes the number of a company, its VAT number and a postal
//! code. Another country is one more [`Country`], its [`Format`] here, and its
//! texts in the screens, which do not compile without them.
//!
//! A right number is worth more than a mistake found: check digits are only
//! looked at when the country itself publishes how they are made.

use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;
use ts_rs::TS;

use crate::Reason;
use crate::rules::{digits, fixed, is_checked, is_siren};

/// Those whose formats are known. Nothing is checked for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "UPPERCASE")]
#[ts(export, rename = "FormatCountry")]
pub enum Country {
    Fr,
    Be,
    Ch,
    Lu,
    De,
    Es,
    It,
    Gb,
}

/// What has a format. The columns have these names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormatKind")]
pub enum Kind {
    RegistrationNumber,
    VatNumber,
    PostalCode,
}

impl Kind {
    /// Name of its column.
    pub fn column(self) -> &'static str {
        match self {
            Self::RegistrationNumber => "registration_number",
            Self::VatNumber => "vat_number",
            Self::PostalCode => "postal_code",
        }
    }
}

/// What is wrong in a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "FormatFault")]
pub enum Fault {
    Form,
    /// The form is right, but a digit does not go with the others.
    CheckDigit,
}

struct Rule {
    example: &'static str,
    /// The value as it is to be kept.
    clean: fn(&str) -> String,
    /// For the whole value, once cleaned up.
    pattern: &'static str,
    /// Whether the check digits are right.
    sound: fn(&str) -> bool,
    compiled: OnceLock<Regex>,
}

impl Rule {
    const fn new(example: &'static str, clean: fn(&str) -> String, pattern: &'static str) -> Self {
        Self::checked(example, clean, pattern, |_| true)
    }

    const fn checked(
        example: &'static str,
        clean: fn(&str) -> String,
        pattern: &'static str,
        sound: fn(&str) -> bool,
    ) -> Self {
        Self {
            example,
            clean,
            pattern,
            sound,
            compiled: OnceLock::new(),
        }
    }

    fn read(&self, text: &str) -> Result<String, Fault> {
        let text = (self.clean)(text);
        let form = self.compiled.get_or_init(|| fixed(self.pattern));
        if !form.is_match(&text) {
            Err(Fault::Form)
        } else if !(self.sound)(&text) {
            Err(Fault::CheckDigit)
        } else {
            Ok(text)
        }
    }
}

struct Format {
    country: Country,
    iso2: &'static str,
    registration_number: Rule,
    vat_number: Rule,
    postal_code: Rule,
}

static FORMATS: [Format; 8] = [
    Format {
        country: Country::Fr,
        iso2: "FR",
        registration_number: Rule::checked("732 829 320", joined, "[0-9]{9}", is_siren),
        // In Monaco, the last nine digits are not a SIREN.
        vat_number: Rule::new("FR44 732829320", joined, "FR[A-HJ-NP-Z0-9]{2}[0-9]{9}"),
        postal_code: Rule::new("13001", joined, "[0-9]{5}"),
    },
    Format {
        country: Country::Be,
        iso2: "BE",
        // From 2 to 8, the first digit is that of an establishment.
        registration_number: Rule::new("0400.123.416", joined, "[01][0-9]{9}"),
        vat_number: Rule::new("BE0400123416", joined, "BE[01][0-9]{9}"),
        postal_code: Rule::new("1000", joined, "[0-9]{4}"),
    },
    Format {
        country: Country::Ch,
        iso2: "CH",
        registration_number: Rule::checked("CHE-109.322.551", joined, "CHE[0-9]{9}", is_uid),
        vat_number: Rule::checked(
            "CHE-109.322.551 TVA",
            joined,
            "CHE[0-9]{9}(MWST|TVA|IVA)",
            is_uid,
        ),
        postal_code: Rule::new("8001", joined, "[1-9][0-9]{3}"),
    },
    Format {
        country: Country::Lu,
        iso2: "LU",
        // The list of the sections, and how long a number gets, are not sure.
        registration_number: Rule::new("B246607", joined, "[A-Z][0-9]+"),
        vat_number: Rule::new("LU15027442", joined, "LU[0-9]{8}"),
        postal_code: Rule::new("L-1009", luxembourgish, "(L-)?[0-9]{4}"),
    },
    Format {
        country: Country::De,
        iso2: "DE",
        // A number is only unique with its court, before it or after it.
        registration_number: Rule::new(
            "HRB 14011 Chemnitz",
            register,
            r"(\p{L}[\p{L} .()/-]*[ ,:]+)?(HRA|HRB|GnR|GsR|PR|VR) [0-9]+( ?[A-Z]{1,3})?([ ,]+[\p{L}(][\p{L} .()/-]*)?",
        ),
        vat_number: Rule::new("DE136695976", joined, "DE[0-9]{9}"),
        postal_code: Rule::new("01067", joined, "[0-9]{5}"),
    },
    Format {
        country: Country::Es,
        iso2: "ES",
        // Companies, then people. New companies are to have letters in the
        // middle one day: nothing says when yet.
        registration_number: Rule::new(
            "A13585625",
            joined,
            "[ABCDEFGHJNPQRSUVW][0-9]{7}[0-9A-J]|[0-9]{8}[A-Z]|[KLMXYZ][0-9]{7}[A-Z]",
        ),
        vat_number: Rule::new(
            "ESA13585625",
            joined,
            "ES([A-Z][0-9]{7}[A-Z0-9]|[0-9]{8}[A-Z])",
        ),
        // Its first two digits are those of the province.
        postal_code: Rule::new("28001", joined, "(0[1-9]|[1-4][0-9]|5[0-2])[0-9]{3}"),
    },
    Format {
        country: Country::It,
        iso2: "IT",
        // The second one is that of a person, for a company of their own.
        registration_number: Rule::checked(
            "00743110157",
            joined,
            "[0-9]{11}|[A-Z]{6}[0-9LMNPQRSTUV]{2}[ABCDEHLMPRST][0-9LMNPQRSTUV]{2}[A-Z][0-9LMNPQRSTUV]{3}[A-Z]",
            |number| digits(number, 11).is_none_or(|digits| is_checked(&digits)),
        ),
        vat_number: Rule::new("IT00743110157", joined, "IT[0-9]{11}"),
        postal_code: Rule::new("00184", joined, "[0-9]{5}"),
    },
    Format {
        country: Country::Gb,
        iso2: "GB",
        // Its official list of prefixes lacks some of them.
        registration_number: Rule::new("SC123456", joined, "[A-Z0-9]{2}[0-9]{5}[A-Z0-9]"),
        // XI: Northern Ireland, to trade with the European Union.
        vat_number: Rule::new(
            "GB333289454",
            joined,
            "(GB|XI)([0-9]{9}|[0-9]{12}|(GD|HA)[0-9]{3})",
        ),
        postal_code: Rule::new(
            "EC1A 1BB",
            british,
            "GIR 0AA|[A-Z]{1,2}[0-9][A-Z0-9]? [0-9][ABD-HJLNP-UW-Z]{2}",
        ),
    },
];

/// In capitals, without what people write between groups to read them.
fn joined(text: &str) -> String {
    let between =
        |c: char| c.is_whitespace() || matches!(c, '.' | '/' | '-' | '\u{2010}'..='\u{2015}');
    text.replace(between, "").to_ascii_uppercase()
}

fn luxembourgish(text: &str) -> String {
    let code = joined(text);
    match code.strip_prefix('L') {
        Some(digits) => format!("L-{digits}"),
        None => code,
    }
}

/// With a space before the last three characters.
fn british(text: &str) -> String {
    let mut code = joined(text);
    if let Some(middle) = code.len().checked_sub(3)
        && code.is_char_boundary(middle)
    {
        code.insert(middle, ' ');
    }
    code
}

/// « hrb 14.011, Chemnitz » : only the register and the number are rewritten.
fn register(text: &str) -> String {
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    let number = NUMBER.get_or_init(|| {
        Regex::new(r"(?i)\b(HRA|HRB|GnR|GsR|PR|VR)[ .]*([0-9]+(?:[ .][0-9]+)*)")
            .expect("a right expression")
    });
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let rewritten = number.replace(&text, |found: &regex::Captures| {
        let registers = ["HRA", "HRB", "GnR", "GsR", "PR", "VR"];
        let mut registers = registers.into_iter();
        let name = registers.find(|name| name.eq_ignore_ascii_case(&found[1]));
        format!("{} {}", name.unwrap_or(&found[1]), joined(&found[2]))
    });
    rewritten.into_owned()
}

/// The check digit of the norm eCH-0097.
fn is_uid(text: &str) -> bool {
    let number: String = text.chars().filter(char::is_ascii_digit).collect();
    digits(&number, 9).is_some_and(|digits| {
        let weights = [5, 4, 3, 2, 7, 6, 5, 4];
        let sum: u32 = digits
            .iter()
            .zip(weights)
            .map(|(n, weight)| n * weight)
            .sum();
        (11 - sum % 11) % 11 == digits[8]
    })
}

fn find(country: Option<&str>, kind: Kind) -> Option<(Country, &'static Rule)> {
    let format = FORMATS.iter().find(|format| Some(format.iso2) == country)?;
    let rule = match kind {
        Kind::RegistrationNumber => &format.registration_number,
        Kind::VatNumber => &format.vat_number,
        Kind::PostalCode => &format.postal_code,
    };
    Some((format.country, rule))
}

/// A value and the country that tells how to write it, as they are in a record.
#[derive(Clone, Copy)]
pub struct Written<'a> {
    pub value: Option<&'a str>,
    pub country: Option<&'a str>,
}

impl Written<'_> {
    /// Whether it does not respect the format of its country.
    pub fn is_off(self, kind: Kind) -> bool {
        self.value.is_some_and(|value| {
            find(self.country, kind).is_some_and(|(_, rule)| rule.read(value).is_err())
        })
    }

    /// The value as it is to be kept. `before`: what the record has now.
    /// Nothing is checked while neither the value nor the country changes.
    pub fn check(self, kind: Kind, before: Option<Written>) -> Result<Option<String>, Reason> {
        let Some(value) = self.value else {
            return Ok(None);
        };
        let kept = before.is_some_and(|before| before.value == self.value);
        let same = kept && before.is_some_and(|before| before.country == self.country);
        let Some((country, rule)) = find(self.country, kind).filter(|_| !same) else {
            return Ok(Some(value.to_owned()));
        };
        rule.read(value)
            .map(Some)
            .map_err(|fault| Reason::OffFormat {
                country,
                kind,
                fault,
                kept,
                example: rule.example,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::{PostalCode, RegistrationNumber, VatNumber};

    fn read(iso2: &str, kind: Kind, value: &str) -> Result<String, Fault> {
        find(Some(iso2), kind).unwrap().1.read(value)
    }

    #[test]
    fn examples_are_right_and_kept_as_they_are() {
        for format in &FORMATS {
            let code = serde_json::to_value(format.country).unwrap();
            assert_eq!(code, format.iso2);
            for kind in [RegistrationNumber, VatNumber, PostalCode] {
                let (_, rule) = find(Some(format.iso2), kind).unwrap();
                let kept = rule.read(rule.example).expect(rule.example);
                assert_eq!(rule.read(&kept), Ok(kept.clone()), "{kept}");
            }
        }
    }

    #[test]
    fn right_values() {
        for (iso2, kind, typed, kept) in [
            ("FR", RegistrationNumber, "732 829 320", "732829320"),
            ("FR", RegistrationNumber, "356.000.000", "356000000"),
            ("FR", VatNumber, "fr 44 732 829 320", "FR44732829320"),
            ("FR", VatNumber, "FRK7399859412", "FRK7399859412"),
            // Of Monaco.
            ("FR", VatNumber, "FR53000004605", "FR53000004605"),
            ("FR", PostalCode, "97400", "97400"),
            ("FR", PostalCode, "98 000", "98000"),
            ("BE", RegistrationNumber, "0400.123.416", "0400123416"),
            ("BE", RegistrationNumber, "1000 000 052", "1000000052"),
            ("BE", VatNumber, "BE 0400.123.416", "BE0400123416"),
            ("BE", PostalCode, "1000", "1000"),
            ("CH", RegistrationNumber, "CHE-109.322.551", "CHE109322551"),
            ("CH", RegistrationNumber, "che 100.155.212", "CHE100155212"),
            ("CH", VatNumber, "CHE-109.322.551 MWST", "CHE109322551MWST"),
            ("CH", VatNumber, "CHE-109.322.551 IVA", "CHE109322551IVA"),
            ("CH", PostalCode, "1003", "1003"),
            ("LU", RegistrationNumber, "b 246.607", "B246607"),
            ("LU", RegistrationNumber, "F1", "F1"),
            ("LU", VatNumber, "LU 150 274 42", "LU15027442"),
            ("LU", PostalCode, "1009", "1009"),
            ("LU", PostalCode, "l 1009", "L-1009"),
            ("DE", RegistrationNumber, "HRB 14011", "HRB 14011"),
            (
                "DE",
                RegistrationNumber,
                "Chemnitz hrb14011",
                "Chemnitz HRB 14011",
            ),
            (
                "DE",
                RegistrationNumber,
                "HRB 14.011 B, Amtsgericht Berlin (Charlottenburg)",
                "HRB 14011 B, Amtsgericht Berlin (Charlottenburg)",
            ),
            (
                "DE",
                RegistrationNumber,
                "HRA 10993 München",
                "HRA 10993 München",
            ),
            ("DE", RegistrationNumber, "gnr 12", "GnR 12"),
            ("DE", RegistrationNumber, "GsR 3142", "GsR 3142"),
            ("DE", RegistrationNumber, "PR 7", "PR 7"),
            ("DE", RegistrationNumber, "VR 7", "VR 7"),
            ("DE", VatNumber, "DE 136 695 976", "DE136695976"),
            ("DE", PostalCode, "01067", "01067"),
            ("ES", RegistrationNumber, "A-13585625", "A13585625"),
            ("ES", RegistrationNumber, "54362315-K", "54362315K"),
            ("ES", RegistrationNumber, "X-2482300-W", "X2482300W"),
            ("ES", VatNumber, "ES A13585625", "ESA13585625"),
            ("ES", VatNumber, "ES54362315K", "ES54362315K"),
            ("ES", PostalCode, "52001", "52001"),
            ("IT", RegistrationNumber, "00743110157", "00743110157"),
            (
                "IT",
                RegistrationNumber,
                "rccmnl83s18d969h",
                "RCCMNL83S18D969H",
            ),
            ("IT", VatNumber, "IT 00743110157", "IT00743110157"),
            ("IT", PostalCode, "00184", "00184"),
            ("GB", RegistrationNumber, "00012345", "00012345"),
            ("GB", RegistrationNumber, "sc 123456", "SC123456"),
            ("GB", RegistrationNumber, "IP12345R", "IP12345R"),
            ("GB", VatNumber, "GB 333 2894 54", "GB333289454"),
            ("GB", VatNumber, "GB333289454001", "GB333289454001"),
            ("GB", VatNumber, "GBGD001", "GBGD001"),
            ("GB", VatNumber, "XI333289454", "XI333289454"),
            ("GB", PostalCode, "ec1a1bb", "EC1A 1BB"),
            ("GB", PostalCode, "M1 1AE", "M1 1AE"),
            ("GB", PostalCode, "GIR 0AA", "GIR 0AA"),
            ("GB", PostalCode, "BF1 0AA", "BF1 0AA"),
        ] {
            assert_eq!(
                read(iso2, kind, typed).as_deref(),
                Ok(kept),
                "{iso2} {typed}"
            );
        }
    }

    #[test]
    fn wrong_values() {
        use Fault::{CheckDigit, Form};
        for (iso2, kind, typed, fault) in [
            ("FR", RegistrationNumber, "732 829 32", Form),
            ("FR", RegistrationNumber, "732 829 321", CheckDigit),
            ("FR", VatNumber, "732829320", Form),
            ("FR", VatNumber, "BE0400123416", Form),
            ("FR", VatNumber, "FRO1732829320", Form),
            ("FR", PostalCode, "1300", Form),
            ("FR", PostalCode, "Marseille 1er", Form),
            ("BE", RegistrationNumber, "732 829 320", Form),
            ("BE", RegistrationNumber, "2400.123.416", Form),
            ("BE", VatNumber, "BE400123416", Form),
            ("BE", PostalCode, "B-1000", Form),
            ("CH", RegistrationNumber, "109.322.551", Form),
            ("CH", RegistrationNumber, "CHE-123.456.789", CheckDigit),
            ("CH", VatNumber, "CHE-109.322.551", Form),
            ("CH", VatNumber, "CHE-109.322.552 TVA", CheckDigit),
            ("CH", PostalCode, "0100", Form),
            ("LU", RegistrationNumber, "246607", Form),
            ("LU", VatNumber, "LU1502744", Form),
            ("LU", PostalCode, "L-100", Form),
            ("DE", RegistrationNumber, "14011", Form),
            ("DE", RegistrationNumber, "HRC 14011", Form),
            ("DE", RegistrationNumber, "HRB Chemnitz", Form),
            ("DE", VatNumber, "DE13669597", Form),
            ("DE", PostalCode, "1067", Form),
            ("ES", RegistrationNumber, "123456789", Form),
            ("ES", RegistrationNumber, "A1358562", Form),
            ("ES", VatNumber, "ES123456789", Form),
            ("ES", PostalCode, "53001", Form),
            ("ES", PostalCode, "00001", Form),
            ("IT", RegistrationNumber, "00743110158", CheckDigit),
            ("IT", RegistrationNumber, "0074311015", Form),
            ("IT", RegistrationNumber, "RCCMNL83S18D969", Form),
            ("IT", VatNumber, "IT0074311015", Form),
            ("IT", PostalCode, "184", Form),
            ("GB", RegistrationNumber, "12345", Form),
            ("GB", VatNumber, "GB12345678", Form),
            ("GB", PostalCode, "EC1A 1BC", Form),
            ("GB", PostalCode, "13001", Form),
            ("GB", PostalCode, "é1", Form),
        ] {
            assert_eq!(read(iso2, kind, typed), Err(fault), "{iso2} {typed}");
        }
    }

    #[test]
    fn only_what_changes_is_checked() {
        let written = |value, country| Written { value, country };
        let check = |now: Written, before| now.check(RegistrationNumber, before);
        let old = written(Some("AB 1234"), Some("FR"));
        assert!(old.is_off(RegistrationNumber));
        assert_eq!(check(old, Some(old)).unwrap().as_deref(), Some("AB 1234"));
        for (before, was_there) in [
            (None, false),
            (Some(written(Some("AB 123"), Some("FR"))), false),
            (Some(written(Some("AB 1234"), None)), true),
            (Some(written(Some("AB 1234"), Some("BE"))), true),
        ] {
            let refused = check(old, before);
            assert!(matches!(refused, Err(Reason::OffFormat { kept, .. }) if kept == was_there));
        }
        for country in [None, Some("GH")] {
            let free = written(Some("AB 1234"), country);
            assert!(!free.is_off(RegistrationNumber));
            assert_eq!(check(free, Some(old)).unwrap().as_deref(), Some("AB 1234"));
        }
        assert_eq!(check(written(None, Some("FR")), None).unwrap(), None);
    }
}
