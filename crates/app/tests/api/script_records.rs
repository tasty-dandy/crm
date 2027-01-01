//! What a script reads of the records of the CRM, with `record("account", $.account)`.

use axum::extract::State;
use axum::{Router, routing::post};
use crm_kernel::auth::{Oidc, OidcConfig};
use crm_kernel::http::Json;
use crm_kernel::{Context, Db, Error, Migration, Module, Permission, Registry, Result};
use crm_scripts::{Failure, Runner};
use crm_services::Reading;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::backups::join_as;
use crate::common::{Client, db_of, secret_key};
use crate::copies::Company;
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{add, close, field, id, object, schema_of};
use crate::workflow_actions::{TICKETS, ready};

/// A module that runs scripts for people, as the services do.
struct Running;

impl Module for Running {
    fn name(&self) -> &'static str {
        "running"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["services"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
            .route("/", post(run))
            .route("/check", post(check))
    }
}

#[derive(Deserialize)]
struct Asked {
    script: String,
    #[serde(default)]
    data: Value,
}

async fn tenant(db: &Db, ctx: &Context) -> Result<Uuid> {
    Ok(db.begin(ctx, Permission::Member).await?.tenant_id())
}

async fn run(
    State(db): State<Db>,
    ctx: Context,
    Json(Asked { script, data }): Json<Asked>,
) -> Result<Json<Value>> {
    let records = Reading {
        db: &db,
        ctx: &ctx,
        module: "support",
        giving: crm_services::Giving::Masked,
    };
    let data = data.to_string();
    let tenant = tenant(&db, &ctx).await?;
    let scripts = db.scripts();
    let given = scripts.run_with(tenant, &script, &data, &records);
    Ok(Json(match given.await {
        Ok(given) => serde_json::from_str(&given)?,
        Err(Failure::TooManyRecords { max }) => json!({ "too_many": max }),
        Err(failure) => return Err(Error::Internal(format!("{failure:?}"))),
    }))
}

/// As whatever saves a script does.
async fn check(
    State(db): State<Db>,
    ctx: Context,
    Json(Asked { script, .. }): Json<Asked>,
) -> Result<Json<Value>> {
    let tenant = tenant(&db, &ctx).await?;
    let reads = db.scripts().reads_records(tenant, &script).await;
    let reads = reads.map_err(|failure| Error::Internal(format!("{failure:?}")))?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    crm_services::check_read(&mut tx, "support", &reads.records).await?;
    Ok(Json(json!(reads.records)))
}

/// The CRM, with something that runs scripts.
async fn running(pool: &PgPool) -> (Db, Router) {
    let mut modules = crm_app::modules();
    modules.push(Box::new(Running));
    let registry = Registry::new(modules).unwrap();
    let registry = registry.with_scripts(Runner::new(env!("CARGO_BIN_EXE_crm")));
    let db = db_of(pool, &registry).await;
    let config = OidcConfig {
        public_url: "https://crm.example.com".to_owned(),
        secret_key: secret_key(),
        allow_private_network: true,
    };
    let app = registry.router(db.clone(), Oidc::new(config).unwrap());
    (db, app)
}

/// Norelia, with the tickets of the module « Support » and the items of another one.
async fn support(pool: &PgPool) -> (Db, Company, Client) {
    let (db, app) = running(pool).await;
    let (mut norelia, mut recette) = ready(&db).await;
    recette.app = app.clone();
    norelia.client.app = app;
    let stock = module("stock", "Stock", &["base"]);
    recette.ok("POST", MODULES, stock).await;
    add(&recette, "stock", object("item", "Article", "Articles")).await;
    (db, norelia, recette)
}

async fn given(client: &Client, script: &str, data: &Value) -> Value {
    let asked = json!({ "script": script, "data": data });
    client.ok("POST", "/running", asked).await
}

const FOLDER: &str = r#"{ "a:": record("account", $.account), "folder": a:$.folder }"#;

