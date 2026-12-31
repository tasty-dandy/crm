//! How the data is arranged, as told to the screen of the objects.

use std::collections::HashMap;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{app, client, db, inside};

fn table<'a>(structure: &'a Value, key: &str) -> &'a Value {
    let tables = structure["tables"].as_array().unwrap();
    tables.iter().find(|table| table["key"] == key).unwrap()
}

#[sqlx::test(migrations = false)]
async fn the_structure_is_that_of_the_database(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let structure = client.ok("GET", "/structure", Value::Null).await;

    // For people, one module.
    assert_eq!(structure["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(structure["blocks"][0]["names"]["fr"], "Module de base");
    let accounts = table(&structure, "accounts.accounts");
    assert_eq!(accounts["names"]["de"], "Firmen");
    assert_eq!(accounts["target"], "accounts");
    let industry = &accounts["fields"][3];
    assert_eq!(industry["kind"], "value");
    assert_eq!(industry["target"]["fr"], "Secteur d'activité");

    let mut tenant = inside(&pool, "Tenant").await.acquire().await.unwrap();
    let columns: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT table_schema || '.' || table_name, column_name, is_nullable = 'NO'
         FROM information_schema.columns",
    )
    .fetch_all(&mut *tenant)
    .await
    .unwrap();
    let lists: Vec<(String, bool, sqlx::types::Json<Value>)> =
        sqlx::query_as("SELECT key, tree, labels FROM schemas.lists")
            .fetch_all(&mut *tenant)
            .await
            .unwrap();
    let mut told = 0;
    for table in structure["tables"].as_array().unwrap() {
        let key = table["key"].as_str().unwrap();
        let is_list = table["kind"] == "list";
        let name = if is_list { "schemas.list_values" } else { key };
        for field in table["fields"].as_array().unwrap() {
            let column = columns.iter().find(|c| c.0 == name && field["key"] == c.1);
            let (.., required) = column.unwrap_or_else(|| panic!("{key}: {field}"));
            assert_eq!(field["required"], *required, "{key}: {field}");
        }
        if is_list {
            let (_, tree, labels) = lists.iter().find(|list| list.0 == key).unwrap();
            assert_eq!(table["names"], labels.0);
            assert_eq!(table["values"]["tree"], *tree);
            let path = table["values"]["path"].as_str().unwrap();
            client.ok("GET", path, Value::Null).await;
            client.ok("GET", &format!("{path}/uses"), Value::Null).await;
            told += 1;
        }
    }
    assert_eq!(told, lists.len());
}

#[sqlx::test(migrations = false)]
async fn links_lead_from_a_table_to_another(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let structure = client.ok("GET", "/structure", Value::Null).await;
    let links = structure["links"].as_array().unwrap();
    let links: HashMap<_, _> = links
        .iter()
        .map(|link| {
            let ends = json!([link["kind"], link["from"], link["to"], link["required"]]);
            (link["key"].as_str().unwrap(), ends)
        })
        .collect();
    let (accounts, contacts) = ("accounts.accounts", "contacts.contacts");
    let addresses = "accounts.addresses";
    assert_eq!(
        links["accounts.accounts.industry"],
        json!(["column", accounts, "accounts.industries", false])
    );
    assert_eq!(
        links["accounts.addresses.account_id"],
        json!(["part", addresses, accounts, true])
    );
    assert_eq!(
        links["accounts.addresses.kind"],
        json!(["column", addresses, "accounts.address_types", true])
    );
    assert_eq!(
        links["contacts.links"],
        json!(["relation", contacts, accounts, false])
    );
    let kinds = [accounts, addresses, contacts, "contacts.emails"]
        .map(|key| table(&structure, key)["kind"].clone());
    assert_eq!(json!(kinds), json!(["object", "part", "object", "part"]));
    // A link holds fields too, and tenants add theirs.
    let link = table(&structure, "contacts.links");
    assert_eq!(
        (&link["kind"], &link["target"]),
        (&json!("relation"), &json!("contacts.links"))
    );
    assert_eq!(link["fields"][0]["key"], "job_title");
    for key in [addresses, "contacts.emails", "contacts.phones"] {
        assert_eq!(table(&structure, key)["target"], key);
    }
    // Members are not in one of these tables.
    assert!(!links.contains_key("accounts.accounts.assigned_user_id"));
}

#[sqlx::test(migrations = false)]
async fn what_is_used_is_counted(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let counts = "/schemas/tables/accounts/counts";
    assert_eq!(client.ok("GET", counts, Value::Null).await, json!({}));
    let schema = client
        .ok("PUT", "/schemas/tables/accounts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let field = |key: &str| json!({ "key": key, "labels": { "fr": key }, "type": "number" });
    let size = client.ok("POST", &fields, field("size")).await;
    let floors = client.ok("POST", &fields, field("floors")).await;
    let industry = json!({ "labels": { "fr": "Commerce" }, "parent_id": null });
    let industries = client.ok("POST", "/accounts/industries", industry).await;
    let types = client
        .ok("GET", "/accounts/address-types", Value::Null)
        .await;
    for (name, extended) in [("A", json!({ "size": 3 })), ("B", json!({}))] {
        let account = json!({ "name": name, "status": "prospect", "extended": extended,
                              "industry": industries[0]["key"] });
        let account = client.ok("POST", "/accounts", account).await;
        let address = json!({ "kind": "billing", "line1": "1 rue", "city": "Nantes",
                              "country": "FR" });
        let path = format!("/accounts/{}/addresses", account["id"].as_str().unwrap());
        client.ok("POST", &path, address).await;
    }
    let id = |value: &Value| value["id"].as_str().unwrap().to_owned();
    assert_eq!(
        client.ok("GET", counts, Value::Null).await,
        json!({ id(&size): 1, id(&floors): 0 })
    );
    let uses = async |path: &str| client.ok("GET", &format!("{path}/uses"), Value::Null).await;
    let accounts =
        |count: i64| json!([{ "table": "accounts.accounts", "count": count, "with_parts": count }]);
    assert_eq!(
        uses("/accounts/industries").await,
        json!({ id(&industries[0]): accounts(2) })
    );
    assert_eq!(
        uses("/accounts/address-types").await,
        json!({ id(&types[0]): accounts(2) })
    );
    let unknown = client.get("/schemas/tables/x/counts").await.0;
    assert_eq!(unknown, StatusCode::NOT_FOUND);
}
