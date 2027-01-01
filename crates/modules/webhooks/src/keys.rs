//! The keys by which the messages name who sends them, and their contract: `boutique-paris`.
//! No other service ever gets one that was used.

use std::collections::HashSet;

use crm_kernel::{Error, Result, SettingsState};
use serde_json::{Value, json};

use crate::proof::Proof;
use crate::{Reason, SERVICES, VERSIONS};

const MAX: usize = 60;
/// Of one made from a name: there is room for a number after it.
const MAX_MADE: usize = 40;

/// What someone typed, checked.
pub fn sender(typed: &str) -> Result<String> {
    let typed = typed.trim();
    let parts = || typed.split('-');
    let good = |part: &str| {
        !part.is_empty()
            && (part.bytes()).all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    };
    if typed.len() <= MAX && parts().all(good) {
        Ok(typed.to_owned())
    } else {
        Err(Error::invalid(Reason::SenderFormat { max: MAX }).on("sender"))
    }
}

/// « Boutique Paris » gives `boutique-paris`.
pub fn from_name(name: &str) -> String {
    let mut key = String::new();
    for letter in name.to_lowercase().chars() {
        let plain = match letter {
            'a'..='z' | '0'..='9' => {
                key.push(letter);
                continue;
            }
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => "o",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ý' | 'ÿ' => "y",
            'œ' => "oe",
            'æ' => "ae",
            'ß' => "ss",
            _ if key.is_empty() || key.ends_with('-') => "",
            _ => "-",
        };
        key.push_str(plain);
    }
    let cut: String = key.trim_matches('-').chars().take(MAX_MADE).collect();
    match cut.trim_matches('-') {
        "" => "service".to_owned(),
        cut => cut.to_owned(),
    }
}

/// The same, or with a number after it when it is taken.
pub fn free(name: &str, taken: &HashSet<String>) -> String {
    let key = from_name(name);
    let others = (2..).map(|number| format!("{key}-{number}"));
    std::iter::once(key.clone())
        .chain(others)
        .find(|key| !taken.contains(key))
        .expect("numbers have no end")
}

/// Gives the services of a former version of the settings what the migrations gave to
/// those of the tenants since.
pub fn upgrade(state: &mut SettingsState) {
    named(state);
    versioned(state);
}

/// What they had of their contract is its first version.
fn versioned(state: &mut SettingsState) {
    let mut versions = Vec::new();
    for service in state.get_mut(SERVICES).into_iter().flatten() {
        let Some(service) = service.as_object_mut() else {
            continue;
        };
        if let Some(exposed) = service.remove("exposed") {
            let id = service["id"].clone();
            let mut had = |key: &str| service.remove(key);
            versions.push(json!({
                "id": id, "service_id": id, "name": "v1", "exposed": exposed,
                "contract_id": had("contract_id"), "personal": had("personal"),
                "identifiers": had("identifiers").unwrap_or_else(|| json!({})),
                "removed": false,
            }));
        }
        for (key, usual) in [
            ("version_source", Value::Null),
            ("version_name", Value::Null),
            ("unknown_version", json!("error")),
        ] {
            service.entry(key).or_insert(usual);
        }
    }
    if !versions.is_empty() {
        let all = state.entry(VERSIONS.to_owned()).or_default();
        all.extend(versions);
        all.sort_by_key(|row| row["id"].as_str().map(str::to_owned));
    }
}

/// The keys by which the messages name them, and how these prove where they come from.
fn named(state: &mut SettingsState) {
    let Some(services) = state.get_mut(SERVICES) else {
        return;
    };
    // In the order of their ids.
    let mut taken = HashSet::new();
    for service in services {
        if service.get("contract_key").is_some_and(Value::is_string) {
            continue;
        }
        let text = |key: &str| service[key].as_str().unwrap_or_default().to_owned();
        let (mut key, id) = (from_name(&text("name")), text("id"));
        if !taken.insert(key.clone()) {
            key = format!("{key}-{}", &id[id.len().saturating_sub(12)..]);
        }
        service["sender"] = json!(key);
        service["contract_key"] = json!(key);
        service["method_source"] = json!("field");
        service["method_name"] = json!("_type");
        service["proof"] = json!(Proof::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_a_key() {
        for (name, key) in [
            ("Boutique Paris", "boutique-paris"),
            ("  L'Œuvre — Été 2026 !", "l-oeuvre-ete-2026"),
            ("Straße", "strasse"),
            ("店", "service"),
            ("-", "service"),
        ] {
            assert_eq!(from_name(name), key);
            assert!(sender(key).is_ok());
        }
        let long = from_name(&"ab ".repeat(40));
        assert!(long.len() <= MAX_MADE && !long.ends_with('-'));
        let taken = ["paris", "paris-2"].map(str::to_owned).into();
        assert_eq!(free("Paris", &taken), "paris-3");
    }

    #[test]
    fn a_typed_key_has_small_letters_figures_and_dashes() {
        assert_eq!(sender(" boutique-paris-2 ").unwrap(), "boutique-paris-2");
        for typed in [
            "",
            "Paris",
            "a--b",
            "-a",
            "a-",
            "a_b",
            "é",
            "a/b",
            &"a".repeat(61),
        ] {
            assert!(sender(typed).is_err(), "{typed}");
        }
    }

    #[test]
    fn former_versions_get_what_the_migration_gave() {
        let row = |id: &str, name: &str| {
            json!({ "id": id, "name": name, "personal": {},
            "contract_id": "c", "exposed": ["commande.creee"] })
        };
        let mut state = SettingsState::new();
        let first = row("019f0000-0000-7000-8000-00000000000a", "Boutique Paris");
        let second = row("019f0000-0000-7000-8000-00000000000b", "Boutique-Paris");
        state.insert(SERVICES.to_owned(), vec![first, second]);
        upgrade(&mut state);
        let services = state[SERVICES].clone();
        assert_eq!(services[0]["sender"], "boutique-paris");
        assert_eq!(services[1]["contract_key"], "boutique-paris-00000000000b");
        assert_eq!(services[1]["proof"]["header"], "X-Signature");
        assert_eq!(services[1]["unknown_version"], "error");
        assert!(services[1].get("exposed").is_none());
        let versions = state[VERSIONS].clone();
        let first = json!({ "id": services[0]["id"], "service_id": services[0]["id"],
            "name": "v1", "contract_id": "c", "exposed": ["commande.creee"], "personal": {},
            "identifiers": {}, "removed": false });
        assert_eq!(versions[0], first);
        upgrade(&mut state);
        assert_eq!(state[SERVICES], services);
        assert_eq!(state[VERSIONS], versions);

        // One that only lacks what came last keeps the rest.
        let mut state = state;
        let one = state.get_mut(SERVICES).unwrap()[0].as_object_mut().unwrap();
        one.remove("unknown_version");
        one.insert("sender".to_owned(), json!("paris"));
        upgrade(&mut state);
        assert_eq!(state[SERVICES][0]["unknown_version"], "error");
        assert_eq!(state[SERVICES][0]["sender"], "paris");
    }
}
