//! Taking away a module of the tenant, or one of its objects or tables, and having
//! back what was archived.

use axum::Router;
use crm_kernel::culture::Names;
use crm_kernel::events::BoxFuture;
use crm_kernel::uses::{Setting, Usage};
use crm_kernel::{Db, Migration, Module, Registry, TenantTx};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as};
use crate::batches::{lines, open};
use crate::common::{Client, db, db_of, inside};
use crate::copies::{Company, count};
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, deal, field, id, object, ready, schema_of};
use crate::updates::{ended, update_of, used};

pub const SALES: &str = "/schemas/modules/sales";
const DEAL_OBJECT: &str = "/schemas/modules/sales/objects/deal";
pub const LINES: &str = "m_sales.deal__lines";
pub const CONTRACTS: &str = "m_sales.base__accounts__contracts";
const ARCHIVES: &str = "/schemas/archives";
const SEE_PAGE: &str = "m_sales:page:follow_up.read";

pub async fn delete(client: &Client, path: &str) {
    client.ok("DELETE", path, Value::Null).await;
}

pub async fn get(client: &Client, path: &str) -> Value {
    client.ok("GET", path, Value::Null).await
}

/// « Lignes » of an opportunity and « Contrats » of an account, with a field each.
async fn tables(recette: &Client) {
    recette.ok("PUT", SALES, change("Ventes", &["base"])).await;
    for (object, key, name, table) in [
        ("m_sales.deal", "lines", "Lignes", LINES),
        ("accounts", "contracts", "Contrats", CONTRACTS),
    ] {
        let input = json!({ "object": object, "key": key, "labels": { "fr": name } });
        let path = format!("{SALES}/linked_tables");
        recette.ok("POST", &path, input).await;
        let fields = schema_of(recette, table).await;
        recette
            .ok("POST", &fields, field("name", "Nom", "text"))
            .await;
    }
}

fn widget(key: &str, object: &str) -> Value {
    json!({ "key": key, "labels": { "fr": key }, "component": "number", "object": object,
            "definition": { "places": { "value": [
                { "type": "calculation", "calculation": "count" }] } } })
}

fn named(key: &str, name: &str, object: &str, definition: Value) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "object": object, "definition": definition })
}

fn filled() -> Value {
    json!({ "matching": "all", "conditions": [
        { "type": "field", "field": "name", "is": "filled" }] })
}

/// Guards, a list, a preset, a page with a widget of the module.
async fn dressed(recette: &Client) {
    tables(recette).await;
    let fields = schema_of(recette, "m_sales.deal").await;
    let mut unit = field("unit", "Unité", "list");
    unit["new_list"] = json!({ "labels": { "fr": "Unités" }, "tree": false });
    recette.ok("POST", &fields, unit).await;
    let guard = named("big_deal", "Grosse affaire", DEAL, filled());
    recette.ok("POST", "/guards", guard).await;
    let preset = json!({ "target": "m_sales.deal", "labels": { "fr": "Standard" },
        "fields": { "name": { "mode": "constant", "value": "Affaire" } } });
    recette.ok("POST", "/presets", preset).await;
    recette.ok("POST", "/widgets", widget("deals", DEAL)).await;
    let page = json!({ "key": "follow_up", "labels": { "fr": "Suivi" } });
    recette.ok("POST", "/widgets/pages/sales", page).await;
    for name in ["Vente", "Autre"] {
        let rights = json!(["m_sales:deal.read", SEE_PAGE]);
        let role = json!({ "name": name, "permissions": rights });
        recette.ok("POST", "/roles", role).await;
    }
}

pub async fn record(client: &Client, name: &str) -> Value {
    let deal = json!({ "name": name, "assigned_user_id": null });
    client.ok("POST", DEALS, deal).await
}

async fn row(client: &Client, table: &str, record: &str, name: &str) {
    let path = format!("/linked/{table}/{record}");
    let input = json!({ "extended": { "name": name } });
    client.ok("POST", &path, input).await;
}

