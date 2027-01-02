//! Which version of its contract a message follows, when its service takes two of them, or
//! took another one before. In order:
//!
//! 1. the message says it, where the service says to look;
//! 2. it respects only one of them;
//! 3. only one describes all its fields: one that the other leaves out would be lost;
//! 4. nobody can tell, and the service says what to do then.
//!
//! What respects neither, or says a version that nobody knows, is in error whatever the
//! service says.
//!
//! A version that was removed is still recognised: its messages would otherwise pass for
//! those of the one that stays, without what this one does not describe.

use std::sync::{Arc, OnceLock};

use crm_kernel::events::{FIELDS, IncomingError, Known, OffVersion, VersionFrom};
use crm_openapi::document::Node;
use crm_openapi::{Contract, MAX_VERSION, Source, Told, check, compare};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::receiving::MAX_METHOD;

/// What to do with a message that may be of both versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export, rename = "WebhookUnknownVersion")]
pub enum Policy {
    Error,
    Oldest,
    Newest,
}

/// The files of a contract, ready to be compared with messages.
pub struct Ready {
    pub sources: Vec<Source>,
    /// What they say, for those that need it.
    told: OnceLock<Contract>,
}

impl Ready {
    pub fn new(sources: Vec<Source>) -> Self {
        Self {
            sources,
            told: OnceLock::new(),
        }
    }

    /// It takes a while the first time.
    pub fn told(&self) -> &Contract {
        // It was read before it was kept.
        self.told
            .get_or_init(|| Contract::read(&self.sources).unwrap_or_default())
    }
}

/// One of the versions of a service.
#[derive(Clone)]
pub struct Way {
    /// `v1`
    pub name: String,
    pub contract: Arc<Ready>,
    pub exposed: Vec<String>,
    /// Its messages are not taken any more.
    pub removed: bool,
}

/// What a message says, and what its service says to do.
pub struct Said<'a> {
    pub message: &'a Node,
    pub method: Option<String>,
    /// The version that it says, or that it is known to follow.
    pub version: Option<String>,
    /// Names at the top of the message that tell the CRM what it is.
    pub own: Vec<String>,
    pub policy: Policy,
}

pub enum Found {
    Kept {
        known: Option<Known>,
        version_from: Option<VersionFrom>,
        error: Option<IncomingError>,
    },
    /// The contract has this method, that nobody exposed.
    NotExposed(Known),
}

impl Found {
    fn failed(error: IncomingError) -> Self {
        Self::Kept {
            known: None,
            version_from: None,
            error: Some(error),
        }
    }
}

