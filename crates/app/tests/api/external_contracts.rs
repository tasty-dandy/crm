//! « Contrats externes »: what a module knows of the sites that its services call.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, norelia, open};
use crate::common::{Client, db};
use crate::copies::Company;
use crate::modules::{MODULES, hugo, module, refusal, why};
use crate::objects::id;
use crate::services::deliver;
use crate::webhooks::Site;

const CONTRACTS: &str = "/services/contracts";
const READ: &str = "/services/contracts/read";

/// A site that sends messages, as it tells it in the former version of OpenAPI.
pub const MESSAGING: &str = r##"openapi: 3.0.3
info: { title: Messagerie, version: "2.1" }
servers: [{ url: /v2 }, { url: /test }, { url: "ftp://files.example.com" }]
security: [{ key: [] }]
paths:
  /messages:
    post:
      summary: Envoyer un message
      requestBody:
        required: true
        content:
          application/json: { schema: { $ref: "#/components/schemas/Message" } }
      responses:
        "201":
          description: Parti
          content: { application/json: { schema: { $ref: "#/components/schemas/Sent" } } }
  /messages/{id}:
    get:
      summary: Lire un message
      parameters: [{ name: id, in: path, required: true, schema: { type: string } }]
      responses:
        "200":
          description: Le message
          content: { application/json: { schema: { $ref: "#/components/schemas/Message" } } }
  /contacts:
    get:
      description: Chercher un contact
      parameters: [{ name: q, in: query, required: true, schema: { type: string } }]
      responses: { "200": { description: Trouvé } }
components:
  securitySchemes: { key: { type: http, scheme: bearer } }
  schemas:
    Message:
      type: object
      required: [to, body]
      properties:
        to: { type: string }
        subject: { type: string, nullable: true }
        body: { type: string }
    Sent: { type: object, properties: { id: { type: string } } }
"##;

