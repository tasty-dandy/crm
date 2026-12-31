//! What addresses are used for, chosen by each tenant.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db};

const TYPES: &str = "/accounts/address-types";

async fn types(client: &Client) -> Vec<Value> {
    let types = client.ok("GET", TYPES, Value::Null).await;
    types.as_array().unwrap().clone()
}

/// Labels of the active types, in order.
async fn labels(client: &Client) -> Vec<String> {
    let types = types(client).await;
    let active = types.iter().filter(|t| t["archived_at"].is_null());
    active
        .map(|t| t["labels"]["fr"].as_str().unwrap().to_owned())
        .collect()
}

async fn path(client: &Client, key: &str) -> String {
    let types = types(client).await;
    let found = types.iter().find(|t| t["key"] == key).unwrap();
    format!("{TYPES}/{}", found["id"].as_str().unwrap())
}

fn address(kind: &str) -> Value {
    json!({ "kind": kind, "line1": "1 rue X", "city": "Paris", "country": "FR" })
}

#[sqlx::test(migrations = false)]
async fn each_tenant_has_its_own_list(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let one = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let first = ["Facturation", "Livraison", "Autre"];
    assert_eq!(labels(&one).await, first);

    let head = json!({ "labels": { "fr": " Siège social " } });
    one.ok("POST", TYPES, head).await;
    assert_eq!(labels(&one).await.last().unwrap(), "Siège social");
    assert_eq!(labels(&two).await, first);

    // One name, one type.
    for (label, status) in [("siege SOCIAL", 409), ("Livraison", 409), (" ", 422)] {
        let body = json!({ "labels": { "fr": label } });
        assert_eq!(one.status("POST", TYPES, body).await, status, "{label}");
    }
    let other = path(&one, "other").await;
    let taken = json!({ "labels": { "fr": "facturation" } });
    assert_eq!(one.status("PUT", &other, taken).await, 409);
    let cased = json!({ "labels": { "fr": "AUTRE" } });
    one.ok("PUT", &other, cased.clone()).await;
    assert_eq!(two.status("PUT", &other, cased).await, 404);

    let mut order: Vec<Value> = types(&one).await.iter().map(|t| t["id"].clone()).collect();
    order.rotate_right(1);
    let put = json!({ "values": order });
    one.ok("PUT", &format!("{TYPES}/order"), put).await;
    assert_eq!(labels(&one).await[0], "Siège social");
    let stale = json!({ "values": order[1..] });
    let status = one.status("PUT", &format!("{TYPES}/order"), stale).await;
    assert_eq!(status, 409);

    // An address takes the types of its tenant only.
    let account = format!("/accounts/{}/addresses", one.create("A", None).await);
    one.ok("POST", &account, address("siege_social")).await;
    let account = format!("/accounts/{}/addresses", two.create("B", None).await);
    let status = two.status("POST", &account, address("siege_social")).await;
    assert_eq!(status, 422);

    // The key of a renamed type is not given twice.
    let head = path(&one, "siege_social").await;
    one.ok("PUT", &head, json!({ "labels": { "fr": "Bureau" } }))
        .await;
    let again = json!({ "labels": { "fr": "Siège social" } });
    one.ok("POST", TYPES, again).await;
    path(&one, "siege_social_2").await;
}

#[sqlx::test(migrations = false)]
async fn a_type_is_withdrawn_and_one_always_remains(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let account = format!("/accounts/{}", client.create("A", None).await);
    let addresses = format!("{account}/addresses");
    let kept = client.ok("POST", &addresses, address("billing")).await;
    let billing = path(&client, "billing").await;
    client
        .ok("POST", &format!("{billing}/archive"), Value::Null)
        .await;

    // Kept by the address that has it, no longer given to another.
    let status = client.status("POST", &addresses, address("billing")).await;
    assert_eq!(status, 422);
    let kept = format!("{addresses}/{}", kept["id"].as_str().unwrap());
    client.ok("PUT", &kept, address("billing")).await;
    client.ok("PUT", &kept, address("shipping")).await;
    assert_eq!(client.status("PUT", &kept, address("billing")).await, 422);
    let same = json!({ "labels": { "fr": "Facturation" } });
    assert_eq!(client.status("POST", TYPES, same).await, 409);

    // Used no more: it stays, and the past still reads.
    let status = client.status("DELETE", &billing, Value::Null).await;
    assert_eq!(status, 405);
    let events = client
        .ok("GET", &format!("{account}/history"), Value::Null)
        .await;
    // Saving the same address again is not an event.
    assert_eq!(events.as_array().unwrap().len(), 3);
    let at = events[1]["occurred_at"]
        .as_str()
        .unwrap()
        .replace('+', "%2B");
    let past = client
        .ok("GET", &format!("{account}?at={at}"), Value::Null)
        .await;
    assert_eq!(past["addresses"][0]["kind"], "billing");

    // One always remains.
    let other = path(&client, "other").await;
    client
        .ok("POST", &format!("{other}/archive"), Value::Null)
        .await;
    let last = path(&client, "shipping").await;
    let archive = format!("{last}/archive");
    assert_eq!(client.status("POST", &archive, Value::Null).await, 409);
    client.ok("DELETE", &kept, Value::Null).await;
    assert_eq!(client.status("POST", &archive, Value::Null).await, 409);
}
