//! What the messages received have about people goes at a date: what is found in them, what
//! is done then, and what becomes of them when the settings change.

use std::time::Instant;

use chrono::{DateTime, Duration, Utc};
use crm_kernel::events::Dispatcher;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backups::{BACKUPS, go_back, put};
use crate::batches::{CLOSE, norelia, open};
use crate::common::{Client, db_of, inside, registry};
use crate::copies::Company;
use crate::incoming::{SECRET, SERVICES, Shop, at, event, give, received, service, with};
use crate::modules::{refusal, why};
use crate::removal::{ended_batch, get};
use crate::transactions::{CREATED, ORDER, ORDERS, Sales, step};
use crate::updates::update_of;

const LIMIT: &str = "/webhooks/retention";
const BLOCKAGES: &str = "/events/blockages";
const CLIENT: &str = "#/components/schemas/Client";
const LINE: &str = "#/components/schemas/Ligne";
const MODIFIED: &str = "client.modifie";
const CANCELLED: &str = "commande.annulee";
/// Something about people, that the contract describes.
const FULL: &str = r#"{ "_type": "commande.creee", "numero": "C-1",
    "client": { "email": "claire@example.com", "nom": "Claire" },
    "lignes": [{ "quantite": 12 }, { "quantite": 3 }] }"#;
/// Nobody in it, and everything is described.
const PLAIN: &str = r#"{ "_type": "commande.annulee", "numero": "C-2" }"#;

fn told<'a>(shown: &'a Value, key: &str) -> &'a Value {
    &shown["incoming"]["retention"][key]
}

fn date(value: &Value) -> DateTime<Utc> {
    value.as_str().unwrap().parse().unwrap()
}

/// As if it had come so many days before.
async fn age(own: &PgPool, event: &str, days: i32) {
    for query in [
        "UPDATE kernel.incoming SET received_at = received_at - make_interval(days => $2)
         WHERE event_id = $1::uuid",
        "UPDATE kernel.incoming_retention SET due_at = due_at - make_interval(days => $2)
         WHERE event_id = $1::uuid",
    ] {
        sqlx::query(query)
            .bind(event)
            .bind(days)
            .execute(own)
            .await
            .unwrap();
    }
}

/// Norelia without any copy: what is changed there counts at once.
struct Alone {
    norelia: Company,
    work: Dispatcher,
    made: Value,
    shop: Shop,
    own: PgPool,
}

impl Alone {
    async fn ready(pool: &PgPool, changes: Value) -> Self {
        let registry = registry();
        let db = db_of(pool, &registry).await;
        let norelia = norelia(&db).await;
        let claire = &norelia.client;
        let mut all = json!({ "exposed": [CREATED, MODIFIED, CANCELLED] });
        for (key, value) in changes.as_object().unwrap() {
            all[key] = value.clone();
        }
        let made = service(claire, "Boutique", all).await;
        give(claire, &made, SECRET).await;
        let shop = Shop::of(claire, &made, SECRET).await;
        let own = inside(pool, "Norélia").await;
        Self {
            work: registry.dispatcher(db),
            norelia,
            made,
            shop,
            own,
        }
    }

    fn claire(&self) -> &Client {
        &self.norelia.client
    }

    async fn run(&self) {
        self.work.run_pending().await.unwrap();
    }

    async fn event(&self, id: &str) -> Value {
        event(self.claire(), id).await
    }

    async fn now(&self) -> Value {
        get(self.claire(), &at(&self.made, "")).await
    }

    async fn ask(&self, changes: Value) -> (axum::http::StatusCode, Value) {
        let input = with(&self.now().await, changes);
        let path = at(&self.made, "");
        self.claire().send("PUT", &path, input).await
    }

    /// Refused first, with the messages that it concerns, then confirmed.
    async fn change(&self, mut changes: Value, expected: (i64, i64)) {
        let before = self.now().await;
        let answer = self.ask(changes.clone()).await;
        assert_eq!(why(&answer), refusal(409, "-", "retention_confirm"));
        let messages = json!({ "count": expected.0, "at_once": expected.1 });
        assert_eq!(answer.1["error"]["messages"], messages);
        // Whoever gives up changes nothing.
        assert_eq!(self.now().await, before);
        changes["confirmed"] = json!(true);
        let answer = self.ask(changes).await;
        assert_eq!(answer.0, 200, "{}", answer.1);
        self.run().await;
    }
}