/// `ways`: the oldest first. One of them at least is not removed.
pub fn find(ways: &[Way], said: Said) -> Found {
    let method = said.method.filter(|method| !method.is_empty());
    let cut = |text: &str, max| text.trim().chars().take(max).collect::<String>();
    let told = method.as_deref().map(|method| cut(method, MAX_METHOD));
    if let Some(version) = said.version.filter(|version| !version.trim().is_empty()) {
        match named(ways, version.trim()) {
            Named::One(way) if way.removed => {
                return Found::failed(IncomingError::VersionRemoved {
                    version: way.name.clone(),
                    method: told,
                });
            }
            Named::One(way) => {
                return within(way, Some(VersionFrom::Said), method, said.message);
            }
            Named::None => {
                return Found::failed(IncomingError::VersionUnknown {
                    version: cut(&version, MAX_VERSION),
                    method: told,
                });
            }
            Named::Several => {}
        }
    }
    let taken: Vec<&Way> = ways.iter().filter(|way| !way.removed).collect();
    // One that was prepared and given up, or that was there for a while, says nothing of
    // the messages of the version that was there before it.
    let is_former = |rank: usize| ways[rank..].iter().any(|way| !way.removed);
    let candidates: Vec<&Way> = (ways.iter().enumerate())
        .filter(|(rank, way)| !way.removed || is_former(*rank))
        .map(|(_, way)| way)
        .collect();
    let (Some(newest), Some(asked)) = (taken.last().copied(), method.clone()) else {
        return Found::failed(IncomingError::MethodMissing);
    };
    if let [only] = candidates[..] {
        return within(only, None, method, said.message);
    }
    let mut judged = Vec::with_capacity(candidates.len());
    for way in candidates {
        let has = check::has(&way.contract.sources, &asked);
        let faults = match has {
            true => check::faults(&way.contract.sources, &asked, said.message),
            false => Ok(Vec::new()),
        };
        match faults {
            Ok(faults) => judged.push((way, has, faults)),
            // What is removed only helps.
            Err(check::Unchecked) if way.removed => {}
            Err(check::Unchecked) => {
                return Found::Kept {
                    known: Some(known(newest, asked)),
                    version_from: None,
                    error: Some(IncomingError::Unchecked),
                };
            }
        }
    }
    if !judged.iter().any(|(_, has, _)| *has) {
        let method = told.unwrap_or_default();
        return Found::failed(IncomingError::MethodUnknown { method });
    }
    let exposes = |way: &Way| way.exposed.contains(&asked);
    let is_exposed = taken.iter().any(|way| exposes(way));
    let respected: Vec<&Way> = (judged.iter())
        .filter(|(_, has, faults)| *has && faults.is_empty())
        .map(|(way, ..)| *way)
        .collect();
    match respected[..] {
        [] => {}
        [way] => return of(way, VersionFrom::Alone, &taken, method, said.message),
        _ => {
            let own = said.own.iter().map(String::as_str);
            let own: Vec<&str> = FIELDS.into_iter().chain(own).collect();
            let describes =
                |way: &&&Way| compare::describes(way.contract.told(), &asked, said.message, &own);
            let all: Vec<&&Way> = respected.iter().filter(describes).collect();
            if let [way] = all[..] {
                return of(way, VersionFrom::Fields, &taken, method, said.message);
            }
            if let [way] = taken[..] {
                return within(way, None, method, said.message);
            }
            if !is_exposed {
                return Found::NotExposed(known(newest, asked));
            }
            let mut ways = respected.iter().filter(|way| exposes(way));
            let way = match said.policy {
                Policy::Error => None,
                Policy::Oldest => ways.next(),
                Policy::Newest => ways.next_back(),
            };
            return match way {
                Some(way) => within(way, Some(VersionFrom::Policy), method, said.message),
                None => Found::failed(IncomingError::VersionUnsure {
                    method: told.unwrap_or_default(),
                }),
            };
        }
    }
    if let [way] = taken[..] {
        // The one that was removed is the only one that has this method.
        let gone = judged.iter().find(|(one, has, _)| one.removed && *has);
        return match gone {
            Some((gone, ..)) if !check::has(&way.contract.sources, &asked) => removed(gone, asked),
            _ => within(way, None, method, said.message),
        };
    }
    if !is_exposed {
        return Found::NotExposed(known(newest, asked));
    }
    let versions = judged
        .into_iter()
        .map(|(way, has_method, faults)| OffVersion {
            version: way.name.clone(),
            has_method,
            faults,
        });
    Found::failed(IncomingError::OffVersions {
        method: told.unwrap_or_default(),
        versions: versions.collect(),
    })
}

enum Named<'a> {
    None,
    One(&'a Way),
    /// The contracts all give themselves this version.
    Several,
}

/// The one that the CRM calls so, or else the one whose contract does.
fn named<'a>(ways: &'a [Way], version: &str) -> Named<'a> {
    let own = |way: &&Way| way.name.eq_ignore_ascii_case(version);
    if let Some(way) = ways.iter().find(own) {
        return Named::One(way);
    }
    let says = |way: &&Way| {
        let told = way.contract.told().version.as_deref();
        told.is_some_and(|told| told.eq_ignore_ascii_case(version))
    };
    let mut found: Vec<&Way> = ways.iter().filter(says).collect();
    if found.iter().any(|way| !way.removed) {
        found.retain(|way| !way.removed);
    }
    match found[..] {
        [] => Named::None,
        [way] => Named::One(way),
        _ => Named::Several,
    }
}

fn known(way: &Way, method: String) -> Known {
    Known {
        version: way.name.clone(),
        method,
    }
}

fn removed(way: &Way, method: String) -> Found {
    Found::failed(IncomingError::VersionRemoved {
        version: way.name.clone(),
        method: Some(method.chars().take(MAX_METHOD).collect()),
    })
}

