//! Programs describe the sites to call, and the services that call them. A person approves
//! each site first, and gives the keys.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db};
use crate::modules::{hugo, refusal, why};
use crate::modules_building::{asked, at, parameter};
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::menu;
use crate::modules_pages::{choice, confirmation};
use crate::modules_view::{column, found, opened, section};
use crate::services::{KEY, Site};
use crate::views::program;
use crate::workflow_actions::ready;

const RIGHTS: [&str; 4] = [
    "schemas.write",
    "schemas.create_modules",
    "accounts.read",
    "accounts.write",
];
const KEEP: &str = r#"[ { "$source": $.features, "street": $.street } ]"#;

async fn done(client: &Client, on: &Value, action: &str, values: Value) -> Value {
    let (status, made) = act(client, on, action, values).await;
    assert_eq!(status, StatusCode::OK, "{action}: {made}");
    made
}

fn address(site: &Site) -> String {
    format!("{}/api.json?server={}", site.url, site.url)
}

/// « Trouver une adresse », on a page of this site.
fn find(name: &str, page: &str) -> Value {
    json!({
        "labels.fr": name, "labels.en": name, "contract": "m_support:site",
        "method": format!("GET {page}"), "effect": "reads",
        "inputs": [{ "labels.fr": "Texte", "labels.en": "Text", "type": "text", "required": true }],
        "parameters": r#"{ "q": $.text }"#, "keep": KEEP,
    })
}

async fn attempt(claude: &Client, service: &Value, values: Value) -> (Value, String) {
    let tried = done(claude, &service["key"], "try", values).await;
    let line = tried["tried"]["lines"][0]["values"].clone();
    (line, tried["note"].as_str().unwrap_or("-").to_owned())
}

async fn contract(client: &Client, key: &Value) -> Value {
    let path = format!("/services/contracts/{}", key.as_str().unwrap());
    client.ok("GET", &path, Value::Null).await
}

fn field<'a>(record: &'a Value, name: &str) -> &'a Value {
    let mut fields = record["fields"].as_array().unwrap().iter();
    &fields.find(|one| one["name"] == name).unwrap()["value"]
}

fn approval(key: &Value) -> String {
    format!("/services/contracts/{}/approval", key.as_str().unwrap())
}

