//! The views that people read with an account of their own in the database, for the tools
//! for reports that speak SQL.

use std::collections::BTreeSet;

use crm_kernel::Db;
use crm_kernel::report_readers::Entry;
use serde_json::{Map, Value, json};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::common::{Client, app, db, inside, registry};
use crate::feed::{expose, reader, rows, tables};
use crate::linked_tables::both;
use crate::objects::{DEAL, DEALS, close, field, id, ready, schema_of};
use crate::own_rights::conditions;
use crate::users::tenant;

const SECRET: &str = "a secret of the tests";

async fn me(client: &Client) -> Uuid {
    let me = client.ok("GET", "/auth/me", Value::Null).await;
    me["user"]["id"].as_str().unwrap().parse().unwrap()
}

fn options(pool: &PgPool, entry: &Entry) -> PgConnectOptions {
    PgConnectOptions::clone(&pool.connect_options())
        .username(&entry.role)
        .password(&entry.password)
        .database(&entry.database)
}

/// The database of a company, for someone who makes reports.
pub async fn enter(db: &Db, pool: &PgPool, company: Uuid, person: &Client) -> PgPool {
    let entry = db.report_entry(company, me(person).await, SECRET).await;
    let entry = entry.unwrap().expect("crm may not make accounts");
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options(pool, &entry));
    pool.await.unwrap()
}

/// Every row of a view, in an order that only depends on them.
pub async fn read(reports: &PgPool, view: &str) -> Vec<Value> {
    let sql = format!("SELECT to_jsonb(v) FROM \"{view}\" v");
    let mut found: Vec<Value> = sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_all(reports)
        .await
        .unwrap_or_else(|error| panic!("{view}: {error}"));
    found.sort_by_key(Value::to_string);
    found
}

async fn views(reports: &PgPool) -> BTreeSet<String> {
    let sql = "SELECT viewname::text FROM pg_views WHERE schemaname = 'report'";
    let all: Vec<String> = sqlx::query_scalar(sql).fetch_all(reports).await.unwrap();
    all.into_iter().collect()
}

async fn columns(reports: &PgPool, view: &str) -> Vec<String> {
    let sql = "SELECT attname::text FROM pg_attribute
               WHERE attrelid = to_regclass('report.' || quote_ident($1)) AND attnum > 0
               ORDER BY attnum";
    let all = sqlx::query_scalar(sql).bind(view).fetch_all(reports).await;
    all.unwrap()
}

/// Checks that the views have the same records as the other programs, for the same person, and
/// returns how many there are in all.
async fn same(reports: &PgPool, program: &Client) -> usize {
    let theirs = tables(program).await;
    let mut count = 0;
    for view in views(reports).await {
        let found = read(reports, &view).await;
        let mut expected = Vec::new();
        if theirs.contains(&view) {
            for row in rows(program, &view).await {
                let row: Map<_, _> = { row.as_object().unwrap().clone().into_iter() }
                    .filter(|(key, _)| !key.contains('@'))
                    .collect();
                expected.push(Value::Object(row));
            }
        }
        expected.sort_by_key(Value::to_string);
        assert_eq!(found, expected, "{view}");
        count += found.len();
    }
    for table in &theirs {
        assert!(views(reports).await.contains(table), "{table}");
    }
    count
}

async fn refused(reports: &PgPool, sql: &str) -> String {
    let done = sqlx::raw_sql(AssertSqlSafe(sql.to_owned()))
        .execute(reports)
        .await;
    let error = done.expect_err(sql);
    let code = error.as_database_error().and_then(|error| error.code());
    code.unwrap_or_default().into_owned()
}

