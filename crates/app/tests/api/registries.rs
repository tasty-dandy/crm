//! The registries of services, allowed by whoever administers the CRM.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use crm_kernel::Db;
use crm_kernel::auth::{Oidc, OidcConfig};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::common::{Client, app_with, db, secret_key};

const PASSWORD: &str = "a long enough password";
pub const REGISTRIES: &str = "/auth/registries";
const KEY: &str = "ghp_the_key_of_the_registry";

fn digest(file: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(file)))
}

/// Stands in for a registry, on this machine.
#[derive(Clone, Default)]
pub struct FakeRegistry(Arc<Mutex<Inside>>);

#[derive(Default)]
struct Inside {
    /// `127.0.0.1:5000`
    site: String,
    /// The key that it asks for, if it does.
    key: Option<String>,
    /// By package then version. Several files make a package of something else.
    packages: BTreeMap<String, BTreeMap<String, Vec<Vec<u8>>>>,
    /// Sends something else than what the version says.
    spoils: bool,
    down: bool,
}

impl FakeRegistry {
    pub async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fake = Self::default();
        fake.0.lock().unwrap().site = listener.local_addr().unwrap().to_string();
        let site = Router::new().fallback(answer).with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, site).await });
        fake
    }

    pub fn site(&self) -> String {
        self.0.lock().unwrap().site.clone()
    }

    pub fn publish(&self, package: &str, version: &str, file: &[u8]) {
        self.publish_all(package, version, &[file]);
    }

    fn publish_all(&self, package: &str, version: &str, files: &[&[u8]]) {
        let files = files.iter().map(|file| file.to_vec()).collect();
        let mut inside = self.0.lock().unwrap();
        let package = inside.packages.entry(package.to_owned()).or_default();
        package.insert(version.to_owned(), files);
    }

    pub fn forget(&self, package: &str) {
        self.0.lock().unwrap().packages.remove(package);
    }

    pub fn stop(&self) {
        self.0.lock().unwrap().down = true;
    }

    pub fn asks_for(&self, key: Option<&str>) {
        self.0.lock().unwrap().key = key.map(str::to_owned);
    }
}

async fn answer(State(fake): State<FakeRegistry>, request: Request) -> Response {
    let fake = fake.0.lock().unwrap();
    if fake.down {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    let path = request.uri().path().to_owned();
    let pass = request.headers().get(header::AUTHORIZATION);
    let pass = pass.map(|pass| pass.to_str().unwrap().to_owned());
    if path.starts_with("/files/") {
        // Where the registry leads is not told its key.
        assert_eq!(pass, None);
    }
    if path == "/token" {
        // The key only comes here.
        let right = fake.key.as_ref().is_none_or(|key| {
            let both = BASE64_STANDARD.encode(format!("robot:{key}"));
            pass == Some(format!("Basic {both}"))
        });
        return match right {
            true => axum::Json(json!({ "token": "a-pass" })).into_response(),
            false => StatusCode::FORBIDDEN.into_response(),
        };
    }
    if path.starts_with("/v2/") && fake.key.is_some() && pass.as_deref() != Some("Bearer a-pass") {
        let site = &fake.site;
        let asked = format!(r#"Bearer realm="http://{site}/token",service="{site}""#);
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, asked)],
        )
            .into_response();
    }
    if path == "/v2/" {
        return StatusCode::OK.into_response();
    }
    let missing = || StatusCode::NOT_FOUND.into_response();
    let all = || {
        fake.packages
            .values()
            .flat_map(|package| package.values().flatten())
    };
    if let Some(wanted) = path.strip_prefix("/files/") {
        let Some(file) = all().find(|file| digest(file) == wanted) else {
            return missing();
        };
        let mut file = file.clone();
        if fake.spoils {
            file.push(0);
        }
        return file.into_response();
    }
    let path = path.strip_prefix("/v2/").unwrap();
    if let Some(package) = path.strip_suffix("/tags/list") {
        let Some(versions) = fake.packages.get(package) else {
            return missing();
        };
        // One by one, as if there were many.
        let query = request.uri().query().unwrap_or_default();
        let last = query.split('&').find_map(|one| one.strip_prefix("last="));
        let mut left = versions
            .keys()
            .filter(|tag| last.is_none_or(|last| tag.as_str() > last));
        let Some(first) = left.next() else {
            return axum::Json(json!({ "tags": null })).into_response();
        };
        let body = axum::Json(json!({ "name": package, "tags": [first] }));
        let next = format!("</v2/{package}/tags/list?last={first}>; rel=\"next\"");
        return match left.next() {
            Some(_) => ([(header::LINK, next)], body).into_response(),
            None => body.into_response(),
        };
    }
    if let Some((package, version)) = path.split_once("/manifests/") {
        let Some(files) = fake.packages.get(package).and_then(|all| all.get(version)) else {
            return missing();
        };
        let layer = |file: &Vec<u8>| {
            json!({
                "mediaType": "application/vnd.oci.image.layer.v1.tar",
                "digest": digest(file),
                "size": file.len(),
            })
        };
        let layers: Vec<_> = files.iter().map(layer).collect();
        return axum::Json(json!({ "schemaVersion": 2, "layers": layers })).into_response();
    }
    if let Some((_, wanted)) = path.split_once("/blobs/") {
        let place = format!("http://{}/files/{wanted}", fake.site);
        return (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, place)]).into_response();
    }
    missing()
}

