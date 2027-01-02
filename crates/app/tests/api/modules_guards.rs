//! Programs add, change, try and delete the guards, the presets and the norms of a company.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{hold, open, release};
use crate::common::{Client, db};
use crate::modules::why;
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_pages::confirmation;
use crate::modules_view::{column, found, line, opened, section, value};
use crate::objects::close;
use crate::presets::{give, make, preset};
use crate::views::program;
use crate::workflow_actions::{TICKET, TICKETS, account, ready, save, settle};

const RIGHTS: [&str; 6] = [
    "schemas.write",
    "schemas.create_modules",
    "guards.write",
    "presets.write",
    "accounts.read",
    "m_support:ticket.read",
];
const PROFILES: &str = "/profiles";

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

fn told(field: &str, reason: &str) -> (String, String) {
    (field.to_owned(), reason.to_owned())
}

/// What the person has to agree with, as the refusal tells it.
fn consequences(answer: &(StatusCode, Value)) -> String {
    let parameters = answer.1["error"]["action"]["parameters"].as_array();
    let parameters = parameters.unwrap_or_else(|| panic!("no action in {answer:?}"));
    let asked = parameters.iter().find(|one| one["name"] == "confirmed");
    asked.unwrap()["help"].as_str().unwrap().to_owned()
}

async fn all(client: &Client, path: &str) -> Value {
    client.ok("GET", path, Value::Null).await
}

/// « À suivre »: prospects with a name.
fn to_follow() -> Value {
    json!({
        "labels.fr": "À suivre", "labels.en": "To follow", "object": "account",
        "conditions": [
            { "field": "status", "is": "is", "value": "prospect" },
            { "field": "name", "is": "filled" },
        ],
    })
}

/// « Ticket urgent »: its gravity is high, and it is due one day.
fn urgent() -> Value {
    json!({
        "labels.fr": "Ticket urgent", "labels.en": "Urgent ticket", "object": TICKET,
        "conditions": [
            { "field": "extended.gravity", "is": "above", "value": "3" },
            { "field": "extended.due", "is": "filled" },
        ],
    })
}

async fn ticket(client: &Client, name: &str, gravity: u8) {
    let ticket = json!({ "name": name, "extended": {
        "folder": "D-1", "gravity": gravity, "due": "2031-01-31" } });
    client.ok("POST", TICKETS, ticket).await;
}