/// How long, and what then.
fn keeping(days: i32, action: &str) -> Value {
    json!({ "days": days, "action": action })
}

#[sqlx::test(migrations = false)]
async fn what_is_about_people_is_told_once_received(pool: PgPool) {
    let changes = json!({ "personal": { CLIENT: ["email"] } });
    let this = Alone::ready(&pool, changes).await;
    let claire = this.claire();
    assert_eq!(this.made["retention_days"], 90);
    assert_eq!(this.made["retention_action"], "anonymise");

    let full = this.shop.kept(FULL).await;
    let shown = this.event(&full).await;
    let due = date(told(&shown, "due_at"));
    let received = date(&shown["occurred_at"]);
    assert!(((due - received) - Duration::days(90)).num_hours().abs() <= 1);
    assert_eq!(told(&shown, "action"), "anonymise");
    assert_eq!(told(&shown, "done"), &Value::Null);
    assert_eq!(told(&shown, "soon"), false);
    let whole = json!({ "marked": ["client.email"], "undescribed": [], "whole": false });
    assert_eq!(shown["personal"], whole);

    // Nothing is marked there, and the contract describes all of it.
    let plain = this.shop.kept(PLAIN).await;
    let shown = this.event(&plain).await;
    assert_eq!(shown["incoming"]["retention"], Value::Null);
    assert_eq!(shown["personal"], Value::Null);

    // What nobody describes may be about anyone.
    let more = PLAIN.replace(
        "\"C-2\"",
        r#""C-3", "telephone": "06", "qui": { "nom": "B" }"#,
    );
    let more = this.shop.kept(&more).await;
    let shown = this.event(&more).await;
    let unknown = json!({ "marked": [], "undescribed": ["qui", "telephone"], "whole": false });
    assert_eq!(shown["personal"], unknown);

    // One in error is told like the others, and one of which nobody knows the method.
    let wrong =
        r#"{ "_type": "client.modifie", "nom": "Claire", "parrain": { "email": "x@y.fr" } }"#;
    let wrong = this.shop.kept(wrong).await;
    let shown = this.event(&wrong).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "off_contract");
    assert_eq!(shown["personal"]["marked"], json!(["parrain.email"]));
    let lost = this
        .shop
        .kept(r#"{ "_type": "autre", "nom": "Claire" }"#)
        .await;
    let shown = this.event(&lost).await;
    assert_eq!(shown["incoming"]["error"]["reason"], "method_unknown");
    assert_eq!(shown["personal"]["whole"], true);

    let ids = async |filter: &str| {
        let all = received_ids(claire, filter).await;
        let named = |id: &String| {
            let names = [
                (&full, "full"),
                (&plain, "plain"),
                (&more, "more"),
                (&wrong, "wrong"),
                (&lost, "lost"),
            ];
            names.iter().find(|(one, _)| *one == id).unwrap().1
        };
        all.iter().map(named).collect::<Vec<_>>()
    };
    assert_eq!(ids("").await.len(), 5);
    assert_eq!(
        ids("&personal=true").await,
        ["lost", "wrong", "more", "full"]
    );
    age(&this.own, &full, 91).await;
    this.run().await;
    assert_eq!(ids("&personal=true").await.len(), 4);
    assert_eq!(ids("&waiting=true").await, ["lost", "wrong", "more"]);
    assert!(ids("&expiring=true").await.is_empty());
}