/// The CRM, that reads registries of this machine if they can be private.
pub fn reading(db: &Db, private: bool) -> Router {
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let oidc = Oidc::new(config).unwrap();
    app_with(db, oidc.reading_private_registries(private))
}

/// The CRM that reads registries of this machine, and its administrator.
pub async fn administrator(db: &Db, private: bool) -> Client {
    let mut ada = Client {
        app: reading(db, private),
        token: String::new(),
        tenant: None,
    };
    let account = json!({ "name": "Ada", "email": "ada@example.com", "password": PASSWORD });
    let session = ada.ok("POST", "/auth/setup", account).await;
    ada.token = session["token"].as_str().unwrap().to_owned();
    ada
}

pub fn public(name: &str, address: &str) -> Value {
    json!({ "name": name, "address": address, "access": null })
}

fn with_key(name: &str, address: &str, key: Option<&str>) -> Value {
    json!({ "name": name, "address": address, "access": { "username": "robot", "key": key } })
}

async fn refused(client: &Client, method: &str, path: &str, body: Value) -> (u16, Value) {
    let (status, body) = client.send(method, path, body).await;
    (status.as_u16(), body["error"].clone())
}

#[sqlx::test(migrations = false)]
async fn a_registry_is_allowed_once_it_answers(pool: PgPool) {
    let fake = FakeRegistry::start().await;
    let site = fake.site();
    let ada = administrator(&db(&pool).await, true).await;
    let empty = json!({ "registries": [], "silent": 0, "changes": [] });
    assert_eq!(ada.get(REGISTRIES).await.1, empty);

    let tests = format!("{REGISTRIES}/test");
    let plain = json!({ "id": null, "address": format!("{site}/example"), "access": null });
    assert_eq!(ada.status("POST", &tests, plain).await, 204);

    fake.asks_for(Some(KEY));
    let address = format!("{site}/example");
    for (key, field, reason) in [
        (Some("wrong"), "key", "registry_key_refused"),
        (Some(" "), "key", "required"),
        (None, "key", "required"),
    ] {
        let body = with_key("Ours", &address, key);
        let (status, error) = refused(&ada, "POST", REGISTRIES, body).await;
        assert_eq!((status, &error["reason"]), (422, &json!(reason)));
        assert_eq!(error["field"], field);
    }
    for (address, reason) in [
        ("http://registry.example.com", "registry_not_https"),
        ("registry", "registry_address_format"),
        ("127.0.0.1:1", "registry_silent"),
    ] {
        let (status, error) = refused(&ada, "POST", REGISTRIES, public("Other", address)).await;
        assert_eq!(
            (status, &error["reason"]),
            (422, &json!(reason)),
            "{address}"
        );
        assert_eq!(error["field"], "address");
    }

    let body = with_key("Ours", &address, Some(KEY));
    let added = ada.ok("POST", REGISTRIES, body).await;
    assert_eq!(added["registry"]["address"], json!(address));
    assert_eq!(added["registry"]["username"], "robot");
    assert_eq!(added["registry"]["uses"], 0);
    let listed = ada.get(REGISTRIES).await.1;
    assert!(!listed.to_string().contains(KEY));
    let (status, error) =
        refused(&ada, "POST", REGISTRIES, with_key("ours", &site, Some(KEY))).await;
    assert_eq!(
        (status, &error["reason"]),
        (409, &json!("registry_name_taken"))
    );
    let (_, error) = refused(&ada, "POST", REGISTRIES, with_key("B", &address, Some(KEY))).await;
    assert_eq!(
        (&error["reason"], &error["name"]),
        (&json!("registry_exists"), &json!("Ours"))
    );

    // Only this program can read the key.
    let stored: Vec<u8> = sqlx::query_scalar("SELECT access_key FROM system.registries")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains(KEY));
}

