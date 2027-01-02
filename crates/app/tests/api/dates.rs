//! Events that leave at a date of the records. Nothing waits here: what is due later is
//! brought to now, straight in the agenda.

use std::time::Duration;

use axum::http::StatusCode;
use chrono::{DateTime, Days, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;
use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{hold, open};
use crate::common::{Client, db, inside};
use crate::copies::{Company, count};
use crate::modules::{MODULES, change, files, module, refusal, why};
use crate::objects::{DEAL, DEALS, close, field, id, ready as with_deals, schema_of};
use crate::updates::update_of;

const EVENTS: &str = "/schemas/events";
const RULES: &str = "/agenda/rules";
const TO_RENEW: &str = "/agenda/events/sales.to_renew/rules";
const TIMEZONE: &str = "/tenant/timezone";
const CURRENCIES: &str = "/tenant/currencies";

struct Place {
    db: Db,
    norelia: Company,
    copy: Value,
    /// The copy being changed: « Ventes » has opportunities that end, and an event for it.
    recette: Client,
    /// Fields of the opportunities.
    fields: String,
    event: Value,
}

async fn ready(pool: &PgPool) -> Place {
    let db = db(pool).await;
    let (norelia, copy, recette) = with_deals(&db).await;
    let sales = format!("{MODULES}/sales");
    recette.ok("PUT", &sales, change("Ventes", &["base"])).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    for (key, name) in [("account", "Compte"), ("reseller", "Revendeur")] {
        let mut link = field(key, name, "link");
        link["target"] = json!("accounts");
        recette.ok("POST", &fields, link).await;
    }
    let ends_on = field("ends_on", "Date de fin", "date");
    let amount = field("amount", "Montant", "number");
    for one in [ends_on, amount] {
        recette.ok("POST", &fields, one).await;
    }
    let event = json!({ "module": "sales", "key": "to_renew",
                        "labels": { "fr": "Contrat à renouveler" } });
    let event = recette.ok("POST", EVENTS, event).await;
    let of_event = format!("/schemas/{}/fields", event["schema_id"].as_str().unwrap());
    for one in [
        field("amount", "Montant", "number"),
        field("customer", "Client", "text"),
    ] {
        recette.ok("POST", &of_event, one).await;
    }
    Place {
        db,
        norelia,
        copy,
        recette,
        fields,
        event,
    }
}

/// « 30 days before the end, at 08:00 ».
fn rule() -> Value {
    json!({
        "object": DEAL, "field": "extended.ends_on",
        "amount": 30, "unit": "day", "side": "before", "at": "08:00",
        "timezone": null, "guard": null, "when_past": "nothing",
        "values": { "amount": { "mode": "copy", "source": "record.extended.amount" } },
    })
}

fn with(mut rule: Value, changes: Value) -> Value {
    let changes = changes.as_object().unwrap().clone();
    rule.as_object_mut().unwrap().extend(changes);
    rule
}

fn day(days: i64) -> NaiveDate {
    let today = Utc::now().date_naive();
    match u64::try_from(days) {
        Ok(days) => today + Days::new(days),
        Err(_) => today - Days::new(days.unsigned_abs()),
    }
}

/// When the clocks of this place show this time.
fn at(zone: &str, day: NaiveDate, time: &str) -> DateTime<Utc> {
    let zone: Tz = zone.parse().unwrap();
    let local: NaiveDateTime = format!("{day}T{time}:00").parse().unwrap();
    local.and_local_timezone(zone).unwrap().to_utc()
}

/// Whoever has a day, or nothing.
fn deal(name: &str, ends_on: Option<NaiveDate>, more: Value) -> Value {
    let mut extended = json!({ "amount": 1200, "ends_on": ends_on });
    if ends_on.is_none() {
        extended.as_object_mut().unwrap().remove("ends_on");
    }
    json!({ "name": name, "assigned_user_id": null, "extended": with(extended, more) })
}

impl Place {
    async fn settle(&self) {
        let registry = crm_app::registry().unwrap();
        let dispatcher = registry.dispatcher(self.db.clone());
        dispatcher.run_pending().await.unwrap();
    }

    async fn inside(&self, pool: &PgPool) -> PgPool {
        inside(pool, "Recette").await
    }

    /// Changes the settings, then goes back to the records.
    async fn set(&self, method: &str, path: &str, body: Value) -> Value {
        open(&self.recette).await;
        let answer = self.recette.ok(method, path, body).await;
        close(&self.recette).await;
        answer
    }

    async fn add(&self, name: &str, ends_on: Option<NaiveDate>, more: Value) -> String {
        let made = self.recette.ok("POST", DEALS, deal(name, ends_on, more));
        id(&made.await).to_owned()
    }

    async fn change(&self, id: &str, name: &str, ends_on: Option<NaiveDate>, more: Value) {
        let path = format!("{DEALS}/{id}");
        let version = self.recette.ok("GET", &path, Value::Null).await["version"].clone();
        let body = json!({ "version": version, "record": deal(name, ends_on, more) });
        self.recette.ok("PUT", &path, body).await;
        self.settle().await;
    }

    /// An account whose main address is there.
    async fn account(&self, name: &str, address: Option<(&str, &str)>) -> (String, String) {
        let account = self.recette.create(name, None).await;
        let addresses = format!("/accounts/{account}/addresses");
        let Some((country, code)) = address else {
            return (account, addresses);
        };
        let added = self.recette.ok("POST", &addresses, there(country, code));
        let one = format!("{addresses}/{}", id(&added.await));
        (account, one)
    }

    async fn departures(&self, rule: &Value) -> Value {
        let path = format!("{RULES}/{}/departures", id(rule));
        self.recette.ok("GET", &path, Value::Null).await
    }

    /// Names, with what becomes of them.
    async fn shown(&self, rule: &Value) -> Vec<(String, String)> {
        let shown = self.departures(rule).await;
        let items = shown["items"].as_array().unwrap().iter();
        let text = |item: &Value, key: &str| item[key].as_str().unwrap().to_owned();
        items
            .map(|item| (text(item, "name"), text(item, "state")))
            .collect()
    }

    /// Those that left, from the first, with the record and the values.
    async fn sent(&self) -> Vec<Value> {
        let path = "/events?limit=100";
        let all = self.recette.ok("GET", path, Value::Null).await;
        let all = all.as_array().unwrap().iter().rev();
        all.filter(|one| one["event"] == "event.sales.to_renew")
            .cloned()
            .collect()
    }
}

fn there(country: &str, code: &str) -> Value {
    json!({ "kind": "billing", "line1": "1 rue X", "city": "Ville", "country": country,
            "postal_code": code, "is_primary": true })
}

/// What waits, from the first due.
async fn agenda(inside: &PgPool) -> Vec<(String, DateTime<Utc>)> {
    sqlx::query_as(
        "SELECT object_id::text, due_at FROM kernel.reminders
         WHERE rule_id IS NOT NULL ORDER BY due_at, object_id",
    )
    .fetch_all(inside)
    .await
    .unwrap()
}

/// All that waits is due.
async fn hurry(inside: &PgPool) {
    sqlx::query("UPDATE kernel.reminders SET due_at = now() WHERE rule_id IS NOT NULL")
        .execute(inside)
        .await
        .unwrap();
}

fn names(shown: &[(String, String)]) -> Vec<(&str, &str)> {
    shown.iter().map(|(a, b)| (&**a, &**b)).collect()
}

#[sqlx::test(migrations = false)]
async fn a_departure_follows_the_date_of_its_record(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let made = recette.ok("POST", TO_RENEW, rule()).await;
    assert_eq!(made["labels"]["fr"], "Date de fin");
    assert_eq!(made["one"]["fr"], "Opportunité");
    close(recette).await;
    let inside = place.inside(&pool).await;
    let expected = |days: i64| at("Europe/Paris", day(days - 30), "08:00");

    let usine = place.add("Usine", Some(day(90)), json!({})).await;
    let atelier = place.add("Atelier", None, json!({})).await;
    place.settle().await;
    assert_eq!(agenda(&inside).await, [(usine.clone(), expected(90))]);

    // The same date again changes nothing, another one moves it.
    place
        .change(&usine, "Usine 2", Some(day(90)), json!({}))
        .await;
    assert_eq!(agenda(&inside).await, [(usine.clone(), expected(90))]);
    place
        .change(&usine, "Usine", Some(day(120)), json!({}))
        .await;
    assert_eq!(agenda(&inside).await, [(usine.clone(), expected(120))]);
    let shown = place.departures(&made).await;
    let one = &shown["items"][0];
    assert_eq!((&one["id"], &one["name"]), (&json!(usine), &json!("Usine")));
    assert_eq!(one["day"], json!(day(120)));
    assert_eq!(one["leaves"], format!("{}T08:00:00", day(90)));
    assert_eq!(one["timezone"], "Europe/Paris");
    assert!(one["moved_at"].is_string(), "{shown}");
    assert_eq!(shown["filling"], false);

    // Emptied, then back.
    place.change(&usine, "Usine", None, json!({})).await;
    assert_eq!(agenda(&inside).await, []);
    assert_eq!(place.shown(&made).await, []);
    place
        .change(&usine, "Usine", Some(day(90)), json!({}))
        .await;
    assert_eq!(agenda(&inside).await, [(usine.clone(), expected(90))]);

    // Archived, then back.
    let one = format!("{DEALS}/{usine}");
    recette
        .ok("POST", &format!("{one}/archive"), Value::Null)
        .await;
    place.settle().await;
    assert_eq!(agenda(&inside).await, []);
    recette
        .ok("POST", &format!("{one}/restore"), Value::Null)
        .await;
    place.settle().await;
    assert_eq!(agenda(&inside).await, [(usine.clone(), expected(90))]);

    // It leaves with what the record has then, once.
    let changed = json!({ "amount": 1500 });
    place.change(&usine, "Usine", Some(day(90)), changed).await;
    hurry(&inside).await;
    place.settle().await;
    place.settle().await;
    let sent = place.sent().await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["object_id"], json!(usine));
    let journal = format!("/events/{}", id(&sent[0]));
    let journal = recette.ok("GET", &journal, Value::Null).await;
    assert!(journal.to_string().contains("1500"), "{journal}");
    assert_eq!(agenda(&inside).await, []);
    assert_eq!(place.shown(&made).await, []);
    // The same date does not have it leave again, a new one does.
    place
        .change(&usine, "Usine 3", Some(day(90)), json!({}))
        .await;
    assert_eq!(agenda(&inside).await, []);
    place
        .change(&usine, "Usine 3", Some(day(91)), json!({}))
        .await;
    assert_eq!(agenda(&inside).await, [(usine, expected(91))]);
    drop(atelier);
}

