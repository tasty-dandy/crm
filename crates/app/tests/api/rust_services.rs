//! The services written in Rust that a module has: where they come from, what they compute in
//! a workflow or an automation, and their versions.

use axum::http::StatusCode;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db};
use crate::copies::{Company, count};
use crate::modules::{hugo, refusal, why};
use crate::modules_building::asked;
use crate::modules_lists::act;
use crate::modules_menus::menu;
use crate::modules_view::{found, opened};
use crate::objects::{field, id, schema_of};
use crate::registries::{FakeRegistry, REGISTRIES, public, reading};
use crate::views::program;
use crate::workflow_actions::{
    SUPPORT, account, at, button, constant, copy, followed, labels, link, press, ready, step,
};
use crate::workflow_services::settle;

const RUST: &str = "/services/rust";
const PACKAGE: &str = "example/calculate-price";
const PRICE: &str = "m_support.rust:price";

/// A file as `cargo crm` makes one: it tells its services, and always answers the same.
/// `body`: what it does before.
fn file(description: &Value, answer: &Value, body: &str, more: &str) -> Vec<u8> {
    let hex = |text: &str| -> String { text.bytes().map(|byte| format!("\\{byte:02x}")).collect() };
    let (description, answer) = (description.to_string(), answer.to_string());
    let place = |at: u64, text: &str| at << 32 | text.len() as u64;
    let wat = format!(
        r#"(module {more}
            (memory (export "memory") 1)
            (data (i32.const 1024) "{}")
            (data (i32.const 32768) "{}")
            (func (export "crm_alloc") (param i32) (result i32) (i32.const 49152))
            (func (export "crm_describe") (result i64) (i64.const {}))
            (func $call (export "crm_call") (param i32 i32) (result i64) {body}
                (i64.const {})))"#,
        hex(&description),
        hex(&answer),
        place(1024, &description),
        place(32768, &answer),
    );
    wat::parse_str(wat).unwrap()
}

/// « Calculer un prix ».
fn described() -> Value {
    json!({ "format": 1, "services": [{
        "key": "price", "label": { "fr": "Calculer un prix", "en": "Calculate a price" },
        "inputs": [
            { "key": "quantity", "label": { "fr": "Quantité" }, "type": "number",
              "required": true },
            { "key": "note", "label": { "fr": "Note" }, "type": "text", "required": false },
        ],
        "outputs": [
            { "key": "total", "label": { "fr": "Prix total" }, "type": "amount",
              "required": true },
            { "key": "told", "label": { "fr": "Détail" }, "type": "text", "required": false },
        ],
        "refusals": [{ "key": "too_large", "label": { "fr": "Remise trop grande" } }],
    }] })
}

fn price(total: &str) -> Vec<u8> {
    let answer = json!({ "ok": { "total": total, "told": "Dix tireuses" } });
    file(&described(), &answer, "", "")
}

struct Shop {
    db: Db,
    norelia: Company,
    recette: Client,
    registry: FakeRegistry,
}

impl Shop {
    /// A copy that is being changed, and a registry that has the version 1.4.0.
    async fn open(pool: &PgPool) -> Self {
        let db = db(pool).await;
        let (mut norelia, mut recette) = ready(&db).await;
        (norelia.client.app, recette.app) = (reading(&db, true), reading(&db, true));
        let registry = FakeRegistry::start().await;
        registry.publish(PACKAGE, "1.4.0", &price("432.00"));
        let allowed = public("Registre interne", &registry.site());
        norelia.client.ok("POST", REGISTRIES, allowed).await;
        let accounts = schema_of(&recette, "accounts").await;
        for one in [
            field("total", "Total", "number"),
            field("summary", "Résumé", "text"),
        ] {
            recette.ok("POST", &accounts, one).await;
        }
        Self {
            db,
            norelia,
            recette,
            registry,
        }
    }

    fn input(&self, version: &str) -> Value {
        json!({ "module": "support", "registry": self.registry.site(), "package": PACKAGE,
                "version": version })
    }

