//! What a list or a table shows, in a file for a spreadsheet.

use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::norelia;
use crate::common::{Client, app, client, db, inside};
use crate::modules::{hugo, refusal, why};
use crate::widgets::{add, information, placed, save, section, widget};

const ACCOUNTS: &str = "/views/account/export";
const CONTACTS: &str = "/views/contact/export";

fn keep(keys: &[&str]) -> Value {
    json!({ "keep": keys })
}

/// The cells of the file, line by line.
pub async fn cells(client: &Client, path: &str, keys: &[&str]) -> Vec<Vec<Data>> {
    let (status, file) = client.file(path, keep(keys)).await;
    assert!(status.is_success(), "{}", String::from_utf8_lossy(&file));
    let mut book = Xlsx::new(Cursor::new(file)).unwrap();
    let sheet = book.worksheet_range_at(0).unwrap().unwrap();
    sheet.rows().map(<[Data]>::to_vec).collect()
}

fn texts(cells: &[Data]) -> Vec<String> {
    cells.iter().map(ToString::to_string).collect()
}

fn keys(offer: &Value) -> Vec<&str> {
    let personal = offer["personal"].as_array().unwrap().iter();
    personal.map(|one| one["key"].as_str().unwrap()).collect()
}

async fn offer(client: &Client, path: &str) -> Value {
    client.ok("GET", path, Value::Null).await
}

/// The traces of the exports, the last one first.
async fn traces(pool: &PgPool) -> Vec<(String, i64, Option<String>)> {
    sqlx::query_as(
        "SELECT labels->>'fr', lines, personal FROM views.exports
         ORDER BY (SELECT max(e.occurred_at) FROM kernel.events e WHERE e.entity_id = exports.id) DESC",
    )
    .fetch_all(&inside(pool, "Norelia").await)
    .await
    .unwrap()
}