#[sqlx::test(migrations = false)]
async fn a_program_describes_a_service_that_a_person_lets_call(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let site = Site::start(&pool).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();

    // By its address, with the only site that it names.
    let missing = act(&claude, &support, "add_contract", json!({ "name": "Site" })).await;
    assert_eq!(wrongs(&missing), [("url".into(), "required".into())]);
    let elsewhere =
        json!({ "name": "Site", "url": address(&site), "site": "https://other.example" });
    let answer = act(&claude, &support, "add_contract", elsewhere).await;
    assert_eq!(wrongs(&answer), [("site".into(), "site_to_choose".into())]);
    assert!(answer.1.to_string().contains(&site.url), "{}", answer.1);
    let values = json!({ "name": "Site", "url": address(&site) });
    let made = done(&claude, &support, "add_contract", values).await;
    let waits = format!(
        "une personne doit valider {}, dans « Modules », Support",
        site.url
    );
    let note = made["note"].as_str().unwrap();
    assert!(note.contains(&waits), "{note}");
    let added = made["parts"]["added"].as_array().unwrap();
    assert!(added.contains(&json!("POST /sms")), "{added:?}");

    // Its methods.
    let told = opened(&claude, &made).await;
    assert_eq!(
        menu(&told),
        ["find_methods", "read_method", "update", "delete"]
    );
    assert_eq!(field(&told, "to_approve"), &json!([site.url]));
    assert_eq!(field(&told, "program"), "Site web");
    let sms = done(
        &claude,
        &made["key"],
        "find_methods",
        json!({ "search": "envoyer SMS" }),
    )
    .await;
    assert_eq!(sms["tried"]["total"], 1, "{sms}");
    assert_eq!(sms["tried"]["lines"][0]["values"]["method"], "POST /sms");
    let method = json!({ "method": "POST /sms" });
    let method = done(&claude, &made["key"], "read_method", method).await;
    let method = method["tried"]["lines"][0]["values"].to_string();
    assert!(
        method.contains("text") && method.contains("example-1"),
        "{method}"
    );
    let answer = act(
        &claude,
        &made["key"],
        "read_method",
        json!({ "method": "GET /x" }),
    )
    .await;
    assert_eq!(wrongs(&answer)[0].0, "method");

    // A script that is badly written is told with its place.
    let form = asked(&claude, Some(&support), "add_service").await;
    choice(&form, "contract", "Site");
    choice(&form, "effect", "Lit seulement");
    let mut broken = find("Find address", "/search");
    broken["keep"] = json!("{ \"street\": \n .street. }");
    let answer = act(&claude, &support, "add_service", broken).await;
    assert_eq!(wrongs(&answer)[0].0, "keep");
    let told = &answer.1["error"]["errors"][0];
    assert_eq!((&told["line"], &told["column"]), (&json!(2), &json!(2)));
    let mut unknown = find("Find address", "/search");
    unknown["inputs"][0]["norm"] = json!("nothing");
    let answer = act(&claude, &support, "add_service", unknown).await;
    assert_eq!(wrongs(&answer)[0].0, "inputs[0].norm");

    let service = find("Find address", "/search");
    let service = done(&claude, &support, "add_service", service).await;
    assert!(
        service["note"].as_str().unwrap().contains(&waits),
        "{service}"
    );
    assert_eq!(service["parts"]["added"], json!(["text"]));
    let told = opened(&claude, &service).await;
    assert_eq!(menu(&told), ["update", "try", "remove_input", "delete"]);
    assert_eq!(column(section(&told, "inputs"), "key"), "text");

    // Nothing leaves as long as nobody approved the site. What would is shown.
    let (line, note) = attempt(&claude, &service, json!({ "inputs.text": "12 quai" })).await;
    assert!(
        note.starts_with("Rien n'est parti. Une personne doit valider"),
        "{note}"
    );
    let url = format!("{}/search?q=12+quai", site.url);
    assert_eq!(line["request"]["url"], url, "{line}");
    assert_eq!(
        line["problem"]["failure"]["reason"],
        "service_site_to_approve"
    );
    assert_eq!(site.calls(), 0);
    // Nor for a person, who is told the same.
    let path = format!("/services/{}/try", service["key"].as_str().unwrap());
    let call = json!({ "inputs": { "text": "12 quai" }, "call": true });
    let trial = recette.ok("POST", &path, call.clone()).await;
    let failure = &trial["trouble"]["failure"];
    assert_eq!(failure["reason"], "service_site_to_approve", "{trial}");
    assert_eq!(failure["contract"], made["key"]);
    assert_eq!(site.calls(), 0);

    // The person reads who added it, and what would leave.
    let all = recette.ok("GET", "/services/contracts", Value::Null).await;
    assert_eq!(all["contracts"][0]["to_approve"], true, "{all}");
    let shown = contract(&recette, &made["key"]).await;
    let asked = &shown["approval"];
    assert_eq!(asked["waiting"], json!([site.url]), "{shown}");
    assert_eq!(asked["program"], "Site web");
    assert_eq!(asked["by"]["name"], "Claire");
    assert_eq!(
        asked["services"][0]["service"]["labels"]["fr"],
        "Find address"
    );
    assert_eq!(asked["approve"]["names"]["fr"], "Valider ce site");
    assert_eq!(asked["withdraw"], Value::Null);
    // Neither it nor the actions that the program is given lets it do so.
    let sites = json!({ "sites": [site.url] });
    let refused = claude
        .send("POST", &approval(&made["key"]), sites.clone())
        .await;
    assert!(refused.0.is_client_error(), "{refused:?}");
    let read = json!({ "sites": [] });
    let answer = recette.send("POST", &approval(&made["key"]), read).await;
    assert_eq!(why(&answer), refusal(409, "-", "external_contract_changed"));
    let shown = recette.ok("POST", &approval(&made["key"]), sites).await;
    assert_eq!(shown["approval"]["waiting"], json!([]));
    let approved = &shown["approval"]["approved"][0];
    assert_eq!(
        (&approved["site"], &approved["name"]),
        (&json!(site.url), &json!("Claire"))
    );

    // It leaves from then on, and for the next services too.
    let (line, note) = attempt(&claude, &service, json!({ "inputs.text": "12 quai" })).await;
    assert_eq!(note, "-");
    assert_eq!(line["problem"], Value::Null, "{line}");
    assert_eq!(line["answer"]["query"], "12 quai");
    assert!(
        line["kept"].to_string().contains("12 quai des Belges"),
        "{line}"
    );
    assert_eq!(site.calls(), 1);
    let sms = json!({
        "labels.fr": "Envoyer un SMS", "labels.en": "Send SMS", "contract": "m_support:site",
        "method": "POST /sms", "effect": "changes",
        "inputs": [{ "labels.en": "To", "labels.fr": "À" }],
        "body": r#"{ "to": $.to, "text": "Bonjour" }"#, "keep": r#"{ "id": $.id }"#,
    });
    let sms = done(&claude, &support, "add_service", sms).await;
    assert_eq!(sms["note"], Value::Null);
    // It sends something: never from a program that tries it.
    let (line, note) = attempt(&claude, &sms, json!({ "inputs.to": "0612" })).await;
    assert!(note.contains("envoie ou modifie"), "{note}");
    assert_eq!(line["request"]["body"]["to"], "0612", "{line}");
    assert_eq!(site.calls(), 1);

    // Its key is given by a person, and nobody sees it again.
    let private = find("Private", "/private");
    let private = done(&claude, &support, "add_service", private).await;
    let (_, note) = attempt(&claude, &private, json!({ "inputs.text": "12" })).await;
    assert!(note.contains("doit saisir la clé d'accès"), "{note}");
    let given = async |key: &str| {
        let path = format!("/services/{}/key", private["key"].as_str().unwrap());
        let answer = recette
            .send("PUT", &path, json!({ "access_key": key }))
            .await;
        assert!(answer.0.is_success(), "{answer:?}");
    };
    given("bad-key").await;
    let (line, _) = attempt(&claude, &private, json!({ "inputs.text": "12" })).await;
    assert_eq!(
        line["problem"]["failure"]["reason"], "service_key_refused",
        "{line}"
    );
    assert!(!line.to_string().contains("bad-key"));
    given(KEY).await;
    let (line, _) = attempt(&claude, &private, json!({ "inputs.text": "12" })).await;
    assert_eq!(line["problem"], Value::Null, "{line}");
    assert!(!line.to_string().contains(KEY));

    // What is used stays.
    let answer = act(&claude, &made["key"], "delete", json!({})).await;
    assert_eq!(answer.0, StatusCode::CONFLICT);
    assert!(
        answer.1.to_string().contains("Find address"),
        "{}",
        answer.1
    );

    // The person goes back on it: nothing leaves, for anyone.
    let calls = site.calls();
    let shown = recette
        .ok("DELETE", &approval(&made["key"]), Value::Null)
        .await;
    assert_eq!(shown["approval"]["waiting"], json!([site.url]));
    let (_, note) = attempt(&claude, &service, json!({ "inputs.text": "12" })).await;
    assert!(note.contains("doit valider"), "{note}");
    let trial = recette.ok("POST", &path, call).await;
    assert_eq!(
        trial["trouble"]["failure"]["reason"],
        "service_site_to_approve"
    );
    assert_eq!(site.calls(), calls);

    for service in [&service, &sms, &private] {
        let told = confirmation(&claude, &service["key"], "delete").await;
        assert!(told.contains("définitivement"), "{told}");
        let yes = json!({ "confirmed": true });
        done(&claude, &service["key"], "delete", yes).await;
    }
    done(
        &claude,
        &made["key"],
        "delete",
        json!({ "confirmed": true }),
    )
    .await;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM system.approved_sites")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, 0);
}