#[sqlx::test(migrations = false)]
async fn each_person_reads_what_the_other_programs_give_them(pool: PgPool) {
    let db = db(&pool).await;
    let (company, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let role = |name: &str, scope: &str| {
        json!({ "name": name, "scopes": { "accounts.read": scope },
            "permissions": ["accounts.write", "contacts.read", "api.create_key", "feed.read"] })
    };
    let own = ada.ok("POST", "/roles", role("Own", "own")).await;
    let team = ada.ok("POST", "/roles", role("Team", "team")).await;
    let only = json!({ "name": "Accounts", "permissions": ["accounts.read", "api.create_key", "feed.read"] });
    let only = ada.ok("POST", "/roles", only).await;
    let bob = join_as(&ada, "bob", &own["id"]).await;
    let zoe = join_as(&ada, "zoe", &team["id"]).await;
    let max = join_as(&ada, "max", &only["id"]).await;

    // A field that opens its records to whoever it names, and several values.
    let fields = schema_of(&ada, "accounts").await;
    let mut named = field("followed_by", "Suivi par", "link");
    named["target"] = json!("user");
    named["multiple"] = json!(true);
    named["opens_record"] = json!(true);
    ada.ok("POST", &fields, named).await;
    ada.ok("POST", &fields, field("size", "Effectif", "number"))
        .await;
    let (of_bob, of_zoe) = (me(&bob).await, me(&zoe).await);
    let mut parent = Value::Null;
    for (name, status, owner, followers) in [
        ("Groupe d'ici", "customer", Value::Null, json!([])),
        ("À Bob", "customer", json!(of_bob), json!([])),
        ("À Zoé", "prospect", json!(of_zoe), json!([of_bob])),
        ("À personne", "customer", Value::Null, json!([of_zoe])),
    ] {
        let account = json!({ "name": name, "status": status, "assigned_user_id": owner,
            "parent_id": parent, "extended": { "followed_by": followers, "size": 12.5 } });
        let made = ada.ok("POST", "/accounts", account).await;
        if parent.is_null() {
            parent = made["id"].clone();
        }
    }
    let guard = json!({ "object": "account", "labels": { "fr": "Clients d'un groupe" },
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "status", "is": "one_of", "value": ["customer", "prospect"] },
            { "type": "related", "relation": "parent", "quantity": "some", "matching": "all",
              "conditions": [{ "type": "field", "field": "name", "is": "is", "value": "groupe d'ici" }] },
        ] } });
    let guard = ada.ok("POST", "/guards", guard).await;
    let view = json!({ "key": "of_a_group", "object": "account", "labels": { "fr": "D'un groupe" },
        "guard": guard["key"], "columns": ["name", "size", "parent_id__name", "assigned_user_id__name"] });
    ada.ok("POST", "/feed/views", view).await;
    expose(
        &ada,
        &[
            ("account", &[]),
            ("contact", &[]),
            ("user", &["people.name"]),
        ],
    )
    .await;

    let all = ["accounts.read", "contacts.read"];
    let mut seen = Vec::new();
    for (name, person) in [("Ada", &ada), ("Bob", &bob), ("Zoe", &zoe)] {
        let (program, _) = reader(person, name, &all).await;
        let reports = enter(&db, &pool, company, person).await;
        seen.push(same(&reports, &program).await);
        let accounts = read(&reports, "account").await.len();
        assert_eq!(accounts, if name == "Ada" { 4 } else { 2 }, "{name}");
    }
    assert!(seen[0] > seen[1] && seen[1] > 0, "{seen:?}");
    // Without the right on the contacts, they are as if there were none.
    let (program, _) = reader(&max, "Max", &["accounts.read"]).await;
    let of_max = enter(&db, &pool, company, &max).await;
    same(&of_max, &program).await;

    // Whoever reads cannot say that they are someone else, nor go anywhere else.
    let reports = enter(&db, &pool, company, &bob).await;
    let sql = format!("SET app.actor = 'user:{of_zoe}'");
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(&reports)
        .await
        .unwrap();
    assert_eq!(read(&reports, "account").await.len(), 2);
    for sql in [
        "SELECT * FROM kernel.members",
        "SELECT kernel.reader_allows('admin')",
        "SELECT schemas.values_below('a', '{}')",
        "SET SESSION AUTHORIZATION crm",
        "CREATE VIEW report.x AS SELECT 1",
        "CREATE TABLE report.x ()",
        "CREATE TEMPORARY TABLE x ()",
        "DELETE FROM account",
    ] {
        assert!(
            ["42501", "25006", "55000"].contains(&refused(&reports, sql).await.as_str()),
            "{sql}"
        );
    }
    let entry = db
        .report_entry(company, of_bob, SECRET)
        .await
        .unwrap()
        .unwrap();
    for database in [pool.connect_options().get_database().unwrap(), "postgres"] {
        let elsewhere = options(&pool, &entry).database(database);
        let refused = PgPoolOptions::new().connect_with(elsewhere).await;
        assert!(refused.is_err(), "{database}");
    }
    assert!(!entry.role.contains("bob"));

    // What they may see is asked each time.
    let less = json!({ "name": "Own", "scopes": {}, "permissions": ["contacts.read"] });
    ada.ok("PUT", &format!("/roles/{}", id(&own)), less).await;
    let reports = enter(&db, &pool, company, &bob).await;
    assert!(read(&reports, "account").await.is_empty());
    assert!(read(&reports, "of_a_group").await.is_empty());
    assert!(!read(&reports, "people").await.is_empty());
}

