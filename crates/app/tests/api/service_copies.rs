//! A second sender for a contract that a service has already: the CRM proposes to copy the
//! settings of this service, and never does it by itself.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, hold, lines, open, release};
use crate::common::{Client, client, db_of, registry};
use crate::incoming::{SECRET, SERVICES, Shop, at, give, with};
use crate::modules::{hugo, refusal, why};
use crate::objects::id;
use crate::removal::{apply, delete, get};
use crate::transactions::{CREATED, ORDER, ORDERS, SALES, step};
use crate::updates::update_of;
use crate::versions::{CANCELLED, CLIENT, FIRST, PAID, Versions, contract, second};

const RECOGNISE: &str = "/webhooks/recognise";
const COPIES: &str = "/webhooks/copies";
const WAITING: &str = "/webhooks/waiting";
const PARIS: &str = "Boutique en ligne";
const LYON: &str = "Boutique de Lyon";

/// The same contract, with its parts in another order and other spaces.
fn written_otherwise() -> String {
    let (head, parts) = FIRST.split_once("components:\n").unwrap();
    let (head, webhooks) = head.split_once("webhooks:\n").unwrap();
    let mut methods: Vec<&str> = webhooks.lines().collect();
    methods.reverse();
    let methods = methods.join("\n\n").replace("{ post: {", "{ post:   {");
    format!("# Exported again\ncomponents:\n{parts}\n{head}webhooks:\n{methods}\n")
}

async fn recognised(client: &Client, source: &Value) -> Vec<Value> {
    let input = json!({ "source": source });
    let all = client.ok("POST", RECOGNISE, input).await;
    all.as_array().unwrap().clone()
}

/// What to send to accept an offer.
fn accepted(offer: &Value, source: &Value, changes: Value) -> Value {
    let mut input = json!({ "name": LYON, "sender": "boutique-lyon", "source": source,
        "from": offer["id"], "version": offer["version"],
        "with_transactions": true, "with_sender": true });
    for (key, value) in changes.as_object().unwrap() {
        input[key] = value.clone();
    }
    input
}

async fn services(client: &Client) -> Vec<Value> {
    let all = get(client, "/webhooks").await["services"].clone();
    all.as_array().unwrap().clone()
}

async fn transactions(client: &Client, service: &Value) -> Vec<Value> {
    let all = get(client, "/transactions").await;
    let all = all.as_array().unwrap().iter();
    all.filter(|one| one["service_id"] == service["id"])
        .cloned()
        .collect()
}

fn of<'a>(all: &'a [Value], method: &str) -> &'a Value {
    all.iter().find(|one| one["method"] == method).unwrap()
}

/// Two shops that have the same contract, and the second one is a copy.
struct Shops {
    first: Versions,
    source: Value,
    lyon: Value,
}

impl Shops {
    async fn ready(pool: &PgPool, changes: Value) -> Self {
        let first = Versions::ready(pool).await;
        let source = contract(first.recette(), "lyon.yaml", &written_otherwise()).await;
        let offer = recognised(first.recette(), &source).await.remove(0);
        let input = accepted(&offer, &source, changes);
        let lyon = first.recette().ok("POST", COPIES, input).await;
        Self {
            first,
            source,
            lyon,
        }
    }

    fn recette(&self) -> &Client {
        self.first.recette()
    }
}

