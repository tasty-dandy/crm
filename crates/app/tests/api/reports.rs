//! The reports: tables of the tenant, on a page that the program supplies.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::norelia;
use crate::common::{Client, app, client, db, inside};
use crate::modules::{hugo, refusal, why};
use crate::objects::id;
use crate::views::{program, read};
use crate::widgets::{add, information, placed, save, section, widget};

const SCREEN: &str = "/widgets/screens/reports";
const LAYOUT: &str = "/widgets/screens/reports/layout";
const VIEW: &str = "reports.prospects";

async fn account(client: &Client, name: &str, status: &str) -> Value {
    let account = json!({ "name": name, "status": status });
    client.ok("POST", "/accounts", account).await
}

async fn contact(client: &Client, last_name: &str, account: &Value) {
    let contact = json!({
        "contact": { "first_name": "Julie", "last_name": last_name },
        "account": { "account_id": account["id"], "job_title": null },
    });
    client.ok("POST", "/contacts", contact).await;
}

/// « Prospect avec au moins un contact ».
async fn guard(client: &Client) -> Value {
    let conditions = json!([
        { "type": "field", "field": "status", "is": "is", "value": "prospect" },
        { "type": "related", "relation": "contacts", "quantity": "some",
          "matching": "all", "conditions": [] },
    ]);
    let guard = json!({ "labels": { "fr": "Prospects suivis" }, "object": "account",
        "definition": { "matching": "all", "conditions": conditions } });
    client.ok("POST", "/guards", guard).await
}

fn columns(keys: &[&str]) -> Value {
    let all = keys.iter().map(|key| information(key)[0].clone());
    json!({ "columns": all.collect::<Vec<_>>() })
}

fn report(key: &str, widget: &Value, from: &str) -> Value {
    let mut report = placed(widget["key"].as_str().unwrap(), &[]);
    report["key"] = json!(key);
    report["from"] = json!(from);
    report
}

/// The only report of the page. Gives its widget.
async fn prospects(client: &Client) -> Value {
    let guard = guard(client).await;
    let definition = json!({ "guard": guard["key"], "opens": true, "limit": 2,
        "places": columns(&["name", "addresses.city", "status"]) });
    let table = add(client, widget("Prospects", "table", "account", definition)).await;
    let content = json!([report("prospects", &table, "account")]);
    save(client, "reports", json!([section("main", content)])).await;
    table
}

async fn page(client: &Client) -> Value {
    client
        .ok("GET", &format!("{SCREEN}/page"), Value::Null)
        .await
}

/// The names of the lines of the report, and how many records it has.
async fn lines(client: &Client, query: &str) -> (Vec<String>, i64) {
    let path = format!("{SCREEN}/data/prospects{query}");
    let data = client.ok("GET", &path, Value::Null).await;
    let rows = data["rows"].as_array().unwrap().iter();
    let names = rows.map(|row| row["values"][0].as_str().unwrap().to_owned());
    (names.collect(), data["total"].as_i64().unwrap())
}