/// What follows a change and that nobody waits for.
async fn work(db: &Db) {
    let dispatcher = registry().dispatcher(db.clone());
    dispatcher.run_pending().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn the_views_follow_the_settings(pool: PgPool) {
    let db = db(&pool).await;
    let (company, ada) = tenant(&db, &app(&db), "Tenant", "ada@example.com").await;
    let reports = || enter(&db, &pool, company, &ada);
    work(&db).await;
    assert!(views(&reports().await).await.is_empty());
    expose(&ada, &[("account", &[])]).await;
    let before = columns(&reports().await, "account").await;
    ada.create("Un", None).await;
    assert_eq!(read(&reports().await, "account").await.len(), 1);

    // A field that comes, then that goes: nobody waits, even for a report being read.
    let long = reports().await;
    let mut reading = long.begin().await.unwrap();
    sqlx::raw_sql("SELECT * FROM account")
        .execute(&mut *reading)
        .await
        .unwrap();
    let fields = schema_of(&ada, "accounts").await;
    let size = field("size", "Effectif", "number");
    let size = ada.ok("POST", &fields, size).await;
    let after = columns(&reports().await, "account").await;
    assert!(after.contains(&"size".to_owned()) && before.iter().all(|one| after.contains(one)));
    let path = format!("{fields}/{}", id(&size));
    ada.ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    ada.ok("DELETE", &path, Value::Null).await;
    assert_eq!(columns(&reports().await, "account").await, before);

    // What is unticked goes, and comes back.
    let shown = ada.ok("GET", "/feed/exposure", Value::Null).await;
    let all = shown["objects"].as_array().unwrap().iter();
    let account = { all }.find(|one| one["object"] == "account").unwrap();
    let keys = account["columns"].as_array().unwrap().iter();
    let keys: Vec<_> = keys.filter_map(|one| one["key"].as_str()).collect();
    let (out, kept): (Vec<_>, Vec<_>) = keys.into_iter().partition(|key| *key == "account.status");
    let input = json!({ "objects": [{ "object": "account", "included": kept, "excluded": out }] });
    ada.ok("PUT", "/feed/exposure", input).await;
    assert!(
        !columns(&reports().await, "account")
            .await
            .contains(&"status".to_owned())
    );
    ada.ok("PUT", "/feed/exposure", json!({ "objects": [] }))
        .await;
    assert!(views(&reports().await).await.is_empty());
    expose(&ada, &[("account", &["account.status"])]).await;
    assert!(
        columns(&reports().await, "account")
            .await
            .contains(&"status".to_owned())
    );

    // Whatever takes them away, they come back.
    let inside = inside(&pool, "Tenant").await;
    sqlx::raw_sql("SELECT kernel.drop_reports()")
        .execute(&inside)
        .await
        .unwrap();
    db.report_entry(company, me(&ada).await, SECRET)
        .await
        .unwrap();
    ada.create("Deux", None).await;
    work(&db).await;
    assert_eq!(read(&reports().await, "account").await.len(), 2);

    // Who is no longer there reads nothing, whatever they still have open.
    let role = json!({ "name": "Reader", "permissions": ["accounts.read"] });
    let role = ada.ok("POST", "/roles", role).await;
    let bob = join_as(&ada, "bob", &role["id"]).await;
    let still = enter(&db, &pool, company, &bob).await;
    assert_eq!(read(&still, "account").await.len(), 2);
    let of_bob = me(&bob).await;
    ada.ok("DELETE", &format!("/users/{of_bob}"), Value::Null)
        .await;
    assert!(read(&still, "account").await.is_empty());
    assert!(db.report_entry(company, of_bob, SECRET).await.is_err());
}

#[sqlx::test(migrations = false)]
async fn a_copy_and_a_backup_have_their_own(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    both(&recette).await;
    conditions(&recette, true).await;
    expose(&recette, &[(DEAL, &[]), ("account", &[])]).await;
    let seller = json!({ "name": "Seller", "permissions":
        ["accounts.write", "m_sales:deal.write", "feed.read", "api.create_key"] });
    let seller = recette.ok("POST", "/roles", seller).await;
    let bob = join_as(&recette, "bob", &seller["id"]).await;
    close(&recette).await;
    let account = json!({ "name": "Un", "status": "customer",
        "specializations": { "terms": { "payment": "30 jours", "discount": 2 } } });
    recette.ok("POST", "/accounts", account).await;
    let deal = json!({ "name": "Toit", "assigned_user_id": null });
    recette.ok("POST", DEALS, deal).await;
    work(&db).await;

    // The table with rights of its own is for who has them.
    let id = copy["id"].as_str().unwrap().parse().unwrap();
    let of_claire = enter(&db, &pool, id, &recette).await;
    let all = [
        "accounts.read",
        "m_sales:deal.read",
        "m_sales:base__accounts__terms.read",
    ];
    let (program, _) = reader(&recette, "Excel", &all).await;
    same(&of_claire, &program).await;
    let apart: Vec<_> = views(&of_claire).await.into_iter().collect();
    let apart = apart.iter().find(|name| name.ends_with("terms")).unwrap();
    assert_eq!(read(&of_claire, apart).await.len(), 1);
    let of_bob = enter(&db, &pool, id, &bob).await;
    assert!(read(&of_bob, apart).await.is_empty());
    assert_eq!(read(&of_bob, "account").await.len(), 1);
    of_bob.close().await;

    // The settings go to the production, that has its own records.
    let claire = &norelia.client;
    claire.create("Production", None).await;
    put(claire, &copy, 2).await;
    work(&db).await;
    let there = enter(&db, &pool, norelia.id, claire).await;
    let (program, _) = reader(claire, "Excel", &all).await;
    assert!(same(&there, &program).await > 0);
    there.close().await;

    // So do those of a backup: the settings of before exposed nothing.
    let shown = claire.ok("GET", BACKUPS, Value::Null).await;
    let first = shown.as_array().or(shown["items"].as_array()).unwrap()[0].clone();
    go_back(claire, &first).await;
    work(&db).await;
    let there = enter(&db, &pool, norelia.id, claire).await;
    assert!(views(&there).await.is_empty());
}