#[sqlx::test(migrations = false)]
async fn a_program_writes_a_guard_with_its_conditions(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();

    // What each information can be compared with is told with the object.
    let about = json!({ "object": "account" });
    let form = given(&claude, &support, "add_guard", about).await;
    let help = parameter(&form, "conditions")["help"].as_str().unwrap();
    assert!(help.contains("extended.folder (Dossier)"), "{help}");
    assert!(help.contains("[is, is_not, contains"), "{help}");
    let columns = parameter(&form, "conditions")["fields"].as_array().unwrap();
    let relation = columns.iter().find(|one| one["name"] == "relation");
    let relations = names(&relation.unwrap()["values"], "key");
    assert!(relations.contains(&"parent".to_owned()), "{relations:?}");

    // Everything that is wrong at once, with the line that says it.
    let mut wrong = to_follow();
    wrong["conditions"] = json!([
        { "field": "extended.folder", "is": "above", "value": "3" },
        { "field": "extended.nothing", "is": "filled" },
        { "field": "extended.folder" },
        { "field": "name", "is": "filled", "in": "nowhere" },
    ]);
    let answer = act(&claude, &support, "add_guard", wrong).await;
    let mut refused = wrongs(&answer);
    refused.sort();
    assert_eq!(
        refused,
        [
            told("conditions[0].is", "unsuited_comparison"),
            told("conditions[1].field", "unknown_information"),
            told("conditions[2].is", "required"),
            told("conditions[3].in", "unknown_condition_group"),
        ]
    );
    let mut empty = to_follow();
    empty["conditions"] = json!([]);
    let answer = act(&claude, &support, "add_guard", empty).await;
    assert_eq!(wrongs(&answer), [told("conditions", "no_condition")]);

    let made = done(&claude, &support, "add_guard", to_follow()).await;
    assert_eq!(made["parts"]["added"], json!(["1", "2"]));
    let guards = all(&recette, "/guards").await;
    let guard = guards.as_array().unwrap().iter();
    let guard = guard.clone().find(|one| one["key"] == "to_follow");
    let conditions = &guard.unwrap()["definition"]["conditions"];
    assert_eq!(conditions[0]["value"], "prospect", "{conditions}");

    // The same from any module: it is for the whole company.
    let whole = element(&claude, "Module de base", "guard", "À suivre").await;
    assert_eq!(whole["key"], made["key"]);
    assert_eq!(menu(&whole), ["update", "try", "delete"]);
    assert_eq!(value(&whole, "object")["text"], "Compte");
    assert_eq!(column(section(&whole, "conditions"), "is"), "is filled");
    assert_eq!(column(section(&whole, "used_by"), "name"), "");

    // Its parent is a customer. What is left out stays, and nothing uses it: nothing is asked.
    let more = json!({ "conditions": [
        { "key": "mother", "type": "related", "relation": "parent" },
        { "in": "mother", "field": "status", "is": "is", "value": "customer" },
    ] });
    let changed = done(&claude, &made["key"], "update", more).await;
    assert_eq!(changed["parts"]["added"], json!(["3", "3.1"]), "{changed}");
    assert_eq!(changed["parts"]["kept"], json!(["1", "2"]), "{changed}");
    let whole = opened(&claude, &made).await;
    let conditions = section(&whole, "conditions");
    assert_eq!(column(conditions, "key"), "1 2 3 3.1");
    assert_eq!(whole["name"], "À suivre");

    let mother = account(&recette, "Brasserie", None).await;
    save(&recette, &mother, "customer", None).await;
    let daughter = json!({ "name": "Brasserie de Lyon", "status": "prospect",
                           "parent_id": mother, "extended": {} });
    let daughter = recette.ok("POST", "/accounts", daughter).await;
    account(&recette, "Garage", None).await;
    let tried = done(&claude, &made["key"], "try", json!({})).await;
    let note = tried["note"].as_str().unwrap();
    assert!(note.starts_with("1 sur 3"), "{note}");
    // With other conditions, and nothing saved.
    let without = json!({ "conditions": [{ "key": "3", "removed": true }] });
    let tried = done(&claude, &made["key"], "try", without.clone()).await;
    let note = tried["note"].as_str().unwrap();
    assert!(note.starts_with("2 sur 3"), "{note}");
    assert_eq!(opened(&claude, &made).await, whole);
    let on_one = json!({ "record": daughter["id"] });
    let tried = done(&claude, &made["key"], "try", on_one).await;
    assert_eq!(tried["note"], "Rempli", "{tried}");
    let nobody = json!({ "record": "00000000-0000-0000-0000-000000000000" });
    let answer = act(&claude, &made["key"], "try", nobody).await;
    assert!(
        answer.1.to_string().contains("unknown_record"),
        "{answer:?}"
    );

    // A change of one condition, and one that goes with what it contains.
    let mut less = without;
    let other = json!({ "key": "1", "value": "customer" });
    less["conditions"].as_array_mut().unwrap().push(other);
    let changed = done(&claude, &made["key"], "update", less).await;
    assert_eq!(changed["parts"]["changed"], json!(["1"]), "{changed}");
    assert_eq!(
        changed["parts"]["removed"],
        json!(["3", "3.1"]),
        "{changed}"
    );

    close(&recette).await;
    hold(&pool, "Recette").await;
    let whole = opened(&claude, &made).await;
    assert_eq!(
        menu(&whole),
        ["update: settings_locked", "try", "delete: settings_locked"]
    );
    release(&pool, "Recette").await;
    open(&recette).await;
    assert_eq!(
        confirmation(&claude, &made["key"], "delete").await,
        "Rien ne l'utilise."
    );
    done(&claude, &made["key"], "delete", json!({})).await;
    let guards = all(&recette, "/guards").await;
    assert!(!guards.to_string().contains("to_follow"), "{guards}");
}

