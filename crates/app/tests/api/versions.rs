//! Two versions of the contract of a service: the second one is prepared apart, both are
//! taken for a while at the same address, then the first one goes away.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{CLOSE, hold, open, release};
use crate::common::Client;
use crate::incoming::{SECRET, Shop, at, event, give, with};
use crate::modules::{refusal, why};
use crate::removal::{apply, ended_batch, get};
use crate::transactions::{CREATED, ORDER, ORDERS, SALES, Sales, step};

const REVIEWS: &str = "/transactions/to-review";
pub const CLIENT: &str = "client.modifie";
pub const PAID: &str = "commande.payee";
pub const CANCELLED: &str = "commande.annulee";
const RENAMED: &str = "commande.supprimee";
const NEW: &str = "commande.expediee";

pub const FIRST: &str = r##"openapi: 3.1.0
info: { title: Boutique, version: "2026-01" }
webhooks:
  commande.creee: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } } } }
  commande.payee: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Paiement" } } } } } }
  commande.annulee: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Annulation" } } } } } }
  client.modifie: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Client" } } } } } }
  stock.change: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Annulation" } } } } } }
components:
  schemas:
    Commande:
      type: object
      required: [numero, date]
      properties:
        numero: { type: string }
        date: { type: string, format: date }
        client: { $ref: "#/components/schemas/Client" }
    Paiement: { type: object, properties: { numero: { type: string }, montant: { type: number } } }
    Annulation: { type: object, required: [numero], properties: { numero: { type: string } } }
    Client: { type: object, properties: { email: { type: string }, nom: { type: string } } }
"##;

/// The e-mail has another name, the date may not be there, a payment has one more field and
/// its amount is a text, a method has another name, and one is new.
pub fn second() -> String {
    FIRST
        .replace("2026-01", "2026-09")
        .replace("email: {", "courriel: {")
        .replace("required: [numero, date]", "required: [numero]")
        .replace(
            "montant: { type: number }",
            "montant: { type: string }, devise: { type: string }",
        )
        .replace("commande.annulee", RENAMED)
        .replace(
            "  stock.change:",
            "  commande.expediee: { post: {} }\n  stock.change:",
        )
}

const ORDERED: &str = r#"{ "name": $.event.numero, "number": $.event.numero,
  "day": $.event.date, "note": $.event.client.email }"#;
const NUMBER: &str = r#"{ "name": $.event.numero, "number": $.event.numero }"#;

fn steps(script: &str) -> Value {
    json!([step(ORDER, "upsert", &["number"], script)])
}

pub async fn contract(client: &Client, name: &str, text: &str) -> Value {
    let file = json!({ "name": name, "text": text });
    let put = client.ok("POST", "/webhooks/contracts", file).await;
    json!({ "from": "space", "contract_id": put["id"] })
}

fn message(method: &str, changes: Value) -> Value {
    let mut body = json!({ "_type": method });
    for (key, value) in changes.as_object().unwrap() {
        body[key] = value.clone();
    }
    body
}

fn ordered(number: &str, client: Value) -> Value {
    message(
        CREATED,
        json!({ "numero": number, "date": "2026-10-12", "client": client }),
    )
}

/// The shop with the first version only, and what each method does.
pub struct Versions {
    pub sales: Sales,
}

