//! The number of a company, its VAT number and postal codes, as each country
//! writes them.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db, inside};

const NUMBER: &str = "registration_number";

/// Field to blame, then what the screens tell about it.
fn refusal((status, body): (StatusCode, Value)) -> Value {
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let error = &body["error"];
    assert_eq!(error["reason"], "off_format", "{error}");
    assert_eq!(error["kind"], error["field"]);
    json!([
        error["field"],
        error["country"],
        error["fault"],
        error["kept"],
        error["example"]
    ])
}

fn account(country: Value, number: Value, vat_number: Value) -> Value {
    json!({ "name": "Brasserie du Port", "status": "prospect", "country": country,
            "registration_number": number, "vat_number": vat_number })
}

async fn made(client: &Client, input: Value) -> Value {
    client.ok("POST", "/accounts", input).await
}

fn path(record: &Value) -> String {
    format!("/accounts/{}", record["id"].as_str().unwrap())
}

/// Changes some fields and leaves the others as they are.
async fn change(client: &Client, record: &Value, more: Value) -> (StatusCode, Value) {
    let now = client.ok("GET", &path(record), Value::Null).await;
    let mut input = json!({});
    for key in ["name", "status", "country", NUMBER, "vat_number", "website"] {
        input[key] = more.get(key).unwrap_or(&now[key]).clone();
    }
    let body = json!({ "version": now["version"], "account": input });
    client.send("PUT", &path(record), body).await
}

/// Goes around the program, as what was typed before it knew the formats.
async fn formerly(pool: &PgPool, sql: &'static str) {
    let mut tx = inside(pool, "Tenant").await.begin().await.unwrap();
    let context = "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                          set_config('app.actor', 'migration', true)";
    sqlx::query(context).execute(&mut *tx).await.unwrap();
    sqlx::query(sql).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn the_country_of_an_account_tells_how_its_numbers_are_written(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let refused = async |country: &str, number: Value, vat_number: Value| {
        let input = account(json!(country), number, vat_number);
        refusal(client.send("POST", "/accounts", input).await)
    };
    assert_eq!(
        refused("FR", json!("732 829 32"), Value::Null).await,
        json!([NUMBER, "FR", "form", false, "732 829 320"])
    );
    assert_eq!(
        refused("fr", json!("732 829 321"), Value::Null).await,
        json!([NUMBER, "FR", "check_digit", false, "732 829 320"])
    );
    assert_eq!(
        refused("FR", json!("732 829 320"), json!("BE0400123416")).await,
        json!(["vat_number", "FR", "form", false, "FR44 732829320"])
    );
    assert_eq!(
        refused("BE", json!("732 829 320"), Value::Null).await,
        json!([NUMBER, "BE", "form", false, "0400.123.416"])
    );
    let empty = made(&client, account(json!("FR"), json!(" "), Value::Null)).await;
    assert_eq!(
        (&empty[NUMBER], &empty["country"]),
        (&Value::Null, &json!("FR"))
    );
    let input = account(json!("FR"), json!("732 829 320"), json!("FR44 732829320"));
    let french = made(&client, input).await;
    assert_eq!(
        (&french[NUMBER], &french["vat_number"]),
        (&json!("732829320"), &json!("FR44732829320"))
    );
    let input = account(json!("BE"), json!("0400.123.416"), json!("BE0400123416"));
    let belgian = made(&client, input).await;
    assert_eq!(belgian[NUMBER], "0400123416");
    assert_eq!(belgian["off_format"], json!([]));

    let unknown = account(json!("ZZ"), Value::Null, Value::Null);
    let (_, answer) = client.send("POST", "/accounts", unknown).await;
    assert_eq!(answer["error"]["field"], "country");
    assert_eq!(answer["error"]["reason"], "unknown_country");
    // They are found as people write them, whatever is kept.
    for search in ["732%20829%20320", "732829", "0400.123"] {
        let found = client.get(&format!("/accounts?search={search}")).await.1;
        assert_eq!(found["total"], 1, "{search}");
    }
    assert_eq!(client.get("/accounts?search=.").await.1["total"], 0);
}

#[sqlx::test(migrations = false)]
async fn without_a_known_format_nothing_is_checked(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    for country in [Value::Null, json!("GH")] {
        let input = account(country, json!("AB 1234"), json!("n/a"));
        let kept = made(&client, input).await;
        assert_eq!(
            (&kept[NUMBER], &kept["vat_number"]),
            (&json!("AB 1234"), &json!("n/a"))
        );
        assert_eq!(kept["off_format"], json!([]));
    }
    // As the accounts made before there was a country.
    let former = json!({ "name": "Atelier Brun", "status": "prospect", NUMBER: "AB 1234" });
    let former = made(&client, former).await;
    assert_eq!(former["country"], Value::Null);
    let (status, body) = change(&client, &former, json!({ NUMBER: "AB 12" })).await;
    assert_eq!((status, &body[NUMBER]), (StatusCode::OK, &json!("AB 12")));
    // Checked as soon as it has one.
    let answer = change(&client, &former, json!({ "country": "FR" })).await;
    assert_eq!(
        refusal(answer),
        json!([NUMBER, "FR", "form", true, "732 829 320"])
    );
}

#[sqlx::test(migrations = false)]
async fn another_country_checks_the_numbers_again(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let input = account(json!("FR"), json!("732829320"), json!("FR44732829320"));
    let made = made(&client, input).await;
    let to = async |more: Value| change(&client, &made, more).await;
    // Neither was touched.
    assert_eq!(
        refusal(to(json!({ "country": "BE" })).await),
        json!([NUMBER, "BE", "form", true, "0400.123.416"])
    );
    let number = json!({ "country": "BE", NUMBER: "0400.123.416" });
    assert_eq!(
        refusal(to(number).await),
        json!(["vat_number", "BE", "form", true, "BE0400123416"])
    );
    let now = client.ok("GET", &path(&made), Value::Null).await;
    assert_eq!(
        (&now["version"], &now["country"]),
        (&json!(1), &json!("FR"))
    );
    let right = json!({ "country": "BE", NUMBER: "0400.123.416", "vat_number": "" });
    let (status, body) = to(right).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body[NUMBER], "0400123416");
    // The same number, written in another way, changes nothing.
    let (_, body) = to(json!({ NUMBER: "0400 123 416" })).await;
    assert_eq!(body["version"], 2);

    let history = format!("{}/history", path(&made));
    let history = client.ok("GET", &history, Value::Null).await;
    assert_eq!(history.as_array().unwrap().len(), 2);
    let updated = &history[0]["changes"][0];
    assert_eq!(history[0]["kind"], "account.updated");
    assert_eq!(updated["before"]["country"], "FR");
    assert_eq!(updated["after"]["country"], "BE");
    let past = history[1]["occurred_at"].as_str().unwrap();
    let past = format!("{}?at={past}", path(&made));
    let past = client.ok("GET", &past, Value::Null).await;
    assert_eq!(
        (&past["country"], &past[NUMBER]),
        (&json!("FR"), &json!("732829320"))
    );
    // Nothing to respect any more.
    assert_eq!(to(json!({ "country": null })).await.0, StatusCode::OK);
}