#[sqlx::test(migrations = false)]
async fn a_script_reads_a_record_by_its_id(pool: PgPool) {
    let (_db, norelia, recette) = support(&pool).await;
    let blind = json!({ "name": "Stock", "permissions": [] });
    let blind = recette.ok("POST", "/roles", blind).await;
    let own = json!({ "name": "Ventes", "permissions": ["accounts.read"],
                      "scopes": { "accounts.read": "own" } });
    let own = recette.ok("POST", "/roles", own).await;
    let eve = join_as(&recette, "eve", &blind["id"]).await;
    let hugo = join_as(&recette, "hugo", &own["id"]).await;
    close(&recette).await;
    let parent = crate::workflow_actions::account(&recette, "Groupe ACME", Some("D-1")).await;
    let acme = json!({ "name": "ACME", "status": "customer", "parent_id": parent,
                       "extended": { "folder": "D-7" } });
    let acme = recette.ok("POST", "/accounts", acme).await;
    let ticket = json!({ "name": "Panne", "extended": { "folder": "D-9", "account": acme["id"] } });
    let ticket = recette.ok("POST", TICKETS, ticket).await;

    // From a ticket to its account, then to the one above it.
    let script = r#"{
        "t:": record("m_support:ticket", $.ticket),
        "a:": record("account", t:$.account),
        "above:": record("account", a:$.parent_id),
        "ticket": t:$.name, "id": a:$.id, "folder": a:$.folder, "status": a:$.status,
        "above": above:$.name, "none": record("account", above:$.parent_id) }"#;
    let found = given(&recette, script, &json!({ "ticket": ticket["id"] })).await;
    let expected = json!({ "ticket": "Panne", "id": acme["id"], "folder": "D-7",
                           "status": "customer", "above": "Groupe ACME", "none": null });
    assert_eq!(found, expected);

    // What is not there, whatever the reason, is the same answer.
    let all = r#"record("account", $.account)"#;
    let nothing = async |client: &Client, script: &str, account: Value| {
        let found = given(client, script, &json!({ "account": account })).await;
        assert_eq!(found, Value::Null, "{account}");
    };
    for key in [
        Value::Null,
        json!(""),
        json!("ACME"),
        json!(12),
        json!("0199f6b0-0000-7000-8000-000000000000"),
    ] {
        nothing(&recette, all, key).await;
    }
    let folder = given(&recette, FOLDER, &json!({ "account": null })).await;
    assert_eq!(folder, json!({ "folder": null }));
    // Of another environment, and of a module that this one does not need.
    nothing(&norelia.client, all, acme["id"].clone()).await;
    let item = json!({ "name": "Vis", "extended": {} });
    let item = recette.ok("POST", "/records/stock/item", item).await;
    let items = r#"record("m_stock:item", $.account)"#;
    nothing(&recette, items, item["id"].clone()).await;

    // Of someone who does not see it, or only sees their own.
    nothing(&eve, all, acme["id"].clone()).await;
    nothing(&hugo, all, acme["id"].clone()).await;

    // Neither its version nor anything that the CRM does not tell is there.
    let found = given(&recette, all, &json!({ "account": acme["id"] })).await;
    assert_eq!(found["name"], "ACME");
    assert_eq!(found.get("version"), None);
    let archive = format!("/accounts/{}/archive", id(&acme));
    recette.ok("POST", &archive, Value::Null).await;
    nothing(&recette, all, acme["id"].clone()).await;

    // Too many of them: the script is stopped. The same one is only read once.
    let each = |key: &str| format!(r#"[ {{ "$source": $, "a": record("account", {key}) }} ]"#);
    let many: Vec<_> = (0..60).map(|_| Uuid::now_v7()).collect();
    let found = given(&recette, &each("$"), &json!(many)).await;
    assert_eq!(found, json!({ "too_many": crm_scripts::MAX_RECORDS }));
    let one = format!("{:?}", many[0].to_string());
    let same = given(&recette, &each(&one), &json!(many)).await;
    assert_eq!(same.as_array().unwrap().len(), 60);
}

#[sqlx::test(migrations = false)]
async fn a_script_only_reads_what_its_module_needs(pool: PgPool) {
    let (_db, _norelia, recette) = support(&pool).await;
    let check = async |script: &str| {
        let asked = json!({ "script": script });
        recette.send("POST", "/running/check", asked).await
    };
    let (status, reads) = check(FOLDER).await;
    assert_eq!((status.as_u16(), reads), (200, json!(["account"])));
    let refused = check(r#"record("invoice", $.id)"#).await;
    assert_eq!(why(&refused), refusal(422, "-", "script_object_unknown"));
    assert_eq!(refused.1["error"]["object"], "invoice");
    let item = r#"record("m_stock:item", $.id)"#;
    let refused = check(item).await;
    assert_eq!(
        why(&refused),
        refusal(422, "-", "script_object_out_of_reach")
    );
    assert_eq!(refused.1["error"]["module"], "stock");

    let needs = change("Support", &["base", "stock"]);
    recette
        .ok("PUT", &format!("{MODULES}/support"), needs)
        .await;
    assert_eq!(check(item).await.0, 200);
    let items = schema_of(&recette, "m_stock.item").await;
    recette
        .ok("POST", &items, field("place", "Place", "text"))
        .await;
    let item = json!({ "name": "Vis", "extended": { "place": "B12" } });
    close(&recette).await;
    let item = recette.ok("POST", "/records/stock/item", item).await;
    let place = r#"{ "i:": record("m_stock:item", $.id), "place": i:$.place }"#;
    assert_eq!(given(&recette, place, &item).await["place"], "B12");
}