    async fn add(&self) -> Value {
        self.recette.ok("POST", RUST, self.input("1.4.0")).await
    }

    /// Its version is changed from the one that it has.
    async fn change(&self, service: &Value, version: &str) -> (StatusCode, Value) {
        let path = format!("{RUST}/{}", id(service));
        let now = self.recette.ok("GET", &path, Value::Null).await;
        let input = json!({ "version": version, "from": now["definition"]["digest"] });
        self.recette.send("PUT", &path, input).await
    }

    /// The same version answers something else, where the record waits.
    async fn becomes(&self, service: &Value, version: &str, file: &[u8]) {
        self.registry.publish(PACKAGE, version, file);
        let answer = self.change(service, version).await;
        assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    }

    async fn field(&self, account: &str, key: &str) -> Value {
        let path = format!("/accounts/{account}");
        let account = self.recette.ok("GET", &path, Value::Null).await;
        account["extended"][key].clone()
    }
}

fn fill(key: &str, field: &str, value: Value) -> Value {
    json!({ "key": key, "service": "crm:fill_field",
            "context": { "object": "account", "field": field },
            "values": { "record": link("record"), "value": value } })
}

fn calculate() -> Value {
    json!({ "key": "price", "service": PRICE, "context": {},
            "values": { "quantity": constant(json!(10)),
                        "note": copy("record.fields.name") } })
}

/// « Lancer » works out the price, then fills two fields with it. « Clôturer » uses it again.
fn quote() -> Value {
    let told = json!({ "mode": "text", "text": [
        { "text": "Total : " }, { "hole": { "source": "result.price.fields.total" } },
        { "text": ", " }, { "hole": { "source": "result.price.fields.told" } }] });
    let mut running = step("running", "En cours", json!([button("Clôturer", "closed")]));
    running["actions"] = json!([
        calculate(),
        fill("total", "extended.total", copy("result.price.fields.total")),
        fill("summary", "extended.summary", told),
    ]);
    running["exit_actions"] = json!([fill(
        "again",
        "extended.folder",
        copy("result.price.fields.told")
    )]);
    json!({ "key": "quote", "labels": labels("Devis"), "object": "account",
        "definition": {
            "starts": [{ "event": "account.created" }],
            "steps": [step("ready", "À préparer", json!([button("Lancer", "running")])),
                      running, step("closed", "Clôturé", json!([]))],
        } })
}

fn reason(answer: &(StatusCode, Value)) -> (u16, String) {
    let (status, _, reason) = why(answer);
    (status, reason)
}