/// Norelia, with a module « Adresses postales » in a copy that can change.
async fn ready(db: &Db) -> (Company, Value, Client, Site) {
    let norelia = norelia(db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let made = module("postal", "Adresses postales", &["base"]);
    recette.ok("POST", MODULES, made).await;
    let site = Site::start().await;
    site.has("/api.yaml", MESSAGING);
    (norelia, copy, recette, site)
}

/// What to send to keep a contract that was just read.
pub fn input(read: &Value, name: &str) -> Value {
    json!({ "module": "postal", "name": name, "category": null, "url": read["url"],
            "site": read["sites"][0],
            "files": read["files"] })
}

async fn added(client: &Client, site: &Site) -> Value {
    let read = client.ok("POST", READ, site.at("/api.yaml")).await;
    client
        .ok("POST", CONTRACTS, input(&read, "Messagerie"))
        .await
}

async fn all(client: &Client) -> Value {
    client.ok("GET", CONTRACTS, Value::Null).await["contracts"].clone()
}

fn at(contract: &Value) -> String {
    format!("{CONTRACTS}/{}", id(contract))
}

#[sqlx::test(migrations = false)]
async fn a_module_has_the_contract_of_a_site(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette, site) = ready(&db).await;
    let read = recette.ok("POST", READ, site.at("/api.yaml")).await;
    assert_eq!(
        (&read["title"], &read["version"], &read["methods"]),
        (&json!("Messagerie"), &json!("2.1"), &json!(3))
    );
    // Only those that can be called.
    let sites = [format!("{}/v2", site.url), format!("{}/test", site.url)];
    assert_eq!(read["sites"], json!(sites));
    // To read is not to keep.
    assert_eq!(all(&recette).await, json!([]));

    let mut wanted = input(&read, " Messagerie ");
    wanted["site"] = json!(sites[1]);
    let made = recette.ok("POST", CONTRACTS, wanted.clone()).await;
    assert_eq!(
        (&made["key"], &made["name"]),
        (&json!("messagerie"), &json!("Messagerie"))
    );
    assert_eq!(
        (&made["site"], &made["sites"]),
        (&json!(sites[1]), &json!(sites))
    );
    assert_eq!(made["contract_version"], "2.1");
    let bearer = json!([{ "place": { "place": "bearer" }, "optional": false }]);
    assert_eq!(made["access"], bearer);
    assert_eq!(made["used_by"], json!([]));
    assert_eq!(
        (&made["change"]["off"], &made["delete"]["off"]),
        (&Value::Null, &Value::Null)
    );
    let methods = made["methods"].as_array().unwrap().iter();
    let methods: Vec<_> = methods.map(|one| (&one["key"], &one["summary"])).collect();
    assert_eq!(
        json!(methods),
        json!([
            ["POST /messages", "Envoyer un message"],
            ["GET /messages/{id}", "Lire un message"],
            ["GET /contacts", "Chercher un contact"]
        ])
    );
    let rows = all(&recette).await;
    let row = json!({ "id": made["id"], "module": "postal", "key": "messagerie",
                      "name": "Messagerie", "category": null, "to_approve": false });
    assert_eq!(rows, json!([row]));

    // Each method tells what it asks for and answers.
    let method = async |key: &str| {
        let path = format!("{}/method?key={key}", at(&made));
        recette.send("GET", &path, Value::Null).await
    };
    let (_, told) = method("POST%20/messages").await;
    let body = &told["method"]["body"];
    assert_eq!(
        (&body["required"], &body["writing"]),
        (&json!(true), &json!("json"))
    );
    assert_eq!(told["method"]["answer"]["status"], "201");
    let fields = told["models"][0]["fields"].as_array().unwrap().iter();
    let fields: Vec<_> = fields
        .map(|one| json!([one["key"], one["required"], one["shape"]["nullable"]]))
        .collect();
    assert_eq!(
        json!(fields),
        json!([
            ["to", true, false],
            ["subject", false, true],
            ["body", true, false]
        ])
    );
    assert_eq!(method("POST%20/none").await.0, 404);

    // Two of them have the same name in no module.
    wanted["name"] = json!("messagerie");
    let answer = recette.send("POST", CONTRACTS, wanted.clone()).await;
    let name_taken = refusal(409, "name", "external_contract_name_taken");
    assert_eq!(why(&answer), name_taken);
    wanted["name"] = json!("Autre");
    wanted["site"] = json!("https://elsewhere.example.com");
    let answer = recette.send("POST", CONTRACTS, wanted.clone()).await;
    assert_eq!(why(&answer), refusal(422, "site", "site_unknown"));

    // The production has none of it, and nothing is added there.
    let claire = &norelia.client;
    assert_eq!(all(claire).await, json!([]));
    assert_eq!(claire.status("GET", &at(&made), Value::Null).await, 404);
    let answer = claire.send("POST", CONTRACTS, wanted).await;
    assert_eq!(answer.0, StatusCode::CONFLICT, "{}", answer.1);

    let told = claire.ok("GET", CONTRACTS, Value::Null).await;
    assert_eq!(told["add"]["off"]["reason"], answer.1["error"]["reason"]);

    // Nor by who may not make modules.
    let (hugo, _) = hugo(&recette, json!(["schemas.write"])).await;
    assert_eq!(hugo.status("GET", &at(&made), Value::Null).await, 200);
    assert_eq!(hugo.status("POST", READ, site.at("/api.yaml")).await, 403);
    assert_eq!(hugo.status("DELETE", &at(&made), Value::Null).await, 403);
}