#[sqlx::test(migrations = false)]
async fn a_guard_that_is_used_is_changed_once_the_person_knows(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let guard = done(&claude, &support, "add_guard", urgent()).await["key"].clone();

    // A workflow and two dates.
    let workflow = json!({
        "labels.fr": "Résolution", "labels.en": "Resolution", "object": TICKET,
        "starts": [{ "event": "m_support:ticket.created" }],
        "steps": [
            { "labels.fr": "À trier", "labels.en": "To sort" },
            { "labels.fr": "Clôturé", "labels.en": "Closed" },
        ],
        "ways": [{ "step": "to_sort", "labels.fr": "Clôturer", "labels.en": "Close",
                   "guard": "urgent_ticket", "to": "closed",
                   "otherwise.fr": "Il n'est pas urgent." }],
    });
    done(&claude, &support, "add_workflow", workflow).await;
    let event = json!({ "labels.fr": "Ticket en retard", "labels.en": "Late ticket" });
    let event = done(&claude, &support, "add_event", event).await;
    for amount in [2, 5] {
        let date = json!({ "object": TICKET, "field": "extended.due", "amount": amount,
                           "guard": "urgent_ticket" });
        done(&claude, &event["key"], "add_date", date).await;
    }
    close(&recette).await;
    ticket(&recette, "Tireuse", 5).await;
    ticket(&recette, "Pompe", 4).await;
    settle(&db).await;
    open(&recette).await;

    let whole = element(&claude, "Support", "guard", "Ticket urgent").await;
    assert_eq!(menu(&whole), ["update", "try", "delete: setting_used"]);
    let places = column(section(&whole, "used_by"), "name");
    for place in ["Résolution", "2 jours avant Échéance", "5 jours avant"] {
        assert!(places.contains(place), "{places}");
    }

    // Nothing is saved without the person.
    let grave = json!({ "conditions": [{ "key": "1", "value": "4" }] });
    let answer = act(&claude, &guard, "update", grave.clone()).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    let help = consequences(&answer);
    for told in [
        "Résolution",
        "2 jours avant Échéance",
        "5 jours avant",
        "même sur une ancienne version : Résolution (2)",
        "le remplissaient : 2. Qui le rempliront : 1.",
    ] {
        assert!(help.contains(told), "{told}: {help}");
    }
    assert_eq!(opened(&claude, &whole).await, whole);
    // Another name changes nothing for anybody.
    let name = json!({ "labels.fr": "Très urgent" });
    done(&claude, &guard, "update", name).await;

    // As it was described before someone else changed it.
    let described = asked(&claude, Some(&guard), "update").await;
    let mut agreed = grave;
    agreed["confirmed"] = json!(true);
    let made = done(&claude, &guard, "update", agreed.clone()).await;
    assert!(made["note"].as_str().unwrap().contains("tout de suite"));
    let body = json!({ "values": agreed, "request": described["request"] });
    let answer = claude.send("POST", &at(Some(&guard), "update"), body).await;
    assert_eq!(why(&answer).2, "changed_since", "{answer:?}");

    let told = asked(&claude, Some(&guard), "delete").await["unavailable"]["text"].clone();
    let told = told.as_str().unwrap();
    assert!(told.contains("5 jours avant Échéance"), "{told}");
    let answer = act(&claude, &guard, "delete", json!({})).await;
    assert_eq!(why(&answer).2, "setting_used");
    assert!(answer.1.to_string().contains("Résolution"), "{answer:?}");
}