/// `taken`: nothing was chosen when there is only one.
fn of(
    way: &Way,
    from: VersionFrom,
    taken: &[&Way],
    method: Option<String>,
    message: &Node,
) -> Found {
    if way.removed {
        return removed(way, method.unwrap_or_default());
    }
    within(way, (taken.len() > 1).then_some(from), method, message)
}

/// What is wrong in a message of this version.
fn within(
    way: &Way,
    version_from: Option<VersionFrom>,
    method: Option<String>,
    message: &Node,
) -> Found {
    let Some(method) = method else {
        return Found::failed(IncomingError::MethodMissing);
    };
    let sources = &way.contract.sources;
    if !check::has(sources, &method) {
        let method = method.chars().take(MAX_METHOD).collect();
        return Found::failed(IncomingError::MethodUnknown { method });
    }
    if !way.exposed.contains(&method) {
        return Found::NotExposed(known(way, method));
    }
    let error = match check::faults(sources, &method, message) {
        Ok(faults) if faults.is_empty() => None,
        Ok(faults) => Some(IncomingError::OffContract { faults }),
        Err(check::Unchecked) => Some(IncomingError::Unchecked),
    };
    Found::Kept {
        known: Some(known(way, method)),
        version_from,
        error,
    }
}

#[cfg(test)]
mod tests {
    use crm_openapi::document;

    use super::*;

