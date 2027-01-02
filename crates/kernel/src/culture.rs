//! Cultures: a language and the customs of a country. Each tenant opens some
//! of them, one being its reference; each member picks one of these.
//!
//! The server gives reasons, and the names that tenants typed in each language:
//! screens put them into words. It only speaks itself in [e-mails](crate::emails).

use std::collections::BTreeMap;

use axum::http::HeaderMap;
use axum::http::header::ACCEPT_LANGUAGE;
use serde::{Deserialize, Serialize};
use sqlx::postgres::{PgHasArrayType, PgTypeInfo};
use ts_rs::TS;

use crate::text::optional;
use crate::{Context, Error, Reason, Result, TenantTx};

/// Languages in which the screens exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Language {
    Fr,
    En,
    Es,
    De,
    It,
}

impl Language {
    pub const ALL: [Self; 5] = [Self::Fr, Self::En, Self::Es, Self::De, Self::It];

    /// As written in a sentence.
    pub const fn names(self) -> Names {
        match self {
            Self::Fr => Names::new("français", "French", "francés", "Französisch", "francese"),
            Self::En => Names::new("anglais", "English", "inglés", "Englisch", "inglese"),
            Self::Es => Names::new("espagnol", "Spanish", "español", "Spanisch", "spagnolo"),
            Self::De => Names::new("allemand", "German", "alemán", "Deutsch", "tedesco"),
            Self::It => Names::new("italien", "Italian", "italiano", "Italienisch", "italiano"),
        }
    }

    /// The one of a code that was kept.
    pub fn coded(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Fr => "fr",
            Self::En => "en",
            Self::Es => "es",
            Self::De => "de",
            Self::It => "it",
        }
    }
}

macro_rules! cultures {
    ($($name:ident $language:ident $tag:literal,)*) => {
        /// The language, and how dates, numbers and countries are written.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
        #[sqlx(type_name = "text", no_pg_array)]
        #[ts(export)]
        pub enum Culture {
            $(#[serde(rename = $tag)] #[sqlx(rename = $tag)] $name,)*
        }

        impl Culture {
            /// Of tenants that do not say.
            pub const DEFAULT: Self = Self::FrFr;
            pub const ALL: &[Self] = &[$(Self::$name),*];

            pub fn tag(self) -> &'static str {
                match self { $(Self::$name => $tag,)* }
            }

            /// Its ISO2 code.
            pub fn country(self) -> &'static str {
                self.tag().split_once('-').expect("a language and a country").1
            }

            pub fn language(self) -> Language {
                match self { $(Self::$name => Language::$language,)* }
            }
        }
    };
}
cultures! {
    FrFr Fr "fr-FR",
    FrBe Fr "fr-BE",
    FrCh Fr "fr-CH",
    FrCa Fr "fr-CA",
    EnGb En "en-GB",
    EnUs En "en-US",
    EsEs Es "es-ES",
    EsMx Es "es-MX",
    DeDe De "de-DE",
    DeAt De "de-AT",
    DeCh De "de-CH",
    ItIt It "it-IT",
    ItCh It "it-CH",
}

impl std::str::FromStr for Culture {
    type Err = String;

    fn from_str(tag: &str) -> std::result::Result<Self, String> {
        let known = Self::ALL.iter().find(|culture| culture.tag() == tag);
        known.copied().ok_or_else(|| {
            let tags: Vec<_> = Self::ALL.iter().map(|culture| culture.tag()).collect();
            format!("cultures possibles : {}", tags.join(", "))
        })
    }
}

impl PgHasArrayType for Culture {
    fn array_type_info() -> PgTypeInfo {
        <String as PgHasArrayType>::array_type_info()
    }
}

/// The culture that the names of a tenant always have.
pub async fn reference(tx: &mut TenantTx) -> Result<Culture> {
    Ok(sqlx::query_scalar("SELECT culture FROM kernel.settings")
        .fetch_one(tx.conn())
        .await?)
}

/// The language to answer in: the one that the program asks for, else that of the person,
/// else that of the tenant.
pub async fn asked(tx: &mut TenantTx, ctx: &Context, headers: &HeaderMap) -> Result<Language> {
    let asked = headers.get(ACCEPT_LANGUAGE);
    let asked = asked.and_then(|header| preferred(header.to_str().ok()?));
    if let Some(language) = asked {
        return Ok(language);
    }
    let own: Option<Option<Culture>> =
        sqlx::query_scalar("SELECT culture FROM kernel.members WHERE user_id = $1")
            .bind(ctx.user_id())
            .fetch_optional(tx.conn())
            .await?;
    match own.flatten() {
        Some(own) => Ok(own.language()),
        None => Ok(reference(tx).await?.language()),
    }
}

