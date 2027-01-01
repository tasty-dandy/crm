//! The services that send data to the tenant: their contracts, the methods that the
//! modules can use, and what is about people in them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::culture::Names;
use crm_kernel::events::BoxFuture;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Db, Migration, Module, Registry, TenantTx};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{norelia, open};
use crate::common::{Client, app_with, db, db_of, secret_key};
use crate::modules::{hugo, refusal, why};
use crate::objects::id;
use crate::removal::ended_batch;
use crate::updates::{ended, update_of};

const WEBHOOKS: &str = "/webhooks";
const READ: &str = "/webhooks/read";
const SERVICES: &str = "/webhooks/services";
const CONTRACTS: &str = "/webhooks/contracts";
const CLIENT: &str = "#/components/schemas/Client";
const ORDER: &str = "#/components/schemas/Commande";

pub const SHOP: &str = r##"openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee:
    post:
      description: Envoyé à la validation du panier.
      requestBody:
        content:
          application/json:
            schema: { $ref: "#/components/schemas/Commande" }
  commande.annulee:
    post:
      requestBody:
        content:
          application/json:
            schema: { type: object, properties: { numero: { type: string } } }
  client.modifie:
    post:
      requestBody:
        content:
          application/json:
            schema: { $ref: "#/components/schemas/Client" }
components:
  schemas:
    Commande:
      type: object
      required: [numero]
      properties:
        numero: { type: string }
        client: { $ref: "#/components/schemas/Client" }
        lignes: { type: array, items: { $ref: "#/components/schemas/Ligne" } }
    Client:
      type: object
      required: [email]
      properties:
        email: { type: string, format: email }
        nom: { type: string }
        parrain: { $ref: "#/components/schemas/Client" }
    Ligne:
      type: object
      properties:
        quantite: { type: integer }
"##;

/// What publishes contracts, on this machine.
#[derive(Clone)]
struct Site {
    url: String,
    pages: Arc<Mutex<HashMap<String, String>>>,
}

impl Site {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = Self {
            url: format!("http://{}", listener.local_addr().unwrap()),
            pages: Arc::default(),
        };
        site.has("/shop.yaml", SHOP);
        let app = Router::new().fallback(answer).with_state(site.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        site
    }

    fn has(&self, path: &str, text: &str) {
        let mut pages = self.pages.lock().unwrap();
        pages.insert(path.to_owned(), text.to_owned());
    }

    fn at(&self, path: &str) -> Value {
        json!({ "url": format!("{}{path}", self.url) })
    }
}

async fn answer(State(site): State<Site>, request: Request) -> Response {
    let path = request.uri().path().to_owned();
    match path.as_str() {
        "/latest" => (StatusCode::FOUND, [("location", "/v4/shop.yaml")]).into_response(),
        "/around" => (StatusCode::FOUND, [("location", "/around")]).into_response(),
        "/private" => StatusCode::UNAUTHORIZED.into_response(),
        "/slow" => {
            tokio::time::sleep(Duration::from_secs(8)).await;
            StatusCode::OK.into_response()
        }
        "/latin" => vec![b'a', 0xe9].into_response(),
        _ => match site.pages.lock().unwrap().get(&path) {
            Some(text) => text.clone().into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        },
    }
}

/// The input of a service whose contract was just read there.
async fn from(client: &Client, site: &Site, name: &str, exposed: &[&str]) -> Value {
    let read = client.ok("POST", READ, site.at("/shop.yaml")).await;
    json!({ "name": name, "exposed": exposed, "personal": {},
            "source": { "from": "address", "url": read["url"], "files": read["files"] } })
}

