//! The main address of an account, ticked by hand.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db, inside};

fn address(city: &str, is_primary: bool) -> Value {
    json!({ "kind": "billing", "line1": "1 rue X", "city": city, "country": "FR",
            "is_primary": is_primary })
}

async fn add(client: &Client, account: &str, input: Value) -> String {
    let path = format!("{account}/addresses");
    let added = client.ok("POST", &path, input).await;
    format!("{path}/{}", added["id"].as_str().unwrap())
}

/// The cities of the main ones.
async fn primary(client: &Client, account: &str) -> Vec<String> {
    let account = client.ok("GET", account, Value::Null).await;
    let addresses = account["addresses"].as_array().unwrap().iter();
    addresses
        .filter(|address| address["is_primary"] == true)
        .map(|address| address["city"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn an_account_has_one_main_address_at_most(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let account = format!("/accounts/{}", client.create("Brasserie", None).await);
    let other = format!("/accounts/{}", client.create("Bar", None).await);
    let nobody = Vec::<String>::new();

    // Not even the only one, unless someone says so.
    let unsaid = json!({ "kind": "billing", "line1": "1 rue X", "city": "Lyon", "country": "FR" });
    let lyon = add(&client, &account, unsaid).await;
    assert_eq!(primary(&client, &account).await, nobody);
    client.ok("PUT", &lyon, address("Lyon", true)).await;
    assert_eq!(primary(&client, &account).await, ["Lyon"]);
    add(&client, &other, address("Brest", true)).await;
    assert_eq!(primary(&client, &account).await, ["Lyon"]);

    // Another one takes its place: both changes are in the same event.
    let before = client.ok("GET", &account, Value::Null).await;
    let nantes = add(&client, &account, address("Nantes", true)).await;
    assert_eq!(primary(&client, &account).await, ["Nantes"]);
    client.ok("PUT", &lyon, address("Lyon", true)).await;
    assert_eq!(primary(&client, &account).await, ["Lyon"]);
    let history = format!("{account}/history");
    let history = client.ok("GET", &history, Value::Null).await;
    let told = |event: &Value| -> Vec<Value> {
        let changes = event["changes"].as_array().unwrap().iter();
        let primary = |row: &Value| row["is_primary"].clone();
        changes
            .map(|change| {
                assert_eq!(change["table_name"], "accounts.addresses");
                let (before, after) = (&change["before"], &change["after"]);
                json!([after["city"], primary(before), primary(after)])
            })
            .collect()
    };
    assert_eq!(history[0]["kind"], "account.address_updated");
    assert_eq!(
        told(&history[0]),
        [json!(["Nantes", true, false]), json!(["Lyon", false, true])]
    );
    assert_eq!(history[1]["kind"], "account.address_added");
    assert_eq!(
        told(&history[1]),
        [json!(["Lyon", true, false]), json!(["Nantes", null, true])]
    );
    // As it was before Nantes.
    let at = history[2]["occurred_at"].as_str().unwrap();
    let past = format!("{account}?at={at}");
    assert_eq!(client.ok("GET", &past, Value::Null).await, before);

    // Without any, and nothing takes its place.
    client.ok("PUT", &lyon, address("Lyon", false)).await;
    assert_eq!(primary(&client, &account).await, nobody);
    client.ok("PUT", &nantes, address("Nantes", true)).await;
    client.ok("DELETE", &nantes, Value::Null).await;
    assert_eq!(primary(&client, &account).await, nobody);
    assert_eq!(primary(&client, &other).await, ["Brest"]);

    // Refused, it leaves the main one as it was.
    client.ok("PUT", &lyon, address("Lyon", true)).await;
    let path = format!("{account}/addresses");
    let mut wrong = address("Paris", true);
    wrong["country"] = json!("ZZ");
    assert_eq!(client.status("POST", &path, wrong).await, 422);
    let said = json!({ "kind": "billing", "line1": "1", "city": "Paris", "country": "FR",
                       "is_primary": "yes" });
    assert_eq!(client.status("POST", &path, said).await, 422);
    assert_eq!(primary(&client, &account).await, ["Lyon"]);

    // The database refuses a second one too.
    let database = inside(&pool, "Tenant").await;
    let index: String = sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes WHERE indexname = 'addresses_primary_idx'",
    )
    .fetch_one(&database)
    .await
    .unwrap();
    assert!(index.starts_with("CREATE UNIQUE INDEX"), "{index}");
}

#[sqlx::test(migrations = false)]
async fn several_people_choose_at_the_same_time(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let account = format!("/accounts/{}", client.create("Brasserie", None).await);
    let lyon = add(&client, &account, address("Lyon", false)).await;
    let nantes = add(&client, &account, address("Nantes", false)).await;
    let path = format!("{account}/addresses");
    for _ in 0..10 {
        let done = tokio::join!(
            client.status("PUT", &lyon, address("Lyon", true)),
            client.status("PUT", &nantes, address("Nantes", true)),
            client.status("POST", &path, address("Brest", true)),
            client.status("PUT", &lyon, address("Lyon", false)),
        );
        assert_eq!(done, (200, 200, 201, 200));
        assert!(primary(&client, &account).await.len() <= 1);
    }
}
