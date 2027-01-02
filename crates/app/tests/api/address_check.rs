//! The service of the CRM that finds addresses: what it is asked, what is kept of it, and
//! what a company chooses instead.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::services::Url;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::{norelia, open};
use crate::common::{Client, app_with, client, db, secret_key};
use crate::modules::{refusal, why};

const SERVICE: &str = "crm:find_address";
const FILLS: &str = "/services/fills";
const FILL: &str = "/services/fills/accounts.addresses";

/// Stands in for the public service, on this machine.
#[derive(Clone, Default)]
struct Site {
    received: Arc<Mutex<Vec<String>>>,
    refuses: Arc<Mutex<Option<StatusCode>>>,
}

async fn answer(State(site): State<Site>, request: Request) -> Response {
    site.received
        .lock()
        .unwrap()
        .push(format!("{} {}", request.method(), request.uri()));
    if let Some(status) = *site.refuses.lock().unwrap() {
        return status.into_response();
    }
    axum::Json(json!({ "type": "FeatureCollection", "features": [{
        "type": "Feature",
        "geometry": { "type": "Point", "coordinates": [2.3308, 48.8693] },
        "properties": { "type": "housenumber", "name": "12 Rue de la Paix", "postcode": "75002",
                        "city": "Paris", "citycode": "75102", "score": 0.97 } }] }))
    .into_response()
}

/// The CRM, asking this machine.
async fn finding(db: &Db) -> (Site, Router) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/geocodage/", listener.local_addr().unwrap());
    let site = Site::default();
    let app = Router::new().fallback(answer).with_state(site.clone());
    tokio::spawn(async move { axum::serve(listener, app).await });
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let oidc = Oidc::new(config).unwrap();
    let app = app_with(db, oidc.finding_addresses_at(Url::parse(&url).unwrap()));
    (site, app)
}

async fn start(db: &Db) -> (Site, Client) {
    let (site, app) = finding(db).await;
    let client = client(db, &app, "Norélia").await;
    (site, client)
}

async fn search(client: &Client, text: &str) -> (StatusCode, Value) {
    let path = format!("{FILL}/search");
    client.send("POST", &path, json!({ "text": text })).await
}

#[sqlx::test(migrations = false)]
async fn an_address_is_found_then_kept_with_its_place(pool: PgPool) {
    let db = db(&pool).await;
    let (site, client) = start(&db).await;
    let fills = client.ok("GET", FILLS, Value::Null).await;
    assert_eq!(fills[0]["service"], SERVICE);
    assert_eq!(fills[0]["countries"], json!(["FR"]));

    let (status, found) = search(&client, " 12 rue de la paix paris ").await;
    assert_eq!(status, 200, "{found}");
    let fields = json!({ "line1": "12 Rue de la Paix", "postal_code": "75002", "city": "Paris",
                         "is_verified": true, "latitude": 48.8693, "longitude": 2.3308 });
    assert_eq!(
        found,
        json!([{ "title": "12 Rue de la Paix, 75002, Paris", "fields": fields, "extended": {} }])
    );
    // Only the address leaves, and nothing when there is not enough.
    assert_eq!(search(&client, "12").await.1, json!([]));
    assert_eq!(
        *site.received.lock().unwrap(),
        ["GET /geocodage/search?q=12+rue+de+la+paix+paris&limit=5"]
    );

    let account = client.create("Brasserie", None).await;
    let path = format!("/accounts/{account}/addresses");
    let mut input = fields;
    input["kind"] = json!("billing");
    input["country"] = json!("FR");
    let kept = client.ok("POST", &path, input.clone()).await;
    assert_eq!(kept["is_verified"], true);
    assert_eq!(kept["latitude"], 48.8693);
    let path = format!("{path}/{}", kept["id"].as_str().unwrap());

    // A program that knows nothing of it only loses it by writing another address.
    for key in ["is_verified", "latitude", "longitude"] {
        input.as_object_mut().unwrap().remove(key);
    }
    input["line2"] = json!("Bât. B");
    let kept = client.ok("PUT", &path, input.clone()).await;
    assert_eq!(
        (&kept["is_verified"], &kept["longitude"]),
        (&json!(true), &json!(2.3308))
    );
    input["line1"] = json!("14 rue de la Paix");
    let kept = client.ok("PUT", &path, input.clone()).await;
    assert_eq!(
        (&kept["is_verified"], &kept["longitude"]),
        (&json!(false), &Value::Null)
    );

    input["is_verified"] = json!(true);
    input["latitude"] = json!(91);
    let answer = client.send("PUT", &path, input).await;
    assert_eq!(why(&answer), refusal(422, "latitude", "out_of_range"));
}

#[sqlx::test(migrations = false)]
async fn what_the_service_does_not_understand_is_no_failure(pool: PgPool) {
    let db = db(&pool).await;
    let (site, client) = start(&db).await;
    let refuse = |status| *site.refuses.lock().unwrap() = Some(status);
    refuse(StatusCode::BAD_REQUEST);
    assert_eq!(search(&client, "12 rue").await, (StatusCode::OK, json!([])));
    refuse(StatusCode::SERVICE_UNAVAILABLE);
    let (status, body) = search(&client, "12 rue").await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["reason"], "service_refuses");
}

#[sqlx::test(migrations = false)]
async fn a_company_can_do_without_it(pool: PgPool) {
    let db = db(&pool).await;
    let (site, app) = finding(&db).await;
    let mut norelia = norelia(&db).await;
    norelia.client.app = app;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let client = norelia.within(&copy);
    open(&client).await;
    let all = client.ok("GET", "/services", Value::Null).await;
    assert_eq!(all["native"][0]["name"], SERVICE);
    assert_eq!(
        all["native"][0]["category"]["fr"],
        "Validation d'adresse (RNVP)"
    );

    client.ok("DELETE", FILL, Value::Null).await;
    assert_eq!(client.ok("GET", FILLS, Value::Null).await, json!([]));
    assert_eq!(search(&client, "12 rue de la paix").await.0, 404);
    assert_eq!(client.status("DELETE", FILL, Value::Null).await, 404);
    assert!(site.received.lock().unwrap().is_empty());

    // Then takes it again, with what it wants of it.
    let wrong = json!({ "service": SERVICE, "fields": [{ "output": "town", "field": "city" }] });
    let answer = client.send("PUT", FILL, wrong).await;
    assert_eq!(why(&answer), refusal(422, "fields.city", "unknown_output"));
    let input = json!({ "service": SERVICE, "fields": [{ "output": "city", "field": "city" }] });
    client.ok("PUT", FILL, input).await;
    let (_, found) = search(&client, "12 rue de la paix").await;
    // What a service finds is verified, unless it says otherwise.
    assert_eq!(
        found[0]["fields"],
        json!({ "city": "Paris", "is_verified": true })
    );
}