async fn received_ids(client: &Client, filter: &str) -> Vec<String> {
    let all = received(client, filter).await;
    all.iter()
        .map(|one| one["id"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_duration_always_has_an_end_and_a_maximum(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: [] } })).await;
    let claire = this.claire();
    for (days, reason) in [
        (json!(null), "required"),
        (json!(0), "retention_days"),
        (json!(-1), "retention_days"),
        (json!(40_000), "retention_days"),
    ] {
        let wanted = json!({ "retention": { "days": days, "action": "erase" } });
        let answer = this.ask(wanted).await;
        assert_eq!(why(&answer), refusal(422, "retention", reason), "{days}");
    }
    assert_eq!(this.now().await["retention_days"], 90);
    for days in [0, -5] {
        let answer = claire.send("PUT", LIMIT, json!({ "max_days": days })).await;
        assert_eq!(why(&answer), refusal(422, "max_days", "retention_days"));
    }

    // None at first.
    let all = get(claire, "/webhooks").await;
    assert_eq!(all["retention"]["max_days"], Value::Null);
    assert_eq!(all["retention"]["usual_days"], 90);
    assert_eq!(all["retention"]["save"]["off"], Value::Null);
    let limit = claire.ok("PUT", LIMIT, json!({ "max_days": 365 })).await;
    assert_eq!(limit["max_days"], 365);
    let wanted = json!({ "retention": keeping(366, "anonymise") });
    let answer = this.ask(wanted).await;
    assert_eq!(
        why(&answer),
        refusal(422, "retention", "retention_too_long")
    );
    assert_eq!(answer.1["error"]["max"], 365);
    let wanted = json!({ "retention": keeping(365, "anonymise") });
    assert_eq!(this.ask(wanted).await.0, 200);
    service(claire, "Autre", json!({})).await;

    // Two messages, one of which would already be late.
    let young = this.shop.kept(FULL).await;
    let old = this.shop.kept(FULL).await;
    age(&this.own, &old, 40).await;
    let asked = json!({ "max_days": 30 });
    let answer = claire.send("PUT", LIMIT, asked.clone()).await;
    assert_eq!(why(&answer), refusal(409, "max_days", "retention_above"));
    let above: Vec<_> = (answer.1["error"]["services"].as_array().unwrap().iter())
        .map(|one| (one["name"].as_str().unwrap(), one["days"].as_i64().unwrap()))
        .collect();
    assert_eq!(above, [("Autre", 90), ("Boutique", 365)]);
    let messages = json!({ "count": 2, "at_once": 1 });
    assert_eq!(answer.1["error"]["messages"], messages);
    // Nothing changed.
    assert_eq!(get(claire, "/webhooks").await["retention"]["max_days"], 365);
    assert_eq!(this.now().await["retention_days"], 365);

    let asked = json!({ "max_days": 30, "confirmed": true });
    let limit = claire.ok("PUT", LIMIT, asked).await;
    assert_eq!(limit["usual_days"], 30);
    assert_eq!(this.now().await["retention_days"], 30);
    this.run().await;
    let shown = this.event(&old).await;
    assert_eq!(told(&shown, "done"), "anonymised");
    assert_eq!(shown["received"]["client"]["email"], Value::Null);
    let shown = this.event(&young).await;
    let left = date(told(&shown, "due_at")) - Utc::now();
    assert!((29..=30).contains(&left.num_days()), "{left}");
    // A new service does not go beyond.
    let made = service(claire, "Nouvelle", json!({})).await;
    assert_eq!(made["retention_days"], 30);
    let limit = claire.ok("PUT", LIMIT, json!({ "max_days": null })).await;
    assert_eq!(limit["max_days"], Value::Null);
}

const SCRIPT: &str = r#"{ "name": "Commande " + $.event.numero, "number": $.event.numero,
    "note": $.event.client.email }"#;

/// Orders made from messages, with what is about people in them, in a copy.
async fn orders(pool: &PgPool, changes: Value) -> (Sales, PgPool) {
    let sales = Sales::ready(pool).await;
    let steps = json!([step(ORDER, "upsert", &["number"], SCRIPT)]);
    sales.saved(&steps).await;
    let input = with(&sales.made, changes);
    let path = at(&sales.made, "");
    sales.recette.ok("PUT", &path, input).await;
    ended_batch(&sales.recette).await;
    let own = inside(pool, "Recette").await;
    (sales, own)
}