async fn account(client: &Client, name: &str, more: Value) -> Value {
    let mut account = json!({ "name": name, "status": "prospect" });
    (account.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
    client.ok("POST", "/accounts", account).await
}

async fn contact(client: &Client, last_name: &str, phone: &str, account: &Value) -> Value {
    let contact = json!({
        "contact": { "first_name": "Julie", "last_name": last_name },
        "account": { "account_id": account["id"], "job_title": "Gérante" },
    });
    let contact = client.ok("POST", "/contacts", contact).await;
    let phones = format!("/contacts/{}/phones", contact["id"].as_str().unwrap());
    let phone = json!({ "kind": "mobile", "value": phone });
    client.ok("POST", &phones, phone).await;
    contact
}

#[sqlx::test(migrations = false)]
async fn a_list_is_given_as_it_is_shown(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Norelia").await;

    // Nothing to give.
    let empty = offer(&ada, ACCOUNTS).await;
    assert_eq!(empty["export"]["key"], "export");
    assert_eq!(empty["export"]["off"]["reason"], "nothing_to_export");
    let refused = ada.send("POST", ACCOUNTS, keep(&[])).await;
    assert_eq!(why(&refused), refusal(409, "-", "nothing_to_export"));

    account(&ada, "=1+1", json!({})).await;
    account(&ada, "Acier", json!({ "status": "customer" })).await;
    let old = account(&ada, "Vieux", json!({})).await;
    let archive = format!("/accounts/{}/archive", old["id"].as_str().unwrap());
    ada.ok("POST", &archive, Value::Null).await;

    let told = offer(&ada, ACCOUNTS).await;
    assert_eq!(told["export"]["off"], Value::Null);
    assert_eq!(told["too_many"], Value::Null);

    // In the order that is asked, and never a formula.
    let columns = format!("{ACCOUNTS}?columns=record.updated_at&sort=name");
    let found = cells(&ada, &columns, &[]).await;
    assert_eq!(found.len(), 3);
    assert_eq!(found[1][0], Data::String("=1+1".to_owned()));
    assert_eq!(found[2][0], Data::String("Acier".to_owned()));
    assert!(matches!(found[1][1], Data::DateTime(_)), "{:?}", found[1]);

    let some = cells(&ada, &format!("{ACCOUNTS}?status=customer"), &[]).await;
    assert_eq!(some.len(), 2);
    let archived = cells(&ada, &format!("{ACCOUNTS}?archived=true"), &[]).await;
    assert_eq!(texts(&archived[1])[0], "Vieux");

    // What the list refuses is refused here.
    for unknown in ["sort=nope", "nope=1", "off_rule=nope"] {
        let path = format!("{ACCOUNTS}?{unknown}");
        let status = ada.status("GET", &path, Value::Null).await;
        assert!((400..500).contains(&status), "{unknown}: {status}");
    }
    assert_eq!(traces(&pool).await.len(), 3);
}

#[sqlx::test(migrations = false)]
async fn who_someone_is_goes_only_if_asked(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Norelia").await;
    let quai = account(&ada, "Quai", json!({})).await;
    contact(&ada, "Lambert", "0612", &quai).await;

    let path = format!("{CONTACTS}?columns=record.phones,record.accounts");
    let told = offer(&ada, &path).await;
    assert_eq!(keys(&told), ["name", "phones"]);

    let without = cells(&ada, &path, &[]).await;
    assert_eq!(without[0].len(), 1);
    assert!(texts(&without[1])[0].contains("Quai"), "{without:?}");

    let with = cells(&ada, &path, &["phones"]).await;
    assert_eq!(with[0].len(), 2);
    assert_eq!(with[1][0], Data::String("0612".to_owned()));
    let traces = traces(&pool).await;
    assert_eq!(traces[1].2, None);
    assert_eq!((traces[0].0.as_str(), traces[0].1), ("Contacts", 1));
    assert_eq!(traces[0].2.as_deref(), Some("Téléphones"));

    // Nothing is left of it.
    let refused = ada
        .send(
            "POST",
            &format!("{CONTACTS}?columns=record.name"),
            keep(&[]),
        )
        .await;
    assert_eq!(why(&refused), refusal(409, "-", "nothing_to_export"));
}

#[sqlx::test(migrations = false)]
async fn it_is_a_right_of_its_own(pool: PgPool) {
    let db = db(&pool).await;
    let company = norelia(&db).await;
    let ada = &company.client;
    account(ada, "Quai", json!({})).await;
    let (hugo, role) = hugo(ada, json!(["accounts.read"])).await;
    let refused = hugo.get(ACCOUNTS).await;
    assert_eq!(refused.0, 403, "{refused:?}");
    assert_eq!(hugo.status("POST", ACCOUNTS, keep(&[])).await, 403);

    let more = json!({ "name": "Métier", "permissions": ["accounts.read", "views.export"] });
    let role = format!("/roles/{}", role["id"].as_str().unwrap());
    ada.ok("PUT", &role, more).await;
    assert_eq!(cells(&hugo, ACCOUNTS, &[]).await.len(), 2);
    // Only of what they see.
    assert_eq!(hugo.status("GET", CONTACTS, Value::Null).await, 403);
    assert_eq!(hugo.status("POST", CONTACTS, keep(&[])).await, 403);

    let events = ada.ok("GET", "/events", Value::Null).await;
    let events = events["items"].as_array().or(events.as_array()).unwrap();
    let done = events.iter().find(|event| event["event"] == "export.done");
    assert!(done.is_some());
}

#[sqlx::test(migrations = false)]
async fn nothing_is_cut_without_a_word(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Norelia").await;
    account(&ada, "Quai", json!({ "status": "customer" })).await;
    let inside = inside(&pool, "Norelia").await;
    sqlx::raw_sql(
        "ALTER TABLE accounts.accounts DISABLE TRIGGER USER;
         INSERT INTO accounts.accounts (id, name, status)
         SELECT gen_random_uuid(), 'Compte ' || n, 'prospect' FROM generate_series(1, 50000) n;
         ALTER TABLE accounts.accounts ENABLE TRIGGER USER",
    )
    .execute(&inside)
    .await
    .unwrap();

    let told = offer(&ada, ACCOUNTS).await;
    let many = json!({ "reason": "too_many_lines", "count": 50001, "most": 50000 });
    assert_eq!(told["too_many"], many);
    assert_eq!(told["export"]["off"], Value::Null);
    let refused = ada.send("POST", ACCOUNTS, keep(&[])).await;
    assert_eq!(why(&refused), refusal(409, "-", "too_many_lines"));
    let all = cells(&ada, &format!("{ACCOUNTS}?status=prospect"), &[]).await;
    assert_eq!(all.len(), 50_001);
    assert_eq!(traces(&pool).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn one_file_at_a_time(pool: PgPool) {
    let db = db(&pool).await;
    let company = norelia(&db).await;
    let ada = &company.client;
    account(ada, "Quai", json!({})).await;
    let (hugo, _) = hugo(ada, json!(["accounts.read", "views.export"])).await;
    let hugo_id = hugo.get("/auth/me").await.1["user"]["id"].clone();
    let inside = inside(&pool, "Norélia").await;
    let mut running = inside.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('views.exports'), hashtext($1))")
        .bind(hugo_id.as_str().unwrap())
        .execute(&mut *running)
        .await
        .unwrap();
    let refused = hugo.send("POST", ACCOUNTS, keep(&[])).await;
    assert_eq!(why(&refused), refusal(409, "-", "export_running"));
    // The others do not wait for it.
    cells(ada, ACCOUNTS, &[]).await;
    running.rollback().await.unwrap();
    cells(&hugo, ACCOUNTS, &[]).await;
}

#[sqlx::test(migrations = false)]
async fn a_table_of_a_page_gives_its_own_lines(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Norelia").await;
    let quai = account(&ada, "Quai", json!({})).await;
    let port = account(&ada, "Port", json!({})).await;
    contact(&ada, "Lambert", "0612", &quai).await;
    contact(&ada, "Morvan", "0613", &port).await;
    let mut shown = information("record.name");
    (shown.as_array_mut().unwrap()).push(information("phones.value")[0].clone());
    let table = json!({ "places": { "columns": shown }, "limit": 1 });
    let people = add(&ada, widget("Interlocuteurs", "table", "contact", table)).await;
    let count = json!([{ "type": "calculation", "calculation": "count" }]);
    let figure = json!({ "places": { "value": count } });
    let figure = add(&ada, widget("Combien", "number", "contact", figure)).await;
    let key = |widget: &Value| widget["key"].as_str().unwrap().to_owned();
    let (people, figure) = (key(&people), key(&figure));
    let content = json!([
        placed(&people, &["contacts"]),
        placed(&figure, &["contacts"])
    ]);
    save(&ada, "account", json!([section("top", content)])).await;

    let quai = quai["id"].as_str().unwrap();
    let path = |key: &str| format!("/views/screens/account/widgets/{key}/export?record={quai}");
    let told = offer(&ada, &path(&people)).await;
    assert_eq!(keys(&told).len(), 2, "{told}");
    let kept = keys(&told);
    let found = cells(&ada, &path(&people), &kept).await;
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(texts(&found[1])[0].contains("Lambert"), "{found:?}");
    assert_eq!(traces(&pool).await[0].0, "Interlocuteurs");

    // What is not made of lines has no file.
    assert_eq!(ada.status("GET", &path(&figure), Value::Null).await, 404);
    assert_eq!(ada.status("GET", &path("nope"), Value::Null).await, 404);
}