#[sqlx::test(migrations = false)]
async fn a_site_is_approved_again_when_a_program_changes_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let (site, other) = (Site::start(&pool).await, Site::start(&pool).await);
    // By a person: there is nothing to approve.
    site.contract(&recette, "support", "Site", &site.url).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let all = recette.ok("GET", "/services/contracts", Value::Null).await;
    let key = all["contracts"][0]["id"].clone();
    assert_eq!(all["contracts"][0]["to_approve"], false);
    assert_eq!(contract(&recette, &key).await["approval"], Value::Null);
    let service = find("Find address", "/search");
    let service = done(&claude, &support, "add_service", service).await;
    assert_eq!(service["note"], Value::Null);
    attempt(&claude, &service, json!({ "inputs.text": "12" })).await;
    assert_eq!(site.calls(), 1);

    // Its name changes nothing. Where it leads does.
    let after = done(&claude, &key, "update", json!({ "name": "Le site" })).await;
    assert_eq!(after["note"], Value::Null);
    let text = json!({
        "openapi": "3.1.0", "info": { "title": "Site", "version": "2" },
        "servers": [{ "url": other.url }],
        "paths": { "/search": { "get": { "summary": "Chercher", "parameters": [
            { "name": "q", "in": "query", "schema": { "type": "string" } }],
            "responses": { "200": { "description": "x" } } } } },
    });
    let file = json!({ "file": text.to_string() });
    let after = done(&claude, &key, "update", file).await;
    assert!(
        after["note"].as_str().unwrap().contains(&other.url),
        "{after}"
    );
    assert!(
        after["parts"]["removed"]
            .as_array()
            .unwrap()
            .contains(&json!("POST /sms"))
    );
    let (_, note) = attempt(&claude, &service, json!({ "inputs.text": "12" })).await;
    assert!(note.contains(&other.url), "{note}");
    // Nor from a form.
    let filled = "/services/fills/accounts.addresses";
    let fields = json!([{ "output": "street", "field": "line1" }]);
    let fill = json!({ "service": "m_support:find_address", "fields": fields });
    recette.ok("PUT", filled, fill).await;
    let search = format!("{filled}/search");
    let answer = recette.send("POST", &search, json!({ "text": "12" })).await;
    assert_eq!(why(&answer), refusal(409, "-", "service_site_to_approve"));
    assert_eq!((site.calls(), other.calls()), (1, 0));
    let shown = contract(&recette, &key).await;
    assert_eq!(shown["approval"]["waiting"], json!([other.url]));
    assert_eq!(shown["approval"]["by"]["made"], false);

    // Whoever cannot make modules sees that it waits, and nothing more.
    let (hugo, _) = hugo(&recette, json!(["schemas.write"])).await;
    let shown = contract(&hugo, &key).await;
    assert_eq!(shown["approval"]["waiting"], json!([other.url]));
    assert_eq!(shown["approval"]["approve"], Value::Null);
    let sites = json!({ "sites": [other.url] });
    let answer = hugo.send("POST", &approval(&key), sites.clone()).await;
    assert_eq!(answer.0, StatusCode::FORBIDDEN);
    recette.ok("POST", &approval(&key), sites).await;
    attempt(&claude, &service, json!({ "inputs.text": "12" })).await;
    assert_eq!((site.calls(), other.calls()), (1, 1));
}