#[sqlx::test(migrations = false)]
async fn a_rule_finds_the_records_that_were_there(pool: PgPool) {
    let place = ready(&pool).await;
    close(&place.recette).await;
    let inside = place.inside(&pool).await;
    for (name, days) in [("A", Some(90)), ("B", Some(10)), ("C", None)] {
        place.add(name, days.map(day), json!({})).await;
    }
    // More than what is looked at in one go. Nobody tells about them.
    let mut tx = inside.begin().await.unwrap();
    sqlx::raw_sql("ALTER TABLE m_sales.deal DISABLE TRIGGER USER")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO m_sales.deal (id, name, \"x_ends_on\")
         SELECT gen_random_uuid(), 'D' || n, $1 FROM generate_series(1, 450) n",
    )
    .bind(day(60))
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::raw_sql("ALTER TABLE m_sales.deal ENABLE TRIGGER USER")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    place.settle().await;

    // The answer does not wait for them: they are looked at afterwards.
    let eager = with(rule(), json!({ "when_past": "send" }));
    let made = place.set("POST", TO_RENEW, eager).await;
    assert_eq!(agenda(&inside).await, []);
    assert_eq!(place.departures(&made).await["filling"], true);
    // Stopped halfway, it goes on where it was, and doubles nothing.
    let registry = crm_app::registry().unwrap();
    let (one, other) = (
        registry.dispatcher(place.db.clone()),
        registry.dispatcher(place.db.clone()),
    );
    let _ = tokio::time::timeout(std::time::Duration::from_millis(30), one.run_pending()).await;
    let (first, second) = tokio::join!(other.run_pending(), one.run_pending());
    first.unwrap();
    second.unwrap();
    place.settle().await;
    assert_eq!(agenda(&inside).await.len(), 451);
    let shown = place.departures(&made).await;
    assert_eq!(shown["filling"], false);
    assert_eq!(shown["items"].as_array().unwrap().len(), 25);
    assert_eq!(shown["more"], true);
    let path = format!("{RULES}/{}/departures?offset=450", id(&made));
    let last = place.recette.ok("GET", &path, Value::Null).await;
    assert_eq!(last["more"], false);
    let last = &last["items"];
    assert_eq!(
        (&last[0]["name"], &last[0]["state"]),
        (&json!("A"), &json!("planned"))
    );
    // « At once » is for a date being typed: nothing is sent about the past.
    assert_eq!(
        (&last[1]["name"], &last[1]["state"]),
        (&json!("B"), &json!("past"))
    );
    assert_eq!(last[1]["typed"], false);
    assert_eq!(place.sent().await.len(), 0);

    // Its departures follow a rule that changes, then go away with it.
    let changed = json!({ "version": made["version"],
                          "rule": with(rule(), json!({ "amount": 1, "unit": "week" })) });
    let path = format!("{RULES}/{}", id(&made));
    let saved = place.set("PUT", &path, changed.clone()).await;
    assert_eq!(saved["version"], 2);
    place.settle().await;
    let all = agenda(&inside).await;
    assert_eq!(all.len(), 452);
    assert_eq!(all[0].1, at("Europe/Paris", day(3), "08:00"));
    assert_eq!(all[451].1, at("Europe/Paris", day(83), "08:00"));
    open(&place.recette).await;
    let answer = place.recette.send("PUT", &path, changed).await;
    assert_eq!(why(&answer), refusal(409, "-", "date_rule_changed"));
    place.recette.ok("DELETE", &path, Value::Null).await;
    close(&place.recette).await;
    assert_eq!(agenda(&inside).await, []);
    assert_eq!(count(&inside, "agenda.departures").await, 0);
    place.settle().await;
    assert_eq!(agenda(&inside).await, []);
}