fn with(input: &Value, changes: Value) -> Value {
    let mut input = input.clone();
    for (key, value) in changes.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

/// What to send to save a service as it is.
fn same(service: &Value) -> Value {
    json!({ "name": service["name"], "exposed": service["exposed"],
            "personal": service["personal"], "version": service["version"],
            "source": { "from": "address", "url": service["url"], "files": null } })
}

fn names(all: &Value) -> Vec<&str> {
    let all = all.as_array().unwrap().iter();
    all.map(|one| one["name"].as_str().unwrap_or("-")).collect()
}

async fn nothing_saved(client: &Client) {
    let all = client.ok("GET", WEBHOOKS, Value::Null).await;
    assert_eq!(all, json!({ "services": [], "contracts": [] }));
}

/// Norelia while its settings can change, in a copy.
async fn ready(db: &Db) -> (crate::copies::Company, Value, Client) {
    let norelia = norelia(db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    (norelia, copy, recette)
}

#[sqlx::test(migrations = false)]
async fn a_service_exposes_what_is_chosen_in_its_contract(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let site = Site::start().await;
    nothing_saved(&recette).await;

    let read = recette.ok("POST", READ, site.at("/shop.yaml")).await;
    let contract = &read["contract"];
    let methods = ["commande.creee", "commande.annulee", "client.modifie"];
    assert_eq!(names(&contract["methods"]), methods);
    let first = &contract["methods"][0];
    assert_eq!(first["documentation"], "Envoyé à la validation du panier.");
    // The one without a name is told by its place.
    assert_eq!(
        names(&contract["models"]),
        ["Commande", "-", "Client", "Ligne"]
    );
    let email = &contract["models"][2]["fields"][0];
    assert_eq!(email["key"], "email");
    assert_eq!(email["required"], true);
    assert_eq!(email["shape"]["kinds"], json!(["text"]));
    assert_eq!(email["shape"]["format"], "email");
    let rows = &contract["models"][0]["fields"][2];
    assert_eq!(rows["shape"]["wraps"], json!(["list"]));
    assert_eq!(rows["required"], false);
    // To read is not to keep.
    nothing_saved(&recette).await;

    let input = from(
        &recette,
        &site,
        " Boutique en ligne ",
        &["client.modifie", "commande.creee"],
    );
    let made = recette.ok("POST", SERVICES, input.await).await;
    assert_eq!(made["name"], "Boutique en ligne");
    // In the order of the contract.
    assert_eq!(made["exposed"], json!(["commande.creee", "client.modifie"]));
    assert_eq!(&made["contract"], contract);
    let all = recette.ok("GET", WEBHOOKS, Value::Null).await;
    let row = json!({ "id": made["id"], "name": "Boutique en ligne", "url": read["url"],
                      "file": null, "exposed": 2 });
    assert_eq!(all, json!({ "services": [row], "contracts": [] }));

    // What is not exposed does not exist for the modules.
    let exposed = recette.ok("GET", "/webhooks/exposed", Value::Null).await;
    let contract = &exposed[0]["contract"];
    assert_eq!(
        names(&contract["methods"]),
        ["commande.creee", "client.modifie"]
    );
    assert_eq!(names(&contract["models"]), ["Commande", "Client", "Ligne"]);

    let path = format!("{SERVICES}/{}", id(&made));
    let none = with(&same(&made), json!({ "exposed": [] }));
    let saved = recette.ok("PUT", &path, none).await;
    assert_eq!(saved["version"], 2);
    let exposed = recette.ok("GET", "/webhooks/exposed", Value::Null).await;
    assert_eq!(exposed, json!([]));

    // Whoever read it before sees that it changed.
    let late = recette.send("PUT", &path, same(&made)).await;
    assert_eq!(why(&late), refusal(409, "-", "webhook_service_changed"));
    let unknown = with(&same(&saved), json!({ "exposed": ["commande.perdue"] }));
    let answer = recette.send("PUT", &path, unknown).await;
    assert_eq!(why(&answer), refusal(422, "exposed", "unknown_method"));
    let twice = from(&recette, &site, "boutique EN ligne", &[]).await;
    let answer = recette.send("POST", SERVICES, twice).await;
    assert_eq!(why(&answer), refusal(409, "name", "webhook_name_taken"));
}

#[sqlx::test(migrations = false)]
async fn a_contract_that_says_nothing_useful_is_refused(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let site = Site::start().await;
    site.has(
        "/empty.yaml",
        "openapi: 3.1.0\ninfo: {title: a}\npaths: {}\n",
    );
    site.has(
        "/old.json",
        r#"{ "openapi": "3.0.3", "webhooks": { "a": {} } }"#,
    );
    site.has("/page", "<html><p>Bonjour : voici</p>\n<a href=\"x: y\">");
    site.has(
        "/broken.json",
        "{\n  \"openapi\": \"3.1.0\",\n  \"webhooks\" 1\n}",
    );
    site.has(
        "/lost.yaml",
        "openapi: 3.1.0\nwebhooks: { a: { $ref: 'gone.yaml#/a' } }",
    );
    site.has(
        "/large.yaml",
        &format!("{SHOP}\n# {}", "x".repeat(1024 * 1024)),
    );
    site.has("/deep.json", &"[".repeat(5000));
    site.has(
        "/circle.yaml",
        "openapi: 3.1.0\nwebhooks: { a: { $ref: '#/webhooks/a' } }",
    );
    for (path, status, reason) in [
        ("/empty.yaml", 422, "contract_without_webhook"),
        ("/old.json", 422, "contract_version"),
        ("/broken.json", 422, "contract_unreadable"),
        ("/latin", 422, "contract_unreadable"),
        ("/lost.yaml", 422, "contract_refused"),
        ("/large.yaml", 422, "contract_too_large"),
        ("/deep.json", 422, "contract_too_complex"),
        ("/circle.yaml", 422, "contract_part_missing"),
        ("/private", 422, "contract_refused"),
        ("/nowhere", 422, "contract_refused"),
        ("/slow", 422, "contract_silent"),
        ("/around", 422, "contract_silent"),
    ] {
        let answer = recette.send("POST", READ, site.at(path)).await;
        assert_eq!(why(&answer), refusal(status, "url", reason), "{path}");
    }
    let page = recette.send("POST", READ, site.at("/page")).await;
    assert_eq!(page.0, StatusCode::UNPROCESSABLE_ENTITY);
    let broken = recette.send("POST", READ, site.at("/broken.json")).await;
    assert_eq!(broken.1["error"]["line"], 3);
    let nobody = json!({ "url": "http://127.0.0.1:1/" });
    let answer = recette.send("POST", READ, nobody).await;
    assert_eq!(why(&answer), refusal(422, "url", "contract_silent"));
    for typed in [
        "",
        "shop",
        "ftp://shop.example/a",
        "https://me:secret@shop.example/a",
    ] {
        let answer = recette.send("POST", READ, json!({ "url": typed })).await;
        assert_eq!(
            why(&answer),
            refusal(422, "url", "contract_address"),
            "{typed}"
        );
    }

    // The same for a file that someone gives.
    for (text, reason) in [
        ("openapi: 3.1.0", "contract_without_webhook"),
        ("nothing", "contract_version"),
        ("a: 1\na: 2", "contract_unreadable"),
        ("a: \0", "contract_unreadable"),
    ] {
        let file = json!({ "name": "contrat.yaml", "text": text });
        let answer = recette.send("POST", CONTRACTS, file).await;
        assert_eq!(why(&answer), refusal(422, "file", reason), "{text}");
    }
    let large = json!({ "name": "contrat.yaml", "text": "x".repeat(1024 * 1024 + 1) });
    let answer = recette.send("POST", CONTRACTS, large).await;
    assert_eq!(why(&answer), refusal(422, "file", "contract_too_large"));

    // Nobody saves what was not read.
    let unread = json!({ "name": "Boutique", "exposed": [], "personal": {},
        "source": { "from": "address", "url": site.at("/shop.yaml")["url"], "files": null } });
    let answer = recette.send("POST", SERVICES, unread.clone()).await;
    assert_eq!(why(&answer), refusal(422, "url", "contract_not_read"));
    let other = json!([{ "address": null, "text": "openapi: 3.1.0" }]);
    let mut made_up = unread;
    made_up["source"]["files"] = other;
    let answer = recette.send("POST", SERVICES, made_up).await;
    assert_eq!(why(&answer), refusal(422, "-", "contract_without_webhook"));
    nothing_saved(&recette).await;
}

/// The program as it is anywhere else than in the tests.
#[sqlx::test(migrations = false)]
async fn only_public_addresses_are_read(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: false,
    };
    let strict = Client {
        app: app_with(&db, Oidc::new(config).unwrap()),
        token: recette.token.clone(),
        tenant: recette.tenant.clone(),
    };
    for (url, reason) in [
        ("http://shop.example.com/", "contract_address"),
        ("https://127.0.0.1/", "contract_address"),
        ("https://169.254.169.254/latest", "contract_address"),
        ("https://[::1]/", "contract_address"),
        ("https://localhost/", "contract_not_public"),
    ] {
        let answer = strict.send("POST", READ, json!({ "url": url })).await;
        assert_eq!(why(&answer), refusal(422, "url", reason), "{url}");
    }
    // Nor those that a contract leads to.
    let leads = "openapi: 3.1.0\nwebhooks: { a: { $ref: 'https://localhost/x.yaml#/a' } }";
    let file = json!({ "name": "contrat.yaml", "text": leads });
    let answer = strict.send("POST", CONTRACTS, file).await;
    assert_eq!(why(&answer), refusal(422, "file", "contract_not_public"));
}

#[sqlx::test(migrations = false)]
async fn a_contract_in_several_files_follows_where_it_moved(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let site = Site::start().await;
    site.has(
        "/v4/shop.yaml",
        "openapi: 3.1.0\nwebhooks: { a: { post: { requestBody: { content: {
         application/json: { schema: { $ref: 'models.json#/Client' } } } } } } }",
    );
    let models = r#"{ "Client": { "properties": { "email": { "type": "string" } } } }"#;
    site.has("/v4/models.json", models);
    let read = recette.ok("POST", READ, site.at("/latest")).await;
    // What was typed: it may move again.
    assert_eq!(read["url"], site.at("/latest")["url"]);
    assert_eq!(read["files"].as_array().unwrap().len(), 2);
    assert_eq!(read["contract"]["models"][0]["fields"][0]["key"], "email");
    let input = json!({ "name": "Boutique", "exposed": ["a"], "personal": {},
        "source": { "from": "address", "url": read["url"], "files": read["files"] } });
    // All of it is kept: the site is not asked again.
    site.pages.lock().unwrap().clear();
    let made = recette.ok("POST", SERVICES, input).await;
    assert_eq!(made["contract"], read["contract"]);
}