    fn sources(schemas: &str, methods: &[(&str, &str)]) -> Vec<Source> {
        let methods: Vec<String> = (methods.iter())
            .map(|(name, model)| {
                format!(
                    r##""{name}": {{ "post": {{ "requestBody": {{ "content": {{
                    "application/json": {{ "schema": {{
                        "$ref": "#/components/schemas/{model}" }} }} }} }} }} }}"##
                )
            })
            .collect();
        let text = format!(
            r#"{{ "openapi": "3.1.0", "info": {{ "version": "4.0" }},
                "webhooks": {{ {} }}, "components": {{ "schemas": {{ {schemas} }} }} }}"#,
            methods.join(", ")
        );
        vec![Source {
            address: None,
            content: document::read(&text).unwrap(),
        }]
    }

    /// `client.email` is required in the first one. The second one has `client.courriel`
    /// instead, that it does not require.
    fn schema(email: &str, required: &str) -> String {
        format!(
            r##""Order": {{ "type": "object", "required": ["number"], "properties": {{
                "number": {{ "type": "string" }},
                "client": {{ "type": "object", "required": [{required}], "properties": {{
                    "{email}": {{ "type": "string" }} }} }} }} }}"##
        )
    }

    fn way(name: &str, schema: &str, methods: &[(&str, &str)], removed: bool) -> Way {
        Way {
            name: name.to_owned(),
            contract: Arc::new(Ready::new(sources(schema, methods))),
            exposed: vec!["sent".to_owned()],
            removed,
        }
    }

    fn both() -> Vec<Way> {
        vec![
            way(
                "v1",
                &schema("email", "\"email\""),
                &[("sent", "Order")],
                false,
            ),
            way("v2", &schema("courriel", ""), &[("sent", "Order")], false),
        ]
    }

    fn told(ways: &[Way], version: Option<&str>, policy: Policy, text: &str) -> String {
        told_of(ways, "sent", version, policy, text)
    }

    fn told_of(
        ways: &[Way],
        method: &str,
        version: Option<&str>,
        policy: Policy,
        text: &str,
    ) -> String {
        let message = document::message(text).unwrap();
        let found = find(
            ways,
            Said {
                message: &message,
                method: Some(method.to_owned()),
                version: version.map(str::to_owned),
                own: vec!["_type".to_owned()],
                policy,
            },
        );
        match found {
            Found::NotExposed(known) => format!("not exposed {}", known.version),
            Found::Kept {
                known,
                version_from,
                error,
            } => {
                let version = known.map_or("?".to_owned(), |known| known.version);
                let from = version_from.map_or(String::new(), |from| format!(" {from:?}"));
                let error = error.map_or(String::new(), |error| {
                    format!(" {}", serde_json::to_value(error).unwrap()["reason"])
                });
                format!("{version}{from}{error}")
            }
        }
    }

    const FIRST: &str = r#"{ "_type": "sent", "number": "1", "client": { "email": "a@b.c" } }"#;
    const SECOND: &str = r#"{ "number": "1", "client": { "courriel": "a@b.c" } }"#;
    const EITHER: &str = r#"{ "number": "1" }"#;
    const NEITHER: &str = r#"{ "client": {} }"#;

    #[test]
    fn what_the_message_says_comes_first() {
        let ways = both();
        let told = |version, text| told(&ways, Some(version), Policy::Newest, text);
        assert_eq!(told("v1", FIRST), "v1 Said");
        assert_eq!(told(" V2 ", EITHER), "v2 Said");
        // What it says counts even when the other one would suit it better.
        assert_eq!(told("v1", SECOND), "v1 Said \"off_contract\"");
        assert_eq!(told("v3", EITHER), "? \"version_unknown\"");
        // Both contracts give themselves this one: it tells nothing.
        assert_eq!(told("4.0", FIRST), "v1 Fields");
        assert_eq!(told("", SECOND), "v2 Alone");
    }

    #[test]
    fn the_name_that_the_contract_gives_itself_is_known_too() {
        let mut ways = both();
        let other = r#"{ "openapi": "3.1.0", "info": { "version": "2026-12" }, "webhooks": {} }"#;
        let content = document::read(other).unwrap();
        ways[1].contract = Arc::new(Ready::new(vec![Source {
            address: None,
            content,
        }]));
        assert!(matches!(named(&ways, "4.0"), Named::One(way) if way.name == "v1"));
    }

    #[test]
    fn a_message_is_of_the_only_one_that_it_respects_or_that_describes_it() {
        let ways = both();
        let told = |policy, text| told(&ways, None, policy, text);
        // The second one respects it too, and would lose the address.
        assert_eq!(told(Policy::Newest, FIRST), "v1 Fields");
        assert_eq!(told(Policy::Oldest, SECOND), "v2 Alone");
        for policy in [Policy::Error, Policy::Oldest, Policy::Newest] {
            assert_eq!(told(policy, NEITHER), "? \"off_versions\"");
        }
    }

    #[test]
    fn the_service_chooses_when_nobody_can_tell() {
        let ways = both();
        let told = |policy, text| told(&ways, None, policy, text);
        assert_eq!(told(Policy::Error, EITHER), "? \"version_unsure\"");
        assert_eq!(told(Policy::Oldest, EITHER), "v1 Policy");
        assert_eq!(told(Policy::Newest, EITHER), "v2 Policy");
    }

    #[test]
    fn a_method_of_one_version_only_tells_which_one_it_is() {
        let mut ways = both();
        let (order, methods) = (
            schema("courriel", ""),
            [("sent", "Order"), ("new", "Order")],
        );
        ways[1] = way("v2", &order, &methods, false);
        let told = |method| told_of(&ways, method, None, Policy::Error, EITHER);
        assert_eq!(told("new"), "not exposed v2");
        assert_eq!(told("other"), "? \"method_unknown\"");
        assert_eq!(told(""), "? \"method_missing\"");
        ways[1].exposed.push("new".to_owned());
        let told = |text| told_of(&ways, "new", None, Policy::Error, text);
        assert_eq!(told(EITHER), "v2 Alone");
        assert_eq!(told(NEITHER), "? \"off_versions\"");
    }

    #[test]
    fn a_removed_version_is_still_recognised() {
        let mut ways = both();
        ways[0].removed = true;
        let told = |version, text| told(&ways, version, Policy::Error, text);
        assert_eq!(told(None, FIRST), "? \"version_removed\"");
        assert_eq!(told(Some("v1"), EITHER), "? \"version_removed\"");
        // Nothing to choose any more.
        assert_eq!(told(None, EITHER), "v2");
        assert_eq!(told(None, SECOND), "v2");
        assert_eq!(told(None, NEITHER), "v2 \"off_contract\"");
    }

    #[test]
    fn a_version_given_up_takes_nothing_from_the_one_before() {
        let mut ways = both();
        ways[1].removed = true;
        let told = |version, text| told(&ways, version, Policy::Error, text);
        assert_eq!(told(None, FIRST), "v1");
        assert_eq!(told(None, SECOND), "v1 \"off_contract\"");
        assert_eq!(told(Some("v2"), SECOND), "? \"version_removed\"");
    }
}
