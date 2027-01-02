//! The objects that a tenant makes in its modules, and their records.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{BATCH, CLOSE, hold, lines, norelia, open};
use crate::common::{Client, app, client, db, inside};
use crate::copies::{Company, count};
use crate::modules::{MODULES, change, files, module, refusal, why};

pub const DEALS: &str = "/records/sales/deal";
pub const DEAL: &str = "m_sales:deal";

pub fn object(key: &str, one: &str, several: &str) -> Value {
    json!({ "key": key, "labels": { "fr": one }, "plurals": { "fr": several } })
}

pub fn deal() -> Value {
    object("deal", "Opportunité", "Opportunités")
}

pub async fn add(client: &Client, module: &str, object: Value) -> Value {
    let path = format!("{MODULES}/{module}/objects");
    client.ok("POST", &path, object).await
}

pub async fn schema_of(client: &Client, target: &str) -> String {
    let path = format!("/schemas/tables/{target}");
    let schema = client.ok("PUT", &path, Value::Null).await;
    format!("/schemas/{}/fields", schema["id"].as_str().unwrap())
}

pub fn field(key: &str, label: &str, kind: &str) -> Value {
    json!({ "key": key, "labels": { "fr": label }, "type": kind, "multiple": false })
}

/// Norelia, with a copy being changed that has a module with opportunities.
pub async fn ready(db: &crm_kernel::Db) -> (Company, Value, Client) {
    let norelia = norelia(db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let sales = module("sales", "Ventes", &[]);
    recette.ok("POST", MODULES, sales).await;
    add(&recette, "sales", deal()).await;
    (norelia, copy, recette)
}

pub async fn close(client: &Client) {
    client.ok("POST", CLOSE, json!({ "name": "Objets" })).await;
}

pub fn id(value: &Value) -> &str {
    value["id"].as_str().unwrap()
}

async fn total(client: &Client, query: &str) -> Vec<String> {
    let page = client
        .ok("GET", &format!("{DEALS}{query}"), Value::Null)
        .await;
    let items = page["items"].as_array().unwrap().iter();
    items
        .map(|item| item["name"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn an_object_is_made_and_named(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let all = recette.ok("GET", "/schemas/objects", Value::Null).await;
    let expected = json!([{ "id": all[0]["id"], "module": "sales", "key": "deal",
                            "labels": { "fr": "Opportunité" },
                            "plurals": { "fr": "Opportunités" },
                            "retention_years": null, "retention_from": null }]);
    assert!(all[0]["id"].is_string());
    assert_eq!(all, expected);
    let claire = &norelia.client;
    let elsewhere = claire.ok("GET", "/schemas/objects", Value::Null).await;
    assert_eq!(elsewhere, json!([]));

    let path = format!("{MODULES}/sales/objects");
    for (key, name, status, field, reason) in [
        ("", "A", 422, "key", "required"),
        ("Deal", "A", 422, "key", "key_format"),
        ("2deal", "A", 422, "key", "key_format"),
        ("deal\"; DROP TABLE x; --", "A", 422, "key", "key_format"),
        (&"d".repeat(41), "A", 422, "key", "too_long"),
        ("deal", "A", 409, "key", "object_key_taken"),
        ("x_deal", "A", 409, "key", "object_key_reserved"),
        ("deal_history", "A", 409, "key", "object_key_reserved"),
        ("deal_inner", "A", 409, "key", "object_key_reserved"),
        ("order", "  opportunite ", 409, "labels.fr", "object_exists"),
    ] {
        let answer = recette.send("POST", &path, object(key, name, "Bs")).await;
        assert_eq!(why(&answer), refusal(status, field, reason), "{key}");
    }
    let answer = recette
        .send("POST", &path, object("order", "Commande", "OPPORTUNITÉS"))
        .await;
    assert_eq!(why(&answer), refusal(409, "plurals.fr", "object_exists"));
    let taken = recette.send("POST", &path, object("deal", "A", "As")).await;
    assert_eq!(taken.1["error"]["name"]["fr"], "Opportunité");
    let nowhere = format!("{MODULES}/nowhere/objects");
    assert_eq!(recette.status("POST", &nowhere, deal()).await, 404);

    // A word of SQL is a name like any other.
    add(&recette, "sales", object("order", "Commande", "Commandes")).await;
    let order = json!({ "name": "C-1", "assigned_user_id": null });
    recette.ok("POST", "/records/sales/order", order).await;
    // The same key in another module is another object.
    let claims = module("claims", "Réclamations", &[]);
    recette.ok("POST", MODULES, claims).await;
    add(&recette, "claims", deal()).await;

    // It is told everywhere as those of the program.
    let shown = recette.ok("GET", "/structure", Value::Null).await;
    assert!(shown.to_string().contains(DEAL), "{shown}");
    let granted = recette.ok("GET", "/permissions", Value::Null).await;
    let granted = granted.as_array().unwrap();
    let write = granted
        .iter()
        .find(|one| one["name"] == format!("{DEAL}.write"));
    assert_eq!(write.unwrap()["needs"], format!("{DEAL}.read"));

    // Named again, its key stays.
    let fields = schema_of(&recette, "m_sales.deal").await;
    let renamed = json!({ "labels": { "fr": "Affaire" }, "plurals": { "fr": "Affaires" } });
    let one = format!("{path}/deal");
    let answer = recette.ok("PUT", &one, renamed.clone()).await;
    assert_eq!(answer["key"], "deal");
    assert_eq!(answer["labels"]["fr"], "Affaire");
    let schema = fields.trim_end_matches("/fields");
    let schema = recette.ok("GET", schema, Value::Null).await;
    assert_eq!(schema["name"], "Affaires");
    let shown = recette.ok("GET", "/structure", Value::Null).await;
    let mut tables = shown["tables"].as_array().unwrap().iter();
    let ours = tables.find(|table| table["key"] == "m_sales.deal").unwrap();
    assert_eq!(ours["names"]["fr"], "Affaires");
    assert_eq!(ours["one"]["fr"], "Affaire");
    assert_eq!(ours["block"], "sales");
    let missing = format!("{path}/nothing");
    assert_eq!(recette.status("PUT", &missing, renamed.clone()).await, 404);

    let shown = recette.ok("GET", BATCH, Value::Null).await;
    assert!(
        lines(&shown).contains(&"added Objet Affaire".to_owned()),
        "{shown}"
    );

    // Not without the right, nor while the settings are locked.
    let role = json!({ "name": "Champs", "permissions": ["schemas.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    let quote = || object("quote", "Devis", "Devis");
    let answer = ines.send("POST", &path, quote()).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    let answer = ines.send("PUT", &one, renamed.clone()).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    close(&recette).await;
    hold(&pool, "Recette").await;
    for (method, path, body) in [("POST", &path, quote()), ("PUT", &one, renamed)] {
        let answer = recette.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }
}

#[sqlx::test(migrations = false)]
async fn its_records_are_as_those_of_an_account(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    for one in [
        field("amount", "Montant", "number"),
        field("tags", "Mots", "text"),
    ] {
        let mut one = one;
        one["multiple"] = json!(one["key"] == "tags");
        recette.ok("POST", &fields, one).await;
    }
    let mut stage = field("stage", "Étape", "list");
    stage["new_list"] = json!({ "labels": { "fr": "Étapes" }, "tree": false });
    let stage = recette.ok("POST", &fields, stage).await;
    let values = format!("/schemas/lists/{}/values", stage["list"].as_str().unwrap());
    let won = json!({ "key": "won", "labels": { "fr": "Gagnée" }, "parent_id": null });
    recette.ok("POST", &values, won).await;
    let reader = [json!("m_sales:deal.read")];
    let writer = [json!("m_sales:deal.write"), json!("m_sales:deal.archive")];
    let role = json!({ "name": "Lecture", "permissions": reader,
                       "scopes": { "m_sales:deal.read": "own" } });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    let role = json!({ "name": "Ventes", "permissions": writer });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let role = json!({ "name": "Comptes", "permissions": ["accounts.read"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    let guard = json!({ "labels": { "fr": "Grosse" }, "object": DEAL,
        "definition": { "matching": "all", "conditions": [
            { "type": "field", "field": "extended.amount", "is": "above", "value": 100 }] } });
    let guard = recette.send("POST", "/guards", guard).await;
    assert!(guard.0.is_success(), "{}", guard.1);
    close(&recette).await;

    let input = |name: &str, extended: Value| json!({ "name": name, "assigned_user_id": null, "extended": extended });
    let big = input(
        "Usine",
        json!({ "amount": 250, "tags": ["a", "b"], "stage": "won" }),
    );
    let big = hugo.ok("POST", DEALS, big).await;
    assert_eq!(big["version"], 1);
    hugo.ok("POST", DEALS, input("Atelier", json!({ "amount": 5 })))
        .await;
    let answer = hugo.send("POST", DEALS, input(" ", json!({}))).await;
    assert_eq!(why(&answer), refusal(422, "name", "required"));
    assert_eq!(total(&hugo, "").await, ["Atelier", "Usine"]);
    assert_eq!(total(&hugo, "?descending=true").await, ["Usine", "Atelier"]);
    assert_eq!(total(&hugo, "?sort=created_at").await, ["Usine", "Atelier"]);
    assert_eq!(total(&hugo, "?search=SIN").await, ["Usine"]);
    assert_eq!(total(&hugo, "?limit=1&offset=1").await, ["Usine"]);
    assert_eq!(total(&hugo, "?guard=grosse").await, ["Usine"]);
    let page = hugo.ok("GET", DEALS, Value::Null).await;
    assert_eq!(page["total"], 2);
    assert_eq!(page["items"][1]["extended"]["tags"], json!(["a", "b"]));

    let one = format!("{DEALS}/{}", id(&big));
    let before = chrono::Utc::now();
    let members = hugo.ok("GET", "/users", Value::Null).await;
    let members = members.as_array().unwrap().clone();
    let lea_id = members.iter().find(|member| member["name"] == "lea");
    let lea_id = lea_id.unwrap()["id"].clone();
    let mut changed = input("Usine de Lyon", json!({ "amount": 300, "stage": "won" }));
    changed["assigned_user_id"] = lea_id.clone();
    let body = json!({ "version": 1, "record": changed });
    assert_eq!(hugo.ok("PUT", &one, body.clone()).await["version"], 2);
    let answer = hugo.send("PUT", &one, body).await;
    assert_eq!(why(&answer), refusal(409, "-", "record_changed"));
    let at = before.to_rfc3339().replace('+', "%2B");
    let past = hugo.ok("GET", &format!("{one}?at={at}"), Value::Null).await;
    assert_eq!(past["name"], "Usine");
    assert_eq!(past["extended"]["amount"], 250);
    let history = hugo.ok("GET", &format!("{one}/history"), Value::Null).await;
    assert_eq!(history[0]["kind"], format!("{DEAL}.updated"));
    assert!(history.to_string().contains("Usine de Lyon"), "{history}");

    // Whoever sees only their own does not know of the others.
    assert_eq!(total(&lea, "").await, ["Usine de Lyon"]);
    let answer = lea
        .send("PUT", &one, json!({ "version": 2, "record": changed }))
        .await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    let archive = format!("{one}/archive");
    assert_eq!(lea.status("POST", &archive, Value::Null).await, 403);
    let others = total(&hugo, "?search=Atelier").await;
    assert_eq!(others.len(), 1);
    let page = hugo
        .ok("GET", &format!("{DEALS}?search=Atelier"), Value::Null)
        .await;
    let other = format!("{DEALS}/{}", id(&page["items"][0]));
    for path in [other.clone(), format!("{other}/history")] {
        assert_eq!(lea.status("GET", &path, Value::Null).await, 404);
    }
    for path in [DEALS, &one, &format!("{one}/history")] {
        assert_eq!(ines.status("GET", path, Value::Null).await, 403, "{path}");
    }
    assert_eq!(
        hugo.status("GET", "/records/sales/nothing", Value::Null)
            .await,
        404
    );
    assert_eq!(
        hugo.status("GET", "/records/sales/deal%22", Value::Null)
            .await,
        404
    );

    // Archived, then back.
    hugo.ok("POST", &archive, Value::Null).await;
    assert_eq!(total(&hugo, "").await, ["Atelier"]);
    assert_eq!(total(&hugo, "?archived=true").await, ["Usine de Lyon"]);
    let restore = format!("{one}/restore");
    hugo.ok("POST", &restore, Value::Null).await;
    assert_eq!(total(&hugo, "").await.len(), 2);

    // Its page can be read, with what the program supplies.
    let page = format!("/widgets/screens/{DEAL}/page?record={}", id(&big));
    let page = hugo.ok("GET", &page, Value::Null).await;
    assert!(page.to_string().contains("records.history"), "{page}");

    // Someone takes over when the person in charge leaves.
    let lea_id = lea_id.as_str().unwrap();
    let path = format!("/users/{lea_id}/assigned");
    let assigned = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(
        assigned,
        json!([{ "object": DEAL, "count": 1, "field": null }])
    );
}

#[sqlx::test(migrations = false)]
async fn a_module_only_uses_the_lists_that_it_needs(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut industry = field("industry", "Secteur", "list");
    industry["list"] = json!("accounts.industries");
    let answer = recette.send("POST", &fields, industry.clone()).await;
    assert_eq!(why(&answer), refusal(422, "list", "list_out_of_reach"));
    assert_eq!(answer.1["error"]["module"], "base");

    let path = format!("{MODULES}/sales");
    recette.ok("PUT", &path, change("Ventes", &["base"])).await;
    let added = recette.ok("POST", &fields, industry).await;
    let answer = recette.send("PUT", &path, change("Ventes", &[])).await;
    assert_eq!(answer.0, 409);
    assert!(answer.1.to_string().contains("Secteur"), "{}", answer.1);
    // It is still there once archived.
    let field_path = format!("{fields}/{}", id(&added));
    recette
        .ok("POST", &format!("{field_path}/archive"), Value::Null)
        .await;
    let answer = recette.send("PUT", &path, change("Ventes", &[])).await;
    assert_eq!(answer.0, 409);
    recette.ok("DELETE", &field_path, Value::Null).await;
    recette.ok("PUT", &path, change("Ventes", &[])).await;

    // A list made there is of the module: the others have to need it.
    let mut stage = field("stage", "Étape", "list");
    stage["new_list"] = json!({ "labels": { "fr": "Étapes" }, "tree": false });
    let stage = recette.ok("POST", &fields, stage).await;
    let list = stage["list"].clone();
    let lists = recette.ok("GET", "/schemas/lists", Value::Null).await;
    let lists = lists.as_array().unwrap().iter();
    let mut lists = lists.filter(|one| one["key"] == list);
    assert_eq!(lists.next().unwrap()["module"], "sales");
    let claims = module("claims", "Réclamations", &[]);
    recette.ok("POST", MODULES, claims).await;
    add(
        &recette,
        "claims",
        object("claim", "Réclamation", "Réclamations"),
    )
    .await;
    let claim = schema_of(&recette, "m_claims.claim").await;
    let accounts = schema_of(&recette, "accounts").await;
    let mut other = field("stage", "Étape", "list");
    other["list"] = list;
    for path in [&claim, &accounts] {
        let answer = recette.send("POST", path, other.clone()).await;
        assert_eq!(why(&answer), refusal(422, "list", "list_out_of_reach"));
        assert_eq!(answer.1["error"]["module"], "sales");
    }
    let path = format!("{MODULES}/claims");
    let needs = change("Réclamations", &["sales"]);
    recette.ok("PUT", &path, needs).await;
    recette.ok("POST", &claim, other).await;
}

#[sqlx::test(migrations = false)]
async fn an_object_goes_to_production_and_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    let fields = schema_of(&recette, "m_sales.deal").await;
    recette
        .ok("POST", &fields, field("note", "Remarque", "text"))
        .await;
    let mut stage = field("stage", "Étape", "list");
    stage["new_list"] = json!({ "labels": { "fr": "Étapes" }, "tree": false });
    recette.ok("POST", &fields, stage).await;
    // A preset fills it like any other object.
    let preset = json!({ "target": "m_sales.deal", "labels": { "fr": "Rappel" }, "fields": {},
                         "extended": { "note": { "mode": "constant", "value": "À rappeler" } } });
    recette.ok("POST", "/presets", preset).await;
    close(&recette).await;
    let stored = files(&pool, &norelia).await;
    for table in ["modules", "objects", "schemas", "fields", "lists"] {
        let path = format!("modules/sales/schemas.{table}.json");
        assert!(stored[&path].is_string(), "{path}");
    }
    assert!(stored["settings/schemas.objects.json"].is_null());
    assert!(
        !stored["settings/schemas.fields.json"]
            .to_string()
            .contains("Remarque")
    );
    // A record that only the copy has.
    let trial = json!({ "name": "Essai", "assigned_user_id": null });
    recette.ok("POST", DEALS, trial).await;

    put(claire, &copy, base + 1).await;
    assert_eq!(total(claire, "").await, Vec::<String>::new());
    let me = claire.ok("GET", "/users", Value::Null).await;
    let real = json!({ "name": "Usine de Norelia", "assigned_user_id": me[0]["id"],
                       "extended": { "note": "Voir Jean" } });
    let real = claire.ok("POST", DEALS, real).await;

    // Another company knows nothing of it, even at its address.
    let other = client(&db, &app(&db), "Ailleurs").await;
    let address = format!("{DEALS}/{}", id(&real));
    for path in [DEALS, &address, &format!("{address}/history")] {
        assert_eq!(other.status("GET", path, Value::Null).await, 404, "{path}");
    }
    let stolen = json!({ "name": "Vol", "assigned_user_id": null });
    assert_eq!(other.status("POST", DEALS, stolen).await, 404);
    for path in ["/permissions", "/structure", "/schemas/objects"] {
        let told = other.ok("GET", path, Value::Null).await.to_string();
        assert!(
            !told.contains("m_sales") && !told.contains("deal"),
            "{path}"
        );
    }

    // Another copy has it, without what tells who it is about.
    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    let copied = essais.ok("GET", DEALS, Value::Null).await;
    assert_eq!(copied["total"], 1, "{copied}");
    let one = &copied["items"][0];
    assert_eq!(one["id"], real["id"]);
    assert_eq!(one["assigned_user_id"], Value::Null);
    assert_eq!(one["extended"], json!({}));
    let masked = one["name"].as_str().unwrap();
    assert!(
        !masked.is_empty() && !masked.contains("Norelia"),
        "{masked}"
    );

    // Abandoning takes away what was made since.
    open(&recette).await;
    add(&recette, "sales", object("order", "Commande", "Commandes")).await;
    recette.ok("DELETE", BATCH, Value::Null).await;
    let database = inside(&pool, "Recette").await;
    let left: Option<String> = sqlx::query_scalar("SELECT to_regclass('m_sales.order')::text")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(left, None);
    assert_eq!(count(&database, "m_sales.deal").await, 1);

    // The backup made before gives back a production without it, and forth.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(claire.status("GET", DEALS, Value::Null).await, 404);
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    assert_eq!(total(claire, "").await, ["Usine de Norelia"]);
}
