//! Nobody is kept for ever: whoever nothing happens about is announced, then anonymised.

use crm_kernel::retention::retire;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join};
use crate::common::{Client, client, db, inside};
use crate::copies::{company, reason};
use crate::incoming::{ORDER, SECRET, Shop, event, give, service};
use crate::objects::id;
use crate::updates::{change, prepared};

const RETENTION: &str = "/contacts/retention";

/// Makes everything older, as if this time had gone by.
pub async fn wait(own: &PgPool, time: &str) {
    wait_with(own, time, &["contacts.contacts"]).await;
}

/// The same with other tables of records.
pub async fn wait_with(own: &PgPool, time: &str, records: &[&str]) {
    // The history refuses to change, and a change would be one more activity.
    let held = |what: &str| {
        let tables = ["kernel.events", "kernel.tracking", "kernel.incoming"];
        let tables = tables.iter().chain(records);
        tables
            .map(|table| format!("ALTER TABLE {table} {what} TRIGGER USER;"))
            .collect::<String>()
    };
    let older: String = records
        .iter()
        .map(|table| {
            format!(
                "UPDATE {table} SET created_at = created_at - interval '{time}',
                     updated_at = updated_at - interval '{time}';"
            )
        })
        .collect();
    let (off, on) = (held("DISABLE"), held("ENABLE"));
    let sql = format!(
        "{off}
         UPDATE kernel.events SET occurred_at = occurred_at - interval '{time}';
         UPDATE kernel.tracking SET occurred_at = occurred_at - interval '{time}';
         UPDATE kernel.incoming SET received_at = received_at - interval '{time}';
         {older}
         UPDATE kernel.activity SET last_at = last_at - interval '{time}',
             kept_at = kept_at - interval '{time}';
         UPDATE kernel.activity_read SET upto = upto - interval '{time}';
         UPDATE kernel.announced SET announced_at = announced_at - interval '{time}';
         {on}"
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(own)
        .await
        .unwrap();
}

pub async fn contact(client: &Client, name: &str, more: Value) -> Value {
    let mut input = json!({ "contact": { "last_name": name } });
    for (key, value) in more.as_object().unwrap() {
        input[key] = value.clone();
    }
    client.ok("POST", "/contacts", input).await
}

async fn show(client: &Client) -> Value {
    client.ok("GET", RETENTION, Value::Null).await
}

/// The names of those who will go.
async fn leaving(client: &Client) -> Vec<String> {
    names(&show(client).await)
}

fn names(shown: &Value) -> Vec<String> {
    let items = shown["items"].as_array().unwrap().iter();
    let mut names: Vec<_> = items
        .map(|one| one["last_name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(shown["total"], names.len());
    names.sort();
    names
}

async fn name(client: &Client, contact: &Value) -> Value {
    let path = format!("/contacts/{}", id(contact));
    client.ok("GET", &path, Value::Null).await["last_name"].clone()
}

/// In how many days something is.
pub fn days(at: &Value) -> i64 {
    let at: chrono::DateTime<chrono::Utc> = at.as_str().unwrap().parse().unwrap();
    (at - chrono::Utc::now()).num_hours().div_euclid(24)
}

#[sqlx::test(migrations = false)]
async fn whoever_is_forgotten_is_told_then_goes(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let shown = show(claire).await;
    assert_eq!((&shown["years"], &shown["total"]), (&json!(3), &json!(0)));
    let account = claire.create("Brasserie du Port", None).await;
    let of = json!({ "account": { "account_id": account } });
    let julie = contact(claire, "Lambert", of).await;
    wait(&own, "10 days").await;
    let karim = contact(claire, "Benali", json!({})).await;

    // Three years later, but for 35 days or less: only the first one is told, until her day.
    wait(&own, "2 years 330 days").await;
    retire(&db).await.unwrap();
    let shown = show(claire).await;
    assert_eq!(names(&shown), ["Lambert"]);
    assert_eq!(shown["items"][0]["accounts"], json!(["Brasserie du Port"]));
    assert_eq!(
        shown["items"][0]["actions"][0]["names"]["fr"],
        "Garder 3 ans de plus"
    );
    assert!((29..=30).contains(&days(&shown["items"][0]["due_at"])));
    wait(&own, "20 days").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Benali", "Lambert"]);
    assert_eq!(name(claire, &julie).await, "Lambert");

    // The CRM was stopped that day. It is done once.
    wait(&own, "11 days").await;
    for _ in 0..2 {
        retire(&db).await.unwrap();
    }
    assert_eq!(name(claire, &julie).await, "Personne anonymisée");
    assert_eq!(name(claire, &karim).await, "Benali");
    assert_eq!(leaving(claire).await, ["Benali"]);
    let path = format!("/contacts/{}", id(&julie));
    let detail = claire.ok("GET", &path, Value::Null).await;
    assert_eq!(detail["anonymised"]["by"], Value::Null);
    let history = format!("{path}/history");
    let history = claire.ok("GET", &history, Value::Null).await;
    let done = history.as_array().unwrap().iter();
    assert_eq!(
        done.filter(|one| one["kind"] == "contact.anonymised")
            .count(),
        1
    );
    let path = format!("/accounts/{account}");
    let account = claire.ok("GET", &path, Value::Null).await;
    assert_eq!(account["name"], "Brasserie du Port");
    assert_eq!(account["archived_at"], Value::Null);
}

#[sqlx::test(migrations = false)]
async fn whatever_happens_about_someone_keeps_them(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let made = service(claire, "Boutique", json!({})).await;
    give(claire, &made, SECRET).await;
    let shop = Shop::of(claire, &made, SECRET).await;
    let accounts = claire
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let link = json!({ "key": "buyer", "labels": { "fr": "Acheteur" }, "type": "link",
                       "target": "contacts", "multiple": false });
    let fields = format!("/schemas/{}/fields", id(&accounts));
    claire.ok("POST", &fields, link).await;

    let email = |value: &str| json!({ "emails": [{ "kind": "work", "value": value }] });
    let phone = json!({ "phones": [{ "kind": "mobile", "value": "06 12 34 56 78" }] });
    contact(claire, "Seen", json!({})).await;
    let changed = contact(claire, "Changed", json!({})).await;
    let linked = contact(claire, "Linked", json!({})).await;
    let reached = contact(claire, "Reached", json!({})).await;
    contact(claire, "Written", email("claire.morvan@example.com")).await;
    contact(claire, "Called", phone).await;
    wait(&own, "3 years").await;
    let all = ["Called", "Changed", "Linked", "Reached", "Seen", "Written"];
    assert_eq!(leaving(claire).await, all);

    for one in claire.ok("GET", "/contacts", Value::Null).await["items"]
        .as_array()
        .unwrap()
    {
        name(claire, one).await;
    }
    assert_eq!(leaving(claire).await, all);
    let input =
        json!({ "version": 1, "contact": { "last_name": "Changed" , "first_name": "Zoé" } });
    claire
        .ok("PUT", &format!("/contacts/{}", id(&changed)), input)
        .await;
    let account = json!({ "name": "Brasserie", "status": "prospect",
                          "extended": { "buyer": id(&linked) } });
    claire.ok("POST", "/accounts", account).await;
    let input = json!({ "kind": "mobile", "value": "07 00 00 00 01" });
    claire
        .ok("POST", &format!("/contacts/{}/phones", id(&reached)), input)
        .await;
    assert_eq!(leaving(claire).await, ["Called", "Seen", "Written"]);
    shop.kept(ORDER).await;
    assert_eq!(leaving(claire).await, ["Called", "Seen"]);
    let order = ORDER.replace(
        "\"note\": null",
        r#""note": "Appeler le +33 6.12.34.56.78""#,
    );
    let kept = shop.kept(&order).await;
    assert_eq!(
        event(claire, &kept).await["received"]["numero"],
        "C-2026-118"
    );
    assert_eq!(leaving(claire).await, ["Seen"]);

    // When nothing happens again, they have 30 days again too.
    wait(&own, "3 years").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await.len(), 5);
    assert_eq!(name(claire, &changed).await, "Changed");
}

#[sqlx::test(migrations = false)]
async fn a_company_keeps_whom_it_wants(pool: PgPool) {
    let db = db(&pool).await;
    let norelia = company(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let julie = contact(claire, "Lambert", json!({})).await;
    for other in ["Benali", "Morel"] {
        contact(claire, other, json!({})).await;
    }
    wait(&own, "2 years").await;
    assert_eq!(show(claire).await["total"], 0);

    // What a shorter time would do is told first. Nothing is done for 30 days.
    let coming = claire
        .ok("GET", &format!("{RETENTION}?years=2&limit=2"), Value::Null)
        .await;
    assert_eq!(coming["total"], 3);
    assert_eq!(coming["items"].as_array().unwrap().len(), 2);
    assert_eq!(coming["actions"], json!([]));
    assert_eq!(show(claire).await["total"], 0);
    for years in [0, 11] {
        let answer = claire
            .send("PUT", RETENTION, json!({ "years": years }))
            .await;
        assert_eq!(reason(&answer), (422, "out_of_range"));
    }
    claire.ok("PUT", RETENTION, json!({ "years": 2 })).await;
    let told = claire
        .ok("GET", "/events?event=tenant.retention_changed", Value::Null)
        .await;
    assert_eq!(told.as_array().unwrap().len(), 1, "{told}");
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Benali", "Lambert", "Morel"]);

    let keep = format!("/contacts/{}/keep", id(&julie));
    claire.ok("POST", &keep, Value::Null).await;
    assert_eq!(leaving(claire).await, ["Benali", "Morel"]);
    let history = format!("/contacts/{}/history", id(&julie));
    let history = claire.ok("GET", &history, Value::Null).await;
    assert_eq!(history[0]["kind"], "contact.kept");
    assert_eq!(history[0]["actor_name"], "Claire");
    // Longer again: they are not told any more, and have 30 days if it changes again.
    wait(&own, "29 days").await;
    claire.ok("PUT", RETENTION, json!({ "years": 10 })).await;
    claire.ok("PUT", RETENTION, json!({ "years": 2 })).await;
    wait(&own, "2 days").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Benali", "Morel"]);
    claire
        .ok("POST", &format!("{RETENTION}/keep"), Value::Null)
        .await;
    wait(&own, "40 days").await;
    retire(&db).await.unwrap();
    assert_eq!(show(claire).await["total"], 0);
    assert_eq!(claire.ok("GET", "/contacts", Value::Null).await["total"], 3);

    // Only its administrators.
    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    let paul = join(claire, "paul", &profiles[1]["id"]).await;
    assert_eq!(paul.status("GET", RETENTION, Value::Null).await, 403);
    assert_eq!(
        paul.status("PUT", RETENTION, json!({ "years": 1 })).await,
        403
    );
    assert_eq!(paul.status("POST", &keep, Value::Null).await, 403);
}

#[sqlx::test(migrations = false)]
async fn neither_a_copy_nor_another_company_is_touched(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let recette = norelia.within(&copy);
    let other = client(&db, &claire.app, "Autre").await;
    let mut all = Vec::new();
    for (client, tenant) in [
        (claire, "Norélia"),
        (&recette, "Recette"),
        (&other, "Autre"),
    ] {
        let made = contact(client, "Lambert", json!({})).await;
        all.push((client, made, inside(&pool, tenant).await));
    }
    for (_, _, own) in &all {
        wait(own, "3 years").await;
    }
    assert_eq!(
        reason(&recette.send("GET", RETENTION, Value::Null).await),
        (409, "copy_refuses")
    );
    let input = json!({ "years": 1 });
    assert_eq!(
        reason(&recette.send("PUT", RETENTION, input).await),
        (409, "copy_refuses")
    );
    retire(&db).await.unwrap();
    other.ok("PUT", RETENTION, json!({ "years": 5 })).await;
    for (_, _, own) in &all {
        wait(own, "31 days").await;
    }
    retire(&db).await.unwrap();
    let mut after = Vec::new();
    for (client, made, _) in &all {
        after.push(name(client, made).await);
    }
    assert_eq!(after, ["Personne anonymisée", "Lambert", "Lambert"]);
}

#[sqlx::test(migrations = false)]
async fn a_backup_gives_thirty_days_again(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    let julie = contact(claire, "Lambert", json!({})).await;
    let own = inside(&pool, "Norélia").await;
    wait(&own, "3 years").await;
    assert_eq!(leaving(claire).await, ["Lambert"]);
    wait(&own, "31 days").await;
    own.close().await;
    change(&pool, &norelia.within(&copy)).await;
    crate::backups::put(claire, &copy, base + 1).await;
    let backup = claire.ok("GET", BACKUPS, Value::Null).await[0].clone();
    go_back(claire, &backup).await;
    retire(&db).await.unwrap();
    assert_eq!(name(claire, &julie).await, "Lambert");
    assert!(days(&show(claire).await["items"][0]["due_at"]) >= 29);
}