impl Versions {
    pub async fn ready(pool: &PgPool) -> Self {
        let sales = Sales::ready(pool).await;
        let recette = &sales.recette;
        let source = contract(recette, "boutique-1.yaml", FIRST).await;
        let by = json!({ "expression": "$.numero", "shorten": false });
        let changes = json!({ "source": source, "personal": { "#/components/schemas/Client": ["email", "nom"] },
            "exposed": [CREATED, PAID, CANCELLED, CLIENT, "stock.change"],
            "identifiers": { CREATED: by, PAID: by, CANCELLED: by, "stock.change": by } });
        let input = with(&sales.made, changes);
        recette.ok("PUT", &at(&sales.made, ""), input).await;
        let this = Self { sales };
        for (method, script) in [
            (CREATED, ORDERED),
            // Wherever it is: only the messages can tell.
            (PAID, r#"{ "name": $.event.numero, "number": $..numero }"#),
            (CANCELLED, NUMBER),
            (CLIENT, r#"{ "name": $.event.nom, "number": $.event.nom }"#),
            ("stock.change", NUMBER),
        ] {
            this.transaction("v1", method, script).await;
        }
        this
    }

    pub fn recette(&self) -> &Client {
        &self.sales.recette
    }

    async fn transaction(&self, version: &str, method: &str, script: &str) -> Value {
        let input = json!({ "service_id": self.sales.made["id"], "contract_version": version,
                            "method": method, "steps": steps(script) });
        self.recette().ok("POST", SALES, input).await
    }

    async fn service(&self, client: &Client, version: &str) -> Value {
        get(client, &self.at(&format!("?version={version}"))).await
    }

    fn at(&self, what: &str) -> String {
        at(&self.sales.made, what)
    }

    /// The second version, added with what the first one has.
    pub async fn add(&self) -> Value {
        let recette = self.recette();
        let source = contract(recette, "boutique-2.yaml", &second()).await;
        let now = get(recette, &self.at("")).await;
        let input = json!({ "source": source, "version": now["version"] });
        recette.ok("POST", &self.at("/versions"), input).await
    }

    pub async fn of(&self, version: &str, method: &str) -> Value {
        let all = get(self.recette(), "/transactions").await;
        let mut all = all.as_array().unwrap().iter();
        let is = |one: &&Value| one["contract_version"] == version && one["method"] == method;
        all.find(is).cloned().unwrap_or(Value::Null)
    }

    pub async fn write(&self, version: &str, method: &str, script: &str) -> Value {
        let now = self.of(version, method).await;
        let input = json!({ "version": now["version"], "steps": steps(script) });
        let path = format!("{SALES}/{}", now["id"].as_str().unwrap());
        self.recette().ok("PUT", &path, input).await
    }

    pub async fn review(&self, method: &str) -> Value {
        let all = get(self.recette(), REVIEWS).await;
        let mut all = all.as_array().unwrap().iter();
        let found = all.find(|one| one["method"] == method);
        found.cloned().unwrap_or(Value::Null)
    }

    /// Both versions, each with its own script, and nothing left to look at.
    async fn both(pool: &PgPool) -> Self {
        let this = Self::ready(pool).await;
        this.add().await;
        let script = ORDERED.replace("client.email", "client.courriel");
        this.write("v2", CREATED, &script).await;
        this
    }

    async fn set(&self, changes: Value) -> Value {
        let now = get(self.recette(), &self.at("")).await;
        let path = self.at("");
        self.recette().ok("PUT", &path, with(&now, changes)).await
    }

    /// Kept, done, and what it became.
    async fn sent(&self, body: &Value) -> Value {
        self.sales.order(body).await
    }

    /// Which version it is said to be, how, and why it is in error.
    async fn known(&self, body: &Value) -> (Value, Value, Value) {
        let told = self.sent(body).await["incoming"].clone();
        (
            told["contract_version"].clone(),
            told["version_from"].clone(),
            told["error"]["reason"].clone(),
        )
    }

    /// The note of each order, where the e-mail is written.
    async fn notes(&self, client: &Client) -> Vec<(String, Value)> {
        let page = get(client, ORDERS).await;
        let items = page["items"].as_array().unwrap().iter();
        let mut all: Vec<_> = items
            .map(|one| {
                let extended = &one["extended"];
                let number = extended["number"].as_str().unwrap().to_owned();
                (number, extended["note"].clone())
            })
            .collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    }
}

fn names(all: &Value) -> Vec<&str> {
    let all = all.as_array().unwrap().iter();
    all.map(|one| one["name"].as_str().unwrap()).collect()
}

fn known(version: &str, from: &str) -> (Value, Value, Value) {
    (json!(version), json!(from), Value::Null)
}

#[sqlx::test(migrations = false)]
async fn a_new_version_is_prepared_with_what_the_former_one_has(pool: PgPool) {
    let this = Versions::ready(&pool).await;
    let recette = this.recette();
    let claire = &this.sales.norelia.client;
    apply(&this.sales.norelia, &this.sales.copy, recette, "erase").await;

    // Where the settings do not change, nobody adds one.
    hold(&pool, "Recette").await;
    let now = get(recette, &this.at("")).await;
    assert_eq!(now["contract_version"], "v1");
    assert_eq!(now["comparison"], Value::Null);
    assert_eq!(now["add_version"]["off"]["reason"], "settings_locked");
    let refused = json!({ "source": { "from": "space", "contract_id": now["contract_id"] },
                          "version": now["version"] });
    let path = this.at("/versions");
    let (status, _) = recette.send("POST", &path, refused.clone()).await;
    assert_eq!(status, 409);
    release(&pool, "Recette").await;
    open(recette).await;
    let now = get(recette, &this.at("")).await;
    assert_eq!(now["add_version"]["off"], Value::Null);
    assert_eq!(
        now["versions"][0]["remove"]["off"]["reason"],
        "webhook_last_version"
    );

    // The same contract: it is said, and nothing is added.
    let source = json!({ "source": refused["source"] });
    let preview = this.at("/versions/compare");
    let same = recette.ok("POST", &preview, source).await;
    assert_eq!(same["same"], true);
    let answer = recette.send("POST", &path, refused).await;
    assert_eq!(why(&answer), refusal(409, "-", "webhook_same_contract"));
    assert_eq!(names(&get(recette, &this.at("")).await["versions"]), ["v1"]);

    let made = this.add().await;
    assert_eq!(made["contract_version"], "v2");
    assert_eq!(names(&made["versions"]), ["v1", "v2"]);
    assert_eq!(made["versions"][0]["given"], "2026-01");
    assert_eq!(made["versions"][1]["given"], "2026-09");
    // What the first one took, without what is gone; the new method is not checked.
    assert_eq!(
        made["exposed"],
        json!([CREATED, PAID, CLIENT, "stock.change"])
    );
    assert_eq!(
        made["personal"],
        json!({ "#/components/schemas/Client": ["nom"] })
    );
    assert_eq!(made["identifiers"][CREATED]["expression"], "$.numero");
    assert_eq!(
        made["add_version"]["off"]["reason"],
        "webhook_versions_full"
    );
    let compared = &made["comparison"];
    assert_eq!(compared["same"], false);
    assert_eq!(compared["removed"], json!([CANCELLED]));
    assert_eq!(compared["added"], json!([RENAMED, NEW]));
    let fields: Vec<_> = (compared["fields"].as_array().unwrap().iter())
        .map(|one| {
            (
                one["field"].as_str().unwrap(),
                one["change"].as_str().unwrap(),
            )
        })
        .collect();
    for expected in [
        ("client.email", "removed"),
        ("client.courriel", "added"),
        ("date", "optional"),
        ("montant", "type"),
        ("devise", "added"),
    ] {
        assert!(fields.contains(&expected), "{expected:?} {fields:?}");
    }

    // The transactions are copied, and nobody has to look at one whose method is the same.
    assert_eq!(this.of("v2", NEW).await, Value::Null);
    assert_eq!(this.of("v2", RENAMED).await, Value::Null);
    let same = this.review("stock.change").await;
    assert_eq!(
        (&same["state"], &same["notes"]),
        (&json!("ready"), &json!([]))
    );
    assert_eq!(same["check"], Value::Null);
    let first = this.review(CREATED).await;
    assert_eq!(first["state"], "review");
    assert_eq!(
        first["notes"],
        json!([{ "step": 1, "line": 2, "column": 32, "why": "removed",
                 "field": "client.email" }])
    );
    // It reads a field that is gone: nobody can say that it is fine.
    assert_eq!(first["check"], Value::Null);
    let paid = this.review(PAID).await;
    assert_eq!(paid["state"], "check");
    assert_eq!(paid["notes"][0]["why"], "unseen");
    assert_eq!(paid["check"]["off"], Value::Null);

    // The changes do not end with something to review.
    let answer = recette.send("POST", CLOSE, json!({ "name": "v2" })).await;
    assert_eq!(why(&answer), refusal(409, "-", "transactions_to_review"));
    let told = answer.1["error"]["transactions"].as_array().unwrap();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["id"], first["id"]);
    let label = format!("{CREATED} · Boutique en ligne v2");
    assert_eq!(told[0]["labels"]["fr"], label);

    // Corrected in the second version, and not in the first one.
    let before = this.of("v1", CREATED).await;
    let script = ORDERED.replace("client.email", "client.courriel");
    this.write("v2", CREATED, &script).await;
    assert_eq!(this.review(CREATED).await["state"], "ready");
    assert_eq!(this.of("v1", CREATED).await, before);
    // Someone looked at the other one.
    let copy = this.of("v2", PAID).await;
    let path = format!("{SALES}/{}/checked", copy["id"].as_str().unwrap());
    let input = json!({ "version": copy["version"] });
    recette.ok("POST", &path, input.clone()).await;
    assert_eq!(this.review(PAID).await["state"], "ready");
    let answer = recette.send("POST", &path, input).await;
    assert_eq!(why(&answer), refusal(409, "-", "transaction_changed"));

    // The method that has another name: someone says which one it is.
    let now = this.service(recette, "v2").await;
    assert_eq!(now["versions"][0]["copy_method"], Value::Null);
    assert_eq!(now["versions"][1]["copy_method"]["off"], Value::Null);
    let path = this.at("/versions/v2/methods");
    let copy = |from: &str, to: &str, version: &Value| json!({ "from": from, "to": to, "version": version });
    let lost = recette
        .send("POST", &path, copy(CANCELLED, "nothing", &now["version"]))
        .await;
    assert_eq!(why(&lost), refusal(422, "to", "unknown_method"));
    let taken = recette
        .send("POST", &path, copy(CANCELLED, CREATED, &now["version"]))
        .await;
    assert_eq!(why(&taken), refusal(409, "to", "transaction_exists"));
    let input = copy(CANCELLED, RENAMED, &now["version"]);
    let copied = recette.ok("POST", &path, input).await;
    assert!(
        copied["exposed"]
            .as_array()
            .unwrap()
            .contains(&json!(RENAMED))
    );
    assert_eq!(copied["identifiers"][RENAMED]["expression"], "$.numero");
    assert_eq!(this.of("v2", RENAMED).await["steps"][0]["script"], NUMBER);
    assert_eq!(this.review(RENAMED).await["state"], "ready");

    // Nothing of it is in the production, until it is put there.
    let there = get(claire, &this.at("")).await;
    assert_eq!(names(&there["versions"]), ["v1"]);
    let now = get(recette, &this.at("")).await;
    let accepted =
        |one: &Value| [&one["versions"][0], &one["versions"][1]].map(|one| one["accepted"].clone());
    assert_eq!(accepted(&now), [json!(true), json!(false)]);
    apply(&this.sales.norelia, &this.sales.copy, recette, "erase").await;
    let there = get(claire, &this.at("")).await;
    assert_eq!(accepted(&there), [json!(true), json!(true)]);
    assert_eq!(
        there["versions"][0]["remove"]["off"]["reason"],
        "settings_locked"
    );
}

#[sqlx::test(migrations = false)]
async fn both_versions_are_taken_in_production(pool: PgPool) {
    let this = Versions::ready(&pool).await;
    let recette = this.recette();
    let claire = &this.sales.norelia.client;
    apply(&this.sales.norelia, &this.sales.copy, recette, "erase").await;
    give(claire, &this.sales.made, SECRET).await;
    let shop = Shop::of(claire, &this.sales.made, SECRET).await;
    let run = async || this.sales.work.run_pending().await.unwrap();

    let email = |mail: &str| json!({ "email": mail, "nom": "Claire" });
    let early = shop
        .kept(&ordered("C-1", email("one@example.com")).to_string())
        .await;
    run().await;
    let shown = event(claire, &early).await;
    assert_eq!(shown["incoming"]["version_from"], Value::Null);

    open(recette).await;
    this.add().await;
    let script = ORDERED.replace("client.email", "client.courriel");
    this.write("v2", CREATED, &script).await;
    // Kept before, and done after.
    let between = shop
        .kept(&ordered("C-2", email("two@example.com")).to_string())
        .await;
    apply(&this.sales.norelia, &this.sales.copy, recette, "erase").await;

    // At the same address, with the same secret, and nothing else to do. The contract of
    // the second one takes the e-mail of the first one too, and does not know it.
    let former = shop
        .kept(&ordered("C-3", email("three@example.com")).to_string())
        .await;
    let courriel = json!({ "courriel": "four@example.com" });
    let newer = shop.kept(&ordered("C-4", courriel).to_string()).await;
    // Without its date, it is only of the second one.
    let undated = message(CREATED, json!({ "numero": "C-5" }));
    let undated = shop.kept(&undated.to_string()).await;
    // The same order again, as the new version says it.
    let again = json!({ "courriel": "again@example.com" });
    let again = shop.kept(&ordered("C-3", again).to_string()).await;
    run().await;
    let mut told = Vec::new();
    for id in [&between, &former, &newer, &undated, &again] {
        let shown = event(claire, id).await["incoming"].clone();
        assert_eq!(shown["processed"], true, "{shown}");
        told.push((
            shown["contract_version"].clone(),
            shown["version_from"].clone(),
        ));
    }
    let fields = |version: &str| (json!(version), json!("fields"));
    assert_eq!(told[1..3], [fields("v1"), fields("v2")]);
    assert_eq!(told[3], (json!("v2"), json!("alone")));
    assert_eq!(told[4], fields("v2"));
    assert_eq!(told[0].0, "v1");
    let expected = [
        ("C-1", json!("one@example.com")),
        ("C-2", json!("two@example.com")),
        ("C-3", json!("again@example.com")),
        ("C-4", json!("four@example.com")),
        ("C-5", Value::Null),
    ];
    let expected = expected.map(|(number, note)| (number.to_owned(), note));
    assert_eq!(this.notes(claire).await, expected);

    // When the last one of each came, as the production knows it, from the copy too.
    for client in [claire, recette] {
        let shown = get(client, &this.at("")).await;
        for version in shown["versions"].as_array().unwrap() {
            assert!(version["last_received"].is_string(), "{shown}");
            assert_eq!(version["errors"], 0);
        }
    }

    // Of neither: what is wrong for each one is said.
    let neither = message(CREATED, json!({ "numero": 7, "date": "2026-10-12" }));
    let neither = shop.kept(&neither.to_string()).await;
    let error = event(claire, &neither).await["incoming"]["error"].clone();
    assert_eq!(error["reason"], "off_versions");
    assert_eq!(error["method"], CREATED);
    let versions = error["versions"].as_array().unwrap();
    for (version, name) in versions.iter().zip(["v1", "v2"]) {
        assert_eq!(version["version"], name);
        assert_eq!(version["has_method"], true);
        assert_eq!(version["faults"].as_array().unwrap().len(), 1, "{error}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_message_says_its_version_or_the_policy_does(pool: PgPool) {
    let this = Versions::both(&pool).await;
    ended_batch(this.recette()).await;
    // Nothing tells them apart: nobody guesses.
    let any = |number: &str| ordered(number, json!({ "nom": "Claire" }));
    let unsure = this.sent(&any("C-1")).await;
    assert_eq!(unsure["incoming"]["error"]["reason"], "version_unsure");
    assert_eq!(unsure["incoming"]["contract_version"], Value::Null);

    for (policy, version, number) in [("oldest", "v1", "C-2"), ("newest", "v2", "C-3")] {
        open(this.recette()).await;
        let versioning = json!({ "version_source": null, "version_name": null,
                                 "unknown_version": policy });
        let saved = this.set(json!({ "versioning": versioning })).await;
        assert_eq!(saved["unknown_version"], policy);
        ended_batch(this.recette()).await;
        assert_eq!(this.known(&any(number)).await, known(version, "policy"));
    }
    // The one in error is asked for again, with the policy of now.
    let id = unsure["id"].as_str().unwrap();
    let input = json!({ "ids": [id] });
    let path = "/events/blockages/replay";
    this.recette().ok("POST", path, input).await;
    this.sales.work.run_pending().await.unwrap();
    let shown = event(this.recette(), id).await["incoming"].clone();
    assert_eq!(shown["processed"], true, "{shown}");
    assert_eq!(
        (&shown["contract_version"], &shown["version_from"]),
        (&json!("v2"), &json!("policy"))
    );

    // The message says it: as the CRM names it, or as its contract does.
    open(this.recette()).await;
    let bad = json!({ "version_source": "header", "version_name": "not a header",
                      "unknown_version": "newest" });
    let now = get(this.recette(), &this.at("")).await;
    let input = with(&now, json!({ "versioning": bad }));
    let answer = this.recette().send("PUT", &this.at(""), input).await;
    assert_eq!(why(&answer).1, "version_name");
    let versioning = json!({ "version_source": "field", "version_name": "version",
                             "unknown_version": "newest" });
    let saved = this.set(json!({ "versioning": versioning })).await;
    assert_eq!(saved["version_name"], "version");
    ended_batch(this.recette()).await;
    let says = |number: &str, version: &str| {
        let mut body = any(number);
        body["version"] = json!(version);
        body
    };
    for (number, said, version) in [
        ("C-4", "v1", "v1"),
        ("C-5", "V2", "v2"),
        ("C-6", "2026-01", "v1"),
        ("C-7", "2026-09", "v2"),
    ] {
        assert_eq!(
            this.known(&says(number, said)).await,
            known(version, "said"),
            "{said}"
        );
    }
    // An unknown one is never taken, whatever the policy.
    let error = this.sent(&says("C-8", "v9")).await["incoming"]["error"].clone();
    assert_eq!(error["reason"], "version_unknown");
    assert_eq!(error["version"], "v9");
    // What it says counts, even if it only respects the other one.
    let mut undated = message(CREATED, json!({ "numero": "C-9", "version": "v1" }));
    assert_eq!(this.known(&undated).await.2, "off_contract");
    undated["version"] = json!("v2");
    assert_eq!(this.known(&undated).await, known("v2", "said"));
}

#[sqlx::test(migrations = false)]
async fn someone_goes_from_a_message_as_its_own_version_says(pool: PgPool) {
    let this = Versions::both(&pool).await;
    let claire = &this.sales.norelia.client;
    apply(
        &this.sales.norelia,
        &this.sales.copy,
        this.recette(),
        "erase",
    )
    .await;
    give(claire, &this.sales.made, SECRET).await;
    let shop = Shop::of(claire, &this.sales.made, SECRET).await;
    let julie = json!({ "contact": { "last_name": "Lambert" },
        "emails": [{ "kind": "work", "value": "one@example.com" }] });
    let julie = claire.ok("POST", "/contacts", julie).await;

    // The amount tells the version. Only the second one has a currency.
    let paid = |amount: Value| {
        let more = json!({ "numero": "C-1", "montant": amount, "devise": "EUR",
                           "memo": "one@example.com" });
        message(PAID, more).to_string()
    };
    let first = shop.kept(&paid(json!(12))).await;
    let other = shop.kept(&paid(json!("12"))).await;
    this.sales.work.run_pending().await.unwrap();
    let path = format!("/contacts/{}/anonymise", julie["id"].as_str().unwrap());
    claire.ok("POST", &path, Value::Null).await;

    for (id, version, amount, currency) in [
        (&first, "v1", json!(12), Value::Null),
        (&other, "v2", json!("12"), json!("EUR")),
    ] {
        let shown = event(claire, id).await;
        assert_eq!(shown["incoming"]["contract_version"], version, "{shown}");
        let received = &shown["received"];
        assert_eq!(received["numero"], "C-1", "{version}");
        assert_eq!(received["montant"], amount, "{version}");
        assert_eq!(received["devise"], currency, "{version}");
        assert_eq!(received["memo"], Value::Null, "{version}");
    }
}

#[sqlx::test(migrations = false)]
async fn the_first_version_goes_away(pool: PgPool) {
    let this = Versions::both(&pool).await;
    let recette = this.recette();
    let claire = &this.sales.norelia.client;
    apply(&this.sales.norelia, &this.sales.copy, recette, "erase").await;
    give(claire, &this.sales.made, SECRET).await;
    let shop = Shop::of(claire, &this.sales.made, SECRET).await;
    let run = async || this.sales.work.run_pending().await.unwrap();
    let email = json!({ "email": "one@example.com" });
    let done = shop.kept(&ordered("C-1", email.clone()).to_string()).await;
    let bad = message("stock.change", json!({ "numero": "C-8" }));
    shop.kept(&bad.to_string()).await;
    run().await;
    // It follows the first one, and its transaction has no name to give.
    let wrong = message(CLIENT, json!({ "email": "two@example.com" }));
    let wrong = shop.kept(&wrong.to_string()).await;
    run().await;
    assert_ne!(
        event(claire, &wrong).await["incoming"]["error"],
        Value::Null
    );

    // Before it goes: when its last message came in production, and those in error there.
    open(recette).await;
    let now = get(recette, &this.at("")).await;
    let first = &now["versions"][0];
    assert!(first["last_received"].is_string(), "{first}");
    let errors = |rank: usize| now["versions"][rank]["errors"].clone();
    assert_eq!((errors(0), errors(1)), (json!(1), json!(0)), "{now}");
    let input = json!({ "version": now["version"] });
    let remove = |name: &str| this.at(&format!("/versions/{name}"));
    assert_eq!(
        claire.send("DELETE", &remove("v1"), input.clone()).await.0,
        409
    );
    assert_eq!(
        recette.send("DELETE", &remove("v3"), input.clone()).await.0,
        404
    );
    recette.ok("DELETE", &remove("v1"), input.clone()).await;
    let now = get(recette, &this.at("")).await;
    assert_eq!(names(&now["versions"]), ["v2"]);
    assert_eq!(this.of("v1", CREATED).await, Value::Null);
    assert_ne!(this.of("v2", CREATED).await, Value::Null);
    // The last one stays: the service itself goes away.
    let input = json!({ "version": now["version"] });
    let answer = recette.send("DELETE", &remove("v2"), input).await;
    assert_eq!(why(&answer), refusal(409, "-", "webhook_last_version"));

    // Until it is applied, the production takes both.
    let still = shop.kept(&ordered("C-3", email.clone()).to_string()).await;
    run().await;
    assert_eq!(event(claire, &still).await["incoming"]["processed"], true);
    apply(&this.sales.norelia, &this.sales.copy, recette, "erase").await;

    let late = shop.kept(&ordered("C-4", email).to_string()).await;
    let courriel = json!({ "courriel": "five@example.com" });
    let fine = shop.kept(&ordered("C-5", courriel).to_string()).await;
    run().await;
    let error = event(claire, &late).await["incoming"]["error"].clone();
    assert_eq!(error["reason"], "version_removed");
    assert_eq!(error["version"], "v1");
    let shown = event(claire, &fine).await["incoming"].clone();
    assert_eq!(
        (&shown["processed"], &shown["contract_version"]),
        (&json!(true), &json!("v2"))
    );

    // What came of the first one is still there.
    let old = event(claire, &done).await;
    assert_eq!(old["incoming"]["contract_version"], "v1");
    assert_eq!(old["received"]["client"]["email"], "one@example.com");
    let notes = this.notes(claire).await;
    assert_eq!(notes[0], ("C-1".to_owned(), json!("one@example.com")));
    // One in error is not done by another version.
    let input = json!({ "ids": [wrong] });
    claire.ok("POST", "/events/blockages/replay", input).await;
    run().await;
    let shown = event(claire, &wrong).await["incoming"].clone();
    assert_eq!(shown["processed"], false, "{shown}");
    assert_eq!(shown["error"]["reason"], "version_removed");

    // The next one is the third: the name of the first one is not for another contract.
    open(recette).await;
    let text = second()
        .replace("2026-09", "2027-01")
        .replace("devise", "monnaie");
    let source = contract(recette, "boutique-3.yaml", &text).await;
    let now = get(recette, &this.at("")).await;
    let input = json!({ "source": source, "version": now["version"] });
    let made = recette.ok("POST", &this.at("/versions"), input).await;
    assert_eq!(names(&made["versions"]), ["v2", "v3"]);
}