#[sqlx::test(migrations = false)]
async fn what_changes_elsewhere_changes_nothing_here(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let site = Site::start().await;
    let input = from(&recette, &site, "Boutique", &["commande.creee"]).await;
    let made = recette.ok("POST", SERVICES, input).await;
    let path = format!("{SERVICES}/{}", id(&made));

    let changed = SHOP.replace("commande.creee", "commande.nouvelle");
    site.has("/shop.yaml", &changed);
    assert_eq!(recette.ok("GET", &path, Value::Null).await, made);
    // Saved again, still on the same copy.
    let saved = recette.ok("PUT", &path, same(&made)).await;
    assert_eq!(saved["contract"], made["contract"]);
    assert_eq!(saved["contract_id"], made["contract_id"]);

    // Until someone reads it again, and saves what they saw.
    let again = from(&recette, &site, "Boutique", &["commande.creee"]).await;
    let again = with(&again, json!({ "version": saved["version"] }));
    let answer = recette.send("PUT", &path, again.clone()).await;
    assert_eq!(why(&answer), refusal(422, "exposed", "unknown_method"));
    let again = with(&again, json!({ "exposed": ["commande.nouvelle"] }));
    let moved = recette.ok("PUT", &path, again).await;
    assert_eq!(moved["exposed"], json!(["commande.nouvelle"]));
    assert_ne!(moved["contract_id"], made["contract_id"]);
    // The first copy served nobody else.
    let old = format!("{CONTRACTS}/{}", made["contract_id"].as_str().unwrap());
    assert_eq!(recette.status("GET", &old, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_file_is_put_in_the_space_then_chosen(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let file = json!({ "name": "boutique.yaml", "text": SHOP });
    let put = recette.ok("POST", CONTRACTS, file.clone()).await;
    assert_eq!(names(&put["contract"]["methods"]).len(), 3);
    let again = recette.send("POST", CONTRACTS, file).await;
    assert_eq!(why(&again), refusal(409, "name", "contract_name_taken"));

    let source = json!({ "from": "space", "contract_id": put["id"] });
    let input = json!({ "name": "Boutique", "source": source, "exposed": ["client.modifie"],
                        "personal": { CLIENT: ["email"] } });
    let made = recette.ok("POST", SERVICES, input.clone()).await;
    assert_eq!(made["file"], "boutique.yaml");
    assert_eq!(made["url"], Value::Null);
    assert_eq!(made["contract"], put["contract"]);
    // The same file for another service, with marks of its own.
    let other = with(&input, json!({ "name": "Atelier", "personal": {} }));
    let other = recette.ok("POST", SERVICES, other).await;
    let all = recette.ok("GET", WEBHOOKS, Value::Null).await;
    assert_eq!(
        all["contracts"][0]["services"],
        json!(["Atelier", "Boutique"])
    );

    let contract = format!("{CONTRACTS}/{}", id(&put));
    let answer = recette.send("DELETE", &contract, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "contract_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["labels"]["fr"], "Atelier");
    for service in [&made, &other] {
        let path = format!("{SERVICES}/{}", id(service));
        recette.ok("DELETE", &path, Value::Null).await;
    }
    // It stays in the space by itself.
    recette.ok("GET", &contract, Value::Null).await;
    recette.ok("DELETE", &contract, Value::Null).await;
    nothing_saved(&recette).await;
    let lost = recette.send("POST", SERVICES, input).await;
    assert_eq!(why(&lost), refusal(422, "contract_id", "unknown_contract"));
}

#[sqlx::test(migrations = false)]
async fn personal_data_is_marked_by_model(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let site = Site::start().await;
    let input = from(&recette, &site, "Boutique", &["commande.creee"]).await;
    let none = "#/webhooks/commande.annulee/post/requestBody/content/application~1json/schema";
    // A property, a model without any, one in a list, one without a name.
    let marks = json!({ CLIENT: ["nom", "email"], ORDER: [],
                        "#/components/schemas/Ligne": ["quantite"], none: ["numero"] });
    let marked = with(&input, json!({ "personal": marks }));
    let made = recette.ok("POST", SERVICES, marked).await;
    let kept = json!({ CLIENT: ["email", "nom"], ORDER: [],
                       "#/components/schemas/Ligne": ["quantite"], none: ["numero"] });
    assert_eq!(made["personal"], kept);
    // Next to the contract, never in it.
    assert!(!made["contract"].to_string().contains("personal"));

    let path = format!("{SERVICES}/{}", id(&made));
    for wrong in [
        json!({ "#/components/schemas/Autre": [] }),
        json!({ CLIENT: ["age"] }),
    ] {
        let wrong = with(&same(&made), json!({ "personal": wrong }));
        let answer = recette.send("PUT", &path, wrong).await;
        assert_eq!(why(&answer), refusal(422, "personal", "unknown_model"));
    }
    // The modules see those of what is exposed.
    let exposed = recette.ok("GET", "/webhooks/exposed", Value::Null).await;
    let seen: Vec<_> = exposed[0]["personal"].as_object().unwrap().keys().collect();
    assert_eq!(seen, [CLIENT, ORDER, "#/components/schemas/Ligne"]);
    let bare = with(&same(&made), json!({ "personal": {} }));
    let saved = recette.ok("PUT", &path, bare).await;
    assert_eq!(saved["personal"], json!({}));
}

#[sqlx::test(migrations = false)]
async fn only_an_administrator_of_the_tenant_sees_them(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let site = Site::start().await;
    let file = json!({ "name": "boutique.yaml", "text": SHOP });
    let put = recette.ok("POST", CONTRACTS, file.clone()).await;
    let input = from(&recette, &site, "Boutique", &["commande.creee"]).await;
    let made = recette.ok("POST", SERVICES, input.clone()).await;
    let service = format!("{SERVICES}/{}", id(&made));
    let contract = format!("{CONTRACTS}/{}", id(&put));

    // Hugo makes modules: he sees what is exposed, and nothing else.
    let rights = json!(["schemas.write", "schemas.create_modules"]);
    let (hugo, _) = hugo(&recette, rights).await;
    for (method, path, body) in [
        ("GET", WEBHOOKS, Value::Null),
        ("POST", READ, site.at("/shop.yaml")),
        ("POST", CONTRACTS, file),
        ("GET", &contract, Value::Null),
        ("DELETE", &contract, Value::Null),
        ("POST", SERVICES, input),
        ("GET", &service, Value::Null),
        ("PUT", &service, same(&made)),
        ("DELETE", &service, Value::Null),
    ] {
        assert_eq!(
            hugo.status(method, path, body).await,
            403,
            "{method} {path}"
        );
    }
    let exposed = hugo.ok("GET", "/webhooks/exposed", Value::Null).await;
    assert_eq!(exposed.as_array().unwrap().len(), 1);

    // Another tenant, here the production, has none of it.
    let claire = &norelia.client;
    nothing_saved(claire).await;
    for path in [&service, &contract] {
        assert_eq!(claire.status("GET", path, Value::Null).await, 404);
    }
    let exposed = claire.ok("GET", "/webhooks/exposed", Value::Null).await;
    assert_eq!(exposed, json!([]));
    // Its settings do not change there.
    let file = json!({ "name": "autre.yaml", "text": SHOP });
    assert_eq!(claire.status("POST", CONTRACTS, file).await, 409);
}

#[sqlx::test(migrations = false)]
async fn a_batch_takes_them_to_the_production(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let site = Site::start().await;
    let input = from(&recette, &site, "Boutique", &["commande.creee"]).await;
    let marked = with(&input, json!({ "personal": { CLIENT: ["email"] } }));
    let made = recette.ok("POST", SERVICES, marked).await;
    let file = json!({ "name": "atelier.yaml", "text": SHOP });
    recette.ok("POST", CONTRACTS, file).await;
    let version = ended_batch(&recette).await;
    let answer = recette
        .send("PUT", &format!("{SERVICES}/{}", id(&made)), same(&made))
        .await;
    assert_eq!(answer.0, StatusCode::CONFLICT, "the batch is over");

    let claire = &norelia.client;
    let update = update_of(&copy);
    let shown = claire.ok("GET", &update, Value::Null).await;
    let changes = shown["changes"].as_array().unwrap().iter();
    let mut told: Vec<_> = changes
        .map(|one| (one["object"].as_str().unwrap(), one["title"].to_string()))
        .filter(|one| one.0.starts_with("webhook"))
        .collect();
    told.sort();
    assert_eq!(told.len(), 3, "{told:?}");
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let there = claire
        .ok("GET", &format!("{SERVICES}/{}", id(&made)), Value::Null)
        .await;
    assert_eq!(there["contract"], made["contract"]);
    assert_eq!(there["personal"], json!({ CLIENT: ["email"] }));
}

/// What receives the messages, as the transactions will.
struct Transactions;

impl Module for Transactions {
    fn name(&self) -> &'static str {
        "transactions"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["webhooks"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
    }
    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, crm_kernel::Result<Vec<Usage>>> {
        Box::pin(async move {
            if setting.kind != crm_webhooks::SERVICE {
                return Ok(Vec::new());
            }
            // Only the one of this name.
            let query =
                "SELECT id FROM webhooks.services WHERE id::text = $1 AND name = 'Boutique'";
            let found: Option<uuid::Uuid> = sqlx::query_scalar(query)
                .bind(setting.key)
                .fetch_optional(tx.conn())
                .await?;
            let names = Names::new(
                "Commandes reçues",
                "Orders",
                "Pedidos",
                "Aufträge",
                "Ordini",
            );
            Ok(found
                .map(|id| Usage {
                    object: "widget",
                    id,
                    labels: names.into(),
                })
                .into_iter()
                .collect())
        })
    }
}

#[sqlx::test(migrations = false)]
async fn a_service_that_something_uses_stays(pool: PgPool) {
    let mut modules = crm_app::modules();
    modules.push(Box::new(Transactions));
    let db = db_of(&pool, &Registry::new(modules).unwrap()).await;
    let (_, _, recette) = ready(&db).await;
    let site = Site::start().await;
    let used = from(&recette, &site, "Boutique", &["commande.creee"]).await;
    let used = recette.ok("POST", SERVICES, used).await;
    let free = from(&recette, &site, "Atelier", &[]).await;
    let free = recette.ok("POST", SERVICES, free).await;

    let path = format!("{SERVICES}/{}", id(&used));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "webhook_service_used"));
    let by = &answer.1["error"]["used_by"];
    assert_eq!(by.as_array().unwrap().len(), 1);
    assert_eq!(by[0]["labels"]["fr"], "Commandes reçues");
    recette.ok("GET", &path, Value::Null).await;
    let path = format!("{SERVICES}/{}", id(&free));
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(recette.status("GET", &path, Value::Null).await, 404);
}
