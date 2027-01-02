//! Programs make the events of a company, with their fields and the dates that have them leave.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{hold, release};
use crate::business_events::{EVENTS, requested};
use crate::common::{Client, db};
use crate::modules::{MODULES, change, module, why};
use crate::modules_building::{asked, at, names, parameter};
use crate::modules_fields::given;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::{element, menu};
use crate::modules_pages::confirmation;
use crate::modules_view::{column, found, line, opened, section, value};
use crate::objects::{DEAL, close, ready};
use crate::views::program;

const RIGHTS: [&str; 2] = ["schemas.write", "schemas.create_modules"];
const RULES: &str = "/agenda/rules";

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

fn told(field: &str, reason: &str) -> (String, String) {
    (field.to_owned(), reason.to_owned())
}

/// « Contrat à renouveler », with an amount and a customer.
fn to_renew() -> Value {
    json!({
        "labels.fr": "Contrat à renouveler", "labels.en": "Contract to renew",
        "fields": [
            { "labels.fr": "Montant", "labels.en": "Amount", "type": "number" },
            { "labels.fr": "Client", "labels.en": "Customer", "type": "text" },
        ],
    })
}

/// « 30 jours avant la fin, à 8 h ».
fn before_the_end() -> Value {
    json!({
        "object": DEAL, "field": "extended.ends_on", "amount": 30, "at": "08:00",
        "values": [{ "field": "amount", "source": "record.extended.amount" }],
    })
}

struct Built {
    recette: Client,
    claude: Client,
    sales: Value,
    event: Value,
}

/// The opportunities end at a date, and have an amount.
async fn built(pool: &PgPool) -> Built {
    let db = db(pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &RIGHTS).await;
    let sales = found(&claude, "", "Ventes").await["key"].clone();
    let deal = element(&claude, "Ventes", "object", "Opportunité").await["key"].clone();
    for (french, english, kind) in [
        ("Date de fin", "Ends on", "date"),
        ("Montant", "Amount", "number"),
    ] {
        let one = json!({ "labels.fr": french, "labels.en": english, "type": kind });
        done(&claude, &deal, "add_field", one).await;
    }
    let event = done(&claude, &sales, "add_event", to_renew()).await;
    Built {
        recette,
        claude,
        sales,
        event,
    }
}

async fn saved(client: &Client) -> Value {
    client.ok("GET", EVENTS, Value::Null).await["own"].clone()
}