#[sqlx::test(migrations = false)]
async fn a_program_writes_a_preset(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let form = given(
        &claude,
        &support,
        "add_preset",
        json!({ "object": "accounts" }),
    )
    .await;
    let help = parameter(&form, "values")["help"].as_str().unwrap();
    assert!(
        help.contains("extended.folder (Dossier) : value, source = "),
        "{help}"
    );
    assert!(help.contains("user.name"), "{help}");

    let brewery = |values: Value| {
        json!({ "labels.fr": "Brasserie", "labels.en": "Brewery", "object": "accounts",
                "values": values })
    };
    let wrong = json!([
        { "field": "status", "value": "nothing" },
        { "field": "extended.folder", "source": "company.country" },
    ]);
    let answer = act(&claude, &support, "add_preset", brewery(wrong)).await;
    let mut fields: Vec<_> = wrongs(&answer)
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    fields.sort();
    assert_eq!(
        fields,
        ["values[0].value", "values[1].source"],
        "{answer:?}"
    );

    let right = json!([
        { "field": "status", "value": "customer" },
        { "field": "extended.folder", "source": "user.name" },
    ]);
    let made = done(&claude, &support, "add_preset", brewery(right)).await;
    let saved = all(&recette, "/presets").await[0].clone();
    assert_eq!(saved["fields"]["status"]["value"], "customer");
    assert_eq!(saved["extended"]["folder"]["source"], "user.name");
    let whole = element(&claude, "Support", "preset", "Brasserie").await;
    assert_eq!(whole["key"], made["key"]);
    assert_eq!(menu(&whole), ["update", "delete"]);
    assert_eq!(value(&whole, "object")["text"], "Compte");
    let values = section(&whole, "values");
    assert_eq!(column(values, "field"), "extended.folder status");

    // What is left out stays, and a field alone goes away.
    let less = json!({ "values": [{ "field": "extended.folder" }] });
    let changed = done(&claude, &made["key"], "update", less).await;
    assert_eq!(changed["parts"]["kept"], json!(["status"]), "{changed}");
    assert_eq!(changed["parts"]["removed"], json!(["extended.folder"]));

    // Two profiles offer it.
    let role = all(&recette, "/roles").await[0]["id"].clone();
    for name in ["Atelier", "Commerce"] {
        let input = json!({ "name": name, "role_id": role, "team_id": null });
        let one = recette.ok("POST", PROFILES, input).await;
        give(&recette, &one, &[(&saved, false)]).await;
    }
    let whole = opened(&claude, &made).await;
    let profiles = section(&whole, "profiles");
    assert_eq!(column(profiles, "name"), "Atelier Commerce");
    let name = json!({ "labels.fr": "Brasseries" });
    done(&claude, &made["key"], "update", name).await;
    let other = json!({ "values": [{ "field": "status", "value": "prospect" }] });
    let answer = act(&claude, &made["key"], "update", other.clone()).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    assert!(consequences(&answer).contains("Atelier, Commerce"));
    let mut agreed = other;
    agreed["confirmed"] = json!(true);
    done(&claude, &made["key"], "update", agreed).await;

    let answer = act(&claude, &made["key"], "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    let text = confirmation(&claude, &made["key"], "delete").await;
    assert_eq!(
        text,
        "2 profils l'utilisent et ne le proposeront plus : Atelier, Commerce."
    );
    let yes = json!({ "confirmed": true });
    done(&claude, &made["key"], "delete", yes).await;
    assert_eq!(all(&recette, "/presets").await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_program_is_told_of_the_imports_that_a_preset_completes(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let rights = [
        "schemas.write",
        "schemas.create_modules",
        "presets.write",
        "imports.run",
        "accounts.write",
    ];
    let claude = program(&recette, &rights).await;
    let status = json!({ "status": "customer" });
    let customer = make(&recette, preset("accounts", "Client", status)).await;
    let profiles = all(&recette, PROFILES).await;
    give(&recette, &profiles[0], &[(&customer, false)]).await;
    let import = json!({
        "name": "Salon de mars", "object": "account", "sheet": null, "on_existing": "keep",
        "version": null, "fixed": {}, "preset": customer["id"],
        "columns": [
            { "name": "Nom", "field": "name", "by": null, "form": null, "words": {} },
        ],
    });
    recette.ok("POST", "/imports", import).await;
    give(&recette, &profiles[0], &[]).await;

    let whole = element(&claude, "Support", "preset", "Client").await;
    assert_eq!(column(section(&whole, "imports"), "name"), "Salon de mars");
    let other = json!({ "values": [{ "field": "status", "value": "prospect" }] });
    let answer = act(&claude, &whole["key"], "update", other).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    assert!(consequences(&answer).contains("Salon de mars"));
    assert_eq!(
        confirmation(&claude, &whole["key"], "delete").await,
        "Un import l'utilise et attendra un autre choix : Salon de mars."
    );
    let yes = json!({ "confirmed": true });
    done(&claude, &whole["key"], "delete", yes).await;
    assert_eq!(all(&recette, "/presets").await, json!([]));
}

/// « D-1 », « D-27 ».
fn folder() -> Value {
    json!({
        "labels.fr": "Numéro de dossier", "labels.en": "Folder number",
        "pattern": r"D-\d+", "example": "D-27",
        "messages.fr": "Un D, un tiret et un nombre.",
    })
}

#[sqlx::test(migrations = false)]
async fn a_program_writes_a_norm(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();

    for (name, wrong, field, reason) in [
        ("pattern", "D-[0-9", "pattern", "pattern_syntax"),
        ("example", "27", "example", "example_refused"),
    ] {
        let mut norm = folder();
        norm[name] = json!(wrong);
        let answer = act(&claude, &support, "add_norm", norm).await;
        assert_eq!(wrongs(&answer), [told(field, reason)], "{answer:?}");
    }
    let made = done(&claude, &support, "add_norm", folder()).await;
    let whole = element(&claude, "Support", "norm", "Numéro de dossier").await;
    assert_eq!(whole["key"], made["key"]);
    assert_eq!(menu(&whole), ["update", "try", "delete"]);
    assert_eq!(value(&whole, "pattern"), r"D-\d+");

    let on = &made["key"];
    let tried = done(&claude, on, "try", json!({ "value": "D-3" })).await;
    assert_eq!(tried["note"], "Acceptée");
    let tried = done(&claude, on, "try", json!({ "value": "3" })).await;
    let note = tried["note"].as_str().unwrap();
    assert!(note.contains("Un D, un tiret et un nombre."), "{note}");
    assert!(note.contains("D-27"), "{note}");

    // A field gets it, among those of the CRM.
    close(&recette).await;
    for name in ["Tireuse", "Pompe"] {
        ticket(&recette, name, 1).await;
    }
    open(&recette).await;
    let ticket_object = element(&claude, "Support", "object", "Ticket").await;
    let field = line(section(&ticket_object, "fields"), "Dossier").clone();
    let form = given(&claude, &field["key"], "update", json!({})).await;
    let norms = names(&parameter(&form, "norm")["values"], "key");
    assert!(norms.contains(&"folder_number".to_owned()), "{norms:?}");
    assert!(norms.contains(&"schemas.email".to_owned()), "{norms:?}");
    done(
        &claude,
        &field["key"],
        "update",
        json!({ "norm": "folder_number" }),
    )
    .await;

    // Two digits from now on.
    let longer = json!({ "pattern": r"D-\d\d" });
    let answer = act(&claude, on, "update", longer.clone()).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    let help = consequences(&answer);
    assert!(help.contains("Dossier"), "{help}");
    assert!(help.contains("respecteraient plus : 2."), "{help}");
    let saved = opened(&claude, &made).await;
    assert_eq!(value(&saved, "pattern"), r"D-\d+");
    assert_eq!(column(section(&saved, "used_by"), "name"), "Dossier");
    assert_eq!(menu(&saved), ["update", "try", "delete: setting_used"]);
    let message = json!({ "messages.fr": "D, un tiret, un nombre." });
    done(&claude, on, "update", message).await;
    let mut agreed = longer;
    agreed["confirmed"] = json!(true);
    done(&claude, on, "update", agreed).await;

    let refused = asked(&claude, Some(on), "delete").await;
    let told = &refused["unavailable"]["text"];
    assert_eq!(*told, "Encore utilisé par : Dossier (Ticket).");
    let answer = act(&claude, on, "delete", json!({})).await;
    assert_eq!(why(&answer).2, "setting_used", "{answer:?}");
    done(&claude, &field["key"], "update", json!({ "norm": null })).await;
    assert_eq!(
        confirmation(&claude, on, "delete").await,
        "Aucun champ ne l'utilise."
    );
    done(&claude, on, "delete", json!({})).await;
}

#[sqlx::test(migrations = false)]
async fn only_with_the_rights_of_the_screen(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let claude = program(&recette, &["schemas.write", "schemas.create_modules"]).await;
    let support = opened(&claude, &found(&claude, "", "Support").await).await;
    let actions = menu(&support);
    assert!(actions.contains(&"add_norm".to_owned()), "{actions:?}");
    for action in ["add_guard", "add_preset"] {
        assert!(!actions.contains(&action.to_owned()), "{actions:?}");
    }
    let client = element(&claude, "Support", "guard", "Client").await;
    assert!(menu(&client).is_empty(), "{client}");
    // The buttons of the screens follow the same rights.
    for path in ["/guards", "/presets", "/schemas/norms"] {
        let path = match path {
            "/schemas/norms" => "/schemas/norms/all-actions".to_owned(),
            path => format!("{path}/actions"),
        };
        let actions = all(&recette, &path).await;
        assert_eq!(names(&actions, "key"), ["add", "change", "delete"]);
        assert!(actions[0]["off"].is_null(), "{actions}");
    }
    close(&recette).await;
    hold(&pool, "Recette").await;
    let actions = all(&recette, "/guards/actions").await;
    assert_eq!(actions[0]["off"]["reason"], "settings_locked", "{actions}");
}