/// Where a role is, and what it can do.
async fn role(client: &Client, name: &str) -> (String, Value) {
    let roles = get(client, "/roles").await;
    let mut roles = roles.as_array().unwrap().iter();
    let role = roles.find(|role| role["name"] == name).unwrap();
    (format!("/roles/{}", id(role)), role["permissions"].clone())
}

/// Closes the batch of the copy and gives its number.
pub async fn ended_batch(recette: &Client) -> i64 {
    let closed = json!({ "name": "Retrait" });
    let made = recette.ok("POST", crate::batches::CLOSE, closed).await;
    made["number"].as_i64().unwrap()
}

/// Puts a copy in production with one answer to all that is asked.
pub async fn apply(norelia: &Company, copy: &Value, recette: &Client, answer: &str) {
    let version = ended_batch(recette).await;
    let claire = &norelia.client;
    let update = update_of(copy);
    let shown = get(claire, &update).await;
    let choices: serde_json::Map<_, _> = used(&shown)
        .into_iter()
        .map(|(_, _, id)| (id.as_str().unwrap().to_owned(), json!(answer)))
        .collect();
    let input = json!({ "version": version, "choices": choices });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
}

/// The module in production: two opportunities, three rows, one contract.
pub async fn sold(db: &crm_kernel::Db) -> (Company, Value, Client, String) {
    let (norelia, copy, recette) = ready(db).await;
    dressed(&recette).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let first = record(claire, "Toiture").await;
    record(claire, "Charpente").await;
    for name in ["Tuiles", "Pose", "Transport"] {
        row(claire, LINES, id(&first), name).await;
    }
    let durand = claire.create("Aciéries Durand", None).await;
    row(claire, CONTRACTS, &durand, "C-1").await;
    open(&recette).await;
    (norelia, copy, recette, durand)
}

/// What the only thing that is asked has: each table with its count.
fn held(rows: &Value) -> Vec<(String, i64)> {
    let rows = rows.as_array().unwrap().iter();
    let told = |row: &Value| {
        let name = row["labels"]["fr"].as_str().unwrap().to_owned();
        (name, row["count"].as_i64().unwrap())
    };
    let mut all: Vec<_> = rows.map(told).collect();
    all.sort();
    all
}

fn all_of_it() -> Vec<(String, i64)> {
    let rows = [("Contrats", 1), ("Lignes", 3), ("Opportunités", 2)];
    rows.map(|(name, count)| (name.to_owned(), count)).to_vec()
}

fn change_of<'a>(shown: &'a Value, name: &str) -> &'a Value {
    let mut changes = shown["changes"].as_array().unwrap().iter();
    let found = changes.find(|change| change["title"]["fr"] == name);
    found.unwrap_or_else(|| panic!("no {name} in {shown}"))
}

/// Archived in production, then in the copy, with a batch open there.
pub async fn archived(db: &crm_kernel::Db) -> (Company, Value, Client, String) {
    let (norelia, copy, recette, durand) = sold(db).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    (norelia, copy, recette, durand)
}