#[sqlx::test(migrations = false)]
async fn a_report_has_the_records_of_its_guard(pool: PgPool) {
    let db = db(&pool).await;
    let company = norelia(&db).await;
    let ada = &company.client;
    let empty = page(ada).await;
    assert_eq!(
        (&empty["placed"], &empty["sections"]),
        (&json!(false), &json!([]))
    );

    for name in ["Port", "Acier", "Quai"] {
        let made = account(ada, name, "prospect").await;
        contact(ada, "Lambert", &made).await;
    }
    account(ada, "Sans contact", "prospect").await;
    let customer = account(ada, "Client", "customer").await;
    contact(ada, "Morvan", &customer).await;
    prospects(ada).await;

    let shown = page(ada).await["sections"][0]["content"][0].clone();
    assert_eq!(shown["key"], "prospects");
    assert_eq!(shown["guard"], "prospects_suivis");
    // As the widget says, until someone asks for more.
    assert_eq!(
        lines(ada, "").await,
        (vec!["Acier".into(), "Port".into()], 3)
    );
    let some = |names: &[&str]| (names.iter().map(|&name| name.to_owned()).collect(), 3);
    let all = some(&["Acier", "Port", "Quai"]);
    assert_eq!(lines(ada, "?limit=25").await, all);

    // All the records are sorted, and not only those of the page.
    assert_eq!(lines(ada, "?sort=-name&limit=1").await, some(&["Quai"]));
    let second = "?sort=-name&limit=1&offset=1";
    assert_eq!(lines(ada, second).await, some(&["Port"]));
    let data = format!("{SCREEN}/data/prospects?sort=-name");
    let data = ada.ok("GET", &data, Value::Null).await;
    assert_eq!(
        data["sort"],
        json!({ "information": "name", "descending": true })
    );
    // Several cities would have no order.
    let sorts = data["columns"].as_array().unwrap().iter();
    let sorts: Vec<_> = sorts.map(|column| column["sort"].clone()).collect();
    assert_eq!(sorts, [json!("name"), Value::Null, json!("status")]);

    for (query, field, reason) in [
        ("sort=website", "sort", "unsuited_order"),
        ("sort=addresses.city", "sort", "unsuited_order"),
        ("limit=0", "limit", "out_of_range"),
        ("limit=201", "limit", "out_of_range"),
        ("limit=5&offset=-1", "offset", "out_of_range"),
    ] {
        let path = format!("{SCREEN}/data/prospects?{query}");
        let answer = ada.get(&path).await;
        assert_eq!(why(&answer), refusal(422, field, reason), "{query}");
    }

    // The file is in the same order.
    let export = "/views/screens/reports/widgets/prospects/export";
    let told = ada
        .ok("GET", &format!("{export}?sort=-name"), Value::Null)
        .await;
    assert_eq!(told["export"]["off"], Value::Null);
    let refused = ada.get(&format!("{export}?sort=website")).await;
    assert_eq!(why(&refused), refusal(422, "sort", "unsuited_order"));
}

#[sqlx::test(migrations = false)]
async fn each_one_sees_what_they_may(pool: PgPool) {
    let db = db(&pool).await;
    let company = norelia(&db).await;
    let ada = &company.client;
    let quai = account(ada, "Quai", "prospect").await;
    contact(ada, "Lambert", &quai).await;
    let table = prospects(ada).await;

    let (hugo, role) = hugo(ada, json!(["contacts.read"])).await;
    let shown = page(&hugo).await;
    assert_eq!(
        (&shown["placed"], &shown["sections"]),
        (&json!(true), &json!([]))
    );
    let data = format!("{SCREEN}/data/prospects");
    assert_eq!(hugo.status("GET", &data, Value::Null).await, 403);

    // With the right, they read it and nothing more.
    let more = json!({ "name": "Métier", "permissions": ["accounts.read", "contacts.read"] });
    ada.ok("PUT", &format!("/roles/{}", id(&role)), more).await;
    assert_eq!(lines(&hugo, "").await, (vec!["Quai".into()], 1));
    for (method, path, input) in [
        ("PUT", LAYOUT, json!({ "version": null, "sections": [] })),
        (
            "POST",
            "/widgets",
            widget("Autre", "table", "account", json!({})),
        ),
    ] {
        assert_eq!(hugo.status(method, path, input).await, 403, "{path}");
    }
    let gone = format!("/widgets/{}", id(&table));
    assert_eq!(hugo.status("DELETE", &gone, Value::Null).await, 403);
}

#[sqlx::test(migrations = false)]
async fn only_tables_are_reports(pool: PgPool) {
    let db = db(&pool).await;
    let ada = client(&db, &app(&db), "Norelia").await;
    let places = json!({ "title": information("name") });
    let list = widget("Liste", "list", "account", json!({ "places": places }));
    let list = add(&ada, list).await;
    let table = json!({ "places": columns(&["name"]) });
    let table = add(&ada, widget("Tableau", "table", "account", table)).await;
    let mut hidden = report("hidden", &table, "account");
    hidden["hide_when_empty"] = json!(true);
    let link = json!({ "type": "link", "key": "link", "page": "m_sales:page:follow_up" });
    let at = "sections[0].content[0]";
    for (content, field, reason) in [
        (
            report("list", &list, "account"),
            format!("{at}.widget"),
            "report_is_table",
        ),
        (hidden, format!("{at}.hide_when_empty"), "unsuited_setting"),
        (link, at.to_owned(), "report_is_table"),
    ] {
        let sections = json!([section("main", json!([content]))]);
        let input = json!({ "version": null, "sections": sections });
        let answer = ada.send("PUT", LAYOUT, input).await;
        assert_eq!(why(&answer), refusal(422, &field, reason));
    }

    // Nor does a report become something else.
    let content = json!([report("one", &table, "account")]);
    save(&ada, "reports", json!([section("main", content)])).await;
    let places = json!({ "title": information("name") });
    let other = widget("Tableau", "list", "account", json!({ "places": places }));
    let path = format!("/widgets/{}", id(&table));
    let (status, body) = ada.send("PUT", &path, other).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["reason"], "report_is_table");
}