#[sqlx::test(migrations = false)]
async fn a_former_wrong_number_stays(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let input = account(Value::Null, json!("732 829 32"), json!("n/a"));
    let made = made(&client, input).await;
    formerly(&pool, "UPDATE accounts.accounts SET country = 'FR'").await;
    let read = client.ok("GET", &path(&made), Value::Null).await;
    assert_eq!(read["off_format"], json!([NUMBER, "vat_number"]));
    let (status, body) = change(&client, &made, json!({ "name": "Brasserie du Quai" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (&body[NUMBER], &body["vat_number"]),
        (&json!("732 829 32"), &json!("n/a"))
    );
    // Only what changes is checked.
    let answer = change(&client, &made, json!({ NUMBER: "732 829" })).await;
    assert_eq!(
        refusal(answer),
        json!([NUMBER, "FR", "form", false, "732 829 320"])
    );
    let (status, body) = change(&client, &made, json!({ NUMBER: "732 829 320" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["off_format"], json!(["vat_number"]));
}

#[sqlx::test(migrations = false)]
async fn a_postal_code_follows_the_country_of_its_address(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    // The account is in Belgium: this changes nothing for its addresses.
    let account = made(&client, account(json!("BE"), Value::Null, Value::Null)).await;
    let all = format!("{}/addresses", path(&account));
    let address = |country: &str, code: Value| {
        json!({ "kind": "billing", "line1": "1 rue", "city": "Marseille",
                "country": country, "postal_code": code })
    };
    let add =
        async |country: &str, code: Value| client.send("POST", &all, address(country, code)).await;
    assert_eq!(
        refusal(add("FR", json!("1300")).await),
        json!(["postal_code", "FR", "form", false, "13001"])
    );
    let (_, french) = add("FR", json!("13 001")).await;
    assert_eq!(french["postal_code"], "13001");
    assert_eq!(
        add("GB", json!("ec1a1bb")).await.1["postal_code"],
        "EC1A 1BB"
    );
    assert_eq!(add("GH", json!("GA-184")).await.1["postal_code"], "GA-184");
    assert_eq!(add("FR", Value::Null).await.0, StatusCode::CREATED);

    let one = format!("{all}/{}", french["id"].as_str().unwrap());
    let put = async |input: Value| client.send("PUT", &one, input).await;
    assert_eq!(
        refusal(put(address("GB", json!("13001"))).await),
        json!(["postal_code", "GB", "form", true, "EC1A 1BB"])
    );
    // An old one stays, and the rest can change.
    formerly(
        &pool,
        "UPDATE accounts.addresses SET postal_code = 'Marseille 1er' WHERE postal_code = '13001'",
    )
    .await;
    let read = client.ok("GET", &path(&account), Value::Null).await;
    assert_eq!(read["addresses"][0]["off_format"], json!(["postal_code"]));
    let mut moved = address("FR", json!("Marseille 1er"));
    moved["line1"] = json!("2 rue");
    let (status, body) = put(moved).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (&body["line1"], &body["postal_code"]),
        (&json!("2 rue"), &json!("Marseille 1er"))
    );
    let answer = put(address("FR", json!("Marseille"))).await;
    assert_eq!(
        refusal(answer),
        json!(["postal_code", "FR", "form", false, "13001"])
    );
}

#[sqlx::test(migrations = false)]
async fn the_country_of_an_account_is_a_field_like_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    for country in [json!("FR"), json!("BE"), Value::Null] {
        made(&client, account(country, Value::Null, Value::Null)).await;
    }
    let france = json!({ "type": "field", "field": "country", "is": "is", "value": "FR" });
    let guard = json!({ "labels": { "fr": "En France" }, "object": "account",
                        "definition": { "matching": "all", "conditions": [france] } });
    client.ok("POST", "/guards", guard).await;
    let met = client
        .ok("GET", "/accounts?guard=en_france", Value::Null)
        .await;
    assert_eq!(met["total"], 1);
    assert_eq!(met["items"][0]["country"], "FR");

    let places = json!({ "information": [{ "type": "information", "key": "country" }] });
    let widget = json!({ "labels": { "fr": "Pays" }, "component": "details", "object": "account",
                         "definition": { "places": places } });
    client.ok("POST", "/widgets", widget).await;
}