#[sqlx::test(migrations = false)]
async fn a_module_goes_with_all_that_is_in_it(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    dressed(&recette).await;
    let role = json!({ "name": "Équipe", "permissions": ["m_sales:deal.read", "accounts.read"],
                       "scopes": { "m_sales:deal.read": "team" } });
    recette.ok("POST", "/roles", role).await;
    // What is made of the module on the screen of an account goes too.
    let supplied = get(&recette, "/widgets/screens/account/layout").await;
    assert!(supplied.to_string().contains(CONTRACTS), "{supplied}");

    // What goes is told first, the guards by name, and nothing is done yet.
    let shown = get(&recette, &format!("{SALES}/removal")).await;
    let told = lines(&shown);
    for line in [
        "removed Module Ventes",
        "removed Objet Opportunité",
        "removed Table liée Lignes",
        "removed Table liée Contrats",
        "removed Guard Grosse affaire",
        "removed Preset Standard",
        "removed Liste de valeurs Unités",
        "removed Widget deals",
        "removed Page Suivi",
    ] {
        assert!(told.contains(&line.to_owned()), "{line} in {told:?}");
    }
    assert_eq!(shown["archived"], false);
    assert_eq!(get(&recette, MODULES).await[0]["key"], "sales");

    delete(&recette, SALES).await;
    for path in [
        MODULES,
        "/schemas/objects",
        "/guards",
        "/presets",
        "/widgets",
        "/widgets/pages",
        ARCHIVES,
    ] {
        assert_eq!(get(&recette, path).await, json!([]), "{path}");
    }
    let layout = get(&recette, "/widgets/screens/account/layout").await;
    assert!(!layout.to_string().contains(CONTRACTS), "{layout}");
    let roles = get(&recette, "/roles").await;
    let role = roles.as_array().unwrap().iter();
    let mut role = role.filter(|role| role["name"] == "Équipe");
    let role = role.next().unwrap();
    assert_eq!(role["permissions"], json!(["accounts.read"]));
    assert_eq!(role["scopes"], json!({}));
    let database = inside(&pool, "Recette").await;
    let left: Vec<String> = sqlx::query_scalar(
        "SELECT schema_name::text FROM information_schema.schemata WHERE schema_name LIKE 'm\\_%'",
    )
    .fetch_all(&database)
    .await
    .unwrap();
    assert_eq!(left, Vec::<String>::new());
    // The journal still tells what it was.
    let events = get(&recette, "/events?kind=module.deleted").await;
    assert!(events.to_string().contains("Ventes"), "{events}");

    // Its key is free, and what takes it starts from nothing.
    recette
        .ok("POST", MODULES, module("sales", "Ventes", &[]))
        .await;
    add(&recette, "sales", deal()).await;
    close(&recette).await;
    assert_eq!(get(&recette, DEALS).await["items"], json!([]));

    // Only in a copy, in a batch, and never the base module.
    let answer = recette.send("DELETE", SALES, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    let claire = &norelia.client;
    let answer = claire.send("DELETE", SALES, Value::Null).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    open(&recette).await;
    let base = format!("{MODULES}/base");
    assert_eq!(recette.status("DELETE", &base, Value::Null).await, 404);
    let reader = json!({ "name": "Champs", "permissions": ["schemas.write"] });
    let reader = recette.ok("POST", "/roles", reader).await;
    let ines = join_as(&recette, "ines", &reader["id"]).await;
    let answer = ines.send("DELETE", SALES, Value::Null).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    drop(copy);
}

#[sqlx::test(migrations = false)]
async fn what_others_need_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    dressed(&recette).await;
    recette
        .ok("POST", MODULES, module("quotes", "Devis", &["sales"]))
        .await;
    add(&recette, "quotes", object("quote", "Devis", "Devis")).await;

    // Nothing uses it yet, but the module says that it needs it.
    let answer = recette.send("DELETE", SALES, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "module_needed"));
    assert_eq!(answer.1["error"]["by"]["fr"], "Devis");
    assert_eq!(answer.1["error"]["uses"], json!([]));

    // A field that leads to the object, even an archived one.
    let fields = schema_of(&recette, "m_quotes.quote").await;
    let mut link = field("deal", "Affaire", "link");
    link["target"] = json!("m_sales.deal");
    let link = recette.ok("POST", &fields, link).await;
    let of_link = json!({ "field": { "fr": "Affaire" } });
    for path in [SALES, DEAL_OBJECT] {
        let answer = recette
            .send("GET", &format!("{path}/removal"), Value::Null)
            .await;
        let told = &answer.1["error"];
        assert_eq!(told["by"]["fr"], "Devis", "{told}");
        match path {
            SALES => assert_eq!(told["uses"], json!([of_link.clone()])),
            _ => {
                assert_eq!(why(&answer), refusal(409, "-", "object_needed"));
                assert_eq!(told["used"], of_link);
            }
        }
    }
    let link = format!("{fields}/{}", id(&link));
    recette.ok("DELETE", &link, Value::Null).await;

    // A guard of another module compares with the object: nothing else tells it.
    let quotes = format!("{MODULES}/quotes");
    recette.ok("PUT", &quotes, change("Devis", &[])).await;
    let compares = json!({ "key": "same_name", "labels": { "fr": "Même nom" },
        "object": "m_quotes:quote", "other": DEAL, "definition": { "matching": "all",
        "conditions": [{ "type": "field", "field": "name", "is": "is", "other": "name" }] } });
    let compares = recette.ok("POST", "/guards", compares).await;
    let answer = recette.send("DELETE", DEAL_OBJECT, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "object_needed"));
    assert_eq!(answer.1["error"]["by"]["fr"], "Devis");
    let used = json!({ "guard": { "fr": "Même nom" } });
    assert_eq!(answer.1["error"]["used"], used);
    assert_eq!(get(&recette, "/guards").await.as_array().unwrap().len(), 2);

    // Once nothing needs it, it goes.
    delete(&recette, &format!("/guards/{}", id(&compares))).await;
    delete(&recette, SALES).await;
}

