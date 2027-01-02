//! The files that people put on their records: who reads them, what is refused, and when they
//! go away.

use std::path::PathBuf;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::api_keys::{key, profile};
use crate::backups::join_as;
use crate::common::{Client, app, db, db_of, inside, registry};
use crate::modules::{refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::removal::get;
use crate::users::tenant;
use crate::views::program;

/// One pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
pub const PDF: &[u8] = b"%PDF-1.7\n%%EOF\n";

fn png() -> Vec<u8> {
    BASE64_STANDARD.decode(PNG).unwrap()
}

fn files(key: &str, label: &str, accepts: &str, multiple: bool) -> Value {
    let mut field = field(key, label, "file");
    field["accepts"] = json!(accepts);
    field["multiple"] = json!(multiple);
    field
}

async fn raw(client: &Client, method: &str, path: &str, body: &[u8]) -> (u16, HeaderMap, Vec<u8>) {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api{path}"))
        .header("authorization", format!("Bearer {}", client.token));
    if let Some(tenant) = &client.tenant {
        request = request.header("x-tenant", tenant);
    }
    let request = request.body(Body::from(body.to_vec())).unwrap();
    let response = client.app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap().to_vec();
    (parts.status.as_u16(), parts.headers, bytes)
}

/// Sends a file for a field. The answer is that of the server, whatever it is.
pub async fn send(client: &Client, field: &Value, name: &str, holds: &[u8]) -> (u16, Value) {
    let field = field.as_str().unwrap_or_else(|| id(field));
    let path = format!("/schemas/files/fields/{field}?name={name}");
    let (status, _, told) = raw(client, "POST", &path, holds).await;
    (status, serde_json::from_slice(&told).unwrap())
}

pub async fn sent(client: &Client, field: &Value, name: &str, holds: &[u8]) -> Value {
    let (status, file) = send(client, field, name, holds).await;
    assert_eq!(status, 201, "{file}");
    file["id"].clone()
}

fn reason(answer: &(u16, Value)) -> (u16, &str) {
    let reason = answer.1["error"]["reason"].as_str();
    (answer.0, reason.unwrap_or_default())
}

pub async fn content(client: &Client, file: &Value) -> (u16, Vec<u8>) {
    let path = format!("/schemas/files/{}/content", file.as_str().unwrap());
    let (status, _, holds) = raw(client, "GET", &path, &[]).await;
    (status, holds)
}

pub async fn details(client: &Client, file: &Value) -> Value {
    let path = format!("/schemas/files?ids={}", file.as_str().unwrap());
    get(client, &path).await[0].clone()
}

pub async fn state(client: &Client, file: &Value) -> String {
    let told = details(client, file).await;
    told["state"].as_str().unwrap().to_owned()
}

fn account(name: &str, extended: &Value) -> Value {
    json!({ "name": name, "status": "customer", "extended": extended })
}

async fn add(client: &Client, name: &str, extended: Value) -> Value {
    client
        .ok("POST", "/accounts", account(name, &extended))
        .await
}

async fn save(client: &Client, record: &Value, extended: Value) -> (axum::http::StatusCode, Value) {
    let path = format!("/accounts/{}", id(record));
    let now = get(client, &path).await;
    let name = now["name"].as_str().unwrap();
    let body = json!({ "version": now["version"], "account": account(name, &extended) });
    client.send("PUT", &path, body).await
}

async fn saved(client: &Client, record: &Value, extended: Value) -> Value {
    let (status, told) = save(client, record, extended).await;
    assert_eq!(status.as_u16(), 200, "{told}");
    told["extended"].clone()
}

/// Where the disk has what a file holds.
fn on_disk(tenant: &str, file: &Value) -> PathBuf {
    let folder = std::env::temp_dir().join("crm-files").join(tenant);
    folder.join(file.as_str().unwrap())
}

async fn later(pool: &PgPool, tenant: &str, change: &str) {
    let own = inside(pool, tenant).await;
    let query = format!("UPDATE kernel.files SET {change}");
    sqlx::raw_sql(sqlx::AssertSqlSafe(query))
        .execute(&own)
        .await
        .unwrap();
    own.close().await;
}

#[sqlx::test(migrations = false)]
async fn a_file_is_read_with_its_record(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    let mut photos = files("photos", "Photos", "images", true);
    photos["max_size"] = json!(1);
    let photos = ada.ok("POST", &fields, photos).await;
    let quote = ada
        .ok("POST", &fields, files("quote", "Devis", "documents", false))
        .await;
    assert_eq!(
        (&quote["accepts"], &quote["max_size"]),
        (&json!("documents"), &json!(10))
    );

    // What is never a file here, and what this field does not want.
    let page = b"<script>alert(1)</script>";
    for (field, name, holds, refused) in [
        (&photos, "page.html", &page[..], (422, "file_kind_refused")),
        (&photos, "logo.svg", b"<svg/>", (422, "file_kind_refused")),
        (&photos, "run.exe", b"MZ", (422, "file_kind_refused")),
        (&photos, "photo", b"x", (422, "file_kind_refused")),
        (&photos, "photo.png", page, (422, "not_that_kind")),
        (&photos, "photo.png", b"", (422, "empty_file")),
        (&photos, "quote.pdf", PDF, (422, "images_only")),
        (&quote, "photo.png", &png(), (422, "documents_only")),
        (&quote, "quote.pdf", page, (422, "not_that_kind")),
        (
            &photos,
            "photo.png",
            &vec![0; 1_000_001],
            (422, "file_too_large"),
        ),
    ] {
        let answer = send(&ada, field, name, holds).await;
        assert_eq!(reason(&answer), refused, "{name}: {}", answer.1);
    }

    let one = sent(&ada, &photos, "..%2F..%2FFa%C3%A7ade.png", &png()).await;
    let two = sent(&ada, &photos, "dos.png", &png()).await;
    let pdf = sent(&ada, &quote, "quote.pdf", PDF).await;
    // Nobody else knows of it yet.
    let sales = json!({ "name": "Vente", "permissions": ["accounts.write"] });
    let sales = ada.ok("POST", "/roles", sales).await["id"].clone();
    let agenda = json!({ "name": "Contacts", "permissions": ["contacts.write"] });
    let agenda = ada.ok("POST", "/roles", agenda).await["id"].clone();
    let paul = join_as(&ada, "paul", &sales).await;
    let zoe = join_as(&ada, "zoe", &agenda).await;
    assert_eq!(content(&paul, &one).await.0, 404);
    assert_eq!(state(&paul, &one).await, "not_copied");
    let taken = json!({ "photos": [one] });
    let taken = paul
        .send("POST", "/accounts", account("Martin", &taken))
        .await;
    assert_eq!(why(&taken), refusal(422, "extended.photos", "file_gone"));
    assert_eq!(
        reason(&send(&zoe, &photos, "a.png", &png()).await).0,
        403,
        "only who can write on the record"
    );

    let extended = json!({ "photos": [two, one], "quote": pdf });
    let durand = add(&ada, "Durand", extended.clone()).await;
    assert_eq!(durand["extended"], extended, "the order is that given");
    assert_eq!(content(&paul, &one).await, (200, png()));
    assert_eq!(content(&zoe, &one).await.0, 404);
    let told = details(&paul, &one).await;
    assert_eq!(told["name"], "../../Façade.png");
    assert_eq!(
        (&told["state"], &told["image"], &told["width"]),
        (&json!("here"), &json!(true), &json!(1))
    );
    assert_eq!(told["actor_name"], "Ada");

    // The browser never runs what it receives, and keeps nothing.
    let path = format!("/schemas/files/{}/content", pdf.as_str().unwrap());
    let (_, headers, holds) = raw(&ada, "GET", &path, &[]).await;
    assert_eq!(holds, PDF);
    assert_eq!(headers["content-type"], "application/pdf");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["cache-control"], "private, no-store");
    assert_eq!(
        headers["content-security-policy"],
        "default-src 'none'; sandbox"
    );
    assert_eq!(
        headers["content-disposition"],
        "inline; filename*=UTF-8''quote.pdf"
    );
    let nobody = Client {
        app: app.clone(),
        token: String::new(),
        tenant: ada.tenant.clone(),
    };
    assert_eq!(content(&nobody, &pdf).await.0, 401);

    // One that someone gives up is gone at once. One that a record has is not theirs to erase.
    let left = sent(&ada, &quote, "left.pdf", PDF).await;
    for file in [&left, &pdf] {
        let path = format!("/schemas/files/{}", file.as_str().unwrap());
        ada.send("DELETE", &path, Value::Null).await;
    }
    assert_eq!(content(&ada, &left).await.0, 404);
    assert_eq!(content(&ada, &pdf).await.0, 200);
    let none = json!({ "quote": "a file" });
    let (_, wrong) = ada
        .send("POST", "/accounts", account("Martin", &none))
        .await;
    assert_eq!(wrong["error"]["reason"], "file_expected", "{wrong}");

    // A smaller limit says nothing of those that are there.
    let at = format!("{fields}/{}", id(&quote));
    let mut smaller = files("quote", "Devis", "images", false);
    smaller.as_object_mut().unwrap().remove("key");
    smaller["required"] = json!(false);
    smaller["position"] = json!(1);
    ada.ok("PUT", &at, smaller).await;
    assert_eq!(saved(&ada, &durand, extended.clone()).await, extended);
}