#[sqlx::test(migrations = false)]
async fn at_its_date_a_message_is_anonymised(pool: PgPool) {
    let by = json!({ "expression": "$.client.email", "shorten": true });
    let changes = json!({ "personal": { CLIENT: ["email"], LINE: ["quantite"] },
        "identifiers": { CREATED: by } });
    let (sales, own) = orders(&pool, changes).await;
    let recette = &sales.recette;
    let body = FULL.replace("\"lignes\"", r#""telephone": "06", "lignes""#);
    let made = sales.done(&serde_json::from_str(&body).unwrap()).await;
    let id = made["id"].as_str().unwrap();
    assert_eq!(
        made["personal"]["marked"],
        json!(["client.email", "lignes[].quantite"])
    );
    assert!(made["received"]["_external_id"].is_string());
    assert!(made["received"]["_external_id_full"].is_string());
    let order = sales.orders().await[0].clone();
    let path = format!("{ORDERS}/{}/history", order["id"].as_str().unwrap());
    let history = get(recette, &path).await;

    age(&own, id, 89).await;
    sales.work.run_pending().await.unwrap();
    assert_eq!(told(&event(recette, id).await, "done"), &Value::Null);
    age(&own, id, 1).await;
    sales.work.run_pending().await.unwrap();

    let shown = event(recette, id).await;
    assert_eq!(told(&shown, "done"), "anonymised");
    let done = date(told(&shown, "done_at"));
    assert!((Utc::now() - done).num_seconds().abs() < 60);
    let held = &shown["received"];
    assert_eq!(held["numero"], "C-1");
    assert_eq!(held["client"], json!({ "email": null, "nom": "Claire" }));
    assert_eq!(
        held["lignes"],
        json!([{ "quantite": null }, { "quantite": null }])
    );
    assert_eq!(held["_sender"], "boutique-en-ligne");
    for gone in ["telephone", "_external_id", "_external_id_full"] {
        assert!(held.get(gone).is_none(), "{gone}");
    }
    let text = shown.to_string();
    assert!(
        !text.contains("claire@example.com") && !text.contains("telephone"),
        "{text}"
    );
    // Done, and its error is none: nothing is asked for again.
    assert_eq!(shown["incoming"]["processed"], true);
    assert_eq!(shown["incoming"]["abandoned"], false);
    // What it made stays, with its history.
    assert_eq!(sales.orders().await[0], order);
    assert_eq!(order["extended"]["note"], "claire@example.com");
    assert_eq!(get(recette, &path).await, history);
    // Nobody tries an identifier on what is left of it.
    let tried = json!({ "method": CREATED, "expression": "$.numero", "shorten": false });
    let tried = recette
        .ok("POST", &at(&sales.made, "/identifier"), tried)
        .await;
    assert_eq!(tried["event_id"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_marked_model_loses_all_that_it_has(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: [] } })).await;
    let body = r#"{ "_type": "client.modifie", "email": "a@b.fr", "nom": "A",
        "parrain": { "email": "c@d.fr", "nom": "C", "parrain": null } }"#;
    let id = this.shop.kept(body).await;
    age(&this.own, &id, 90).await;
    this.run().await;
    let held = this.event(&id).await["received"].clone();
    for (key, value) in held.as_object().unwrap() {
        // Only what the CRM wrote is left, and how the message says what it is.
        assert_eq!(value.is_null(), !key.starts_with('_'), "{key}");
    }
    assert_eq!(held["_type"], MODIFIED);

    // What is not as the contract says could be anyone.
    let body = r#"{ "_type": "commande.creee", "numero": ["Ann"],
        "lignes": ["Bob", { "quantite": 2, "pour": "Eve" }] }"#;
    let id = this.shop.kept(body).await;
    age(&this.own, &id, 90).await;
    this.run().await;
    let held = this.event(&id).await["received"].clone();
    assert!(held.get("numero").is_none());
    assert_eq!(held["lignes"], json!([null, { "quantite": 2 }]));
    let body = r#"{ "_type": "commande.creee", "numero": "C-9",
        "lignes": [["Zoé", { "de": "Max" }]] }"#;
    let id = this.shop.kept(body).await;
    age(&this.own, &id, 90).await;
    this.run().await;
    let held = this.event(&id).await["received"].clone();
    assert_eq!(held["numero"], "C-9");
    assert_eq!(held["lignes"], json!([[null, {}]]));
}