/// A module that has something of « Devis » rely on the guard of an opportunity.
struct Relying;

impl Module for Relying {
    fn name(&self) -> &'static str {
        "relying"
    }
    fn dependencies(&self) -> &'static [&'static str] {
        &["schemas"]
    }
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
    fn routes(&self) -> Router<Db> {
        Router::new()
    }
    fn uses<'a>(
        &'a self,
        tx: &'a mut TenantTx,
        setting: &'a Setting<'a>,
    ) -> BoxFuture<'a, crm_kernel::Result<Vec<Usage>>> {
        Box::pin(async move {
            let query = "SELECT id FROM schemas.objects WHERE module = 'quotes'";
            let ids: Vec<uuid::Uuid> = sqlx::query_scalar(query).fetch_all(tx.conn()).await?;
            let relies = (setting.kind, setting.key) == ("guard", "big_deal");
            let ids = ids.into_iter().filter(|_| relies);
            let labels = Names::new("Suivi", "Follow-up", "Suivi", "Suivi", "Suivi");
            Ok(ids
                .map(|id| Usage {
                    object: "widget",
                    id,
                    labels: labels.into(),
                })
                .collect())
        })
    }
}

#[sqlx::test(migrations = false)]
async fn a_guard_that_another_module_uses_stays(pool: PgPool) {
    let mut modules = crm_app::modules();
    modules.push(Box::new(Relying));
    let db = db_of(&pool, &Registry::new(modules).unwrap()).await;
    let (_, _, recette) = ready(&db).await;
    dressed(&recette).await;
    recette
        .ok("POST", MODULES, module("quotes", "Devis", &[]))
        .await;
    add(&recette, "quotes", object("quote", "Devis", "Devis")).await;
    for path in [SALES, DEAL_OBJECT] {
        let answer = recette.send("DELETE", path, Value::Null).await;
        assert_eq!(why(&answer), refusal(409, "-", "guard_needed"));
        let told = &answer.1["error"];
        assert_eq!(told["guard"]["fr"], "Grosse affaire");
        assert_eq!(told["by"]["fr"], "Devis");
        assert_eq!(told["used"]["widget"]["fr"], "Suivi");
    }
}

