//! Fields whose changes wait until someone else accepts them, such as an IBAN.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::join_as;
use crate::common::{Client, app, db};
use crate::modules::{refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::removal::get;
use crate::specializations::breakdown;
use crate::users::tenant;
use crate::views::{program, read};
use crate::workflow_services::settle;

const OLD: &str = "FR7630006000011234567890189";
const NEW: &str = "FR8930006000011234567894417";
const THIRD: &str = "FR7630004000031234567890143";

fn approved(mut field: Value, roles: &[&Value]) -> Value {
    field["needs_approval"] = json!(true);
    field["approvers"] = json!(roles);
    field
}

/// The same without what never changes.
fn update(mut field: Value) -> Value {
    field.as_object_mut().unwrap().remove("key");
    field["required"] = json!(false);
    field["position"] = json!(0);
    field
}

fn iban() -> Value {
    field("iban", "IBAN", "text")
}

fn account(name: &str, extended: &Value) -> Value {
    json!({ "name": name, "status": "customer", "extended": extended })
}

async fn add(client: &Client, name: &str, extended: Value) -> String {
    let made = client
        .ok("POST", "/accounts", account(name, &extended))
        .await;
    format!("/accounts/{}", id(&made))
}

async fn save(client: &Client, path: &str, name: &str, extended: Value) -> (StatusCode, Value) {
    let version = get(client, path).await["version"].clone();
    let body = json!({ "version": version, "account": account(name, &extended) });
    client.send("PUT", path, body).await
}

async fn role(client: &Client, name: &str) -> Value {
    let role = json!({ "name": name, "permissions":
        ["accounts.write", "accounts.archive", "api.create_key"] });
    client.ok("POST", "/roles", role).await["id"].clone()
}

/// What waits for a record, and what was refused to whoever asks.
async fn of(client: &Client, path: &str) -> Value {
    let id = path.rsplit('/').next().unwrap();
    get(client, &format!("/schemas/approvals/records/account/{id}")).await
}

async fn waiting(client: &Client, path: &str) -> Value {
    let told = of(client, path).await["waiting"].clone();
    assert_eq!(told.as_array().unwrap().len(), 1, "{told}");
    told[0].clone()
}

fn keys(change: &Value) -> Vec<&str> {
    let all = change["actions"].as_array().unwrap().iter();
    all.map(|one| one["key"].as_str().unwrap()).collect()
}

async fn answer(client: &Client, change: &Value, what: &str, with: Value) -> (StatusCode, Value) {
    let path = format!("/schemas/approvals/{}/{what}", id(change));
    client.send("POST", &path, with).await
}

async fn done(client: &Client, change: &Value, what: &str, with: Value) {
    let (status, told) = answer(client, change, what, with).await;
    assert_eq!(status.as_u16(), 200, "{told}");
}

/// Kinds of the events of an account, the last one first.
async fn history(client: &Client, path: &str) -> Vec<String> {
    let all = get(client, &format!("{path}/history")).await;
    let all = all.as_array().unwrap().iter();
    all.map(|one| one["kind"].as_str().unwrap().to_owned())
        .collect()
}

/// Ada is an administrator. Paul and Claire are accountants, Zoe has no such role.
struct Company {
    ada: Client,
    paul: Client,
    claire: Client,
    zoe: Client,
    accountant: Value,
    /// Of the fields of the accounts.
    fields: String,
}

async fn company(db: &crm_kernel::Db) -> Company {
    let app = app(db);
    let (_, ada) = tenant(db, &app, "Tenant", "ada@example.com").await;
    let accountant = role(&ada, "Comptable").await;
    let sales = role(&ada, "Vente").await;
    Company {
        paul: join_as(&ada, "paul", &accountant).await,
        claire: join_as(&ada, "claire", &accountant).await,
        zoe: join_as(&ada, "zoe", &sales).await,
        fields: schema_of(&ada, "accounts").await,
        accountant,
        ada,
    }
}

#[sqlx::test(migrations = false)]
async fn a_change_waits_for_someone_else(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let field = it.ada.ok("POST", &it.fields, iban()).await;
    let path = add(&it.ada, "Durand", json!({ "iban": OLD })).await;
    // What is there when it is marked stays as it is.
    let at = format!("{}/{}", it.fields, id(&field));
    let marked = update(approved(iban(), &[&it.accountant]));
    it.ada.ok("PUT", &at, marked).await;
    assert_eq!(of(&it.ada, &path).await["waiting"], json!([]));

    // The rest is saved at once.
    let (status, saved) = save(&it.paul, &path, "Durand SA", json!({ "iban": NEW })).await;
    assert_eq!(status.as_u16(), 200, "{saved}");
    assert_eq!(
        (&saved["name"], &saved["extended"]["iban"]),
        (&json!("Durand SA"), &json!(OLD))
    );
    let change = waiting(&it.paul, &path).await;
    assert_eq!(change["values"][0]["value"], NEW);
    assert_eq!(change["labels"]["fr"], "IBAN");
    assert_eq!(
        (&change["own"], &change["alone"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(change["roles"], json!(["Comptable"]));
    assert_eq!(change["reachable"], true);
    assert_eq!(change["actor_name"], "paul");

    // Neither who asked, nor someone without the role.
    assert_eq!(keys(&change), ["withdraw_change"]);
    let own = answer(&it.paul, &change, "accept", json!({})).await;
    assert_eq!(why(&own), refusal(403, "-", "own_change"));
    assert_eq!(keys(&waiting(&it.zoe, &path).await), Vec::<&str>::new());
    let other = answer(&it.zoe, &change, "accept", json!({})).await;
    assert_eq!(why(&other), refusal(403, "-", "not_approver"));
    let other = answer(&it.zoe, &change, "withdraw", Value::Null).await;
    assert_eq!(why(&other), refusal(403, "-", "not_author"));
    let all = get(&it.zoe, "/schemas/approvals").await;
    assert_eq!(all, json!({ "approver": false, "changes": [] }));
    let all = get(&it.paul, "/schemas/approvals").await;
    assert_eq!(all, json!({ "approver": true, "changes": [] }));

    // An accountant finds it, and an administrator too.
    for client in [&it.claire, &it.ada] {
        let all = get(client, "/schemas/approvals").await;
        let one = &all["changes"][0];
        assert_eq!(
            (&one["id"], &one["name"]),
            (&change["id"], &json!("Durand SA"))
        );
        assert_eq!(keys(one), ["accept_change", "refuse_change"]);
    }
    done(&it.claire, &change, "accept", json!({})).await;
    let now = get(&it.paul, &path).await;
    assert_eq!(now["extended"]["iban"], NEW);
    assert!(now["version"].as_i64() > saved["version"].as_i64());
    assert_eq!(of(&it.paul, &path).await["waiting"], json!([]));
    let late = answer(&it.ada, &change, "accept", json!({})).await;
    assert_eq!(why(&late), refusal(409, "-", "change_decided"));

    // The history has who asked and who accepted, and the event leaves once it is there.
    let told = history(&it.ada, &path).await;
    let expected = [
        "change_request.accepted",
        "account.updated",
        "account.updated",
        "change_request.created",
        "account.created",
    ];
    assert_eq!(told, expected);

    // Of a whole save, only what waits: the record does not change.
    let (_, same) = save(&it.paul, &path, "Durand SA", json!({ "iban": OLD })).await;
    assert_eq!(same["version"], now["version"]);
    assert_eq!(history(&it.ada, &path).await[0], "change_request.created");
}

#[sqlx::test(migrations = false)]
async fn a_request_is_refused_withdrawn_or_taken_over(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let marked = approved(iban(), &[&it.accountant]);
    it.ada.ok("POST", &it.fields, marked).await;
    // It is there at once, without its value.
    let path = add(&it.paul, "Durand", json!({ "iban": OLD })).await;
    assert_eq!(get(&it.ada, &path).await["extended"]["iban"], Value::Null);
    let change = waiting(&it.claire, &path).await;

    let silent = answer(&it.claire, &change, "refuse", json!({ "reason": " " })).await;
    assert_eq!(why(&silent), refusal(422, "reason", "required"));
    let reason = json!({ "reason": "Ce n'est pas leur compte" });
    done(&it.claire, &change, "refuse", reason).await;
    let told = of(&it.paul, &path).await;
    assert_eq!(told["waiting"], json!([]));
    assert_eq!(told["refused"][0]["reason"], "Ce n'est pas leur compte");
    assert_eq!(told["refused"][0]["by"], "claire");
    assert_eq!(of(&it.zoe, &path).await["refused"], json!([]));

    // The last one of someone replaces theirs, and what they asked again no longer shows.
    for value in [NEW, THIRD] {
        save(&it.paul, &path, "Durand", json!({ "iban": value })).await;
    }
    let change = waiting(&it.paul, &path).await;
    assert_eq!(change["values"][0]["value"], THIRD);
    assert_eq!(of(&it.paul, &path).await["refused"], json!([]));

    // Claire becomes the author: she cannot accept it, and Paul can.
    save(&it.claire, &path, "Durand", json!({ "iban": NEW })).await;
    let change = waiting(&it.claire, &path).await;
    assert_eq!(keys(&change), ["withdraw_change"]);
    assert_eq!(
        keys(&waiting(&it.paul, &path).await),
        ["accept_change", "refuse_change"]
    );
    done(&it.claire, &change, "withdraw", Value::Null).await;
    assert_eq!(of(&it.ada, &path).await["waiting"], json!([]));
    assert_eq!(history(&it.ada, &path).await[0], "change_request.withdrawn");
    assert_eq!(get(&it.ada, &path).await["extended"]["iban"], Value::Null);

    // Archived, nothing waits for it.
    save(&it.paul, &path, "Durand", json!({ "iban": NEW })).await;
    it.ada
        .ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    assert!(
        history(&it.ada, &path)
            .await
            .contains(&"change_request.cancelled".to_owned())
    );
    let all = get(&it.ada, "/schemas/approvals").await;
    assert_eq!(all["changes"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn what_would_be_refused_never_waits(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let mut marked = approved(iban(), &[&it.accountant]);
    marked["norm"] = json!("schemas.iban");
    marked["required"] = json!(true);
    it.ada.ok("POST", &it.fields, marked).await;
    let rule = json!({ "key": "iban", "labels": { "fr": "IBAN" },
                       "fields": ["extended.iban"], "loose": true });
    let rules = "/schemas/tables/accounts/duplicate_rules";
    it.ada.ok("POST", rules, rule).await;
    let missing = account("Durand", &json!({}));
    let missing = it.paul.send("POST", "/accounts", missing).await;
    assert_eq!(why(&missing), refusal(422, "extended.iban", "required"));
    let path = add(&it.paul, "Durand", json!({ "iban": OLD })).await;
    // It is required, and on its way: the rest of the record can change.
    let (status, told) = save(&it.zoe, &path, "Durand SA", json!({})).await;
    assert_eq!(status.as_u16(), 200, "{told}");
    done(
        &it.claire,
        &waiting(&it.claire, &path).await,
        "accept",
        json!({}),
    )
    .await;

    let other = add(&it.paul, "Martin", json!({ "iban": NEW })).await;
    let wrong = save(&it.zoe, &other, "Martin", json!({ "iban": "FR12" })).await;
    assert_eq!(wrong.0.as_u16(), 422, "{}", wrong.1);
    let twice = save(&it.zoe, &other, "Martin", json!({ "iban": OLD })).await;
    assert_eq!(twice.0.as_u16(), 409, "{}", twice.1);
    assert_eq!(waiting(&it.zoe, &other).await["actor_name"], "paul");

    // Checked again when it is accepted: someone else has it since.
    let third = add(&it.paul, "Petit", json!({ "iban": NEW })).await;
    done(
        &it.claire,
        &waiting(&it.claire, &other).await,
        "accept",
        json!({}),
    )
    .await;
    let late = waiting(&it.claire, &third).await;
    let refused = answer(&it.claire, &late, "accept", json!({})).await;
    assert_eq!(refused.0.as_u16(), 409, "{}", refused.1);
    assert_eq!(waiting(&it.claire, &third).await["id"], late["id"]);
}

#[sqlx::test(migrations = false)]
async fn every_field_of_a_request_has_to_be_within_reach(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let boss = role(&it.ada, "Direction").await;
    let boss_only = approved(field("limit", "Encours", "number"), &[&boss]);
    let limit = it.ada.ok("POST", &it.fields, boss_only.clone()).await;
    let marked = approved(iban(), &[&it.accountant, &boss]);
    it.ada.ok("POST", &it.fields, marked).await;
    let path = add(&it.zoe, "Durand", json!({ "iban": OLD, "limit": 100 })).await;
    let change = waiting(&it.paul, &path).await;
    assert_eq!(change["labels"]["fr"], "Encours, IBAN");
    assert_eq!(keys(&change), Vec::<&str>::new());
    // Nobody is in that role yet.
    assert_eq!(
        (&change["roles"], &change["reachable"]),
        (&json!(["Direction"]), &json!(false))
    );
    let max = join_as(&it.ada, "max", &boss).await;
    let change = waiting(&max, &path).await;
    assert_eq!(change["reachable"], true);
    assert_eq!(keys(&change), ["accept_change", "refuse_change"]);

    // Roles that change count at once.
    let at = format!("{}/{}", it.fields, id(&limit));
    let both = approved(field("limit", "Encours", "number"), &[&it.accountant]);
    it.ada.ok("PUT", &at, update(both)).await;
    done(
        &it.paul,
        &waiting(&it.paul, &path).await,
        "accept",
        json!({}),
    )
    .await;
    let now = get(&it.ada, &path).await["extended"].clone();
    assert_eq!(now, json!({ "iban": OLD, "limit": 100 }));
}

#[sqlx::test(migrations = false)]
async fn the_only_user_accepts_their_own(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "accounts").await;
    ada.ok("POST", &fields, approved(iban(), &[])).await;
    let path = add(&ada, "Durand", json!({ "iban": OLD })).await;
    let change = waiting(&ada, &path).await;
    assert_eq!(change["alone"], true);
    assert_eq!(keys(&change), ["accept_change", "withdraw_change"]);
    let unsure = answer(&ada, &change, "accept", json!({})).await;
    assert_eq!(why(&unsure), refusal(409, "-", "own_change_alone"));
    done(&ada, &change, "accept", json!({ "alone": true })).await;
    assert_eq!(get(&ada, &path).await["extended"]["iban"], OLD);
    let told = get(&ada, &format!("{path}/history")).await;
    let accepted = &told[0]["changes"];
    assert!(
        accepted.to_string().contains(r#""alone":true"#),
        "{accepted}"
    );

    // No longer once there is someone else.
    save(&ada, &path, "Durand", json!({ "iban": NEW })).await;
    let sales = role(&ada, "Vente").await;
    join_as(&ada, "zoe", &sales).await;
    let change = waiting(&ada, &path).await;
    assert_eq!(keys(&change), ["withdraw_change"]);
    let refused = answer(&ada, &change, "accept", json!({ "alone": true })).await;
    assert_eq!(why(&refused), refusal(403, "-", "own_change"));
}

#[sqlx::test(migrations = false)]
async fn a_field_that_needs_nobody_any_more(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let marked = approved(iban(), &[&it.accountant]);
    let made = it.ada.ok("POST", &it.fields, marked.clone()).await;
    let one = add(&it.paul, "Durand", json!({ "iban": OLD })).await;
    let at = format!("{}/{}", it.fields, id(&made));
    let mut free = update(iban());
    free["needs_approval"] = json!(false);
    let asked = it.ada.send("PUT", &at, free.clone()).await;
    assert_eq!(why(&asked), refusal(409, "waiting_changes", "changes_wait"));
    assert_eq!(asked.1["error"]["count"], 1);
    // The form of the field asks it.
    let form = get(&it.ada, &format!("/schemas/fields/{}/form", id(&made))).await;
    let all = form["parameters"].as_array().unwrap();
    let asked = all.iter().find(|one| one["key"] == "waiting_changes");
    assert_eq!(asked.unwrap()["names"]["fr"], "Changements en attente (1)");

    free["waiting_changes"] = json!("accept");
    it.ada.ok("PUT", &at, free.clone()).await;
    assert_eq!(get(&it.ada, &one).await["extended"]["iban"], OLD);
    assert_eq!(history(&it.ada, &one).await[0], "change_request.accepted");

    it.ada.ok("PUT", &at, update(marked.clone())).await;
    save(&it.paul, &one, "Durand", json!({ "iban": NEW })).await;
    free["waiting_changes"] = json!("cancel");
    it.ada.ok("PUT", &at, free).await;
    assert_eq!(get(&it.ada, &one).await["extended"]["iban"], OLD);
    assert_eq!(history(&it.ada, &one).await[0], "change_request.cancelled");

    // Archived, the requests go a moment later.
    it.ada.ok("PUT", &at, update(marked)).await;
    save(&it.paul, &one, "Durand", json!({ "iban": NEW })).await;
    it.ada
        .ok("POST", &format!("{at}/archive"), Value::Null)
        .await;
    assert_eq!(of(&it.ada, &one).await["waiting"], json!([]));
    settle(&db).await;
    assert_eq!(history(&it.ada, &one).await[0], "change_request.cancelled");
}

#[sqlx::test(migrations = false)]
async fn a_masked_value_stays_so_while_it_waits(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let mut marked = approved(iban(), &[&it.accountant]);
    marked["masked"] = json!(true);
    marked["seen_by"] = json!([it.accountant]);
    let made = it.ada.ok("POST", &it.fields, marked).await;
    let path = add(&it.zoe, "Durand", json!({ "iban": OLD })).await;
    done(
        &it.paul,
        &waiting(&it.paul, &path).await,
        "accept",
        json!({}),
    )
    .await;
    assert_eq!(get(&it.paul, &path).await["extended"]["iban"], "•••• 0189");
    // All of what is there already, typed again, asks for nothing.
    save(&it.zoe, &path, "Durand", json!({ "iban": OLD })).await;
    assert_eq!(of(&it.zoe, &path).await["waiting"], json!([]));

    save(&it.zoe, &path, "Durand", json!({ "iban": NEW })).await;
    let change = waiting(&it.zoe, &path).await;
    assert_eq!(change["values"][0]["value"], "•••• 4417");
    let whole = json!({ "field": made["id"] });
    let hidden = answer(&it.zoe, &change, "reveal", whole.clone()).await;
    assert_eq!(hidden.0.as_u16(), 404);
    assert_eq!(
        waiting(&it.paul, &path).await["values"][0]["reveal"]["key"],
        "reveal"
    );
    let shown = answer(&it.paul, &change, "reveal", whole).await;
    assert_eq!(shown.1["value"], NEW);
    assert_eq!(history(&it.ada, &path).await[0], "shown_value.created");
    for path in [
        "/events".to_owned(),
        format!("{path}/history"),
        "/schemas/approvals".to_owned(),
    ] {
        let told = get(&it.ada, &path).await.to_string();
        assert!(!told.contains("600001123"), "{path} {told}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_row_of_a_record_waits_too(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let rows = schema_of(&it.ada, "accounts.addresses").await;
    let code = approved(field("code", "Code", "text"), &[&it.accountant]);
    it.ada.ok("POST", &rows, code).await;
    let path = add(&it.paul, "Durand", json!({})).await;
    let address = |code: &str| {
        json!({ "kind": "billing", "line1": "1 rue X", "city": "Lyon", "country": "FR",
                "extended": { "code": code } })
    };
    let all = format!("{path}/addresses");
    let made = it.paul.ok("POST", &all, address("A1")).await;
    assert_eq!(made["extended"]["code"], Value::Null);
    let change = waiting(&it.claire, &path).await;
    assert_eq!(change["row"], made["id"]);
    assert_eq!(change["part"]["fr"], "Adresse");
    done(&it.claire, &change, "accept", json!({})).await;
    let now = get(&it.ada, &path).await["addresses"][0].clone();
    assert_eq!(now["extended"]["code"], "A1");

    let one = format!("{all}/{}", id(&made));
    it.paul.ok("PUT", &one, address("B2")).await;
    waiting(&it.claire, &path).await;
    it.paul.status("DELETE", &one, Value::Null).await;
    assert_eq!(of(&it.ada, &path).await["waiting"], json!([]));
    let told = history(&it.ada, &path).await;
    assert!(
        told.contains(&"change_request.cancelled".to_owned()),
        "{told:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn what_a_specialization_has_waits_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    breakdown(&recette).await;
    let fields = schema_of(&recette, "m_sales.deal__breakdown").await;
    let code = approved(field("code", "Code", "text"), &[]);
    recette.ok("POST", &fields, code).await;
    close(&recette).await;
    let input = json!({ "name": "Serveur", "extended": { "category": "hardware" },
                        "specializations": { "breakdown": { "code": "A1" } } });
    let made = recette.ok("POST", DEALS, input.clone()).await;
    let one = format!("{DEALS}/{}", id(&made));
    let told = get(&recette, &one).await;
    assert_eq!(told["specializations"][0]["extended"]["code"], Value::Null);
    let path = format!("/schemas/approvals/records/m_sales:deal/{}", id(&made));
    let change = get(&recette, &path).await["waiting"][0].clone();
    assert_eq!(change["values"][0]["value"], "A1");
    done(&recette, &change, "accept", json!({ "alone": true })).await;
    let told = get(&recette, &one).await;
    assert_eq!(told["specializations"][0]["extended"]["code"], "A1");
}

#[sqlx::test(migrations = false)]
async fn a_program_answers_as_its_owner(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let marked = approved(iban(), &[&it.accountant]);
    it.ada.ok("POST", &it.fields, marked).await;
    let path = add(&it.paul, "Durand", json!({})).await;
    let record = path.replace("/accounts/", "/accounts/records/");
    let doing = |action: &str| format!("/v1/views{record}/actions/{action}");
    let of_paul = program(&it.paul, &["accounts.write"]).await;
    let form = of_paul.ok("GET", &doing("edit"), Value::Null).await;
    let asked = json!({ "values": { "extended.iban": NEW }, "request": form["request"] });
    of_paul.ok("POST", &doing("edit"), asked).await;
    let change = waiting(&it.paul, &path).await;
    assert_eq!(
        (&change["own"], &change["actor_name"]),
        (&json!(true), &json!("paul"))
    );
    assert_eq!(change["connection"], "Site web");
    let names = |told: &Value| crate::actions::actions(told);
    let told = read(&of_paul, &record).await;
    let told = names(&told);
    assert!(told.contains(&"withdraw_change".to_owned()), "{told:?}");
    assert!(!told.contains(&"accept_change".to_owned()), "{told:?}");

    let of_claire = program(&it.claire, &["accounts.write"]).await;
    let form = of_claire
        .ok("GET", &doing("accept_change"), Value::Null)
        .await;
    let which = &form["parameters"][0]["values"][0];
    assert_eq!(which["key"], change["id"]);
    let asked = json!({ "values": { "change": change["id"] } });
    let own = of_paul
        .send("POST", &doing("accept_change"), asked.clone())
        .await;
    assert_ne!(own.0.as_u16(), 200, "{}", own.1);
    of_claire.ok("POST", &doing("accept_change"), asked).await;
    assert_eq!(get(&it.ada, &path).await["extended"]["iban"], NEW);
}

#[sqlx::test(migrations = false)]
async fn nothing_waits_for_someone_anonymised(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let fields = schema_of(&ada, "contacts").await;
    ada.ok("POST", &fields, approved(iban(), &[])).await;
    let zoe = json!({ "contact": { "last_name": "Martin", "extended": { "iban": OLD } } });
    let zoe = ada.ok("POST", "/contacts", zoe).await;
    let path = format!("/contacts/{}", id(&zoe));
    let waits = format!("/schemas/approvals/records/contact/{}", id(&zoe));
    assert_eq!(get(&ada, &waits).await["waiting"][0]["object"], "contact");
    let gone = format!("{path}/anonymise");
    assert_eq!(ada.status("POST", &gone, Value::Null).await, 204);
    assert_eq!(get(&ada, "/schemas/approvals").await["changes"], json!([]));
}