#[sqlx::test(migrations = false)]
async fn a_contract_that_cannot_be_called_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&db).await;
    site.has("/hooks.yaml", "openapi: 3.1.0\nwebhooks: { a: {} }");
    site.has("/old.json", r#"{ "swagger": "2.0" }"#);
    site.has("/page", "<html><p>Bonjour : voici</p>\n<a href=\"x: y\">");
    let large = format!("{MESSAGING}\n# {}", "x".repeat(3 * 1024 * 1024));
    site.has("/large.yaml", &large);
    let only_ftp = "openapi: 3.1.0\nservers: [{ url: 'ftp://a' }]\npaths: { /a: { get: {} } }";
    site.has("/ftp.yaml", only_ftp);
    for (path, reason) in [
        ("/hooks.yaml", "contract_without_method"),
        ("/old.json", "calls_version"),
        ("/large.yaml", "contract_too_large"),
        ("/ftp.yaml", "contract_without_site"),
        ("/nowhere", "contract_refused"),
        ("/private", "contract_refused"),
        ("/slow", "contract_silent"),
    ] {
        let answer = recette.send("POST", READ, site.at(path)).await;
        assert_eq!(why(&answer), refusal(422, "url", reason), "{path}");
    }
    let page = recette.send("POST", READ, site.at("/page")).await;
    assert_eq!(page.0, StatusCode::UNPROCESSABLE_ENTITY);

    // A file is next to nothing: it has to name its site.
    for (text, reason) in [
        ("a: 1\na: 2", "contract_unreadable"),
        (
            "openapi: 3.1.0\npaths: { /a: { get: {} } }",
            "contract_without_site",
        ),
    ] {
        let answer = recette.send("POST", READ, json!({ "text": text })).await;
        assert_eq!(why(&answer), refusal(422, "file", reason), "{text}");
    }
    assert_eq!(all(&recette).await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn a_contract_only_changes_when_someone_says_so(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&db).await;
    let made = added(&recette, &site).await;
    let again = format!("{}/read", at(&made));
    let nothing = json!({ "text": null });
    let told = recette.ok("POST", &again, nothing.clone()).await;
    assert_eq!(
        (&told["same"], &told["changes"]),
        (&json!(true), &json!([]))
    );

    let next = MESSAGING
        .replace("version: \"2.1\"", "version: \"2.2\"")
        .replace("required: [to, body]", "required: [to, body, subject]")
        .replace("  /contacts:", "  /people:");
    site.has("/api.yaml", &next);
    // Nothing moves here by itself.
    let shown = recette.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(shown, made);
    let told = recette.ok("POST", &again, nothing.clone()).await;
    assert_eq!(
        (&told["same"], &told["contract_version"]),
        (&json!(false), &json!("2.2"))
    );
    assert_eq!(
        told["changes"],
        json!([{ "method": "POST /messages", "what": "changed" },
               { "method": "GET /messages/{id}", "what": "changed" },
               { "method": "GET /contacts", "what": "gone" },
               { "method": "GET /people", "what": "new" }])
    );
    assert_eq!(recette.ok("GET", &at(&made), Value::Null).await, made);

    let wanted = json!({ "name": "Messages", "category": null, "site": made["site"], "files": told["files"],
                         "version": made["version"] });
    let moved = recette.ok("PUT", &at(&made), wanted.clone()).await;
    assert_eq!(
        (&moved["contract_version"], &moved["name"], &moved["key"]),
        (&json!("2.2"), &json!("Messages"), &json!("messagerie"))
    );
    assert_ne!(moved["read_at"], made["read_at"]);
    // Whoever read it before sees that it changed.
    let answer = recette.send("PUT", &at(&made), wanted).await;
    assert_eq!(why(&answer), refusal(409, "-", "external_contract_changed"));
    // Another name only is no other reading.
    let named = json!({ "name": "Messagerie", "category": null, "site": moved["site"], "files": null,
                        "version": moved["version"] });
    let named = recette.ok("PUT", &at(&made), named).await;
    assert_eq!(named["read_at"], moved["read_at"]);

    // One that was given as a file waits for another file.
    let servers = "servers: [{ url: 'https://api.example.com' }, ";
    let text = MESSAGING.replace("servers: [", servers);
    let read = recette.ok("POST", READ, json!({ "text": text })).await;
    assert_eq!(read["sites"], json!(["https://api.example.com"]));
    let answer = recette
        .send("POST", CONTRACTS, input(&read, "Fichier"))
        .await;
    // Its name is looked up, which the tests may not do.
    let file = match answer.0 {
        StatusCode::CREATED => answer.1,
        _ => panic!("{}", answer.1),
    };
    let again = format!("{}/read", at(&file));
    let answer = recette.send("POST", &again, nothing).await;
    assert_eq!(why(&answer), refusal(422, "text", "required"));
    let told = recette.ok("POST", &again, json!({ "text": text })).await;
    assert_eq!(told["same"], true);
    recette.ok("DELETE", &at(&file), Value::Null).await;
    assert_eq!(recette.status("GET", &at(&file), Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_contract_goes_with_its_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, site) = ready(&db).await;
    let claire = &norelia.client;
    let made = added(&recette, &site).await;
    let closed = recette
        .ok("POST", CLOSE, json!({ "name": "Contrat" }))
        .await;
    let number = closed["number"].as_i64().unwrap();
    deliver(claire, &copy, number, json!({})).await;
    let shown = claire.ok("GET", &at(&made), Value::Null).await;
    assert_eq!(shown["methods"], made["methods"]);
    let check = "/environments/repository/check";
    claire.ok("POST", check, Value::Null).await;
    let files = norelia
        .git
        .git("norelia", &["ls-tree", "-r", "--name-only", "crm"])
        .await;
    let file = files
        .lines()
        .find(|file| file.contains("services.contracts"));
    assert!(
        file.is_some_and(|file| file.starts_with("modules/postal/")),
        "{files}"
    );

    // And leaves with it.
    open(&recette).await;
    recette
        .ok("DELETE", &format!("{MODULES}/postal"), Value::Null)
        .await;
    assert_eq!(all(&recette).await, json!([]));
}

const CATEGORIES: &str = "/services/categories";

fn category(key: &str, fr: &str, en: &str) -> Value {
    json!({ "key": key, "labels": { "fr": fr, "en": en } })
}

/// What can be done, and why not.
fn off(action: &Value) -> &Value {
    &action["off"]["reason"]
}

#[sqlx::test(migrations = false)]
async fn contracts_are_sorted_in_the_categories_of_the_company(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, site) = ready(&db).await;
    let claire = &norelia.client;
    let empty = recette.ok("GET", CATEGORIES, Value::Null).await;
    assert_eq!(empty["categories"], json!([]));
    assert_eq!(empty["add"]["off"], Value::Null);

    let sms = category("sms_service", "Service de SMS", "SMS service");
    let sms = recette.ok("POST", CATEGORIES, sms).await;
    assert_eq!(sms["key"], "sms_service");
    // Its key comes from its name in English, or from what there is.
    let labels = json!({ "labels": { "fr": "Recherche d'adresse", "en": "Address search" } });
    let search = recette.ok("POST", CATEGORIES, labels).await;
    assert_eq!(search["key"], "address_search");
    for (input, refused) in [
        (
            category("other", "service de sms", "Other"),
            refusal(409, "labels.fr", "category_exists"),
        ),
        (
            category("sms_service", "Autre", "Other"),
            refusal(409, "key", "key_taken"),
        ),
        (
            category("2fa", "Autre", "Other"),
            refusal(422, "key", "key_format"),
        ),
    ] {
        let answer = recette.send("POST", CATEGORIES, input).await;
        assert_eq!(why(&answer), refused);
    }

    // A contract has one when it is added, or later, or none.
    let read = recette.ok("POST", READ, site.at("/api.yaml")).await;
    let mut wanted = input(&read, "Messagerie");
    wanted["category"] = json!("nowhere");
    let answer = recette.send("POST", CONTRACTS, wanted.clone()).await;
    assert_eq!(why(&answer), refusal(422, "category", "unknown_category"));
    wanted["category"] = json!("sms_service");
    let made = recette.ok("POST", CONTRACTS, wanted).await;
    assert_eq!(made["category"], "sms_service");
    assert_eq!(all(&recette).await[0]["category"], "sms_service");
    let moved = json!({ "name": "Messagerie", "category": "address_search", "site": made["site"],
                        "files": null, "version": made["version"] });
    let made = recette.ok("PUT", &at(&made), moved).await;
    assert_eq!(made["category"], "address_search");

    // Another name is the same category.
    let search = format!("{CATEGORIES}/{}", id(&search));
    let names = json!({ "labels": { "fr": "Adresses", "en": "Addresses" } });
    let renamed = recette.ok("PUT", &search, names).await;
    assert_eq!(renamed["key"], "address_search");
    assert_eq!(renamed["used_by"][0]["id"], made["id"]);
    assert_eq!(off(&renamed["delete"]), "setting_used");

    // One that has a contract stays. One that has none leaves.
    let answer = recette.send("DELETE", &search, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"], renamed["used_by"]);
    let sms = format!("{CATEGORIES}/{}", id(&sms));
    recette.ok("DELETE", &sms, Value::Null).await;
    assert_eq!(recette.status("DELETE", &sms, Value::Null).await, 404);

    // The list goes to the production and to git with the other settings, and is locked there.
    let closed = recette
        .ok("POST", CLOSE, json!({ "name": "Catégories" }))
        .await;
    let number = closed["number"].as_i64().unwrap();
    deliver(claire, &copy, number, json!({})).await;
    let there = claire.ok("GET", CATEGORIES, Value::Null).await;
    assert_eq!(there["categories"][0]["labels"]["fr"], "Adresses");
    assert_eq!(off(&there["add"]), "settings_locked");
    assert_eq!(off(&there["categories"][0]["rename"]), "settings_locked");
    let other = category("other", "Autre", "Other");
    assert_eq!(claire.status("POST", CATEGORIES, other).await, 409);
    claire
        .ok("POST", "/environments/repository/check", Value::Null)
        .await;
    let files = norelia
        .git
        .git("norelia", &["ls-tree", "-r", "--name-only", "crm"])
        .await;
    assert!(files.contains("services.categories"), "{files}");
}

/// Its services are told before it changes, and nothing leaves once their method is gone.
#[sqlx::test(migrations = false)]
async fn a_contract_that_changes_tells_its_services(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette, site) = ready(&db).await;
    let made = added(&recette, &site).await;
    let service = json!({ "module": "postal", "key": "warn", "labels": { "fr": "Prévenir" },
        "definition": {
            "type": "open_api", "effect": "changes", "contract": "m_postal:messagerie",
            "method": "POST /messages", "object": "account",
            "inputs": [{ "key": "text", "labels": { "fr": "Message" } }], "parameters": "",
            "body": r#"{ "to": $.phone, "body": $.text }"#, "keep": r#"{ "id": $.id }"# } });
    let service = recette.ok("POST", "/services", service).await;
    let own = format!("/services/{}", id(&service));
    let used = recette.ok("GET", &at(&made), Value::Null).await;
    let methods = used["methods"].as_array().unwrap().iter();
    let mut methods = methods.filter(|one| one["key"] == "POST /messages");
    let uses = &methods.next().unwrap()["used_by"];
    assert_eq!(uses[0]["id"], service["id"], "{used}");

    // One more thing is asked for: that is said of the method that this service calls.
    let again = format!("{}/read", at(&made));
    let more = MESSAGING.replace("required: [to, body]", "required: [to, body, subject]");
    site.has("/api.yaml", &more);
    let told = recette.ok("POST", &again, json!({ "text": null })).await;
    let changed = json!({ "method": "POST /messages", "what": "changed" });
    assert_eq!(told["changes"][0], changed, "{told}");

    // Its method goes: the service says so, and sends nothing.
    site.has(
        "/api.yaml",
        &MESSAGING.replace("  /messages:", "  /letters:"),
    );
    let told = recette.ok("POST", &again, json!({ "text": null })).await;
    let version = recette.ok("GET", &at(&made), Value::Null).await["version"].clone();
    let wanted = json!({ "version": version, "name": "Messagerie", "category": null,
        "site": made["site"], "files": told["files"] });
    recette.ok("PUT", &at(&made), wanted).await;
    let look = json!({ "inputs": null, "call": false });
    let trial = recette.ok("POST", &format!("{own}/try"), look).await;
    let gone = json!({ "reason": "service_method_gone", "method": "POST /messages" });
    assert_eq!(trial["trouble"]["failure"], gone, "{trial}");
    let shown = recette.ok("GET", &own, Value::Null).await;
    assert_eq!(shown["site"], Value::Null);
}