#[sqlx::test(migrations = false)]
async fn archived_or_erased_someone_decides(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, durand) = sold(&db).await;
    let claire = &norelia.client;
    delete(&recette, SALES).await;
    let version = ended_batch(&recette).await;

    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let asked = used(&shown);
    assert_eq!(asked.len(), 1, "one question for all of it: {asked:?}");
    assert_eq!((asked[0].0.as_str(), asked[0].1), ("Ventes", 6));
    let told = &change_of(&shown, "Ventes")["used"];
    assert_eq!(told["held"], "records");
    assert_eq!(told["can_keep"], true);
    assert_eq!(told["archived"], false);
    assert_eq!(held(&told["tables"]), all_of_it());

    // Nothing without an answer.
    let input = json!({ "version": version, "choices": {} });
    let answer = claire.send("POST", &update, input).await;
    assert_eq!(why(&answer), refusal(409, "-", "used_settings"));
    assert_eq!(
        get(claire, DEALS).await["items"].as_array().unwrap().len(),
        2
    );

    let id_of = asked[0].2.as_str().unwrap();
    let input = json!({ "version": version, "choices": { id_of: "keep" } });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");

    // Nobody sees it, and all of it is still there.
    let database = inside(&pool, "Norélia").await;
    for client in [claire, &recette] {
        for path in ["/schemas/objects", "/guards", "/widgets", "/widgets/pages"] {
            assert_eq!(get(client, path).await, json!([]), "{path}");
        }
        assert_eq!(client.status("GET", DEALS, Value::Null).await, 404);
        let rights = get(client, "/permissions").await.to_string();
        assert!(!rights.contains("m_sales"), "{rights}");
        let guards = get(client, "/guards/objects").await.to_string();
        assert!(!guards.contains("m_sales"), "{guards}");
        let archives = get(client, ARCHIVES).await;
        assert_eq!(archives.as_array().unwrap().len(), 1, "{archives}");
        let one = &archives[0];
        assert_eq!(
            (&one["kind"], &one["key"]),
            (&json!("module"), &json!("sales"))
        );
        assert_eq!(one["by"], "Claire");
        assert!(one["archived_at"].is_string());
        assert_eq!(held(&one["held"]), all_of_it());
        assert_eq!(one["tables"].as_array().unwrap().len(), 3);
    }
    assert_eq!(count(&database, "m_sales.deal").await, 2);
    assert_eq!(count(&database, LINES).await, 3);
    // The account that had a contract is as it was.
    get(claire, &format!("/accounts/{durand}")).await;
    let history = get(claire, &format!("/accounts/{durand}/history")).await;
    assert!(!history.as_array().unwrap().is_empty());
    let events = get(claire, "/events").await.to_string();
    assert!(events.contains("m_sales:deal"), "{events}");

    // Of the two roles that could do something with it, one changes meanwhile and
    // the other one goes.
    open(&recette).await;
    let (vente, _) = role(&recette, "Vente").await;
    let input = json!({ "name": "Vente", "permissions": ["accounts.read"] });
    recette.ok("PUT", &vente, input).await;
    assert_eq!(role(&recette, "Vente").await.1, json!(["accounts.read"]));
    let (autre, _) = role(&recette, "Autre").await;
    delete(&recette, &autre).await;

    let path = format!("{SALES}/restoration");
    let back = get(&recette, &path).await;
    assert_eq!(back["with"], json!([]));
    assert_eq!(held(&back["held"]), all_of_it());
    recette
        .ok("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
    assert_eq!(get(&recette, ARCHIVES).await, json!([]));
    assert_eq!(get(&recette, "/guards").await[0]["key"], "big_deal");
    assert_eq!(get(&recette, "/widgets/pages").await[0]["key"], "follow_up");
    let version = ended_batch(&recette).await;
    assert_eq!(
        get(&recette, DEALS).await["items"],
        json!([]),
        "none in a copy"
    );

    let shown = get(claire, &update).await;
    assert_eq!(used(&shown), []);
    assert_eq!(held(&change_of(&shown, "Ventes")["back"]), all_of_it());
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let deals = get(claire, DEALS).await;
    let deals = deals["items"].as_array().unwrap();
    assert_eq!(deals.len(), 2);
    let roof = deals.iter().find(|deal| deal["name"] == "Toiture").unwrap();
    let rows = get(claire, &format!("/linked/{LINES}/{}", id(roof))).await;
    assert!(rows.to_string().contains("Tuiles"), "{rows}");
    let history = get(claire, &format!("{DEALS}/{}/history", id(roof))).await;
    assert!(history.as_array().unwrap().len() >= 4, "{history}");
    let rights = role(claire, "Vente").await.1;
    assert_eq!(
        rights,
        json!(["accounts.read", "m_sales:deal.read", SEE_PAGE])
    );
    let roles = get(claire, "/roles").await.to_string();
    assert!(!roles.contains("Autre"), "{roles}");
}