#[sqlx::test(migrations = false)]
async fn a_rule_is_removed_while_it_looks_at_the_records(pool: PgPool) {
    let place = ready(&pool).await;
    close(&place.recette).await;
    place.add("A", Some(day(90)), json!({})).await;
    place.settle().await;
    open(&place.recette).await;
    let made = place.recette.ok("POST", TO_RENEW, rule()).await;
    let path = format!("{RULES}/{}", id(&made));
    place.settle().await;
    // It looks at them again.
    let sooner =
        json!({ "version": made["version"], "rule": with(rule(), json!({ "amount": 7 })) });
    place.recette.ok("PUT", &path, sooner).await;
    let inside = place.inside(&pool).await;
    // Both go as far as they can, then on.
    let mut held = inside.begin().await.unwrap();
    sqlx::raw_sql("LOCK TABLE agenda.departures IN SHARE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let waiting = async |count: i64| {
        let asked = "SELECT count(*) FROM pg_stat_activity
                     WHERE datname = current_database() AND wait_event_type = 'Lock'";
        while sqlx::query_scalar::<_, i64>(asked)
            .fetch_one(&inside)
            .await
            .unwrap()
            < count
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let steps = async {
        waiting(1).await;
        let remove = place.recette.ok("DELETE", &path, Value::Null);
        let release = async {
            waiting(2).await;
            // The removal waits for the rule itself: with the rule in hand, it would wait for
            // the other one, that waits for the rule.
            let halfway: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks WHERE NOT granted AND locktype = 'relation'
                     AND database = (SELECT oid FROM pg_database WHERE datname = current_database())",
            )
            .fetch_one(&inside)
            .await
            .unwrap();
            assert_eq!(halfway, 1);
            held.rollback().await.unwrap();
        };
        tokio::join!(remove, release);
    };
    let all = async { tokio::join!(place.settle(), steps) };
    tokio::time::timeout(Duration::from_secs(60), all)
        .await
        .unwrap();
    assert_eq!(agenda(&inside).await, []);
    assert_eq!(count(&inside, "agenda.departures").await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_date_already_past_leaves_only_if_asked(pool: PgPool) {
    let place = ready(&pool).await;
    let asleep = place.recette.ok("POST", TO_RENEW, rule()).await;
    close(&place.recette).await;
    let inside = place.inside(&pool).await;
    let usine = place.add("Usine", Some(day(10)), json!({})).await;
    place.settle().await;
    assert_eq!(agenda(&inside).await, []);
    let shown = place.departures(&asleep).await;
    let one = &shown["items"][0];
    assert_eq!(
        (&one["state"], &one["typed"]),
        (&json!("past"), &json!(true))
    );
    assert_eq!(one["leaves"], format!("{}T08:00:00", day(-20)));
    assert_eq!(place.sent().await.len(), 0);

    let eager = with(rule(), json!({ "when_past": "send" }));
    let path = format!("{RULES}/{}", id(&asleep));
    let body = json!({ "version": 1, "rule": eager });
    place.set("PUT", &path, body).await;
    place.settle().await;
    assert_eq!(place.sent().await.len(), 0);
    place
        .change(&usine, "Usine", Some(day(11)), json!({}))
        .await;
    assert_eq!(place.sent().await.len(), 1);
    // Exactly once, whatever happens to the record next.
    place
        .change(&usine, "Usine 2", Some(day(11)), json!({}))
        .await;
    for action in ["archive", "restore"] {
        let path = format!("{DEALS}/{usine}/{action}");
        place.recette.ok("POST", &path, Value::Null).await;
        place.settle().await;
    }
    assert_eq!(place.sent().await.len(), 1);
    assert_eq!(agenda(&inside).await, []);
}

#[sqlx::test(migrations = false)]
async fn it_leaves_at_the_time_of_the_place(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let by_account = |link: &str| {
        let there = json!({ "object": "account", "link": link });
        with(rule(), json!({ "amount": 0, "timezone": there }))
    };
    // Which link it is has to be said.
    for (wrong, status) in [
        (json!({ "object": "account", "link": null }), 422),
        (
            json!({ "object": "account", "link": "extended.amount" }),
            422,
        ),
        (
            json!({ "object": "contact", "link": "extended.account" }),
            422,
        ),
    ] {
        let wrong = with(rule(), json!({ "timezone": wrong }));
        let answer = recette.send("POST", TO_RENEW, wrong).await;
        assert_eq!(
            why(&answer),
            refusal(status, "timezone", "no_address_there")
        );
    }
    let offered = recette
        .ok("GET", "/agenda/events/sales.to_renew/objects", Value::Null)
        .await;
    let offered = offered.as_array().unwrap();
    let ours = offered.iter().find(|one| one["object"] == DEAL).unwrap();
    let links: Vec<_> = ours["places"].as_array().unwrap().iter().collect();
    let links: Vec<_> = links.iter().map(|one| &one["link"]).collect();
    assert_eq!(links, ["extended.account", "extended.reseller"]);
    let account = offered.iter().find(|one| one["object"] == "account");
    assert_eq!(account.unwrap()["places"][0]["link"], Value::Null);

    let made = recette
        .ok("POST", TO_RENEW, by_account("extended.account"))
        .await;
    close(recette).await;
    let inside = place.inside(&pool).await;
    let (reunion, address) = place.account("Réunion", Some(("FR", "97400"))).await;
    let (tahiti, _) = place.account("Tahiti", Some(("PF", "98713"))).await;
    let (nowhere, _) = place.account("Sans adresse", None).await;
    let (berlin, _) = place.account("Berlin", Some(("DE", "10115"))).await;
    let customer = |id: &str| json!({ "account": id, "reseller": tahiti });
    let date = "2030-01-15".parse().unwrap();
    for (name, account) in [("1", &reunion), ("2", &nowhere), ("3", &berlin)] {
        place.add(name, Some(date), customer(account)).await;
    }
    place
        .add("4", Some(date), json!({ "account": tahiti }))
        .await;
    place.settle().await;
    let dues = async || {
        let all = agenda(&inside).await.into_iter();
        all.map(|(_, due)| due).collect::<Vec<_>>()
    };
    let (at_reunion, at_paris, at_tahiti) = (
        at("Indian/Reunion", date, "08:00"),
        at("Europe/Paris", date, "08:00"),
        at("Pacific/Tahiti", date, "08:00"),
    );
    assert_eq!(at_reunion.to_rfc3339(), "2030-01-15T04:00:00+00:00");
    assert_eq!(dues().await, [at_reunion, at_paris, at_paris, at_tahiti]);
    let shown = place.departures(&made).await;
    assert_eq!(shown["items"][0]["leaves"], "2030-01-15T08:00:00");
    assert_eq!(shown["items"][0]["timezone"], "Indian/Reunion");

    // The account moves to Lyon: only its own departures do.
    recette.ok("PUT", &address, there("FR", "69001")).await;
    place.settle().await;
    assert_eq!(dues().await, [at_paris, at_paris, at_paris, at_tahiti]);
    // It has no main address any more, then one again.
    recette.ok("PUT", &address, there("FR", "97400")).await;
    place.settle().await;
    assert_eq!(dues().await[0], at_reunion);
    recette.ok("DELETE", &address, Value::Null).await;
    place.settle().await;
    assert_eq!(dues().await[0], at_paris);

    // The company is elsewhere: those that have no other place follow.
    let elsewhere = json!({ "timezone": "America/Guadeloupe" });
    place.set("PUT", TIMEZONE, elsewhere).await;
    place.settle().await;
    let at_home = at("America/Guadeloupe", date, "08:00");
    assert_eq!(dues().await, [at_home, at_home, at_home, at_tahiti]);

    // Another link, then the company itself.
    let path = format!("{RULES}/{}", id(&made));
    let changed = json!({ "version": 1, "rule": by_account("extended.reseller") });
    place.set("PUT", &path, changed).await;
    place.settle().await;
    assert_eq!(dues().await, [at_home, at_tahiti, at_tahiti, at_tahiti]);
    let changed = json!({ "version": 2, "rule": with(rule(), json!({ "amount": 0 })) });
    place.set("PUT", &path, changed).await;
    place.settle().await;
    assert_eq!(dues().await, [at_home; 4]);
}

#[sqlx::test(migrations = false)]
async fn it_leaves_at_the_time_that_the_clocks_show(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let on_the_day = with(rule(), json!({ "amount": 0 }));
    recette.ok("POST", TO_RENEW, on_the_day.clone()).await;
    let at_night = with(on_the_day, json!({ "at": "02:30" }));
    recette.ok("POST", TO_RENEW, at_night).await;
    close(recette).await;
    let inside = place.inside(&pool).await;
    // The last Sundays of March and of October 2030.
    for day in ["2030-03-31", "2030-10-27"] {
        place.add(day, Some(day.parse().unwrap()), json!({})).await;
    }
    place.settle().await;
    let dues: Vec<_> = agenda(&inside).await;
    let dues: Vec<_> = dues.iter().map(|(_, due)| due.to_rfc3339()).collect();
    assert_eq!(
        dues,
        [
            // 2:30 does not exist: at 3:00. 8:00 is one hour closer.
            "2030-03-31T01:00:00+00:00",
            "2030-03-31T06:00:00+00:00",
            // 2:30 comes twice: the first one.
            "2030-10-27T00:30:00+00:00",
            "2030-10-27T07:00:00+00:00",
        ]
    );
    let rules = recette.ok("GET", RULES, Value::Null).await;
    let shown = place.departures(&rules[1]).await;
    assert_eq!(shown["items"][0]["leaves"], "2030-03-31T03:00:00");
}

#[sqlx::test(migrations = false)]
async fn a_condition_is_read_when_it_leaves(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let guard = json!({ "labels": { "fr": "Gros" }, "object": DEAL, "key": "big",
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "extended.amount", "is": "above", "value": 100 }] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let guarded = with(rule(), json!({ "guard": "big" }));
    let made = recette.ok("POST", TO_RENEW, guarded).await;
    // It cannot go away as long as it is used.
    let path = format!("/guards/{}", id(&guard));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(answer.0, StatusCode::CONFLICT);
    assert_eq!(answer.1["error"]["used_by"][0]["object"], "date_rule");
    close(recette).await;
    let inside = place.inside(&pool).await;
    let small = place
        .add("Petit", Some(day(90)), json!({ "amount": 500 }))
        .await;
    place
        .add("Gros", Some(day(90)), json!({ "amount": 500 }))
        .await;
    place.settle().await;
    assert_eq!(agenda(&inside).await.len(), 2);
    place
        .change(&small, "Petit", Some(day(90)), json!({ "amount": 5 }))
        .await;
    assert_eq!(agenda(&inside).await.len(), 2);
    hurry(&inside).await;
    place.settle().await;
    let sent = place.sent().await;
    assert_eq!(sent.len(), 1);
    assert_ne!(sent[0]["object_id"], json!(small));
    let shown = place.shown(&made).await;
    assert_eq!(names(&shown), [("Petit", "unmet")]);
    assert_eq!(agenda(&inside).await, []);
}

#[sqlx::test(migrations = false)]
async fn what_the_event_refuses_does_not_leave(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let of_event = format!(
        "/schemas/{}/fields",
        place.event["schema_id"].as_str().unwrap()
    );
    let mut owner = field("reference", "Référence", "number");
    owner["required"] = json!(true);
    recette.ok("POST", &of_event, owner).await;
    // What is required must come from somewhere.
    let answer = recette.send("POST", TO_RENEW, rule()).await;
    assert_eq!(why(&answer), refusal(422, "values.reference", "required"));
    let values = json!({ "reference": { "mode": "copy", "source": "record.extended.amount" } });
    let made = recette
        .ok("POST", TO_RENEW, with(rule(), json!({ "values": values })))
        .await;
    close(recette).await;
    let inside = place.inside(&pool).await;
    let empty = json!({ "name": "Vide", "assigned_user_id": null,
                        "extended": { "ends_on": day(90) } });
    recette.ok("POST", DEALS, empty).await;
    place.settle().await;
    hurry(&inside).await;
    place.settle().await;
    let shown = place.departures(&made).await;
    let one = &shown["items"][0];
    assert_eq!(one["state"], "refused", "{shown}");
    assert_eq!(one["reason"]["reason"], "required");
    assert_eq!(place.sent().await.len(), 0);
    assert_eq!(agenda(&inside).await, []);
}

/// What was due while the CRM was stopped leaves once, however many programs there are.
#[sqlx::test(migrations = false)]
async fn what_is_late_leaves_once_when_the_crm_is_back(pool: PgPool) {
    let place = ready(&pool).await;
    place.recette.ok("POST", TO_RENEW, rule()).await;
    close(&place.recette).await;
    let inside = place.inside(&pool).await;
    for n in 0..20 {
        place.add(&format!("D{n}"), Some(day(90)), json!({})).await;
    }
    place.settle().await;
    // Two days ago, when nobody was there.
    sqlx::query("UPDATE kernel.reminders SET due_at = now() - interval '2 days'")
        .execute(&inside)
        .await
        .unwrap();
    // One is stopped while it works, then two programs start.
    let start = || crm_app::registry().unwrap().dispatcher(place.db.clone());
    let stopped = start();
    let _ = tokio::time::timeout(std::time::Duration::from_millis(40), stopped.run_pending()).await;
    let (one, other) = (start(), start());
    let (first, second) = tokio::join!(one.run_pending(), other.run_pending());
    first.unwrap();
    second.unwrap();
    place.settle().await;
    let sent = place.sent().await;
    let mut records: Vec<_> = sent
        .iter()
        .map(|one| one["object_id"].to_string())
        .collect();
    assert_eq!(records.len(), 20);
    records.sort();
    records.dedup();
    assert_eq!(records.len(), 20);
    assert_eq!(agenda(&inside).await, []);
}

#[sqlx::test(migrations = false)]
async fn a_field_that_a_rule_uses_stays(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let made = recette.ok("POST", TO_RENEW, rule()).await;
    let detail = place.fields.trim_end_matches("/fields");
    let all = recette.ok("GET", detail, Value::Null).await;
    let all = all["fields"].as_array().unwrap().clone();
    let path = |key: &str| {
        let field = all.iter().find(|one| one["key"] == key).unwrap();
        format!("{}/{}", place.fields, id(field))
    };
    let of_event = place.event["schema_id"].as_str().unwrap();
    let event = recette
        .ok("GET", &format!("/schemas/{of_event}"), Value::Null)
        .await;
    let amount = id(&event["fields"][0]).to_owned();
    let used = |answer: &(StatusCode, Value)| {
        let by = &answer.1["error"]["used_by"][0];
        assert_eq!(answer.0, StatusCode::CONFLICT, "{}", answer.1);
        assert_eq!(
            (&by["object"], &by["id"]),
            (&json!("date_rule"), &made["id"])
        );
        assert_eq!(by["labels"]["fr"], "Date de fin");
    };
    for path in [
        path("ends_on"),
        path("amount"),
        format!("/schemas/{of_event}/fields/{amount}"),
        format!("{EVENTS}/{}", id(&place.event)),
    ] {
        used(&recette.send("DELETE", &path, Value::Null).await);
    }
    // The event tells what sends it.
    let events = recette.ok("GET", EVENTS, Value::Null).await;
    assert_eq!(events["own"][0]["sent_by"][0]["id"], made["id"]);
    let one = format!("{RULES}/{}", id(&made));
    recette.ok("DELETE", &one, Value::Null).await;
    recette.ok("DELETE", &path("ends_on"), Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn a_rule_only_uses_what_is_there(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let copy =
        |source: &str| json!({ "values": { "amount": { "mode": "copy", "source": source } } });
    let constant =
        |value: Value| json!({ "values": { "amount": { "mode": "constant", "value": value } } });
    for (changes, field, reason) in [
        (
            json!({ "object": "nowhere" }),
            "object",
            "unknown_record_type",
        ),
        (
            json!({ "field": "extended.nothing" }),
            "field",
            "unknown_date",
        ),
        (
            json!({ "field": "extended.amount" }),
            "field",
            "unknown_date",
        ),
        (json!({ "amount": 3651 }), "amount", "out_of_range"),
        (json!({ "at": "25:00" }), "at", "invalid_time"),
        (json!({ "guard": "nowhere" }), "guard", "unknown_guard"),
        (
            copy("record.fields.name"),
            "values.amount",
            "date_value_unsuited",
        ),
        (
            copy("record.extended.nothing"),
            "values.amount",
            "date_value_unsuited",
        ),
        (constant(json!("much")), "values.amount", "number_expected"),
        (
            json!({ "values": { "nothing": { "mode": "constant", "value": 1 } } }),
            "values.nothing",
            "unknown_event_field",
        ),
    ] {
        let answer = recette
            .send("POST", TO_RENEW, with(rule(), changes.clone()))
            .await;
        assert_eq!(why(&answer), refusal(422, field, reason), "{changes}");
    }
    let nowhere = "/agenda/events/nowhere/rules";
    assert_eq!(recette.status("POST", nowhere, rule()).await, 404);
    // Records of a module that this one does not need.
    let sales = module("claims", "Réclamations", &[]);
    recette.ok("POST", MODULES, sales).await;
    let event = json!({ "module": "claims", "key": "late", "labels": { "fr": "En retard" } });
    recette.ok("POST", EVENTS, event).await;
    let answer = recette
        .send(
            "POST",
            "/agenda/events/claims.late/rules",
            with(rule(), json!({ "values": {} })),
        )
        .await;
    assert_eq!(why(&answer), refusal(422, "object", "date_out_of_reach"));
    assert_eq!(answer.1["error"]["module"], "sales");
    // The module that is needed cannot be done without.
    let sales = format!("{MODULES}/sales");
    recette
        .ok(
            "POST",
            TO_RENEW,
            with(
                rule(),
                json!({ "values": {
        "customer": { "mode": "copy", "source": "record.extended.account.fields.name" },
        "amount": { "mode": "constant", "value": 12 } } }),
            ),
        )
        .await;
    let answer = recette.send("PUT", &sales, change("Ventes", &[])).await;
    assert_eq!(answer.0, StatusCode::CONFLICT);
}

/// Whoever does not see a record does not learn that it exists.
#[sqlx::test(migrations = false)]
async fn departures_hide_what_the_person_does_not_see(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let made = recette.ok("POST", TO_RENEW, rule()).await;
    let role = json!({ "name": "Les siennes", "permissions": ["m_sales:deal.read"],
                       "scopes": { "m_sales:deal.read": "own" } });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(recette, "lea", &role["id"]).await;
    let role = json!({ "name": "Comptes", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(recette, "ines", &role["id"]).await;
    close(recette).await;
    let path = format!("{RULES}/{}/departures", id(&made));
    let nothing = json!({ "visible": true, "filling": true, "items": [], "more": false });
    assert_eq!(recette.ok("GET", &path, Value::Null).await, nothing);

    let members = recette.ok("GET", "/users", Value::Null).await;
    let mut members = members.as_array().unwrap().iter();
    let hers = members.find(|member| member["name"] == "lea").unwrap()["id"].clone();
    let mut own = deal("La sienne", Some(day(90)), json!({}));
    own["assigned_user_id"] = hers;
    recette.ok("POST", DEALS, own).await;
    place.add("Secret", Some(day(80)), json!({})).await;
    place.settle().await;
    assert_eq!(place.shown(&made).await.len(), 2);
    let shown = lea.ok("GET", &path, Value::Null).await;
    assert_eq!(shown["items"].as_array().unwrap().len(), 1);
    assert_eq!(shown["items"][0]["name"], "La sienne");
    assert!(!shown.to_string().contains("Secret"));
    let hidden = json!({ "visible": false, "filling": false, "items": [], "more": false });
    assert_eq!(ines.ok("GET", &path, Value::Null).await, hidden);

    // Everyone reads the rule, nobody without the right changes it.
    let all = ines.ok("GET", RULES, Value::Null).await;
    assert_eq!(all[0]["id"], made["id"]);
    open(recette).await;
    let one = format!("{RULES}/{}", id(&made));
    let update = json!({ "version": 1, "rule": rule() });
    for (method, path, body) in [
        ("POST", TO_RENEW, rule()),
        ("PUT", &one, update.clone()),
        ("DELETE", &one, Value::Null),
    ] {
        let answer = lea.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    close(recette).await;
    hold(&pool, "Recette").await;
    for (method, path, body) in [
        ("POST", TO_RENEW, rule()),
        ("PUT", &one, update),
        ("DELETE", &one, Value::Null),
    ] {
        let answer = recette.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }
}

/// The rules go to production with the module, and back. A copy sends nothing about the
/// dates that it finds, and a rule there only leads to an event of its own.
#[sqlx::test(migrations = false)]
async fn a_rule_follows_its_module(pool: PgPool) {
    let place = ready(&pool).await;
    let (recette, claire) = (&place.recette, &place.norelia.client);
    let base = place.copy["version"]["number"].as_i64().unwrap();
    let eager = with(rule(), json!({ "when_past": "send" }));
    let made = recette.ok("POST", TO_RENEW, eager).await;
    close(recette).await;
    let files = files(&pool, &place.norelia).await.to_string();
    assert!(files.contains("agenda.rules"), "{files}");
    let shown = claire.ok("GET", &update_of(&place.copy), Value::Null).await;
    assert!(shown.to_string().contains("Date de fin"), "{shown}");
    put(claire, &place.copy, base + 1).await;
    let rules = claire.ok("GET", RULES, Value::Null).await;
    assert_eq!(rules[0]["id"], made["id"]);
    // In production, it is only read.
    let path = format!("{RULES}/{}", id(&made));
    let answer = claire.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));

    let production = inside(&pool, "Norélia").await;
    for (name, days) in [("Passé", 10), ("À venir", 90)] {
        let made = deal(name, Some(day(days)), json!({}));
        claire.ok("POST", DEALS, made).await;
    }
    place.settle().await;
    assert_eq!(agenda(&production).await.len(), 1);
    let sent = async |client: &Client| {
        let all = client.ok("GET", "/events?limit=100", Value::Null).await;
        let all = all.as_array().unwrap().iter();
        all.filter(|one| one["event"] == "event.sales.to_renew")
            .count()
    };
    assert_eq!(sent(claire).await, 1);

    // The copy does not take what waits there with it: it works it out for its records.
    let copy = place.norelia.copy(place.norelia.input("Essai")).await;
    let essai = place.norelia.within(&copy);
    let copied = inside(&pool, "Essai").await;
    let records = count(&copied, "m_sales.deal").await;
    place.settle().await;
    assert_eq!(sent(&essai).await, 0);
    assert!(i64::try_from(agenda(&copied).await.len()).unwrap() <= records);
    assert_eq!(agenda(&production).await.len(), 1);

    // Back to before the rule: what waited goes with it.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    let backup = backups["backups"].as_array().or(backups.as_array());
    let backup = backup.unwrap().last().unwrap().clone();
    go_back(claire, &backup).await;
    assert_eq!(claire.ok("GET", RULES, Value::Null).await, json!([]));
    place.settle().await;
    let production = inside(&pool, "Norélia").await;
    assert_eq!(agenda(&production).await, []);
}

#[sqlx::test(migrations = false)]
async fn a_company_says_where_it_is(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let access = format!("/auth/access/{}", recette.tenant.as_ref().unwrap());
    let shown = recette.ok("GET", &access, Value::Null).await;
    assert_eq!(shown["timezone"], "Europe/Paris");
    for wrong in ["", "Paris", "+01:00", "Europe/Paris'"] {
        let answer = recette
            .send("PUT", TIMEZONE, json!({ "timezone": wrong }))
            .await;
        assert_eq!(why(&answer), refusal(422, "timezone", "unknown_timezone"));
    }
    let reunion = json!({ "timezone": "Indian/Reunion" });
    recette.ok("PUT", TIMEZONE, reunion.clone()).await;
    let shown = recette.ok("GET", &access, Value::Null).await;
    assert_eq!(shown["timezone"], "Indian/Reunion");
    let events = recette.ok("GET", "/events", Value::Null).await;
    assert_eq!(events[0]["event"], "settings.timezone_changed");
    let role = json!({ "name": "Rien", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(recette, "ines", &role["id"]).await;
    assert_eq!(ines.status("PUT", TIMEZONE, reunion.clone()).await, 403);
    // So do its currencies.
    let franc = json!({ "code": "CHF" });
    recette.ok("POST", CURRENCIES, franc).await;
    close(recette).await;
    hold(&pool, "Recette").await;
    let elsewhere = json!({ "timezone": "Europe/Paris" });
    for answer in [
        recette.send("PUT", TIMEZONE, elsewhere).await,
        recette
            .send("POST", CURRENCIES, json!({ "code": "USD" }))
            .await,
    ] {
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }
    let locked = recette.ok("GET", CURRENCIES, Value::Null).await;
    assert_eq!(locked["accept"]["off"]["reason"], "settings_locked");
    // It goes along with the other settings.
    let claire = &place.norelia.client;
    let base = place.copy["version"]["number"].as_i64().unwrap();
    put(claire, &place.copy, base + 1).await;
    let access = format!("/auth/access/{}", place.norelia.id);
    let shown = claire.ok("GET", &access, Value::Null).await;
    assert_eq!(shown["timezone"], "Indian/Reunion");
    let shown = claire.ok("GET", CURRENCIES, Value::Null).await;
    let codes = shown["currencies"].as_array().unwrap().iter();
    let codes: Vec<_> = codes.map(|one| &one["code"]).collect();
    assert_eq!(codes, ["EUR", "CHF"]);
}

/// What will leave by itself, with these filters.
async fn coming(client: &Client, query: &str) -> Value {
    let path = format!("/events/coming?{query}");
    client.ok("GET", &path, Value::Null).await
}

/// The records, from the one that leaves first.
fn titles(shown: &Value) -> Vec<&str> {
    let items = shown["items"].as_array().unwrap().iter();
    items.map(|one| one["title"].as_str().unwrap()).collect()
}

#[sqlx::test(migrations = false)]
async fn what_will_leave_is_shown_with_its_reasons(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    let guard = json!({ "labels": { "fr": "Gros" }, "object": DEAL, "key": "big",
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "extended.amount", "is": "above", "value": 100 }] } });
    recette.ok("POST", "/guards", guard).await;
    let local = json!({ "amount": 2, "unit": "week", "guard": "big",
                        "timezone": { "object": "account", "link": "extended.account" } });
    let made = recette.ok("POST", TO_RENEW, with(rule(), local)).await;
    let after = json!({ "key": "after", "labels": { "fr": "Relancer" }, "object": DEAL,
        "places": {}, "definition": { "starts": [{ "event": "event.sales.to_renew" }], "boxes": [
            { "key": "pause", "service": "crm:wait", "context": {}, "values": {
                "amount": { "mode": "constant", "value": 3 },
                "unit": { "mode": "constant", "value": "days" } } }] } });
    let automations = "/workflows/module-automations/sales";
    let after = recette.ok("POST", automations, after).await;
    // Dates leave while the settings change too.
    assert_eq!(coming(recette, "").await["held"], false);
    close(recette).await;

    let none = coming(recette, "").await;
    assert_eq!((&none["items"], &none["next"]), (&json!([]), &Value::Null));
    assert_eq!(
        (&none["timezone"], &none["held"]),
        (&json!("Europe/Paris"), &json!(false))
    );

    let (reunion, _) = place.account("Réunion", Some(("FR", "97400"))).await;
    // The same day at the same time: two hours or three sooner there.
    let usine = place.add("Usine", Some(day(90)), json!({})).await;
    let hangar = place
        .add("Hangar", Some(day(90)), json!({ "account": reunion }))
        .await;
    let atelier = place.add("Atelier", Some(day(40)), json!({})).await;
    place.settle().await;
    let shown = coming(recette, "").await;
    assert_eq!(titles(&shown), ["Atelier", "Hangar", "Usine"], "{shown}");
    let one = &shown["items"][1];
    assert_eq!(one["timezone"], "Indian/Reunion");
    assert_eq!(one["leaves"], format!("{}T08:00:00", day(76)));
    assert_eq!(
        (&one["event"], &one["labels"]["fr"]),
        (
            &json!("event.sales.to_renew"),
            &json!("Contrat à renouveler")
        )
    );
    assert_eq!(
        (&one["object_type"], &one["object_id"]),
        (&json!(DEAL), &json!(hangar))
    );
    assert_eq!(
        (&one["object_names"]["fr"], &one["gone"]),
        (&json!("Opportunité"), &json!(false))
    );
    assert_eq!(
        (&one["setting"], &one["setting_id"]),
        (&json!("date_rule"), &made["id"])
    );
    assert_eq!(
        (&one["module"]["key"], &one["module"]["labels"]["fr"]),
        (&json!("sales"), &json!("Ventes"))
    );
    let details = &one["details"];
    assert_eq!(
        (&details["day"], &details["field"]["fr"]),
        (&json!(day(90)), &json!("Date de fin"))
    );
    assert_eq!(
        (&details["amount"], &details["unit"], &details["side"]),
        (&json!(2), &json!("week"), &json!("before"))
    );
    assert_eq!(details["guard"]["fr"], "Gros");
    let launches = details["launches"].as_array().unwrap();
    assert_eq!(launches.len(), 1, "{details}");
    assert_eq!(
        (&launches[0]["object"], &launches[0]["id"]),
        (&json!("automation"), &after["id"])
    );

    // It moves with its date, and goes away without one.
    place
        .change(&atelier, "Atelier", Some(day(200)), json!({}))
        .await;
    place.change(&hangar, "Hangar", None, json!({})).await;
    assert_eq!(titles(&coming(recette, "").await), ["Usine", "Atelier"]);

    // Once it left, it is in the journal, and what it had start waits in its turn.
    let inside = place.inside(&pool).await;
    sqlx::query("UPDATE kernel.reminders SET due_at = now() WHERE object_id = $1::uuid")
        .bind(&usine)
        .execute(&inside)
        .await
        .unwrap();
    place.settle().await;
    assert_eq!(place.sent().await.len(), 1);
    let shown = coming(recette, "").await;
    assert_eq!(titles(&shown), ["Usine", "Atelier"]);
    let wait = &shown["items"][0];
    assert_eq!(
        (&wait["setting"], &wait["setting_id"]),
        (&json!("automation"), &after["id"])
    );
    assert_eq!(wait["details"]["next"], Value::Null);
    let choices = recette
        .ok("GET", "/events/coming/choices", Value::Null)
        .await;
    assert_eq!(
        choices,
        json!({ "objects": [DEAL],
                                "events": ["automation_run.waiting", "event.sales.to_renew"] })
    );
    assert_eq!(
        titles(&coming(recette, "event=event.sales.to_renew").await),
        ["Atelier"]
    );
    assert_eq!(
        titles(&coming(recette, "event=automation_run.waiting").await),
        ["Usine"]
    );
    let both = format!("object={DEAL}&event=event.sales.to_renew");
    assert_eq!(titles(&coming(recette, &both).await), ["Atelier"]);
    assert_eq!(coming(recette, "object=account").await["items"], json!([]));
}

/// Many of them, that leave together for most.
#[sqlx::test(migrations = false)]
async fn what_will_leave_comes_page_after_page(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    recette.ok("POST", TO_RENEW, rule()).await;
    close(recette).await;
    let inside = place.inside(&pool).await;
    for n in 0..12 {
        let ends = day(if n < 9 { 90 } else { 91 });
        place.add(&format!("D{n}"), Some(ends), json!({})).await;
    }
    place.settle().await;
    // Nobody knows what planned this one: it is not shown, and the page is full all the same.
    sqlx::query(
        "INSERT INTO kernel.reminders (id, due_at, kind, version, object_id, data, depth,
                                       root_actor, rule_id)
         VALUES (gen_random_uuid(), now(), 'event.lost', 1, gen_random_uuid(), '{}', 0, 'system',
                 gen_random_uuid())",
    )
    .execute(&inside)
    .await
    .unwrap();
    let whole = coming(recette, "").await;
    let whole = titles(&whole);
    assert_eq!(whole.len(), 12);
    let (mut read, mut query) = (Vec::new(), "limit=4".to_owned());
    loop {
        let page = coming(recette, &query).await;
        let titles = titles(&page).into_iter().map(str::to_owned);
        let before = read.len();
        read.extend(titles);
        let Some(next) = page["next"].as_str() else {
            break;
        };
        assert_eq!(read.len() - before, 4);
        query = format!("limit=4&after={next}");
    }
    assert_eq!(read, whole);
    for (query, status) in [("limit=0", 422), ("limit=101", 422), ("after=nowhere", 404)] {
        let path = format!("/events/coming?{query}");
        assert_eq!(
            recette.status("GET", &path, Value::Null).await,
            status,
            "{query}"
        );
    }
    // What was planned before the agenda could be read is completed by the module.
    sqlx::query("UPDATE kernel.reminders SET object_type = NULL")
        .execute(&inside)
        .await
        .unwrap();
    let filtered = format!("object={DEAL}");
    assert_eq!(coming(recette, &filtered).await["items"], json!([]));
    let complete = include_str!("../../../modules/agenda/migrations/0002_coming.sql");
    sqlx::raw_sql(complete).execute(&inside).await.unwrap();
    assert_eq!(titles(&coming(recette, &filtered).await).len(), 12);
    // What is asked goes straight to its rows, however many there are.
    for (column, value) in [("object_type", DEAL), ("kind", "event.sales.to_renew")] {
        let mut tx = inside.begin().await.unwrap();
        // Only if there is no other way.
        sqlx::query("SET LOCAL enable_sort = off")
            .execute(&mut *tx)
            .await
            .unwrap();
        let plan: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "EXPLAIN SELECT id FROM kernel.reminders
             WHERE {column} = '{value}' AND (due_at, id) > (now(), gen_random_uuid())
             ORDER BY due_at, id LIMIT 51"
        )))
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert!(!plan.concat().contains("Sort"), "{plan:?}");
    }
}