#[sqlx::test(migrations = false)]
async fn at_its_date_a_message_is_erased(pool: PgPool) {
    let changes = json!({ "personal": { CLIENT: ["email"] }, "retention": keeping(10, "erase") });
    let this = Alone::ready(&pool, changes).await;
    let id = this.shop.kept(FULL).await;
    assert_eq!(told(&this.event(&id).await, "action"), "erase");
    age(&this.own, &id, 10).await;
    this.run().await;
    let shown = this.event(&id).await;
    assert_eq!(shown["received"], Value::Null);
    assert_eq!(told(&shown, "done"), "erased");
    assert!(told(&shown, "done_at").is_string());
    // The line of the journal says the rest.
    assert_eq!(shown["event"], "incoming.boutique/v1/commande.creee");
    assert_eq!(shown["incoming"]["method"], CREATED);
    assert_eq!(shown["incoming"]["sender"], "boutique");
    assert_eq!(received(this.claire(), "").await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_message_in_error_is_given_up_at_its_date(pool: PgPool) {
    let by = json!({ "expression": "$.numero", "shorten": false });
    let changes = json!({ "personal": { CLIENT: ["email"] }, "identifiers": { CREATED: by } });
    let (sales, own) = orders(&pool, changes).await;
    let recette = &sales.recette;
    // Its e-mail is not a text: the script says so with what it holds.
    let wrong = FULL.replace("\"claire@example.com\"", r#"["claire@example.com"]"#);
    let wrong = sales.shop.kept(&wrong).await;
    let next = sales.shop.kept(FULL).await;
    sales.work.run_pending().await.unwrap();
    let shown = event(recette, &next).await;
    assert_eq!(shown["waits_for"]["id"], wrong, "{shown}");
    let summary = async || get(recette, &format!("{BLOCKAGES}/summary")).await;
    assert_eq!(summary().await["expiring"], 0);
    assert_eq!(summary().await["expiring_at"], Value::Null);

    // The administrators are told before.
    age(&own, &wrong, 85).await;
    let shown = event(recette, &wrong).await;
    assert_eq!(told(&shown, "soon"), true);
    assert_eq!(summary().await["expiring"], 1);
    assert_eq!(&summary().await["expiring_at"], told(&shown, "due_at"));
    assert_eq!(
        received_ids(recette, "&expiring=true").await,
        [wrong.as_str()]
    );

    age(&own, &wrong, 5).await;
    sales.work.run_pending().await.unwrap();
    let shown = event(recette, &wrong).await;
    assert_eq!(shown["incoming"]["abandoned"], true);
    assert_eq!(told(&shown, "done"), "anonymised");
    assert!(!shown.to_string().contains("claire@example.com"), "{shown}");
    // What waited for it is done.
    let shown = event(recette, &next).await;
    assert_eq!(shown["incoming"]["processed"], true, "{shown}");
    assert_eq!(sales.orders().await.len(), 1);
    assert_eq!(summary().await["expiring"], 0);

    // Nobody asks for it again, and the screen says why.
    let queue = get(recette, &format!("{BLOCKAGES}/{wrong}")).await;
    let mut messages = queue["messages"].as_array().unwrap().iter();
    let one = messages.find(|one| one["id"] == wrong).unwrap();
    assert_eq!(one["state"], "abandoned");
    assert_eq!(one["actions"][0]["key"], "replay");
    assert_eq!(one["actions"][0]["off"]["reason"], "message_anonymised");
    let path = format!("{BLOCKAGES}/replay");
    let answer = recette.send("POST", &path, json!({ "ids": [wrong] })).await;
    assert_eq!(why(&answer), refusal(409, "-", "message_anonymised"));
}

/// Whatever stops the CRM, each message is done once.
#[sqlx::test(migrations = false)]
async fn it_goes_on_after_a_stop_and_slows_nobody(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: ["email"] } })).await;
    let mut all = Vec::new();
    for _ in 0..120 {
        all.push(this.shop.kept(FULL).await);
    }
    let later = this.shop.kept(FULL).await;
    for (index, id) in all.iter().enumerate() {
        age(&this.own, id, 300 - i32::try_from(index).unwrap()).await;
    }
    let done = async || -> Vec<(Uuid, DateTime<Utc>)> {
        let done = "SELECT event_id, done_at FROM kernel.incoming_retention
                    WHERE done_at IS NOT NULL ORDER BY event_id";
        sqlx::query_as(done).fetch_all(&this.own).await.unwrap()
    };
    // The CRM stops in the middle: a message of the second part cannot be done.
    let stop = format!(
        "CREATE FUNCTION public.stop() RETURNS trigger LANGUAGE plpgsql AS
             $$ BEGIN RAISE EXCEPTION 'stopped'; END $$;
         CREATE TRIGGER stop BEFORE UPDATE ON kernel.incoming_retention
             FOR EACH ROW WHEN (new.done_at IS NOT NULL AND new.event_id = '{}')
             EXECUTE FUNCTION public.stop()",
        all[70]
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(stop))
        .execute(&this.own)
        .await
        .unwrap();
    drop(this.work.run_pending().await);
    let before = done().await;
    assert!(!before.is_empty() && before.len() < 120, "{}", before.len());
    // Whoever is not done is whole: nothing is half done.
    let whole: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM kernel.incoming WHERE content #>> '{client,email}' IS NOT NULL",
    )
    .fetch_one(&this.own)
    .await
    .unwrap();
    assert_eq!(usize::try_from(whole).unwrap() + before.len(), 121);

    sqlx::raw_sql("DROP TRIGGER stop ON kernel.incoming_retention")
        .execute(&this.own)
        .await
        .unwrap();
    // Someone looks at one of them, and others work meanwhile.
    let mut held = this.own.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM kernel.incoming_retention WHERE event_id = $1::uuid FOR UPDATE")
        .bind(&all[119])
        .execute(&mut *held)
        .await
        .unwrap();
    let start = Instant::now();
    tokio::join!(this.run(), async {
        for index in 0..5 {
            let name = format!("Client {index}");
            this.claire().create(&name, None).await;
            this.shop.kept(PLAIN).await;
        }
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    });
    assert_eq!(done().await.len(), 119);
    held.rollback().await.unwrap();
    this.run().await;
    let after = done().await;
    // Nothing twice, and nothing forgotten.
    assert_eq!(after.len(), 120);
    assert!(before.iter().all(|one| after.contains(one)));
    assert_eq!(told(&this.event(&later).await, "done"), &Value::Null);
}