#[sqlx::test(migrations = false)]
async fn a_service_comes_from_a_registry(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let Shop {
        recette, registry, ..
    } = &shop;
    registry.publish(PACKAGE, "1.3.0", &price("1.00"));
    let site = registry.site();
    let asked = format!("registry={site}&package={PACKAGE}");
    let versions = recette
        .ok("GET", &format!("{RUST}/versions?{asked}"), Value::Null)
        .await;
    assert_eq!(versions, json!(["1.4.0", "1.3.0"]));
    let content = format!("{RUST}/content?{asked}&version=1.4.0");
    let content = recette.ok("GET", &content, Value::Null).await;
    assert_eq!(content[0]["inputs"][0]["key"], "quantity");

    let service = shop.add().await;
    assert_eq!(service["labels"]["en"], "Calculate a price");
    assert_eq!(service["registry_name"], "Registre interne");
    assert_eq!(service["definition"]["version"], "1.4.0");
    assert_eq!(service["definition"]["outputs"][0]["key"], "total");
    assert_eq!(service["max_seconds"], 5);
    let again = recette.send("POST", RUST, shop.input("1.4.0")).await;
    assert_eq!(why(&again), refusal(409, "service", "service_key_taken"));

    // Each thing that prevents it says which one.
    registry.publish(PACKAGE, "2.0.0", b"not a file of this kind");
    let network = r#"(import "wasi_snapshot_preview1" "sock_open" (func (result i32)))"#;
    let asks = file(&described(), &json!({ "ok": {} }), "", network);
    registry.publish(PACKAGE, "2.1.0", &asks);
    registry.publish(PACKAGE, "2.2.0", &vec![0; 21 * 1024 * 1024]);
    for (version, told) in [
        ("2.0.0", "package_not_service"),
        ("2.1.0", "rust_file_asks"),
        ("2.2.0", "package_too_big"),
        ("9.0.0", "package_missing"),
    ] {
        let answer = recette.send("POST", RUST, shop.input(version)).await;
        assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY, "{version}");
        assert_eq!(reason(&answer).1, told, "{}", answer.1);
    }
    let mut other = shop.input("1.4.0");
    other["package"] = json!("example/nothing");
    let answer = recette.send("POST", RUST, other).await;
    assert_eq!(reason(&answer).1, "package_missing", "{}", answer.1);

    // Tried with values: nothing else is done.
    let path = format!("{RUST}/{}", id(&service));
    let tries = format!("{path}/try");
    let values = json!({ "inputs": { "quantity": 10 } });
    let tried = recette.ok("POST", &tries, values).await;
    assert_eq!(tried["outputs"]["total"], "432", "{tried}");
    assert!(tried["milliseconds"].is_number());
    let answer = recette.send("POST", &tries, json!({ "inputs": {} })).await;
    assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", answer.1);

    // The registry goes away, or its version becomes something else: this one stays.
    registry.publish(PACKAGE, "1.4.0", &price("1.00"));
    let same = recette
        .ok("POST", &tries, json!({ "inputs": { "quantity": 10 } }))
        .await;
    assert_eq!(same["outputs"]["total"], "432");
    registry.forget(PACKAGE);
    let same = recette
        .ok("POST", &tries, json!({ "inputs": { "quantity": 10 } }))
        .await;
    assert_eq!(same["outputs"]["total"], "432");
    registry.stop();
    let answer = recette.send("POST", RUST, shop.input("1.3.0")).await;
    assert_eq!(reason(&answer).1, "registry_refuses");
    assert_eq!(
        recette.ok("GET", &path, Value::Null).await["definition"],
        service["definition"]
    );

    // Without the right to set the modules, or where nothing is being changed, it is only read.
    let (reader, _) = hugo(recette, json!(["accounts.read"])).await;
    assert_eq!(reader.status("POST", RUST, shop.input("1.4.0")).await, 403);
    let claire = &shop.norelia.client;
    let answer = claire.send("POST", RUST, shop.input("1.4.0")).await;
    assert_eq!(answer.0, StatusCode::CONFLICT, "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn a_workflow_fills_fields_with_what_a_service_gives(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let Shop { db, recette, .. } = &shop;
    let service = shop.add().await;
    let made = recette.ok("POST", SUPPORT, quote()).await;
    let acme = account(recette, "ACME", None).await;
    settle(db).await;

    // In order, and at once: nothing is called a moment later.
    let (status, answer) = press(recette, &acme, 0).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(shop.field(&acme, "total").await, json!(432));
    let told = shop.field(&acme, "summary").await;
    let told = told.as_str().unwrap();
    assert!(
        told.starts_with("Total : 432") && told.ends_with("Dix tireuses"),
        "{told}"
    );
    let shown = followed(recette, "account", &acme).await;
    assert_eq!(shown["calls"], json!([]));
    let path = format!("/accounts/{acme}/history");
    let history = recette.ok("GET", &path, Value::Null).await;
    let computed = json!([{ "service": service["labels"], "version": "1.4.0" }]);
    let events = history.as_array().unwrap().iter();
    let mut events = events.flat_map(|event| event["changes"].as_array().unwrap());
    let found = events.any(|change| change["after"]["last"]["computed"] == computed);
    assert!(found || history.to_string().contains("1.4.0"), "{history}");
    assert!(!history.to_string().contains("\"given\""), "{history}");

    // What leaves the step still has it. Then it is gone.
    let (status, answer) = press(recette, &acme, 0).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(shop.field(&acme, "folder").await, json!("Dix tireuses"));

    // What it uses stays, and what comes before the service cannot read it.
    let path = format!("{RUST}/{}", id(&service));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(reason(&answer), (409, "setting_used".to_owned()));
    assert_eq!(answer.1["error"]["used_by"][0]["labels"], made["labels"]);
    let mut early = quote();
    early["key"] = json!("early");
    early["labels"] = labels("Trop tôt");
    let actions = early["definition"]["steps"][1]["actions"]
        .as_array_mut()
        .unwrap();
    actions.rotate_left(1);
    let answer = recette.send("POST", SUPPORT, early).await;
    assert!(answer.1.to_string().contains("made_after"), "{}", answer.1);
    let mut unknown = quote();
    unknown["key"] = json!("unknown");
    unknown["labels"] = labels("Inconnu");
    unknown["definition"]["steps"][1]["actions"][1]["values"]["value"] =
        copy("result.price.fields.nothing");
    let answer = recette.send("POST", SUPPORT, unknown).await;
    assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn a_service_that_goes_wrong_leaves_everything_as_it_was(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let Shop { db, recette, .. } = &shop;
    let service = shop.add().await;
    recette.ok("POST", SUPPORT, quote()).await;
    let acme = account(recette, "ACME", None).await;
    settle(db).await;

    let right = json!({ "ok": { "total": "1.00" } });
    let wrong = json!({ "ok": { "total": "a lot" } });
    let refused = json!({ "refused": "too_large" });
    let cases = [
        ("1.4.1", &refused, "", "rust_refused"),
        ("1.4.2", &right, "unreachable", "rust_crashed"),
        ("1.4.3", &right, "(loop $on (br $on))", "rust_too_long"),
        (
            "1.4.4",
            &right,
            "(loop $on (br_if $on (i32.ne (memory.grow (i32.const 64)) (i32.const -1))))
             unreachable",
            "rust_too_much_memory",
        ),
        ("1.4.5", &wrong, "", "rust_answer_wrong"),
    ];
    for (version, answer, body, told) in cases {
        let file = file(&described(), answer, body, "");
        shop.becomes(&service, version, &file).await;
        let answer = press(recette, &acme, 0).await;
        assert_eq!(reason(&answer), (409, "action_failed".to_owned()));
        let cause = &answer.1["error"]["cause"];
        assert_eq!(cause["reason"], told, "{}", answer.1);
        if told == "rust_refused" {
            assert_eq!(cause["message"]["fr"], "Remise trop grande");
        }
        assert_eq!(at(recette, &acme).await, "ready");
        assert_eq!(shop.field(&acme, "total").await, Value::Null);
    }
    // The CRM goes on.
    shop.becomes(&service, "1.4.6", &price("50.5")).await;
    let (status, answer) = press(recette, &acme, 0).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(shop.field(&acme, "total").await, json!(50.5));
}

#[sqlx::test(migrations = false)]
async fn an_automation_uses_what_a_service_gave(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let Shop { db, recette, .. } = &shop;
    let service = shop.add().await;
    let mut first = calculate();
    first["succeeded"] = json!({ "to": "total" });
    let total = fill("total", "extended.total", copy("result.price.fields.total"));
    let automation = json!({ "key": "welcome", "labels": labels("Accueil"), "object": "account",
        "definition": { "starts": [{ "event": "account.created" }], "boxes": [first, total] },
        "places": {} });
    let path = "/workflows/module-automations/support";
    recette.ok("POST", path, automation).await;
    let acme = account(recette, "ACME", None).await;
    settle(db).await;
    assert_eq!(shop.field(&acme, "total").await, json!(432));
    let path = format!("/workflows/automation-runs/account/{acme}");
    let runs = recette.ok("GET", &path, Value::Null).await;
    let passages = &runs["runs"][0]["passages"];
    let computed = json!({ "service": service["labels"], "version": "1.4.0" });
    assert_eq!(passages[0]["computed"], computed, "{runs}");

    // « Remise trop grande » is told where the automation stopped.
    let refused = file(&described(), &json!({ "refused": "too_large" }), "", "");
    shop.becomes(&service, "1.4.1", &refused).await;
    let other = account(recette, "Globex", None).await;
    settle(db).await;
    let path = format!("/workflows/automation-runs/account/{other}");
    let runs = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(runs["runs"][0]["outcome"], "failed");
    let cause = &runs["runs"][0]["reason"]["cause"];
    assert_eq!(cause["message"]["fr"], "Remise trop grande", "{runs}");
}

#[sqlx::test(migrations = false)]
async fn another_version_says_what_changes(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let Shop {
        recette, registry, ..
    } = &shop;
    let service = shop.add().await;
    let made = recette.ok("POST", SUPPORT, quote()).await;
    let path = format!("{RUST}/{}", id(&service));
    let newest = recette
        .ok("GET", &format!("{path}/newest"), Value::Null)
        .await;
    assert_eq!(newest["newer"], Value::Null);

    // 1.5.0 takes the country too, and gives the detail no more.
    let mut described = described();
    let content = &mut described["services"][0];
    let country = json!({ "key": "country", "label": { "fr": "Pays" }, "type": "text",
                          "required": false });
    content["inputs"].as_array_mut().unwrap().push(country);
    content["outputs"].as_array_mut().unwrap().pop();
    let right = json!({ "ok": { "total": "1.00" } });
    registry.publish(PACKAGE, "1.5.0", &file(&described, &right, "", ""));
    let newest = recette
        .ok("GET", &format!("{path}/newest"), Value::Null)
        .await;
    assert_eq!(newest["newer"], "1.5.0");
    let changes = format!("{path}/changes?version=1.5.0");
    let changes = recette.ok("GET", &changes, Value::Null).await;
    let changes = changes["changes"].as_array().unwrap();
    let told: Vec<_> = changes
        .iter()
        .map(|one| (one["key"].as_str().unwrap(), one["what"].as_str().unwrap()))
        .collect();
    assert_eq!(told, [("country", "added"), ("told", "removed")]);
    assert_eq!(changes[0]["used_by"], json!([]));
    assert_eq!(changes[1]["used_by"][0]["labels"], made["labels"]);
    let answer = shop.change(&service, "1.5.0").await;
    assert_eq!(why(&answer), refusal(409, "version", "rust_change_used"));

    // Once nothing reads it any more, it goes.
    let mut without = quote();
    let running = &mut without["definition"]["steps"][1];
    running["actions"].as_array_mut().unwrap().pop();
    running["exit_actions"] = json!([]);
    let input = json!({ "version": made["version"], "labels": made["labels"],
                        "definition": without["definition"], "places": {} });
    let workflow = format!("{SUPPORT}/quote");
    recette.ok("PUT", &workflow, input).await;
    let answer = shop.change(&service, "1.5.0").await;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    assert_eq!(answer.1["definition"]["version"], "1.5.0");
    // Someone else read the one before.
    let old = json!({ "version": "1.4.0", "from": service["definition"]["digest"] });
    let answer = recette.send("PUT", &path, old).await;
    assert_eq!(reason(&answer), (409, "service_changed".to_owned()));
}

#[sqlx::test(migrations = false)]
async fn a_service_goes_with_its_module(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let Shop {
        norelia,
        recette,
        registry,
        ..
    } = &shop;
    shop.add().await;
    recette.ok("POST", SUPPORT, quote()).await;
    let copy = norelia.client.ok("GET", "/environments", Value::Null).await;
    let copy = crate::copies::named(&copy, "Recette");
    registry.stop();
    // In production without the registry: the CRM has the file, and has it once.
    crate::removal::apply(norelia, &copy, recette, "erase").await;
    let claire = &norelia.client;
    let there = claire.ok("GET", RUST, Value::Null).await;
    assert_eq!(there["services"].as_array().unwrap().len(), 1);
    assert_ne!(there["add"]["off"], Value::Null, "{there}");
    assert_eq!(count(&pool, "system.service_files").await, 1);
    let acme = account(claire, "ACME", None).await;
    settle(&shop.db).await;
    let (status, answer) = press(claire, &acme, 0).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let acme = format!("/accounts/{acme}");
    let acme = claire.ok("GET", &acme, Value::Null).await;
    assert_eq!(acme["extended"]["total"], json!(432));
    let listed = claire.ok("GET", REGISTRIES, Value::Null).await;
    // In production, and in the copy.
    assert_eq!(listed["registries"][0]["uses"], 2, "{listed}");
}

#[sqlx::test(migrations = false)]
async fn a_program_adds_a_service_and_changes_its_version(pool: PgPool) {
    let shop = Shop::open(&pool).await;
    let rights = ["schemas.write", "schemas.create_modules", "accounts.read"];
    let claude = program(&shop.recette, &rights).await;
    let support = found(&claude, "", "Support").await["key"].clone();
    asked(&claude, Some(&support), "add_rust_service").await;
    let values = json!({ "registry": shop.registry.site(), "package": PACKAGE,
                         "version": "1.4.0" });
    let (status, made) = act(&claude, &support, "add_rust_service", values).await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let told = opened(&claude, &made).await;
    assert_eq!(
        menu(&told),
        ["see_version_changes", "change_version", "try", "delete"]
    );
    let (status, tried) = act(
        &claude,
        &made["key"],
        "try",
        json!({ "inputs.quantity": 10 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tried}");
    assert!(tried.to_string().contains("432"), "{tried}");

    shop.registry.publish(PACKAGE, "1.5.0", &price("500.00"));
    let version = json!({ "version": "1.5.0" });
    let (status, changed) = act(&claude, &made["key"], "change_version", version).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    let there = shop.recette.ok("GET", RUST, Value::Null).await;
    assert_eq!(there["services"][0]["definition"]["version"], "1.5.0");
}

#[sqlx::test(migrations = false)]
async fn a_service_fills_a_table_with_one_text(pool: PgPool) {
    const FILL: &str = "/services/fills/accounts.addresses";
    let shop = Shop::open(&pool).await;
    let Shop {
        recette, registry, ..
    } = &shop;
    shop.add().await;
    let plugged = |service: &str, output: &str| json!({ "service": service, "fields": [{ "output": output, "field": "city" }] });
    // This one also needs a quantity, that nobody types there.
    let answer = recette.send("PUT", FILL, plugged(PRICE, "told")).await;
    assert_eq!(answer.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", answer.1);

    let text = |key: &str, label: &str, required: bool| json!({ "key": key, "label": { "fr": label }, "type": "text", "required": required });
    let town = json!({ "format": 1, "services": [{
        "key": "town", "label": { "fr": "Trouver une ville" }, "refusals": [],
        "inputs": [text("text", "Adresse", true)], "outputs": [text("city", "Ville", false)],
    }] });
    let town = file(&town, &json!({ "ok": { "city": "Lyon" } }), "", "");
    registry.publish("example/town", "1.0.0", &town);
    let input = json!({ "module": "support", "registry": registry.site(),
                        "package": "example/town", "version": "1.0.0" });
    let service = recette.ok("POST", RUST, input).await;
    let town = "m_support.rust:town";
    recette.ok("PUT", FILL, plugged(town, "city")).await;
    let found = recette
        .ok("POST", &format!("{FILL}/search"), json!({ "text": "rue" }))
        .await;
    assert!(found.to_string().contains("Lyon"), "{found}");
    let path = format!("{RUST}/{}", id(&service));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.0, StatusCode::CONFLICT, "{}", answer.1);
}