#[sqlx::test(migrations = false)]
async fn what_is_done_to_a_registry_leaves_a_trace(pool: PgPool) {
    let fake = FakeRegistry::start().await;
    fake.asks_for(Some(KEY));
    let site = fake.site();
    let ada = administrator(&db(&pool).await, true).await;
    let added = ada
        .ok("POST", REGISTRIES, with_key("Ours", &site, Some(KEY)))
        .await;
    let id = added["registry"]["id"].as_str().unwrap();
    let one = format!("{REGISTRIES}/{id}");

    // Nothing changes: nothing is told.
    ada.ok("PUT", &one, with_key("Ours", &site, None)).await;
    // Another name, with the key that was there.
    ada.ok("PUT", &one, with_key("Services", &site, None)).await;
    fake.asks_for(Some("another key"));
    let (_, error) = refused(&ada, "PUT", &one, with_key("Services", &site, Some(KEY))).await;
    assert_eq!(error["reason"], "registry_key_refused");
    let given = with_key("Services", &site, Some("another key"));
    let changed = ada.ok("PUT", &one, given).await;
    let told: Vec<_> = (changed["changes"].as_array().unwrap().iter())
        .map(|one| {
            (
                one["by"].clone(),
                one["change"].clone(),
                one["what"].clone(),
            )
        })
        .collect();
    let told_by_ada = |change: &str, what: Value| (json!("Ada"), json!(change), what);
    let expected = [
        told_by_ada("changed", json!(["access"])),
        told_by_ada("changed", json!(["name"])),
        told_by_ada("added", json!([])),
    ];
    assert_eq!(told, expected);

    // The key never goes to another address.
    let elsewhere = FakeRegistry::start().await.site();
    let (_, error) = refused(&ada, "PUT", &one, with_key("Services", &elsewhere, None)).await;
    assert_eq!(
        (&error["field"], &error["reason"]),
        (&json!("key"), &json!("required"))
    );

    assert_eq!(ada.status("DELETE", &one, Value::Null).await, 204);
    assert_eq!(ada.status("DELETE", &one, Value::Null).await, 404);
    let left = ada.get(REGISTRIES).await.1;
    assert_eq!(left["registries"], json!([]));
    assert_eq!(left["changes"][0]["change"], "removed");
    assert!(!left.to_string().contains("another key"));
    let erased = sqlx::query("DELETE FROM system.registry_changes")
        .execute(&pool)
        .await;
    assert!(erased.is_err());
}

#[sqlx::test(migrations = false)]
async fn only_who_administers_the_crm_sees_them(pool: PgPool) {
    let db = db(&pool).await;
    let fake = FakeRegistry::start().await;
    // The setting of the server is what opens the internal network.
    let ada = administrator(&db, false).await;
    let (_, error) = refused(&ada, "POST", REGISTRIES, public("Ours", &fake.site())).await;
    assert_eq!(error["reason"], "registry_not_public");
    let inside = public("Ours", "localhost:1");
    let (_, error) = refused(&ada, "POST", REGISTRIES, inside).await;
    assert_eq!(error["reason"], "registry_not_public");

    sqlx::query("UPDATE system.users SET administers_crm = false")
        .execute(&pool)
        .await
        .unwrap();
    for (method, path) in [
        ("GET", REGISTRIES.to_owned()),
        ("POST", REGISTRIES.to_owned()),
        ("POST", format!("{REGISTRIES}/test")),
        ("DELETE", format!("{REGISTRIES}/{}", uuid::Uuid::now_v7())),
    ] {
        let body = match path.ends_with("test") {
            true => json!({ "id": null, "address": "ghcr.io", "access": null }),
            false => public("Ours", "ghcr.io"),
        };
        assert_eq!(
            ada.status(method, &path, body).await,
            403,
            "{method} {path}"
        );
    }
}