#[sqlx::test(migrations = false)]
async fn a_company_never_touches_another(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: ["email"] } })).await;
    // A copy has its own messages and its own settings: another company for the CRM.
    let copy = this.norelia.copy(this.norelia.input("Recette")).await;
    let recette = this.norelia.within(&copy);
    give(&recette, &this.made, SECRET).await;
    let there = Shop::of(&recette, &this.made, SECRET).await;
    let (ours, theirs) = (this.shop.kept(FULL).await, there.kept(FULL).await);
    let other = inside(&pool, "Recette").await;
    age(&this.own, &ours, 50).await;
    age(&other, &theirs, 50).await;
    open(&recette).await;
    let input = with(&this.made, json!({ "retention": keeping(30, "erase") }));
    recette.ok("PUT", &at(&this.made, ""), input).await;
    ended_batch(&recette).await;
    this.run().await;
    let shown = event(&recette, &theirs).await;
    assert_eq!(told(&shown, "done"), "erased");
    let shown = this.event(&ours).await;
    assert_eq!(told(&shown, "done"), &Value::Null);
    assert_eq!(told(&shown, "action"), "anonymise");
    assert_eq!(shown["received"]["client"]["email"], "claire@example.com");
}

#[sqlx::test(migrations = false)]
async fn a_change_recalculates_what_was_received(pool: PgPool) {
    let this = Alone::ready(&pool, json!({})).await;
    let full = this.shop.kept(FULL).await;
    let old = this.shop.kept(FULL).await;
    let plain = this.shop.kept(PLAIN).await;
    age(&this.own, &old, 50).await;
    assert_eq!(this.event(&full).await["personal"], Value::Null);

    // A property that was forgotten: two messages have this model, and count from the day
    // when they came.
    this.change(json!({ "personal": { CLIENT: ["email"] } }), (2, 0))
        .await;
    let shown = this.event(&old).await;
    assert_eq!(shown["personal"]["marked"], json!(["client.email"]));
    let left = date(told(&shown, "due_at")) - Utc::now();
    assert!((39..=40).contains(&left.num_days()), "{left}");
    assert_eq!(this.event(&plain).await["personal"], Value::Null);

    // Longer: nothing at once. Nothing else asks for anything.
    this.change(json!({ "retention": keeping(200, "anonymise") }), (2, 0))
        .await;
    let left = date(told(&this.event(&old).await, "due_at")) - Utc::now();
    assert!((149..=150).contains(&left.num_days()), "{left}");
    assert_eq!(this.ask(json!({ "name": "La boutique" })).await.0, 200);
    // Shorter: one is late already.
    this.change(json!({ "retention": keeping(30, "anonymise") }), (2, 1))
        .await;
    let shown = this.event(&old).await;
    assert_eq!(told(&shown, "done"), "anonymised");
    assert_eq!(shown["received"]["client"]["nom"], "Claire");
    let left = date(told(&this.event(&full).await, "due_at")) - Utc::now();
    assert!((29..=30).contains(&left.num_days()), "{left}");

    // One mark more: what was anonymised loses it too.
    let both = json!({ "personal": { CLIENT: ["email", "nom"] } });
    this.change(both, (2, 1)).await;
    let shown = this.event(&old).await;
    assert_eq!(
        shown["received"]["client"],
        json!({ "email": null, "nom": null })
    );
    assert_eq!(
        shown["personal"]["marked"],
        json!(["client.email", "client.nom"])
    );
    let shown = this.event(&full).await;
    assert_eq!(shown["received"]["client"]["nom"], "Claire");

    // No mark any more: those that are whole lose their date, and nothing comes back.
    this.change(json!({ "personal": {} }), (1, 0)).await;
    assert_eq!(
        this.event(&full).await["incoming"]["retention"],
        Value::Null
    );
    let shown = this.event(&old).await;
    assert_eq!(told(&shown, "done"), "anonymised");
    assert_eq!(shown["received"]["client"]["email"], Value::Null);
    let all = json!({ "retention": keeping(300, "erase"), "personal": { CLIENT: [] } });
    this.change(all, (2, 1)).await;
    let shown = this.event(&old).await;
    assert_eq!(told(&shown, "done"), "anonymised");
    assert_eq!(shown["received"]["client"]["email"], Value::Null);
    assert_eq!(told(&this.event(&full).await, "action"), "erase");
}