#[sqlx::test(migrations = false)]
async fn a_program_changes_a_service(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = ready(&db).await;
    let site = Site::start(&pool).await;
    site.contract(&recette, "support", "Site", &site.url).await;
    let claude = program(&recette, &RIGHTS).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    let values = find("Find address", "/search");
    let service = done(&claude, &support, "add_service", values).await;
    let key = &service["key"];

    // Only what is sent changes.
    let city = json!({ "labels.fr": "Ville", "labels.en": "City", "type": "text" });
    let after = done(&claude, key, "update", json!({ "inputs": [city] })).await;
    let parts = &after["parts"];
    assert_eq!(
        (&parts["added"], &parts["kept"]),
        (&json!(["city"]), &json!(["text"]))
    );
    let form = asked(&claude, Some(key), "update").await;
    assert_eq!(parameter(&form, "method")["value"], "GET /search");
    assert_eq!(parameter(&form, "inputs")["value"][1]["key"], "city");
    done(&claude, key, "remove_input", json!({ "input": "city" })).await;
    let told = opened(&claude, &service).await;
    assert_eq!(column(section(&told, "inputs"), "key"), "text");

    // Someone changed it since it was described.
    let form = asked(&claude, Some(key), "update").await;
    done(&claude, key, "update", json!({ "labels.fr": "Chercher" })).await;
    let body = json!({ "values": { "labels.fr": "Trouver" }, "request": form["request"] });
    let answer = claude.send("POST", &at(Some(key), "update"), body).await;
    assert_eq!(answer.0, StatusCode::CONFLICT, "{}", answer.1);

    // Nothing is written twice for the same request.
    let form = asked(&claude, Some(&support), "add_service").await;
    let values = find("Another", "/search");
    let body = json!({ "values": values, "request": form["request"] });
    let path = at(Some(&support), "add_service");
    let first = claude.ok("POST", &path, body.clone()).await;
    let again = claude.ok("POST", &path, body).await;
    assert_eq!(first["key"], again["key"]);
}