#[sqlx::test(migrations = false)]
async fn nothing_is_asked_without_a_record(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    dressed(&recette).await;
    apply(&norelia, &copy, &recette, "erase").await;
    open(&recette).await;
    delete(&recette, SALES).await;
    let version = ended_batch(&recette).await;
    let claire = &norelia.client;
    let shown = get(claire, &update_of(&copy)).await;
    assert_eq!(used(&shown), []);
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(get(claire, MODULES).await, json!([]));
    assert_eq!(get(claire, ARCHIVES).await, json!([]));
}

#[sqlx::test(migrations = false)]
async fn what_is_erased_comes_back_with_a_backup(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, durand) = sold(&db).await;
    let claire = &norelia.client;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let database = inside(&pool, "Norélia").await;
    let table: Option<String> = sqlx::query_scalar("SELECT to_regclass('m_sales.deal')::text")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(table, None);
    database.close().await;
    get(claire, &format!("/accounts/{durand}")).await;
    // What is told of the records that are gone does not look for them.
    get(claire, "/events").await;

    let backups = get(claire, BACKUPS).await;
    go_back(claire, &backups[0]).await;
    let deals = get(claire, DEALS).await;
    assert_eq!(deals["items"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = false)]
async fn an_archived_module_keeps_its_key_until_it_is_erased(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = archived(&db).await;
    let claire = &norelia.client;
    // It is looked at in production, and comes back from a copy only.
    let answer = claire
        .send("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    let answer = recette
        .send("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    open(&recette).await;
    let answer = recette
        .send("POST", MODULES, module("sales", "Autre", &[]))
        .await;
    assert_eq!(why(&answer), refusal(409, "key", "module_key_taken"));
    assert_eq!(answer.1["error"]["archived"], true);
    // Nothing changes in it, and nothing new relies on it.
    let answer = recette.send("PUT", SALES, change("Autre", &[])).await;
    assert_eq!(why(&answer), refusal(409, "-", "module_archived"));
    let path = format!("{SALES}/objects");
    let answer = recette.send("POST", &path, object("a", "A", "As")).await;
    assert_eq!(why(&answer), refusal(409, "-", "module_archived"));
    let needs = module("quotes", "Devis", &["sales"]);
    assert_eq!(recette.send("POST", MODULES, needs).await.0, 422);

    let shown = get(&recette, &format!("{SALES}/removal")).await;
    assert_eq!(shown["archived"], true);
    assert_eq!(held(&shown["held"]), all_of_it());
    delete(&recette, SALES).await;
    let version = ended_batch(&recette).await;
    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let told = &change_of(&shown, "Ventes")["used"];
    assert_eq!(
        (&told["can_keep"], &told["archived"]),
        (&json!(false), &json!(true))
    );
    let one = told["id"].as_str().unwrap();
    let input = json!({ "version": version, "choices": { one: "keep" } });
    let answer = claire.send("POST", &update, input).await;
    assert_eq!(why(&answer), refusal(409, "-", "used_settings"));
    let input = json!({ "version": version, "choices": { one: "erase" } });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(get(claire, ARCHIVES).await, json!([]));
    open(&recette).await;
    recette
        .ok("POST", MODULES, module("sales", "Ventes", &[]))
        .await;
}

#[sqlx::test(migrations = false)]
async fn what_it_needs_comes_back_with_it(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = sold(&db).await;
    let claire = &norelia.client;
    let quotes = format!("{MODULES}/quotes");
    recette
        .ok("POST", MODULES, module("quotes", "Devis", &["sales"]))
        .await;
    add(&recette, "quotes", object("quote", "Devis", "Devis")).await;
    let fields = schema_of(&recette, "m_quotes.quote").await;
    let mut link = field("deal", "Affaire", "link");
    link["target"] = json!("m_sales.deal");
    recette.ok("POST", &fields, link).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let quote = json!({ "name": "D-1", "assigned_user_id": null });
    claire.ok("POST", "/records/quotes/quote", quote).await;

    open(&recette).await;
    delete(&recette, &quotes).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    open(&recette).await;
    // An archived one still needs it.
    let answer = recette.send("DELETE", SALES, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "module_needed"));
    assert_eq!(answer.1["error"]["archived"], true);

    let back = get(&recette, &format!("{quotes}/restoration")).await;
    assert_eq!(back["with"], json!([{ "fr": "Ventes" }]));
    let mut names: Vec<_> = back["names"].as_array().unwrap().iter().collect();
    names.sort_by_key(|name| name["fr"].to_string());
    let all = ["Contrats", "Devis", "Lignes", "Opportunités"];
    assert_eq!(json!(names), json!(all.map(|name| json!({ "fr": name }))));
    recette
        .ok("POST", &format!("{quotes}/restore"), Value::Null)
        .await;
    assert_eq!(get(&recette, ARCHIVES).await, json!([]));
    apply(&norelia, &copy, &recette, "erase").await;
    let left = get(claire, DEALS).await;
    assert_eq!(left["items"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = false)]
async fn an_object_or_a_table_alone(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, durand) = sold(&db).await;
    let claire = &norelia.client;
    let contracts = format!("{SALES}/linked_tables/accounts/contracts");
    delete(&recette, DEAL_OBJECT).await;
    delete(&recette, &contracts).await;
    let version = ended_batch(&recette).await;
    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let asked = used(&shown);
    let told: Vec<_> = asked
        .iter()
        .map(|(n, count, _)| (n.as_str(), *count))
        .collect();
    assert_eq!(told, [("Contrats", 1), ("Opportunité", 5)]);
    let choices = json!({ asked[0].2.as_str().unwrap(): "keep",
                          asked[1].2.as_str().unwrap(): "keep" });
    let input = json!({ "version": version, "choices": choices });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    let archives = get(claire, ARCHIVES).await;
    let kinds = archives.as_array().unwrap().iter();
    let kinds: Vec<_> = kinds.map(|one| one["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["object", "table"]);
    get(claire, &format!("/accounts/{durand}")).await;
    assert_eq!(get(claire, MODULES).await[0]["key"], "sales");

    open(&recette).await;
    // Their keys stay taken.
    let path = format!("{SALES}/objects");
    let answer = recette.send("POST", &path, object("deal", "A", "As")).await;
    assert_eq!(why(&answer), refusal(409, "key", "object_key_taken"));
    assert_eq!(answer.1["error"]["archived"], true);
    for path in [DEAL_OBJECT, &contracts] {
        recette
            .ok("POST", &format!("{path}/restore"), Value::Null)
            .await;
    }
    apply(&norelia, &copy, &recette, "erase").await;
    let rows = get(claire, &format!("/linked/{CONTRACTS}/{durand}")).await;
    assert!(rows.to_string().contains("C-1"), "{rows}");
    assert_eq!(
        get(claire, DEALS).await["items"].as_array().unwrap().len(),
        2
    );
}

#[sqlx::test(migrations = false)]
async fn one_that_takes_its_place_starts_from_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = sold(&db).await;
    let claire = &norelia.client;
    delete(&recette, SALES).await;
    recette
        .ok("POST", MODULES, module("sales", "Ventes", &[]))
        .await;
    add(&recette, "sales", deal()).await;
    let version = ended_batch(&recette).await;
    let update = update_of(&copy);
    let shown = get(claire, &update).await;
    let asked = used(&shown);
    assert_eq!(asked.len(), 1, "{shown}");
    let mut changes = shown["changes"].as_array().unwrap().iter();
    let told = changes.find(|change| !change["used"].is_null()).unwrap();
    assert_eq!(told["used"]["can_keep"], false);
    let input = json!({ "version": version, "choices": { asked[0].2.as_str().unwrap(): "erase" } });
    claire.ok("POST", &update, input).await;
    let shown = ended(claire).await;
    assert_eq!(shown["update"]["failure"], Value::Null, "{shown}");
    assert_eq!(get(claire, DEALS).await["items"], json!([]));
}