#[sqlx::test(migrations = false)]
async fn what_goes_to_the_production_says_what_it_does_there(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: ["email"] } })).await;
    let claire = this.claire();
    let copy = this.norelia.copy(this.norelia.input("Recette")).await;
    let recette = this.norelia.within(&copy);
    let (young, old) = (this.shop.kept(FULL).await, this.shop.kept(FULL).await);
    age(&this.own, &old, 40).await;
    open(&recette).await;
    // Nothing is asked there: the messages are in the production.
    let input = with(&this.made, json!({ "retention": keeping(60, "anonymise") }));
    recette.ok("PUT", &at(&this.made, ""), input).await;
    let answer = recette.send("PUT", LIMIT, json!({ "max_days": 30 })).await;
    assert_eq!(why(&answer), refusal(409, "max_days", "retention_above"));
    assert_eq!(answer.1["error"]["messages"], Value::Null);
    let asked = json!({ "max_days": 30, "confirmed": true });
    recette.ok("PUT", LIMIT, asked).await;
    let closed = recette.ok("POST", CLOSE, json!({ "name": "Durées" })).await;
    let shown = get(claire, &update_of(&copy)).await;
    assert_eq!(shown["messages"], json!({ "count": 2, "at_once": 1 }));
    this.run().await;
    assert_eq!(told(&this.event(&old).await, "done"), &Value::Null);

    put(claire, &copy, closed["number"].as_i64().unwrap()).await;
    this.run().await;
    assert_eq!(get(claire, "/webhooks").await["retention"]["max_days"], 30);
    assert_eq!(told(&this.event(&old).await, "done"), "anonymised");
    let left = date(told(&this.event(&young).await, "due_at")) - Utc::now();
    assert!((29..=30).contains(&left.num_days()), "{left}");
}

#[sqlx::test(migrations = false)]
async fn a_backup_gives_nothing_back_that_had_to_go(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: ["email"] } })).await;
    let claire = this.claire();
    let copy = this.norelia.copy(this.norelia.input("Recette")).await;
    let recette = this.norelia.within(&copy);
    let late = this.shop.kept(FULL).await;
    let other = this.shop.kept(FULL).await;
    age(&this.own, &other, 10).await;
    let due = told(&this.event(&other).await, "due_at").clone();
    // Its date passes between the backup and the day when this one is put back.
    sqlx::query(
        "UPDATE kernel.incoming_retention SET due_at = now() + interval '3 seconds'
         WHERE event_id = $1::uuid",
    )
    .bind(&late)
    .execute(&this.own)
    .await
    .unwrap();
    open(&recette).await;
    let input = with(&this.made, json!({ "name": "La boutique" }));
    recette.ok("PUT", &at(&this.made, ""), input).await;
    let closed = recette.ok("POST", CLOSE, json!({ "name": "Nom" })).await;
    put(claire, &copy, closed["number"].as_i64().unwrap()).await;
    let backups = get(claire, BACKUPS).await;
    this.own.close().await;
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;

    // Nothing else works meanwhile: it is done before anyone enters.
    go_back(claire, &backups[0]).await;
    let shown = this.event(&late).await;
    assert_eq!(told(&shown, "done"), "anonymised");
    assert_eq!(shown["received"]["client"]["email"], Value::Null);
    let shown = this.event(&other).await;
    assert_eq!(told(&shown, "due_at"), &due);
    assert_eq!(told(&shown, "done"), &Value::Null);
    assert_eq!(shown["received"]["client"]["email"], "claire@example.com");
}