#[sqlx::test(migrations = false)]
async fn what_will_leave_is_shown_whatever_became_of_its_record(pool: PgPool) {
    let place = ready(&pool).await;
    let recette = &place.recette;
    recette.ok("POST", TO_RENEW, rule()).await;
    let role = json!({ "name": "Vendeur", "permissions": [] });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(recette, "lea", &role["id"]).await;
    close(recette).await;
    let inside = place.inside(&pool).await;
    let usine = place.add("Usine", Some(day(90)), json!({})).await;
    let atelier = place.add("Atelier", Some(day(91)), json!({})).await;
    place.settle().await;
    for path in ["/events/coming", "/events/coming/choices"] {
        assert_eq!(lea.status("GET", path, Value::Null).await, 403, "{path}");
    }

    // Archived, then gone, before anything noticed.
    let archive = format!("{DEALS}/{usine}/archive");
    recette.ok("POST", &archive, Value::Null).await;
    let mut tx = inside.begin().await.unwrap();
    sqlx::raw_sql("ALTER TABLE m_sales.deal DISABLE TRIGGER USER")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("DELETE FROM m_sales.deal WHERE id = $1::uuid")
        .bind(&atelier)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql("ALTER TABLE m_sales.deal ENABLE TRIGGER USER")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    // The CRM was stopped a few minutes: what is late is still told as it is.
    let late = "UPDATE kernel.reminders SET due_at = now() - interval '5 minutes'";
    sqlx::query(late).execute(&inside).await.unwrap();
    let shown = coming(recette, "").await;
    let items = shown["items"].as_array().unwrap();
    let gone = |id: &str| {
        let one = items.iter().find(|one| one["object_id"] == id).unwrap();
        assert!(one["title"].is_string() && one["details"]["day"].is_string());
        one["gone"].as_bool().unwrap()
    };
    assert_eq!(
        (items.len(), gone(&usine), gone(&atelier)),
        (2, false, true)
    );
    // The archived one never leaves.
    place.settle().await;
    let left = coming(recette, "").await;
    assert!(!titles(&left).contains(&"Usine"), "{left}");
    // The production has nothing of this.
    let there = coming(&place.norelia.client, "").await;
    assert_eq!(there["items"], json!([]));
}