#[sqlx::test(migrations = false)]
async fn a_report_is_a_view(pool: PgPool) {
    let db = db(&pool).await;
    let company = norelia(&db).await;
    let ada = &company.client;
    for name in ["Port", "Acier", "Quai"] {
        let made = account(ada, name, "prospect").await;
        contact(ada, "Lambert", &made).await;
    }
    let table = prospects(ada).await;
    let site = program(ada, &["accounts.read", "contacts.read"]).await;
    let all = read(&site, "").await["views"].clone();
    let all = all.as_array().unwrap();
    let last = all.last().unwrap();
    assert_eq!(
        (&last["name"], &last["label"], &last["group"]),
        (&json!(VIEW), &json!("Prospects"), &json!("Rapports"))
    );

    let told = read(&site, &format!("/{VIEW}")).await;
    let names = |list: &str| -> Vec<String> {
        let all = told[list].as_array().unwrap().iter();
        all.map(|one| one["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names("columns"), ["name", "addresses.city", "status"]);
    assert_eq!(names("sorts"), ["name", "-name", "status", "-status"]);
    assert_eq!(told["filters"], json!([]));

    let path = format!("/{VIEW}/records?sort=-name&limit=2");
    let found = read(&site, &path).await;
    assert_eq!(found["total"], 3);
    let records = found["records"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["values"]["name"], "Quai");
    // A record of it opens as in any other view.
    let key = records[0]["key"].as_str().unwrap();
    let opened = read(&site, &format!("/{VIEW}/records/{key}")).await;
    assert_eq!(opened["name"], "Quai");
    for (query, field, reason) in [
        ("sort=website", "sort", "unknown_sort"),
        ("status=prospect", "status", "unknown_filter"),
    ] {
        let path = format!("/v1/views/{VIEW}/records?{query}");
        let answer = site.get(&path).await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }

    // Who takes a column away is told who reads it.
    let inside = inside(&pool, "Norélia").await;
    for _ in 0..100 {
        let noted = "SELECT count(*) FROM kernel.connection_views WHERE view = $1";
        let noted: i64 = sqlx::query_scalar(noted)
            .bind(VIEW)
            .fetch_one(&inside)
            .await
            .unwrap();
        if noted > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let mut less = table.clone();
    less["definition"]["places"] = columns(&["name", "addresses.city"]);
    let input = json!({ "labels": less["labels"], "component": "table", "object": "account",
        "definition": less["definition"] });
    let answer = ada
        .send("PUT", &format!("/widgets/{}", id(&table)), input)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "views_read"));
    let broken = &answer.1["error"]["views"][0];
    assert_eq!(broken["name"], VIEW);
    assert_eq!(broken["losses"][0]["kind"], "column");

    let layout = ada.ok("GET", LAYOUT, Value::Null).await;
    let none = json!({ "version": layout["version"], "sections": [section("main", json!([]))] });
    let answer = ada.send("PUT", LAYOUT, none).await;
    assert_eq!(why(&answer), refusal(409, "-", "views_read"));
    let broken = &answer.1["error"]["views"][0];
    assert_eq!(broken["losses"], json!([{ "kind": "list" }]));

    // Without the right to see accounts, it does not exist.
    let other = program_of(ada).await;
    let answer = other.get(&format!("/v1/views/{VIEW}")).await;
    assert_eq!(why(&answer), refusal(404, "view", "unknown_view"));
}

async fn program_of(client: &Client) -> Client {
    let profile = crate::api_keys::profile(client, "Few", &["contacts.read"]).await;
    crate::api_keys::key(client, "Autre", &profile).await.0
}
