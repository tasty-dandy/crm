//! A service that uses everything, asked as the CRM does it.

use crm_service::inside;
use crm_service::prelude::*;
use serde_json::{Value, json};

#[derive(Choices)]
enum Country {
    #[text(en = "France", fr = "France")]
    France,
    #[text(en = "United Kingdom", fr = "Royaume-Uni")]
    UnitedKingdom,
}

#[derive(Inputs)]
struct Asked {
    #[text(fr = "Nom")]
    name: String,
    #[text(fr = "Quantité")]
    quantity: Number,
    #[text(fr = "Montant")]
    price: Option<Amount>,
    #[text(fr = "Le")]
    on: Option<Date>,
    #[text(fr = "Pressé")]
    r#in: bool,
    #[text(fr = "Pays")]
    country: Option<Country>,
}

#[derive(Outputs)]
struct Given {
    #[text(fr = "Nom")]
    name: String,
    #[text(fr = "Taux")]
    rate: Percentage,
    #[text(fr = "Montant")]
    price: Option<Amount>,
    #[text(fr = "Échéance")]
    due: Option<Date>,
    #[text(fr = "Pressé")]
    hurry: bool,
    #[text(fr = "Pays")]
    country: Country,
}

#[derive(Refusals)]
enum Refused {
    #[text(fr = "Le nom est vide")]
    NoName,
}

#[service(fr = "Tout essayer", en = "Try everything")]
#[about(fr = "Sert aux essais.")]
fn everything(asked: Asked) -> Result<Given, Refused> {
    if asked.name.is_empty() {
        return Err(Refused::NoName);
    }
    Ok(Given {
        name: format!("« {} »", asked.name),
        rate: asked.quantity.0.into(),
        price: asked.price,
        due: asked.on.map(|on| on.plus_days(30)),
        hurry: asked.r#in,
        country: asked.country.unwrap_or(Country::UnitedKingdom),
    })
}

#[derive(Inputs)]
struct Nothing {}

#[derive(Outputs)]
struct One {
    #[text(fr = "Un")]
    one: Number,
}

#[service(fr = "Toujours un")]
fn always_one(_: Nothing) -> One {
    One { one: 1.into() }
}

crm_service::services![everything, always_one];

const SERVICES: &[inside::Service] = &[everything::SERVICE, always_one::SERVICE];

fn ask(service: &str, inputs: Value) -> Value {
    let asked = json!({"service": service, "inputs": inputs}).to_string();
    serde_json::from_slice(&inside::answer(SERVICES, asked.as_bytes())).unwrap()
}

#[test]
fn the_file_tells_what_it_holds() {
    let told: Value = serde_json::from_slice(&inside::description(SERVICES)).unwrap();
    assert_eq!(told["format"], 1);
    assert_eq!(told["needs"], json!([]));
    let service = &told["services"][0];
    assert_eq!(service["key"], "everything");
    assert_eq!(
        service["label"],
        json!({"fr": "Tout essayer", "en": "Try everything"})
    );
    let types: Vec<_> = (service["inputs"].as_array().unwrap().iter())
        .map(|field| {
            (
                field["key"].clone(),
                field["type"].clone(),
                field["required"].clone(),
            )
        })
        .collect();
    let expected = [
        ("name", "text", true),
        ("quantity", "number", true),
        ("price", "amount", false),
        ("on", "date", false),
        ("in", "yes_no", true),
        ("country", "choice", false),
    ];
    let expected = expected.map(|(key, kind, required)| (json!(key), json!(kind), json!(required)));
    assert_eq!(types, expected);
    assert_eq!(service["inputs"][5]["choices"][1]["key"], "united_kingdom");
    let refusals = json!([{"key": "no_name", "label": {"fr": "Le nom est vide"}}]);
    assert_eq!(service["refusals"], refusals);
}

#[test]
fn values_come_and_go_as_they_are() {
    let given = ask(
        "everything",
        json!({
            "name": "Zoé", "quantity": "12.50", "price": "0.10", "on": "2027-01-31",
            "in": true, "country": "france",
        }),
    );
    let expected = json!({"ok": {
        "name": "« Zoé »", "rate": "12.50", "price": "0.10", "due": "2027-03-02",
        "hurry": true, "country": "france",
    }});
    assert_eq!(given, expected);
    let little = ask(
        "everything",
        json!({"name": "a", "quantity": "-0", "in": false}),
    );
    assert_eq!(little["ok"]["price"], Value::Null);
    assert_eq!(little["ok"]["rate"], "0");
    assert_eq!(little["ok"]["country"], "united_kingdom");
    assert_eq!(ask("always_one", json!({})), json!({"ok": {"one": "1"}}));
}

#[test]
fn errors_and_unreadable_values_are_told() {
    let refused = ask(
        "everything",
        json!({"name": "", "quantity": "1", "in": true}),
    );
    assert_eq!(refused, json!({"refused": "no_name"}));
    let unreadable = json!({"unreadable": true});
    let number = json!({"name": "a", "quantity": 1.5, "in": true});
    assert_eq!(ask("everything", number), unreadable);
    assert_eq!(ask("elsewhere", json!({})), unreadable);
}