/// The language of the program that comes first in an `Accept-Language`.
fn preferred(header: &str) -> Option<Language> {
    let mut best: Option<(f32, Language)> = None;
    for one in header.split(',') {
        let mut parts = one.split(';').map(str::trim);
        let tag = parts.next().unwrap_or_default();
        let code = tag.split('-').next().unwrap_or_default();
        let code = code.to_ascii_lowercase();
        let known = Language::ALL.into_iter().find(|one| one.code() == code);
        let weight = parts.find_map(|part| part.strip_prefix("q="));
        let weight = weight.map_or(Some(1.0), |weight| weight.parse().ok());
        if let (Some(language), Some(weight)) = (known, weight)
            && weight > best.map_or(0.0, |(weight, _)| weight)
        {
            best = Some((weight, language));
        }
    }
    best.map(|(_, language)| language)
}

/// The languages in which a tenant names things: that of its culture, then the others.
pub async fn languages(tx: &mut TenantTx) -> Result<Vec<Language>> {
    let (own, others): (Culture, Vec<Culture>) =
        sqlx::query_as("SELECT culture, cultures FROM kernel.settings")
            .fetch_one(tx.conn())
            .await?;
    let mut all = vec![own.language()];
    for culture in others {
        if !all.contains(&culture.language()) {
            all.push(culture.language());
        }
    }
    Ok(all)
}

/// A name typed by a tenant, in one or several languages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Labels(BTreeMap<Language, String>);

impl FromIterator<(Language, String)> for Labels {
    fn from_iter<I: IntoIterator<Item = (Language, String)>>(names: I) -> Self {
        Self(names.into_iter().collect())
    }
}

impl Labels {
    /// A name that nobody translates, such as that of a file.
    pub fn in_every_language(name: &str) -> Self {
        let all = [
            Language::Fr,
            Language::En,
            Language::Es,
            Language::De,
            Language::It,
        ];
        all.map(|language| (language, name.to_owned()))
            .into_iter()
            .collect()
    }
}

impl From<Names> for Labels {
    fn from(names: Names) -> Self {
        Self::in_each(|language| names.get(language).to_owned())
    }
}

impl Labels {
    /// Made in every language of the program.
    pub fn in_each(name: impl Fn(Language) -> String) -> Self {
        let languages = Language::ALL.into_iter();
        languages.map(|one| (one, name(one))).collect()
    }

    pub fn get(&self, language: Language) -> Option<&str> {
        self.0.get(&language).map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Language, &str)> {
        self.0
            .iter()
            .map(|(language, name)| (*language, name.as_str()))
    }

    /// Cleans the names up. Only that in the reference language is required.
    pub fn validated(self, field: &str, reference: Language) -> Result<Self> {
        let mut names = BTreeMap::new();
        for (language, name) in self.0 {
            let field = format!("{field}.{}", language.code());
            if let Some(name) = optional(&field, Some(name))? {
                names.insert(language, name);
            }
        }
        if names.contains_key(&reference) {
            Ok(Self(names))
        } else {
            let field = format!("{field}.{}", reference.code());
            Err(Error::invalid(Reason::Required).on(field))
        }
    }

    /// The names that `before` did not have.
    pub fn changed_from(&self, before: &Self) -> Self {
        let changed = self
            .0
            .iter()
            .filter(|(language, name)| before.0.get(language) != Some(name));
        Self(changed.map(|(l, n)| (*l, n.clone())).collect())
    }
}

/// A name of the program itself, in every language.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[ts(export)]
pub struct Names {
    pub fr: &'static str,
    pub en: &'static str,
    pub es: &'static str,
    pub de: &'static str,
    pub it: &'static str,
}

impl Names {
    /// In the order French, English, Spanish, German, Italian.
    pub const fn new(
        fr: &'static str,
        en: &'static str,
        es: &'static str,
        de: &'static str,
        it: &'static str,
    ) -> Self {
        Self { fr, en, es, de, it }
    }

    pub fn get(&self, language: Language) -> &'static str {
        match language {
            Language::Fr => self.fr,
            Language::En => self.en,
            Language::Es => self.es,
            Language::De => self.de,
            Language::It => self.it,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(names: &[(Language, &str)]) -> Labels {
        Labels(names.iter().map(|(l, n)| (*l, (*n).to_owned())).collect())
    }

    #[test]
    fn only_the_reference_name_is_required() {
        let given = labels(&[(Language::Fr, " Nom "), (Language::En, "  ")]);
        let clean = given.clone().validated("labels", Language::Fr).unwrap();
        assert_eq!(clean, labels(&[(Language::Fr, "Nom")]));
        assert!(given.validated("labels", Language::En).is_err());
    }

    #[test]
    fn the_language_is_the_first_known_one() {
        for (header, language) in [
            ("fr", Some(Language::Fr)),
            ("de-CH, de;q=0.9, en;q=0.8", Some(Language::De)),
            ("pt, es;q=0.4, it;q=0.7", Some(Language::It)),
            ("pt-BR", None),
            ("fr;q=0", None),
            ("*", None),
            ("", None),
        ] {
            assert_eq!(preferred(header), language, "{header}");
        }
    }

    #[test]
    fn cultures_are_read_from_their_tag() {
        for culture in Culture::ALL {
            assert_eq!(culture.tag().parse(), Ok(*culture));
            assert!(culture.tag().starts_with(culture.language().code()));
            assert_eq!(serde_json::json!(culture), culture.tag());
        }
        assert!("xx-XX".parse::<Culture>().is_err());
    }
}