/// The second version has one more property: each has its own marks.
#[sqlx::test(migrations = false)]
async fn a_mark_of_one_version_only_counts_for_its_messages(pool: PgPool) {
    let changes = json!({ "personal": { CLIENT: ["email"] } });
    let (sales, _) = orders(&pool, changes).await;
    let recette = &sales.recette;
    open(recette).await;
    let text = crate::webhooks::SHOP.replace(
        "nom: { type: string }",
        "nom: { type: string }\n        mobile: { type: string }",
    );
    let file = json!({ "name": "boutique-2.yaml", "text": text });
    let file = recette.ok("POST", "/webhooks/contracts", file).await;
    let now = get(recette, &at(&sales.made, "")).await;
    let input = json!({ "source": { "from": "space", "contract_id": file["id"] },
                        "version": now["version"] });
    let made = recette
        .ok("POST", &at(&sales.made, "/versions"), input)
        .await;
    // It has the marks of the first one, and what is new is told.
    assert_eq!(made["personal"], json!({ CLIENT: ["email"] }));
    let fields = made["comparison"]["fields"].as_array().unwrap();
    let is_new = |one: &&Value| one["field"] == "client.mobile" && one["change"] == "added";
    assert!(fields.iter().any(|one| is_new(&one)), "{fields:?}");
    let where_said = json!({ "version_source": "field", "version_name": "version",
                             "unknown_version": "oldest" });
    let input = with(
        &made,
        json!({ "versioning": where_said, "contract_version": "v2" }),
    );
    recette.ok("PUT", &at(&sales.made, ""), input).await;
    ended_batch(recette).await;
    let first = FULL.replace("\"numero\"", r#""version": "v1", "numero""#);
    let first = sales.shop.kept(&first).await;
    let second = FULL.replace("\"numero\"", r#""version": "v2", "numero""#);
    let second = sales.shop.kept(&second).await;
    for id in [&first, &second] {
        let shown = event(recette, id).await;
        assert_eq!(shown["personal"]["marked"], json!(["client.email"]));
    }

    open(recette).await;
    let now = get(recette, &at(&sales.made, "?version=v2")).await;
    let marks = json!({ "personal": { CLIENT: ["email", "nom"] }, "contract_version": "v2" });
    recette
        .ok("PUT", &at(&sales.made, ""), with(&now, marks))
        .await;
    // Nothing is judged again with settings that are not finished.
    sales.work.run_pending().await.unwrap();
    let marked = async |id: &str| event(recette, id).await["personal"]["marked"].clone();
    assert_eq!(marked(&second).await, json!(["client.email"]));
    ended_batch(recette).await;
    sales.work.run_pending().await.unwrap();
    assert_eq!(marked(&second).await, json!(["client.email", "client.nom"]));
    assert_eq!(marked(&first).await, json!(["client.email"]));
}

/// The messages that came before there were dates, and those of a service that is gone.
#[sqlx::test(migrations = false)]
async fn messages_that_nobody_judged_get_a_date(pool: PgPool) {
    let this = Alone::ready(&pool, json!({ "personal": { CLIENT: ["email"] } })).await;
    let full = this.shop.kept(FULL).await;
    let plain = this.shop.kept(PLAIN).await;
    let forget = async || {
        sqlx::raw_sql(
            "DELETE FROM kernel.incoming_retention;
             UPDATE kernel.incoming SET retention_rule = ''",
        )
        .execute(&this.own)
        .await
        .unwrap();
    };
    forget().await;
    this.run().await;
    assert_eq!(
        this.event(&full).await["personal"]["marked"],
        json!(["client.email"])
    );
    assert_eq!(this.event(&plain).await["personal"], Value::Null);

    forget().await;
    let gone = format!("{SERVICES}/{}", this.made["id"].as_str().unwrap());
    this.claire().ok("DELETE", &gone, Value::Null).await;
    this.run().await;
    for id in [&full, &plain] {
        assert_eq!(this.event(id).await["personal"]["whole"], true);
    }
    age(&this.own, &full, 90).await;
    this.run().await;
    let held = this.event(&full).await["received"].clone();
    assert!(
        held["_sender"].is_string() && held.get("numero").is_none(),
        "{held}"
    );
}
