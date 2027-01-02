//! What a form is, as the tenant sets it, and what makes it right by itself. What it leads
//! to is checked in `store`.

use std::collections::HashSet;

use crm_kernel::culture::{Labels, Language};
use crm_kernel::{Error, Reason as Common, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;

/// Of what is written under a field, or said once a form is sent.
const MAX_TEXT: usize = 2_000;
const MAX_QUESTIONS: usize = 100;
/// The key of its event, made from it, has a length of its own.
pub const MAX_KEY: usize = 30;
const SUBMITTED: &str = "_submitted";

/// Something that a form asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PublicFormQuestion")]
pub struct Question {
    /// Of the record: `name`, or `extended.email` for a property.
    pub field: String,
    /// What is asked. The name of the field by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub labels: Option<Labels>,
    /// Said under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub help: Option<Labels>,
    pub required: bool,
}

/// Something that a visitor agrees to. What they read is kept with their answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PublicFormConsent")]
pub struct Consent {
    pub text: Labels,
    /// Nothing can be sent without it.
    pub required: bool,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "PublicFormInput")]
pub struct FormInput {
    pub labels: Labels,
    /// Type of the record: `account`, `m_sales:lead`.
    pub object: String,
    /// Key of an exact duplicate rule of these records.
    #[ts(optional = nullable)]
    pub rule: Option<String>,
    pub questions: Vec<Question>,
    /// By field, as in the questions.
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub presets: Map<String, Value>,
    /// Besides that of the tenant.
    #[serde(default)]
    pub languages: Vec<Language>,
    /// What is said once it is sent. The program says something by default.
    #[ts(optional = nullable)]
    pub thanks: Option<Labels>,
    /// Or the page where the visitor goes.
    #[ts(optional = nullable)]
    pub page: Option<String>,
    /// What is said while it is closed, the same.
    #[ts(optional = nullable)]
    pub closed: Option<Labels>,
    #[ts(optional = nullable)]
    pub consent: Option<Consent>,
    #[serde(default)]
    pub campaign: bool,
}

/// A form, as it is saved.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Form {
    pub id: Uuid,
    pub module: String,
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub object: String,
    pub rule: Option<String>,
    pub event: String,
    #[sqlx(json)]
    pub questions: Vec<Question>,
    #[sqlx(json)]
    pub presets: Map<String, Value>,
    #[sqlx(json)]
    pub languages: Vec<Language>,
    #[sqlx(json(nullable))]
    pub thanks: Option<Labels>,
    pub page: Option<String>,
    #[sqlx(json(nullable))]
    pub closed: Option<Labels>,
    #[sqlx(json(nullable))]
    pub consent: Option<Consent>,
    pub campaign: bool,
    pub version: i32,
}

impl Form {
    pub fn into_input(self) -> FormInput {
        FormInput {
            labels: self.labels,
            object: self.object,
            rule: self.rule,
            questions: self.questions,
            presets: self.presets,
            languages: self.languages,
            thanks: self.thanks,
            page: self.page,
            closed: self.closed,
            consent: self.consent,
            campaign: self.campaign,
        }
    }
}

/// Key of the event of a form.
pub fn event_key(form: &str) -> String {
    format!("{form}{SUBMITTED}")
}

/// Its name in every language that the form has.
pub fn event_labels(form: &Labels) -> Labels {
    let names = form.iter().map(|(language, name)| {
        let name = match language {
            Language::Fr => format!("Formulaire « {name} » déposé"),
            Language::En => format!("Form “{name}” submitted"),
            Language::Es => format!("Formulario «{name}» enviado"),
            Language::De => format!("Formular „{name}“ eingereicht"),
            Language::It => format!("Modulo «{name}» inviato"),
        };
        (language, name)
    });
    names.collect()
}