#[sqlx::test(migrations = false)]
async fn what_is_taken_off_can_be_put_back(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (own, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let own = own.to_string();
    let fields = schema_of(&ada, "accounts").await;
    let plans = ada
        .ok("POST", &fields, files("plans", "Plans", "any", true))
        .await;
    let one = sent(&ada, &plans, "one.pdf", PDF).await;
    let two = sent(&ada, &plans, "two.pdf", PDF).await;
    let durand = add(&ada, "Durand", json!({ "plans": [one, two] })).await;
    let before = chrono::Utc::now().to_rfc3339().replace('+', "%2B");

    // Another record that takes it has its own.
    let martin = add(&ada, "Martin", json!({ "plans": [one] })).await;
    let copied = martin["extended"]["plans"][0].clone();
    assert_ne!(copied, one);
    assert_eq!(content(&ada, &copied).await, (200, PDF.to_vec()));

    saved(&ada, &durand, json!({ "plans": [two] })).await;
    assert_eq!(state(&ada, &one).await, "removed");
    let path = format!("/accounts/{}", id(&durand));
    let past = get(&ada, &format!("{path}?at={before}")).await;
    assert_eq!(past["extended"]["plans"], json!([one, two]));
    assert_eq!(content(&ada, &one).await.0, 200, "the past still shows it");
    let removed = format!(
        "/schemas/files/removed?row={}&field={}",
        id(&durand),
        id(&plans)
    );
    let told = get(&ada, &removed).await;
    assert_eq!(told[0]["id"], one, "{told}");
    saved(&ada, &durand, json!({ "plans": [two, one] })).await;
    assert_eq!(state(&ada, &one).await, "here");
    assert_eq!(get(&ada, &removed).await, json!([]));

    // After thirty days, it is gone for good. The copy is not.
    saved(&ada, &durand, json!({ "plans": [two] })).await;
    later(
        &pool,
        "Tenant",
        "removed_at = now() - interval '29 days' WHERE removed_at IS NOT NULL",
    )
    .await;
    crm_kernel::files::sweep(&db).await.unwrap();
    assert!(on_disk(&own, &one).is_file());
    later(
        &pool,
        "Tenant",
        "removed_at = now() - interval '31 days' WHERE removed_at IS NOT NULL",
    )
    .await;
    let unused = sent(&ada, &plans, "unused.pdf", PDF).await;
    crm_kernel::files::sweep(&db).await.unwrap();
    assert!(!on_disk(&own, &one).exists());
    assert_eq!(state(&ada, &one).await, "erased");
    assert_eq!(details(&ada, &one).await["name"], "one.pdf");
    assert_eq!(content(&ada, &one).await.0, 404);
    assert_eq!(content(&ada, &copied).await.0, 200);
    let back = save(&ada, &durand, json!({ "plans": [two, one] })).await;
    assert_eq!(why(&back), refusal(422, "extended.plans", "file_gone"));

    // So is one that no record ever had, after a day.
    assert!(on_disk(&own, &unused).is_file());
    later(
        &pool,
        "Tenant",
        "uploaded_at = now() - interval '2 days' WHERE attached_at IS NULL",
    )
    .await;
    crm_kernel::files::sweep(&db).await.unwrap();
    assert!(!on_disk(&own, &unused).exists());

    // An archived record keeps its own.
    let version = get(&ada, &path).await["version"].clone();
    let archive = format!("{path}/archive");
    ada.ok("POST", &archive, json!({ "version": version }))
        .await;
    crm_kernel::files::sweep(&db).await.unwrap();
    assert_eq!(content(&ada, &two).await.0, 200);
}

#[sqlx::test(migrations = false)]
async fn a_file_waits_with_its_change(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Comptable", "permissions": ["accounts.write"] });
    let role = ada.ok("POST", "/roles", role).await["id"].clone();
    let paul = join_as(&ada, "paul", &role).await;
    let claire = join_as(&ada, "claire", &role).await;
    let fields = schema_of(&ada, "accounts").await;
    let mut proof = files("proof", "Justificatif", "any", false);
    proof["needs_approval"] = json!(true);
    proof["approvers"] = json!([role]);
    let proof = ada.ok("POST", &fields, proof).await;
    let durand = add(&ada, "Durand", json!({})).await;
    let waiting = format!("/schemas/approvals/records/account/{}", id(&durand));
    let answer = async |client: &Client, what: &str| {
        let told = get(client, &waiting).await["waiting"][0].clone();
        let path = format!("/schemas/approvals/{}/{what}", id(&told));
        let with = match what {
            "refuse" => json!({ "reason": "Illisible" }),
            _ => json!({}),
        };
        client.ok("POST", &path, with).await;
    };

    let file = sent(&paul, &proof, "rib.pdf", PDF).await;
    assert_eq!(
        saved(&paul, &durand, json!({ "proof": file })).await["proof"],
        Value::Null
    );
    // Claire reads it before she answers, and it does not go away meanwhile.
    later(&pool, "Tenant", "uploaded_at = now() - interval '9 days'").await;
    crm_kernel::files::sweep(&db).await.unwrap();
    assert_eq!(content(&claire, &file).await.0, 200);
    answer(&claire, "accept").await;
    let path = format!("/accounts/{}", id(&durand));
    assert_eq!(get(&claire, &path).await["extended"]["proof"], file);

    let other = sent(&paul, &proof, "other.pdf", PDF).await;
    saved(&paul, &durand, json!({ "proof": other })).await;
    answer(&claire, "refuse").await;
    assert_eq!(get(&claire, &path).await["extended"]["proof"], file);
    later(&pool, "Tenant", "uploaded_at = now() - interval '9 days'").await;
    crm_kernel::files::sweep(&db).await.unwrap();
    assert_eq!(content(&paul, &other).await.0, 404);
    assert_eq!(content(&paul, &file).await.0, 200);
}

#[sqlx::test(migrations = false)]
async fn those_of_someone_anonymised_are_erased(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (own, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "contacts").await;
    let card = ada
        .ok("POST", &fields, files("badge", "Badge", "any", false))
        .await;
    let file = sent(&ada, &card, "julie.pdf", PDF).await;
    let julie = json!({ "contact": { "last_name": "Lambert", "extended": { "badge": file } } });
    let julie = ada.ok("POST", "/contacts", julie).await;
    let on_disk = on_disk(&own.to_string(), &file);
    assert!(on_disk.is_file());
    let path = format!("/contacts/{}/anonymise", id(&julie));
    ada.ok("POST", &path, Value::Null).await;
    assert!(!on_disk.exists());
    let told = details(&ada, &file).await;
    assert_eq!(
        (&told["state"], &told["name"]),
        (&json!("erased"), &json!(""))
    );
    assert_eq!(content(&ada, &file).await.0, 404);
}

#[sqlx::test(migrations = false)]
async fn copies_have_no_file_but_those_of_their_modules(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let logo = recette
        .ok("POST", &fields, files("logo", "Logo", "images", false))
        .await;
    // One that comes with the module goes wherever it does.
    let file = sent(&recette, &logo, "logo.png", &png()).await;
    let record = json!({ "name": "Essentiel", "extended": { "logo": file }, "linked": {} });
    let path = "/schemas/modules/sales/objects/deal/reference";
    recette.ok("POST", path, record).await;
    let all = get(&recette, DEALS).await;
    let shared = all["items"][0]["extended"]["logo"].clone();
    assert_ne!(shared, file, "{all}");
    assert_eq!(content(&recette, &shared).await, (200, png()));
    close(&recette).await;
    crate::backups::put(&norelia.client, &copy, 2).await;
    let claire = &norelia.client;
    let all = get(claire, DEALS).await;
    assert_eq!(all["items"][0]["extended"]["logo"], shared, "{all}");
    assert_eq!(content(claire, &shared).await, (200, png()));

    // Those of the records stay in production.
    let own = sent(claire, &logo["id"], "own.png", &png()).await;
    let deal = json!({ "name": "Port", "extended": { "logo": own } });
    claire.ok("POST", DEALS, deal).await;
    let essai = norelia.copy(norelia.input("Essai")).await;
    let essai = norelia.within(&essai);
    let all = get(&essai, DEALS).await;
    let found = all["items"].as_array().unwrap();
    let port = found.iter().find(|one| one["extended"]["logo"] == own);
    let port = port.unwrap_or_else(|| panic!("{all}"));
    assert_eq!(port["extended"]["logo"], own);
    assert_eq!(state(&essai, &own).await, "not_copied");
    assert_eq!(content(&essai, &own).await.0, 404);
    assert_eq!(content(&essai, &shared).await.0, 200);
    // The record can still be saved with what it has.
    let path = format!("{DEALS}/{}", id(port));
    let now = get(&essai, &path).await;
    let same = json!({ "version": now["version"],
                       "record": { "name": "Port 2", "extended": { "logo": own } } });
    essai.ok("PUT", &path, same).await;
    assert_eq!(content(claire, &own).await.0, 200);
}

#[sqlx::test(migrations = false)]
async fn without_its_disk_only_files_are_missing(pool: PgPool) {
    let folder = std::env::temp_dir().join(format!("crm-files-{}", uuid::Uuid::now_v7()));
    let db = db_of(&pool, &registry().with_files(folder.clone())).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    let plan = ada
        .ok("POST", &fields, files("plan", "Plan", "any", false))
        .await;
    let file = sent(&ada, &plan, "plan.pdf", PDF).await;
    let durand = add(&ada, "Durand", json!({ "plan": file })).await;
    let aside = folder.with_extension("aside");
    std::fs::rename(&folder, &aside).unwrap();

    // Nothing is written in its place, and nothing is taken for lost.
    assert_eq!(
        reason(&send(&ada, &plan, "b.pdf", PDF).await),
        (409, "files_unavailable")
    );
    assert_eq!(content(&ada, &file).await.0, 409);
    crm_kernel::files::sweep(&db).await.unwrap();
    assert!(!folder.exists());
    let extended = json!({ "plan": file });
    assert_eq!(saved(&ada, &durand, extended.clone()).await, extended);
    std::fs::rename(&aside, &folder).unwrap();
    assert_eq!(content(&ada, &file).await, (200, PDF.to_vec()));
    std::fs::remove_dir_all(folder).unwrap();
}

#[sqlx::test(migrations = false)]
async fn programs_send_and_read_files(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    ada.ok("POST", &fields, files("photos", "Photos", "images", true))
        .await;
    let site = program(&ada, &["accounts.write"]).await;
    let durand = add(&ada, "Durand", json!({})).await;
    let path = format!("/v1/views/accounts/records/{}", id(&durand));
    let edit = format!("{path}/actions/edit");
    let form = get(&site, &edit).await;
    let all = form["parameters"].as_array().unwrap();
    let photos = all
        .iter()
        .find(|one| one["name"] == "extended.photos")
        .unwrap_or_else(|| panic!("{form}"));
    assert_eq!(
        (&photos["type"], &photos["multiple"]),
        (&json!("file"), &json!(true))
    );
    let upload = &photos["upload"];
    assert_eq!(
        (&upload["accepts"], &upload["max_size"]),
        (&json!("images"), &json!(10))
    );
    let address = format!("/v1{}", upload["address"].as_str().unwrap());
    let refused = raw(&site, "POST", &format!("{address}?name=a.exe"), b"MZ").await;
    assert_eq!(refused.0, 422);
    let (status, _, told) = raw(&site, "POST", &format!("{address}?name=a.png"), &png()).await;
    let told: Value = serde_json::from_slice(&told).unwrap();
    assert_eq!(status, 201, "{told}");
    let values = json!({ "extended.photos": [told["key"]] });
    let doing = json!({ "values": values, "request": form["request"] });
    site.ok("POST", &edit, doing).await;
    let record = get(&site, &path).await.to_string();
    assert!(record.contains("\"media_type\":\"image/png\""), "{record}");
    assert!(record.contains("\"name\":\"a.png\""), "{record}");
    let read = format!("/v1/files/{}", told["key"].as_str().unwrap());
    let (status, _, holds) = raw(&site, "GET", &read, &[]).await;
    assert_eq!((status, holds), (200, png()));
    // The rights are those of the key.
    let contacts = profile(&ada, "Contacts", &["contacts.read"]).await;
    let other = key(&ada, "Agenda", &contacts).await.0;
    assert_eq!(raw(&other, "GET", &read, &[]).await.0, 404);
}