#[sqlx::test(migrations = false)]
async fn a_contract_that_a_service_has_is_recognised_and_nothing_is_done(pool: PgPool) {
    let this = Versions::ready(&pool).await;
    let recette = this.recette();
    // Other spaces, and another order.
    let source = contract(recette, "lyon.yaml", &written_otherwise()).await;
    let found = recognised(recette, &source).await;
    assert_eq!(found.len(), 1, "{found:?}");
    let offer = &found[0];
    assert_eq!(offer["name"], PARIS);
    assert_eq!(offer["id"], this.sales.made["id"]);
    assert_eq!(
        (&offer["same"], &offer["comparison"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(
        (&offer["contract_version"], &offer["several"]),
        (&json!("v1"), &json!(false))
    );
    assert_eq!(offer["with_transactions"], true);
    assert_eq!(offer["copy"]["off"], Value::Null);
    let all = offer["transactions"].as_array().unwrap();
    assert_eq!(all.len(), 5, "{all:?}");
    // Two shops can have the same number: it is said before anything is saved.
    for one in all {
        assert_eq!(one["module_names"]["fr"], "Ventes");
        let loose = one["loose"].as_array().unwrap();
        assert_eq!(loose.len(), 1, "{one}");
        assert_eq!(loose[0]["step"], 1);
        assert_eq!(loose[0]["table"]["fr"], "Commandes");
        assert_eq!(loose[0]["key"][0]["fr"], "Numéro");
        assert_eq!(loose[0]["sender"]["names"]["fr"], "Expéditeur");
        assert_eq!(loose[0]["sender"]["new"], true);
    }
    // Another contract is nobody's.
    let other = FIRST
        .replace("title: Boutique", "title: Caisse")
        .replace("numero", "ticket");
    let other = contract(recette, "caisse.yaml", &other).await;
    assert_eq!(recognised(recette, &other).await, Vec::<Value>::new());

    // Nothing was made, and whoever says no starts from nothing.
    assert_eq!(services(recette).await.len(), 1);
    let input = json!({ "name": LYON, "exposed": [], "personal": {}, "source": source });
    let made = recette.ok("POST", SERVICES, input).await;
    assert_eq!(made["exposed"], json!([]));
    assert_eq!(made["identifiers"], json!({}));
    assert_eq!(transactions(recette, &made).await, Vec::<Value>::new());
    assert_eq!(get(recette, WAITING).await, json!([]));

    // Another company that has the same contract learns nothing.
    let db = db_of(&pool, &registry()).await;
    let other = client(&db, &recette.app, "Autre société").await;
    let source = contract(&other, "boutique.yaml", FIRST).await;
    assert_eq!(recognised(&other, &source).await, Vec::<Value>::new());
}

#[sqlx::test(migrations = false)]
async fn everything_is_copied_but_what_is_of_the_sender(pool: PgPool) {
    let this = Versions::ready(&pool).await;
    let recette = this.recette();
    let now = get(recette, &at(&this.sales.made, "")).await;
    let mut proof = now["proof"].clone();
    proof["header"] = json!("X-Boutique");
    let changes = json!({ "reception": { "method_source": "header", "method_name": "X-Method",
                                         "proof": proof },
                          "retention": { "days": 30, "action": "erase" } });
    let input = with(&now, changes);
    let paris = recette.ok("PUT", &at(&now, ""), input).await;

    let source = contract(recette, "lyon.yaml", &written_otherwise()).await;
    let offer = recognised(recette, &source).await.remove(0);
    // Nobody saves it without knowing that both would write on the same orders.
    let blind = accepted(&offer, &source, json!({ "with_sender": null }));
    let answer = recette.send("POST", COPIES, blind).await;
    assert_eq!(
        why(&answer),
        refusal(409, "with_sender", "webhook_sender_missing")
    );
    // Each one has its own functional key.
    let same = accepted(&offer, &source, json!({ "sender": paris["sender"] }));
    let answer = recette.send("POST", COPIES, same).await;
    assert_eq!(why(&answer), refusal(409, "sender", "sender_taken"));
    let none = accepted(&offer, &source, json!({ "sender": " " }));
    let answer = recette.send("POST", COPIES, none).await;
    assert_eq!(why(&answer), refusal(422, "sender", "required"));
    let old = accepted(&offer, &source, json!({ "version": 1 }));
    let answer = recette.send("POST", COPIES, old).await;
    assert_eq!(why(&answer), refusal(409, "-", "webhook_service_changed"));
    assert_eq!(services(recette).await.len(), 1);

    let input = accepted(&offer, &source, json!({}));
    let lyon = recette.ok("POST", COPIES, input).await;
    // In the order of its own contract.
    let sorted = |service: &Value| {
        let mut all: Vec<String> = serde_json::from_value(service["exposed"].clone()).unwrap();
        all.sort();
        all
    };
    assert_eq!(sorted(&lyon), sorted(&paris));
    for key in [
        "personal",
        "identifiers",
        "method_source",
        "method_name",
        "proof",
        "retention_days",
        "retention_action",
        "unknown_version",
    ] {
        assert_ne!(lyon[key], Value::Null, "{key}");
        assert_eq!(lyon[key], paris[key], "{key}");
    }
    assert_eq!(lyon["retention_days"], 30);
    assert_eq!(lyon["sender"], "boutique-lyon");
    assert_ne!(lyon["contract_key"], paris["contract_key"]);
    assert_eq!(lyon["received"], json!([]));
    let (here, there) = (
        get(recette, &at(&lyon, "/receiver")).await,
        get(recette, &at(&paris, "/receiver")).await,
    );
    assert_ne!(here["token"], there["token"]);
    assert_eq!(here["given_at"], Value::Null, "{here}");
    assert_ne!(there["given_at"], Value::Null, "{there}");

    // Nobody has to look again at what was written for the same contract.
    let copied = transactions(recette, &lyon).await;
    assert_eq!(copied.len(), 5);
    for one in &copied {
        assert_eq!(one["copied_from"], Value::Null);
        assert_eq!(one["module"], "sales");
        assert_eq!(one["steps"][0]["key"], json!(["number", "sender"]));
        let script = one["steps"][0]["script"].as_str().unwrap();
        assert!(
            script.starts_with(r#"{ "sender": $.event._sender, "name""#),
            "{script}"
        );
    }
    assert_eq!(get(recette, "/transactions/to-review").await, json!([]));
    assert_eq!(get(recette, WAITING).await, json!([]));

    // The one that was copied is as it was.
    for one in transactions(recette, &paris).await {
        assert_eq!(one["steps"][0]["key"], json!(["number"]));
    }
    assert_eq!(
        get(recette, &at(&paris, "")).await["version"],
        paris["version"]
    );
}

#[sqlx::test(migrations = false)]
async fn two_senders_have_the_same_number_and_each_its_order(pool: PgPool) {
    let shops = Shops::ready(&pool, json!({})).await;
    let recette = shops.recette();
    // The first shop gets the sender in its key too: that is its own setting.
    let paris = shops.first.of("v1", CREATED).await;
    let script = r#"{ "name": $.event.numero, "number": $.event.numero,
        "sender": $.event._sender }"#;
    let steps = json!([step(ORDER, "upsert", &["number", "sender"], script)]);
    let input = json!({ "version": paris["version"], "steps": steps });
    let path = format!("{SALES}/{}", id(&paris));
    recette.ok("PUT", &path, input).await;
    give(recette, &shops.lyon, SECRET).await;
    let lyon = Shop::of(recette, &shops.lyon, SECRET).await;
    crate::removal::ended_batch(recette).await;

    let order = json!({ "_type": CREATED, "numero": "C-1042", "date": "2026-10-12" });
    shops.first.sales.done(&order).await;
    for _ in 0..2 {
        lyon.kept(&order.to_string()).await;
        shops.first.sales.work.run_pending().await.unwrap();
    }
    let page = get(recette, ORDERS).await;
    let orders = page["items"].as_array().unwrap().iter();
    let mut senders: Vec<_> = orders
        .map(|one| {
            assert_eq!(one["extended"]["number"], "C-1042");
            one["extended"]["sender"].as_str().unwrap().to_owned()
        })
        .collect();
    senders.sort();
    assert_eq!(senders, ["boutique-en-ligne", "boutique-lyon"]);
}

#[sqlx::test(migrations = false)]
async fn what_changes_in_one_service_changes_nothing_in_the_other(pool: PgPool) {
    let shops = Shops::ready(&pool, json!({})).await;
    let recette = shops.recette();
    let paris = get(recette, &at(&shops.first.sales.made, "")).await;
    let before = (paris.clone(), transactions(recette, &paris).await);

    // In the copy…
    let now = transactions(recette, &shops.lyon).await;
    let gone = of(&now, CANCELLED);
    delete(recette, &format!("{SALES}/{}", id(gone))).await;
    let changes = json!({ "exposed": [CREATED, PAID, CLIENT, "stock.change"], "personal": {},
                          "retention": { "days": 10, "action": "erase" } });
    let input = with(&shops.lyon, changes);
    recette.ok("PUT", &at(&shops.lyon, ""), input).await;
    let after = get(recette, &at(&paris, "")).await;
    assert_eq!((after, transactions(recette, &paris).await), before);

    // … and in the one that was copied.
    let lyon = get(recette, &at(&shops.lyon, "")).await;
    let before = (lyon.clone(), transactions(recette, &lyon).await);
    let script = r#"{ "name": "Autre", "number": $.event.numero }"#;
    shops.first.write("v1", CREATED, script).await;
    let input = with(&paris, json!({ "personal": {} }));
    recette.ok("PUT", &at(&paris, ""), input).await;
    let after = get(recette, &at(&lyon, "")).await;
    assert_eq!((after, transactions(recette, &lyon).await), before);
}

#[sqlx::test(migrations = false)]
async fn the_transactions_wait_for_someone_who_may_copy_them(pool: PgPool) {
    let shops = Shops::ready(&pool, json!({ "with_transactions": false })).await;
    let (recette, lyon) = (shops.recette(), &shops.lyon);
    // All the rest is there.
    assert_eq!(lyon["exposed"].as_array().unwrap().len(), 5);
    assert_eq!(lyon["identifiers"][CREATED]["expression"], "$.numero");
    assert_eq!(transactions(recette, lyon).await, Vec::<Value>::new());

    // Hugo makes modules, and does not see the services.
    let (hugo, _) = hugo(recette, json!(["schemas.create_modules"])).await;
    assert_eq!(hugo.status("GET", &at(lyon, ""), Value::Null).await, 403);
    let waiting = get(&hugo, WAITING).await;
    assert_eq!(waiting.as_array().unwrap().len(), 1);
    assert_eq!(waiting[0]["id"], lyon["id"]);
    assert_eq!(waiting[0]["name"], LYON);
    let offer = &waiting[0]["offer"];
    assert_eq!(
        (&offer["name"], &offer["same"]),
        (&json!(PARIS), &json!(true))
    );
    assert_eq!(offer["transactions"].as_array().unwrap().len(), 5);
    assert_eq!(offer["copy"]["off"], Value::Null);
    let path = at(lyon, "/transactions");
    let input = json!({ "version": offer["version"] });
    let answer = hugo.send("POST", &path, input).await;
    assert_eq!(
        why(&answer),
        refusal(409, "with_sender", "webhook_sender_missing")
    );

    // One that someone wrote meanwhile stays as it is.
    let mine = json!([step(ORDER, "add", &[], r#"{ "name": $.event.numero }"#)]);
    let input = json!({ "service_id": lyon["id"], "contract_version": "v1",
                        "method": CREATED, "steps": mine });
    hugo.ok("POST", SALES, input).await;
    let offer = get(&hugo, WAITING).await[0]["offer"].clone();
    assert_eq!(offer["transactions"].as_array().unwrap().len(), 4);

    // Both keys are left as they are, if that is what someone wants.
    let input = json!({ "version": offer["version"], "with_sender": false });
    hugo.ok("POST", &path, input.clone()).await;
    let copied = transactions(recette, lyon).await;
    assert_eq!(copied.len(), 5);
    assert_eq!(of(&copied, CREATED)["steps"][0]["action"], "add");
    assert_eq!(of(&copied, PAID)["steps"][0]["key"], json!(["number"]));
    // Once only.
    assert_eq!(get(&hugo, WAITING).await, json!([]));
    assert_eq!(hugo.status("POST", &path, input).await, 404);
}

#[sqlx::test(migrations = false)]
async fn only_who_makes_modules_copies_the_transactions(pool: PgPool) {
    let shops = Shops::ready(&pool, json!({ "with_transactions": false })).await;
    let (recette, lyon) = (shops.recette(), &shops.lyon);
    let (hugo, _) = hugo(recette, json!(["schemas.write"])).await;
    assert_eq!(hugo.status("GET", WAITING, Value::Null).await, 403);
    let path = at(lyon, "/transactions");
    let input = json!({ "version": 1, "with_sender": true });
    assert_eq!(hugo.status("POST", &path, input).await, 403);
    let input = accepted(
        &json!({ "id": lyon["id"], "version": 1 }),
        &shops.source,
        json!({}),
    );
    assert_eq!(hugo.status("POST", COPIES, input).await, 403);
    let input = json!({ "source": shops.source });
    assert_eq!(hugo.status("POST", RECOGNISE, input).await, 403);

    // The service that had them is gone: nothing waits any more.
    for one in transactions(recette, &shops.first.sales.made).await {
        delete(recette, &format!("{SALES}/{}", id(&one))).await;
    }
    assert_eq!(get(recette, WAITING).await, json!([]));
    delete(recette, &at(&shops.first.sales.made, "")).await;
    assert_eq!(get(recette, WAITING).await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn one_service_is_chosen_among_those_that_have_the_contract(pool: PgPool) {
    let shops = Shops::ready(&pool, json!({})).await;
    let recette = shops.recette();
    let input = with(
        &shops.lyon,
        json!({ "exposed": shops.lyon["exposed"], "personal": {} }),
    );
    let lyon = recette.ok("PUT", &at(&shops.lyon, ""), input).await;
    let found = recognised(recette, &shops.source).await;
    let names: Vec<_> = found
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, [LYON, PARIS]);
    // Its keys tell who sends already.
    for one in found[0]["transactions"].as_array().unwrap() {
        assert_eq!(one["loose"], json!([]), "{one}");
    }
    let changes = json!({ "name": "Boutique de Nantes", "sender": "boutique-nantes",
                          "with_sender": null });
    let input = accepted(&found[0], &shops.source, changes);
    let nantes = recette.ok("POST", COPIES, input).await;
    assert_eq!(nantes["personal"], lyon["personal"]);
    let copied = transactions(recette, &nantes).await;
    assert_eq!(
        of(&copied, PAID)["steps"],
        of(&transactions(recette, &lyon).await, PAID)["steps"]
    );

    // A service that has two versions gives the one with this contract.
    shops.first.add().await;
    let found = recognised(recette, &shops.source).await;
    let paris = found.iter().find(|one| one["name"] == PARIS).unwrap();
    assert_eq!(
        (
            &paris["contract_version"],
            &paris["several"],
            &paris["same"]
        ),
        (&json!("v1"), &json!(true), &json!(true))
    );
    let source = contract(recette, "v2.yaml", &second()).await;
    let found = recognised(recette, &source).await;
    // The same contract comes first.
    assert_eq!(found[0]["name"], PARIS);
    assert_eq!(
        (&found[0]["contract_version"], &found[0]["same"]),
        (&json!("v2"), &json!(true))
    );
    assert_eq!(found[1]["same"], false);
}

#[sqlx::test(migrations = false)]
async fn what_stops_working_with_another_version_is_told(pool: PgPool) {
    let this = Versions::ready(&pool).await;
    let recette = this.recette();
    let source = contract(recette, "lyon.yaml", &second()).await;
    let offer = recognised(recette, &source).await.remove(0);
    assert_eq!(offer["same"], false);
    assert_eq!(offer["comparison"]["removed"], json!([CANCELLED]));
    // That of the method that is gone is not copied.
    assert_eq!(offer["transactions"].as_array().unwrap().len(), 4);

    let lyon = recette
        .ok("POST", COPIES, accepted(&offer, &source, json!({})))
        .await;
    assert_eq!(
        lyon["exposed"],
        json!([CREATED, PAID, CLIENT, "stock.change"])
    );
    assert_eq!(
        lyon["personal"],
        json!({ "#/components/schemas/Client": ["nom"] })
    );
    let review = this.review(CREATED).await;
    assert_eq!(review["service_id"], lyon["id"]);
    assert_eq!(review["state"], "review");
    assert_eq!(review["notes"][0]["field"], "client.email");
    assert_eq!(this.review(PAID).await["state"], "check");
    assert_eq!(this.review("stock.change").await["state"], "ready");
    let answer = recette.send("POST", CLOSE, json!({ "name": "Lyon" })).await;
    assert_eq!(why(&answer), refusal(409, "-", "transactions_to_review"));
}

#[sqlx::test(migrations = false)]
async fn a_contract_at_the_same_address_is_another_version(pool: PgPool) {
    let this = Versions::ready(&pool).await;
    let recette = this.recette();
    let url = "https://boutique.example/webhooks.yaml";
    let at_address = |text: &str| json!({ "from": "address", "url": url, "files": [{ "address": url, "text": text }] });
    let now = get(recette, &at(&this.sales.made, "")).await;
    let input = with(&now, json!({ "source": at_address(FIRST) }));
    let paris = recette.ok("PUT", &at(&now, ""), input).await;
    // Under another title too.
    let source = at_address(&second().replace("title: Boutique", "title: Commerce"));
    let found = recognised(recette, &source).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["same"], false);
    let input = accepted(&found[0], &source, json!({}));
    let lyon = recette.ok("POST", COPIES, input).await;
    assert_eq!(lyon["url"], url);

    // The first one goes away: what is left to look at is still known.
    let notes = this.review(CREATED).await["notes"].clone();
    for one in transactions(recette, &paris).await {
        delete(recette, &format!("{SALES}/{}", id(&one))).await;
    }
    delete(recette, &at(&paris, "")).await;
    assert_eq!(this.review(CREATED).await["notes"], notes);
    for one in transactions(recette, &lyon).await {
        delete(recette, &format!("{SALES}/{}", id(&one))).await;
    }
    delete(recette, &at(&lyon, "")).await;
    let left: i64 = {
        let inside = crate::common::inside(&pool, "Recette").await;
        let count = "SELECT count(*) FROM webhooks.contracts WHERE url IS NOT NULL";
        sqlx::query_scalar(count).fetch_one(&inside).await.unwrap()
    };
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn a_copy_goes_to_production_with_the_other_settings(pool: PgPool) {
    let first = Versions::ready(&pool).await;
    let (norelia, copy) = (&first.sales.norelia, &first.sales.copy);
    let recette = first.recette();
    let source = contract(recette, "lyon.yaml", &written_otherwise()).await;
    apply(norelia, copy, recette, "erase").await;

    // Only where the settings are changed.
    hold(&pool, "Recette").await;
    let offer = recognised(recette, &source).await.remove(0);
    assert_eq!(offer["copy"]["off"]["reason"], "settings_locked");
    let input = accepted(&offer, &source, json!({ "with_transactions": false }));
    let (status, _) = recette.send("POST", COPIES, input.clone()).await;
    assert_eq!(status, 409);

    release(&pool, "Recette").await;
    open(recette).await;
    let lyon = recette.ok("POST", COPIES, input).await;
    apply(norelia, copy, recette, "erase").await;
    let claire = &norelia.client;
    let there = get(claire, &at(&lyon, "")).await;
    assert_eq!(there["sender"], "boutique-lyon");
    // What waits goes there too, and is only copied in a copy.
    let waiting = get(claire, WAITING).await;
    assert_eq!(waiting[0]["id"], lyon["id"]);
    assert_ne!(waiting[0]["offer"]["copy"]["off"], Value::Null);

    open(recette).await;
    let offer = get(recette, WAITING).await[0]["offer"].clone();
    let input = json!({ "version": offer["version"], "with_sender": true });
    recette.ok("POST", &at(&lyon, "/transactions"), input).await;
    crate::removal::ended_batch(recette).await;
    let told = lines(&get(claire, &update_of(copy)).await);
    for expected in [
        "added Transaction commande.creee",
        "added Propriété Expéditeur",
    ] {
        assert!(told.iter().any(|line| line == expected), "{told:?}");
    }
}