#[sqlx::test(migrations = false)]
async fn a_program_makes_an_event_with_its_fields(pool: PgPool) {
    let Built {
        recette,
        claude,
        sales,
        event,
    } = built(&pool).await;
    assert_eq!(event["parts"]["added"].as_array().unwrap().len(), 2);
    let own = saved(&recette).await;
    assert_eq!(own[0]["key"], "sales.contract_to_renew");
    assert_eq!(own[0]["module"], "sales");

    let key = &event["key"];
    let whole = element(&claude, "Ventes", "event", "Contrat à renouveler").await;
    assert_eq!(whole["key"], *key);
    assert_eq!(menu(&whole), ["update", "add_field", "delete", "add_date"]);
    assert_eq!(value(&whole, "event"), "event.sales.contract_to_renew");
    assert_eq!(column(section(&whole, "fields"), "key"), "amount customer");
    assert_eq!(column(section(&whole, "sent_by"), "name"), "");
    assert_eq!(column(section(&whole, "heard_by"), "name"), "");

    // Each module has its own names: only the same one twice is refused.
    let installation = module("installation", "Installation", &[]);
    recette.ok("POST", MODULES, installation).await;
    requested(&recette).await;
    let same = json!({ "labels.fr": "Autre", "labels.en": "Contract to renew" });
    let answer = act(&claude, &sales, "add_event", same).await;
    assert_eq!(wrongs(&answer), [told("key", "event_key_taken")]);
    let module = &answer.1["error"]["errors"][0]["module"];
    assert_eq!(module["fr"], "Ventes");
    // For a workflow of the module, its key says so before it is made.
    let workflow = json!({ "key": "deal_follow_up", "labels": { "fr": "Suivi" }, "object": DEAL,
        "definition": { "starts": [{ "event": format!("{DEAL}.created") }], "steps": [
            { "key": "open", "labels": { "fr": "Ouverte" }, "transitions": [] }] } });
    recette.ok("POST", "/workflows/sales", workflow).await;
    let chosen = json!({ "labels.fr": "Attente", "labels.en": "Standby",
                         "workflow": "deal_follow_up" });
    let made = done(&claude, &sales, "add_event", chosen).await;
    let whole = opened(&claude, &made).await;
    assert_eq!(value(&whole, "event"), "event.sales.deal_follow_up.standby");
    done(&claude, &made["key"], "delete", json!({})).await;
    // A field that is wrong: nothing is made.
    let mut wrong = to_renew();
    wrong["labels.en"] = json!("Other");
    wrong["fields"][0]["minimum"] = json!(5);
    wrong["fields"][0]["maximum"] = json!(1);
    let answer = act(&claude, &sales, "add_event", wrong).await;
    assert_ne!(answer.0, StatusCode::OK, "{answer:?}");
    assert_eq!(saved(&recette).await.as_array().unwrap().len(), 2);

    // A forgotten field stays, and the key does not change.
    let more = json!({
        "labels.fr": "Contrat bientôt fini",
        "fields": [{ "labels.fr": "Jour", "labels.en": "Day", "type": "date" }],
    });
    let made = done(&claude, key, "update", more).await;
    assert_eq!(made["parts"]["added"].as_array().unwrap().len(), 1);
    let whole = opened(&claude, &event).await;
    assert_eq!(whole["name"], "Contrat bientôt fini");
    assert_eq!(value(&whole, "event"), "event.sales.contract_to_renew");
    let fields = section(&whole, "fields");
    assert_eq!(column(fields, "key"), "amount customer day");

    // Each field opens and is set as that of an object.
    let day = opened(&claude, line(fields, "Jour")).await;
    assert_eq!(menu(&day), ["update", "delete"]);
    let form = asked(&claude, Some(&day["key"]), "update").await;
    let values = json!({ "labels.fr": "Jour dit",
                         "type": form["record"]["type"].as_str().unwrap_or("date") });
    done(&claude, &day["key"], "update", values).await;
    done(&claude, &day["key"], "delete", json!({})).await;
    let note = json!({ "labels.fr": "Note", "labels.en": "Note", "type": "text" });
    done(&claude, key, "add_field", note).await;
    let whole = opened(&claude, &event).await;
    assert_eq!(
        column(section(&whole, "fields"), "key"),
        "amount customer note"
    );

    // Those of the CRM are read, and not changed.
    let base = opened(&claude, &found(&claude, "", "Module de base").await).await;
    let created = line(section(&base, "event"), "Fiche créée");
    let created = opened(&claude, created).await;
    assert_eq!(menu(&created), Vec::<String>::new());
    assert_eq!(value(&created, "event"), "{type}.created");

    let text = confirmation(&claude, key, "delete").await;
    assert!(text.contains("Rien ne pourra plus le déclencher"), "{text}");
    assert_eq!(saved(&recette).await.as_array().unwrap().len(), 2);
    close(&recette).await;
    hold(&pool, "Recette").await;
    let whole = opened(&claude, &event).await;
    assert_eq!(menu(&whole)[0], "update: settings_locked");
    release(&pool, "Recette").await;
    crate::batches::open(&recette).await;
    done(&claude, key, "delete", json!({})).await;
    assert_eq!(saved(&recette).await.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_program_has_an_event_leave_at_a_date(pool: PgPool) {
    let Built {
        recette,
        claude,
        sales,
        event,
    } = built(&pool).await;
    let key = &event["key"];

    // What each field can have is told with the object.
    let form = given(&claude, key, "add_date", json!({ "object": DEAL })).await;
    let dates = names(&parameter(&form, "field")["values"], "key");
    assert!(dates.contains(&"extended.ends_on".to_owned()), "{dates:?}");
    let help = parameter(&form, "values")["help"].as_str().unwrap();
    let amount = "amount (Montant) : value, source = ";
    assert!(help.contains(amount), "{help}");
    assert!(help.contains("record.extended.amount"), "{help}");

    // Everything that is wrong at once.
    let mut wrong = before_the_end();
    wrong["amount"] = json!(4000);
    wrong["at"] = json!("8h");
    wrong["values"] = json!([
        { "field": "customer", "source": "record.nothing" },
        { "field": "amount", "value": "beaucoup" },
    ]);
    let answer = act(&claude, key, "add_date", wrong).await;
    let all: Vec<_> = wrongs(&answer)
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    let fields = ["amount", "at", "values[1].value", "values[0].source"];
    assert_eq!(all, fields, "{answer:?}");

    let made = done(&claude, key, "add_date", before_the_end()).await;
    let note = made["note"].as_str().unwrap();
    assert!(note.contains("pour les fiches qui existent déjà"), "{note}");
    assert!(
        note.contains("Rien n'écoute encore cet évènement"),
        "{note}"
    );
    let rules = recette.ok("GET", RULES, Value::Null).await;
    assert_eq!(rules.as_array().unwrap().len(), 1);
    assert_eq!(rules[0]["amount"], 30);

    let whole = opened(&claude, &event).await;
    let date = line(section(&whole, "sent_by"), "30 jours avant Date de fin");
    let date = opened(&claude, date).await;
    assert_eq!(date["key"], made["key"]);
    assert_eq!(menu(&date), ["update", "delete"]);
    assert_eq!(value(&date, "at"), "08:00");
    assert_eq!(column(section(&date, "values"), "field"), "amount");

    // What is left out stays.
    let later = json!({
        "object": DEAL, "field": "extended.ends_on", "amount": 2, "unit": "week",
        "values": [{ "field": "customer", "value": "Inconnu" }],
    });
    done(&claude, &made["key"], "update", later).await;
    let date = opened(&claude, &made).await;
    assert_eq!(date["name"], "2 semaines avant Date de fin");
    assert_eq!(value(&date, "at"), "08:00");
    assert_eq!(column(section(&date, "values"), "field"), "amount customer");
    let empty = json!({
        "object": DEAL, "field": "extended.ends_on", "amount": 2,
        "values": [{ "field": "customer" }],
    });
    done(&claude, &made["key"], "update", empty).await;

    // The date does not fill in the customer: nobody makes it required without knowing.
    let required = json!({ "fields": [{ "key": "customer", "required": true }] });
    let (status, answer) = act(&claude, key, "update", required.clone()).await;
    assert_ne!(status, StatusCode::OK);
    let told_all = answer.to_string();
    assert!(told_all.contains("event_not_filled"), "{answer}");
    assert!(told_all.contains("Date de fin"), "{answer}");
    let whole = opened(&claude, &event).await;
    let customer = line(section(&whole, "fields"), "Client");
    assert_eq!(customer["values"]["required"], false);
    let mut agreed = required;
    agreed["confirmed"] = json!(true);
    done(&claude, key, "update", agreed).await;
    // From now on it has to be there.
    let (_, answer) = act(&claude, key, "add_date", before_the_end()).await;
    assert!(answer.to_string().contains("values.customer"), "{answer}");

    // An automation listens: it is told, and the event is no longer deleted.
    let listening = json!({
        "labels.fr": "Relancer", "labels.en": "Chase", "object": DEAL,
        "starts": [{ "event": "event.sales.contract_to_renew" }],
        "boxes": [{ "key": "pause", "service": "crm:wait" }],
        "values": [
            { "box": "pause", "field": "amount", "value": "1" },
            { "box": "pause", "field": "unit", "value": "hours" },
        ],
    });
    done(&claude, &sales, "add_automation", listening).await;
    let whole = opened(&claude, &event).await;
    assert_eq!(column(section(&whole, "heard_by"), "name"), "Relancer");
    let mut another = before_the_end();
    another["values"][0] = json!({ "field": "customer", "value": "Inconnu" });
    let second = done(&claude, key, "add_date", another).await;
    assert!(!second["note"].as_str().unwrap().contains("Rien n'écoute"));
    let path = at(Some(key), "delete");
    let answer = claude.send("GET", &path, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used");
    assert!(answer.1.to_string().contains("Relancer"), "{answer:?}");

    // A date goes once the person knows.
    let text = confirmation(&claude, &made["key"], "delete").await;
    assert!(text.contains("prochains départs sont annulés"), "{text}");
    let answer = act(&claude, &made["key"], "delete", json!({})).await;
    assert_eq!(wrongs(&answer), [told("confirmed", "required")]);
    let yes = json!({ "confirmed": true });
    done(&claude, &made["key"], "delete", yes).await;
    let rules = recette.ok("GET", RULES, Value::Null).await;
    assert_eq!(rules.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = false)]
async fn only_what_the_module_needs_is_listened_to(pool: PgPool) {
    let Built {
        recette,
        claude,
        sales,
        ..
    } = built(&pool).await;
    let installation = module("installation", "Installation", &[]);
    recette.ok("POST", MODULES, installation).await;
    requested(&recette).await;
    let listening = json!({
        "labels.fr": "Poser", "labels.en": "Fit", "object": DEAL,
        "starts": [{ "event": "event.installation.installation_requested" }],
        "boxes": [{ "key": "pause", "service": "crm:wait" }],
        "values": [
            { "box": "pause", "field": "amount", "value": "1" },
            { "box": "pause", "field": "unit", "value": "hours" },
        ],
    });
    let form = given(&claude, &sales, "add_automation", json!({ "object": DEAL })).await;
    assert!(form.to_string().contains("Modifier le module"), "{form}");
    let answer = act(&claude, &sales, "add_automation", listening.clone()).await;
    assert_ne!(answer.0, StatusCode::OK, "{answer:?}");
    assert!(answer.1.to_string().contains("out_of_reach"), "{answer:?}");

    // The same for the records whose date has an event leave.
    let other = element(&claude, "Installation", "event", "Installation demandée").await;
    let form = asked(&claude, Some(&other["key"]), "add_date").await;
    let object = parameter(&form, "object");
    assert!(
        object["help"]
            .as_str()
            .unwrap()
            .contains("Modifier le module"),
        "{object}"
    );
    let all = object["values"].as_array().unwrap().iter();
    let deal = all.clone().find(|one| one["key"] == DEAL).unwrap();
    let off = deal["unavailable"]["text"].as_str().unwrap();
    assert!(off.contains("Modifier le module"), "{off}");
    let mut far = before_the_end();
    far["values"] = json!([{ "field": "wished_date", "value": "2027-02-01" }]);
    let answer = act(&claude, &other["key"], "add_date", far).await;
    assert_ne!(answer.0, StatusCode::OK, "{answer:?}");
    assert!(answer.1.to_string().contains("out_of_reach"), "{answer:?}");

    let sales_path = format!("{MODULES}/sales");
    let needs = change("Ventes", &["installation"]);
    recette.ok("PUT", &sales_path, needs).await;
    done(&claude, &sales, "add_automation", listening).await;
}