/// A text of several lines, in several languages. `None` if there is nothing in any.
fn long_text(field: &str, text: Option<Labels>, reference: Language) -> Result<Option<Labels>> {
    let mut clean = Vec::new();
    for (language, text) in text.iter().flat_map(Labels::iter) {
        let refused = |why: Common| {
            let field = format!("{field}.{}", language.code());
            Err(Error::invalid(why).on(field))
        };
        let text = text.trim();
        if text.chars().count() > MAX_TEXT {
            return refused(Common::TooLong { max: MAX_TEXT });
        }
        if text.chars().any(|one| one.is_control() && one != '\n') {
            return refused(Common::ForbiddenCharacter);
        }
        if !text.is_empty() {
            clean.push((language, text.to_owned()));
        }
    }
    if clean.is_empty() {
        return Ok(None);
    }
    if !clean.iter().any(|(language, _)| *language == reference) {
        let field = format!("{field}.{}", reference.code());
        return Err(Error::invalid(Common::Required).on(field));
    }
    Ok(Some(clean.into_iter().collect()))
}

/// The address of a page: nothing else than a site is ever opened.
fn page_address(page: Option<String>) -> Result<Option<String>> {
    let page = page.map(|page| page.trim().to_owned());
    let Some(page) = page.filter(|page| !page.is_empty()) else {
        return Ok(None);
    };
    let refused = || Error::invalid(Reason::PageFormat).on("page");
    let rest = page.strip_prefix("https://").ok_or_else(refused)?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let is_plain = |one: char| one.is_ascii_graphic() && !matches!(one, '"' | '<' | '>' | '\\');
    if page.len() > MAX_TEXT || !page.chars().all(is_plain) || !is_host(host) {
        return Err(refused());
    }
    Ok(Some(page))
}

/// `www.example.com`, maybe with a port. Neither a wildcard nor someone's name before it.
fn is_host(host: &str) -> bool {
    let (name, port) = host.split_once(':').unwrap_or((host, "443"));
    let is_part = |part: &str| {
        !part.is_empty()
            && part.len() <= 63
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part
                .chars()
                .all(|one| one.is_ascii_alphanumeric() || one == '-')
    };
    name.len() <= 253
        && name.split('.').all(is_part)
        && port.len() <= 5
        && port.parse::<u16>().is_ok_and(|port| port > 0)
}

/// The address of a site, as a browser says it: `https://www.example.com`. Only this
/// machine can do without `https`.
pub fn site_address(site: &str) -> Result<String> {
    let refused = || Error::invalid(Reason::SiteFormat);
    let site = site.trim().trim_end_matches('/').to_ascii_lowercase();
    let (scheme, host) = site.split_once("://").ok_or_else(refused)?;
    let name = host.split(':').next().unwrap_or_default();
    let is_here = matches!(name, "localhost" | "127.0.0.1");
    let is_known = scheme == "https" || (scheme == "http" && is_here);
    if !is_known || !is_host(host) || !(is_here || name.contains('.')) {
        return Err(refused());
    }
    // As the browsers say it: without the usual port.
    Ok(site.strip_suffix(":443").unwrap_or(&site).to_owned())
}

impl FormInput {
    /// Cleaned up, and right by itself.
    pub fn validated(mut self, reference: Language) -> Result<Self> {
        self.labels = self.labels.validated("labels", reference)?;
        if self.questions.is_empty() {
            return Err(Error::invalid(Reason::NothingAsked).on("questions"));
        }
        if self.questions.len() > MAX_QUESTIONS {
            let max = MAX_QUESTIONS;
            return Err(Error::invalid(Common::TooLong { max }).on("questions"));
        }
        let mut known = HashSet::new();
        for (rank, question) in self.questions.iter_mut().enumerate() {
            let at = |name: &str| format!("questions[{rank}].{name}");
            if !known.insert(question.field.clone()) || self.presets.contains_key(&question.field) {
                return Err(Error::invalid(Reason::FieldRepeated).on(at("field")));
            }
            let labels = question.labels.take();
            question.labels = match labels.filter(|labels| !is_blank(labels)) {
                Some(labels) => Some(labels.validated(&at("labels"), reference)?),
                None => None,
            };
            question.help = long_text(&at("help"), question.help.take(), reference)?;
        }
        self.presets.retain(|_, value| !value.is_null());
        self.languages.retain(|one| *one != reference);
        self.languages.sort();
        self.languages.dedup();
        self.page = page_address(self.page)?;
        self.thanks = match self.page {
            Some(_) => None,
            None => long_text("thanks", self.thanks, reference)?,
        };
        self.closed = long_text("closed", self.closed, reference)?;
        self.consent = match self.consent {
            None => None,
            Some(consent) => {
                let text = long_text("consent.text", Some(consent.text), reference)?;
                let text = text.ok_or_else(|| {
                    let field = format!("consent.text.{}", reference.code());
                    Error::invalid(Common::Required).on(field)
                })?;
                Some(Consent { text, ..consent })
            }
        };
        Ok(self)
    }
}

fn is_blank(labels: &Labels) -> bool {
    labels.iter().all(|(_, name)| name.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn input(changes: Value) -> FormInput {
        let mut all = json!({
            "labels": { "fr": " Contact " }, "object": "m_sales:lead",
            "questions": [{ "field": "name", "required": true }],
        });
        let changes = changes.as_object().unwrap().clone();
        all.as_object_mut().unwrap().extend(changes);
        serde_json::from_value(all).unwrap()
    }

    fn refused(changes: Value) -> (String, Value) {
        let error = input(changes).validated(Language::Fr).unwrap_err();
        let reason = error.reason().unwrap()["reason"].clone();
        (error.field().unwrap_or_default().to_owned(), reason)
    }

    #[test]
    fn what_is_empty_is_not_kept() {
        let form = input(json!({
            "questions": [{ "field": "name", "labels": { "fr": " " }, "help": {}, "required": true }],
            "presets": { "extended.origin": null },
            "languages": ["en", "fr", "en"],
            "thanks": { "fr": "  " }, "page": " ",
        }));
        let form = form.validated(Language::Fr).unwrap();
        assert_eq!(form.labels.get(Language::Fr), Some("Contact"));
        assert_eq!(form.questions[0].labels, None);
        assert_eq!(form.questions[0].help, None);
        assert!(form.presets.is_empty());
        assert_eq!(form.languages, [Language::En]);
        assert_eq!((form.thanks, form.page), (None, None));
    }

    #[test]
    fn what_is_wrong_is_told_with_its_place() {
        let twice = json!([{ "field": "name", "required": true },
                           { "field": "name", "required": false }]);
        let field = |field: &str, reason: &str| (field.to_owned(), json!(reason));
        assert_eq!(
            refused(json!({ "questions": [] })),
            field("questions", "nothing_asked")
        );
        assert_eq!(
            refused(json!({ "questions": twice })),
            field("questions[1].field", "field_repeated")
        );
        assert_eq!(
            refused(json!({ "presets": { "name": "x" } })),
            field("questions[0].field", "field_repeated")
        );
        assert_eq!(
            refused(json!({ "thanks": { "en": "Thank you" } })),
            field("thanks.fr", "required")
        );
        assert_eq!(
            refused(json!({ "consent": { "text": {}, "required": true } })),
            field("consent.text.fr", "required")
        );
        for page in [
            "javascript:alert(1)",
            "http://example.com",
            "https://",
            "https://a b.com",
        ] {
            assert_eq!(
                refused(json!({ "page": page })),
                field("page", "page_format"),
                "{page}"
            );
        }
    }

    #[test]
    fn a_site_is_only_an_address() {
        for (given, kept) in [
            (" https://www.Example.com/ ", "https://www.example.com"),
            ("https://example.com:443", "https://example.com"),
            ("https://example.com:8443", "https://example.com:8443"),
            ("http://localhost:4000", "http://localhost:4000"),
        ] {
            assert_eq!(site_address(given).unwrap(), kept);
        }
        for wrong in [
            "",
            "*",
            "https://*.example.com",
            "http://example.com",
            "https://example.com/page",
            "https://example.com; script-src *",
            "https://example.com https://other.com",
            "https://user@example.com",
            "https://example",
            "data://example.com",
        ] {
            assert!(site_address(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn its_event_has_its_name() {
        let labels = Labels::from_iter([(Language::Fr, "Contact".to_owned())]);
        let named = event_labels(&labels);
        assert_eq!(
            named.get(Language::Fr),
            Some("Formulaire « Contact » déposé")
        );
        assert_eq!(event_key("contact"), "contact_submitted");
        assert!(event_key(&"a".repeat(MAX_KEY)).len() <= crm_schemas::MAX_OBJECT_KEY);
    }
}
