//! The tables that a tenant links to its objects, and to those of the program.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{BATCH, CLOSE, hold, lines, open};
use crate::common::{Client, db, inside};
use crate::copies::count;
use crate::modules::{MODULES, change, files, module, refusal, why};
use crate::objects::{DEALS, add as add_object, close, field, id, object, ready, schema_of};
use crate::updates::update_of;

const LINES: &str = "m_sales.deal__lines";
pub const CONTRACTS: &str = "m_sales.base__accounts__contracts";

fn table(object: &str, key: &str, name: &str) -> Value {
    json!({ "object": object, "key": key, "labels": { "fr": name } })
}

fn tables(module: &str) -> String {
    format!("{MODULES}/{module}/linked_tables")
}

/// « Lignes » of an opportunity, and « Contrats » of an account.
pub async fn both(recette: &Client) -> (String, String) {
    let needs = change("Ventes", &["base"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), needs).await;
    let path = tables("sales");
    let lines = table("m_sales.deal", "lines", "Lignes");
    recette.ok("POST", &path, lines).await;
    let contracts = table("accounts", "contracts", "Contrats");
    recette.ok("POST", &path, contracts).await;
    let of_lines = schema_of(recette, LINES).await;
    let mut product = field("product", "Produit", "text");
    product["required"] = json!(true);
    recette.ok("POST", &of_lines, product).await;
    let mut quantity = field("quantity", "Quantité", "number");
    quantity["minimum"] = json!(1);
    recette.ok("POST", &of_lines, quantity).await;
    let mut tags = field("tags", "Mots", "text");
    tags["multiple"] = json!(true);
    recette.ok("POST", &of_lines, tags).await;
    let of_contracts = schema_of(recette, CONTRACTS).await;
    recette
        .ok(
            "POST",
            &of_contracts,
            field("number", "Numéro de contrat", "text"),
        )
        .await;
    (of_lines, of_contracts)
}

fn line(product: &str, quantity: i64) -> Value {
    json!({ "extended": { "product": product, "quantity": quantity } })
}

fn rows(table: &str, record: &Value) -> String {
    format!("/linked/{table}/{}", id(record))
}

async fn deal(client: &Client, name: &str) -> Value {
    let deal = json!({ "name": name, "assigned_user_id": null });
    client.ok("POST", DEALS, deal).await
}

async fn history(client: &Client, record: &str) -> Vec<Value> {
    let path = format!("{record}/history");
    let events = client.ok("GET", &path, Value::Null).await;
    events.as_array().unwrap().clone()
}

/// What is asked at this address: the key of the action, then of each parameter.
async fn asked(client: &Client, path: &str) -> (String, Vec<String>, Value) {
    let form = client.ok("GET", path, Value::Null).await;
    let text = |value: &Value| value["key"].as_str().unwrap().to_owned();
    let parameters = form["parameters"].as_array().unwrap();
    let keys = parameters.iter().map(text).collect();
    (text(&form["action"]), keys, form["parameters"].clone())
}

#[sqlx::test(migrations = false)]
async fn the_server_tells_what_objects_tables_and_lists_ask(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let of_lines = "/schemas/tables/m_sales.deal/new-linked-table/form";
    let of_contracts = "/schemas/tables/accounts/new-linked-table/form";
    let (_, _, parameters) = asked(&recette, of_contracts).await;
    let module = parameters.as_array().unwrap().last().unwrap().clone();
    assert_eq!(module["key"], "module");
    // No module needs that of the accounts yet.
    assert_eq!(module["choices"], json!([]));

    both(&recette).await;
    let (action, _, parameters) = asked(&recette, of_contracts).await;
    assert_eq!(action, "add_linked_table");
    let module = parameters.as_array().unwrap().last().unwrap().clone();
    assert_eq!(module["choices"][0]["value"], "sales");
    // It can only be in the module of its object.
    let (_, keys, _) = asked(&recette, of_lines).await;
    assert_eq!(keys, ["labels.fr", "labels.en", "key"]);

    let new = format!("{MODULES}/sales/new-object/form");
    let (action, keys, _) = asked(&recette, &new).await;
    assert_eq!(action, "add_table");
    // The name in English only makes the key: the company does not speak it.
    assert_eq!(keys, ["labels.fr", "plurals.fr", "labels.en", "key"]);
    for path in ["objects/deal", "linked_tables/accounts/contracts"] {
        let path = format!("{MODULES}/sales/{path}/form");
        assert_eq!(asked(&recette, &path).await.0, "update");
    }

    let (action, keys, _) = asked(&recette, "/schemas/new-list/form").await;
    assert_eq!(action, "add_list");
    assert_eq!(keys, ["labels.fr", "labels.en", "key", "tree"]);
    let levels =
        json!({ "list": { "key": "levels", "labels": { "fr": "Niveaux" }, "tree": false } });
    recette.ok("POST", "/schemas/lists", levels).await;
    let (action, keys, _) = asked(&recette, "/schemas/lists/levels/form").await;
    assert_eq!(action, "update");
    assert_eq!(keys, ["labels.fr", "key"]);

    for path in [
        // The CRM supplies it: its name stays.
        "/schemas/lists/accounts.industries/form".to_owned(),
        format!("{MODULES}/ghost/new-object/form"),
        format!("{MODULES}/sales/objects/ghost/form"),
        format!("{MODULES}/sales/linked_tables/accounts/ghost/form"),
        "/schemas/tables/ghost/new-linked-table/form".to_owned(),
    ] {
        assert_eq!(recette.send("GET", &path, Value::Null).await.0, 404);
    }
}

#[sqlx::test(migrations = false)]
async fn a_table_is_linked_to_any_object_within_reach(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let path = tables("sales");
    // Nothing of the base module without saying so.
    let contracts = || table("accounts", "contracts", "Contrats");
    let answer = recette.send("POST", &path, contracts()).await;
    assert_eq!(why(&answer), refusal(422, "object", "object_out_of_reach"));
    assert_eq!(answer.1["error"]["module"], "base");
    let claims = module("claims", "Réclamations", &["sales"]);
    recette.ok("POST", MODULES, claims).await;
    // Even needed, another module of the company keeps its objects as they are.
    let answer = recette
        .send(
            "POST",
            &tables("claims"),
            table("m_sales.deal", "lines", "Lignes"),
        )
        .await;
    assert_eq!(why(&answer), refusal(422, "object", "object_out_of_reach"));

    both(&recette).await;
    let all = recette
        .ok("GET", "/schemas/linked_tables", Value::Null)
        .await;
    assert_eq!(all.as_array().unwrap().len(), 2);
    assert_eq!(
        all[1],
        json!({ "module": "sales", "object": "accounts", "key": "contracts",
                "labels": { "fr": "Contrats" }, "table": CONTRACTS,
                "kind": "lines", "guard": null, "host": null,
                "own_rights": false, "can_read": true, "can_write": true })
    );

    for (object, key, name, status, field, reason) in [
        ("m_sales.deal", "", "A", 422, "key", "required"),
        ("m_sales.deal", "Notes", "A", 422, "key", "key_format"),
        ("m_sales.deal", "2notes", "A", 422, "key", "key_format"),
        (
            "m_sales.deal",
            "a; DROP TABLE x",
            "A",
            422,
            "key",
            "key_format",
        ),
        ("m_sales.deal", "lines", "A", 409, "key", "table_key_taken"),
        ("m_sales.deal", "name", "A", 409, "key", "table_key_taken"),
        (
            "m_sales.deal",
            "extended",
            "A",
            409,
            "key",
            "table_key_taken",
        ),
        (
            "m_sales.deal",
            "a_history",
            "A",
            409,
            "key",
            "object_key_reserved",
        ),
        (
            "m_sales.deal",
            "rows",
            " lignes ",
            409,
            "labels.fr",
            "table_exists",
        ),
        ("m_sales.deal", "rows", "", 422, "labels.fr", "required"),
        // Those of the base module count too.
        ("accounts", "addresses", "A", 409, "key", "table_key_taken"),
        ("accounts", "contracts", "A", 409, "key", "table_key_taken"),
        (
            "accounts",
            "places",
            "ADRESSES",
            409,
            "labels.fr",
            "table_exists",
        ),
        ("nowhere", "rows", "A", 422, "object", "unknown_object"),
        // No table in another.
        (LINES, "rows", "A", 422, "object", "unknown_object"),
        (
            "accounts.addresses",
            "rows",
            "A",
            422,
            "object",
            "unknown_object",
        ),
    ] {
        let answer = recette.send("POST", &path, table(object, key, name)).await;
        assert_eq!(
            why(&answer),
            refusal(status, field, reason),
            "{object} {key} {name}"
        );
    }
    let taken = recette
        .send("POST", &path, table("accounts", "addresses", "A"))
        .await;
    assert_eq!(taken.1["error"]["name"]["fr"], "Adresses");
    // The same key for another object, or from another module, is another table.
    recette
        .ok("POST", &path, table("contacts", "contracts", "Contrats"))
        .await;
    let quotes = module("quotes", "Devis", &["base"]);
    recette.ok("POST", MODULES, quotes).await;
    let answer = recette.send("POST", &tables("quotes"), contracts()).await;
    assert_eq!(why(&answer), refusal(409, "key", "table_key_taken"));
    // An object cannot have the name of such a table.
    let answer = recette
        .send(
            "POST",
            &format!("{MODULES}/sales/objects"),
            object("deal__lines", "Ligne", "Lignes"),
        )
        .await;
    assert_eq!(why(&answer), refusal(409, "key", "object_key_reserved"));

    // Told with its object, and with the module where it is.
    let shown = recette.ok("GET", "/structure", Value::Null).await;
    let told = |key: &str| {
        let mut all = shown["tables"].as_array().unwrap().iter();
        all.find(|table| table["key"] == key).unwrap().clone()
    };
    assert_eq!(told(LINES)["block"], "sales");
    assert_eq!(told(CONTRACTS)["block"], "sales");
    assert_eq!(told(CONTRACTS)["names"]["fr"], "Contrats");
    assert_eq!(told("accounts.accounts")["block"], "base");

    // Named again, its key stays.
    let one = format!("{path}/accounts/contracts");
    let renamed = json!({ "labels": { "fr": "Conventions" } });
    let answer = recette.ok("PUT", &one, renamed.clone()).await;
    assert_eq!(answer["key"], "contracts");
    assert_eq!(answer["labels"]["fr"], "Conventions");
    let taken = json!({ "labels": { "fr": "Adresses" } });
    let answer = recette.send("PUT", &one, taken).await;
    assert_eq!(why(&answer), refusal(409, "labels.fr", "table_exists"));
    let missing = format!("{path}/accounts/nothing");
    assert_eq!(recette.status("PUT", &missing, renamed.clone()).await, 404);
    let elsewhere = format!("{}/accounts/contracts", tables("quotes"));
    assert_eq!(
        recette.status("PUT", &elsewhere, renamed.clone()).await,
        404
    );

    // Its module cannot do without the base module any more.
    let answer = recette
        .send("PUT", &format!("{MODULES}/sales"), change("Ventes", &[]))
        .await;
    assert_eq!(why(&answer), refusal(409, "needs.base", "module_in_use"));
    let uses = answer.1["error"]["uses"].to_string();
    assert!(uses.contains("Conventions"), "{uses}");

    let shown = recette.ok("GET", BATCH, Value::Null).await;
    let told = lines(&shown);
    assert!(
        told.contains(&"added Table liée Conventions".to_owned()),
        "{told:?}"
    );

    // Not without the right, nor while the settings are locked.
    let role = json!({ "name": "Champs", "permissions": ["schemas.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let ines = join_as(&recette, "ines", &role["id"]).await;
    for (method, path, body) in [
        ("POST", &path, table("accounts", "notes", "Notes")),
        ("PUT", &one, renamed.clone()),
    ] {
        let answer = ines.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    }
    close(&recette).await;
    hold(&pool, "Recette").await;
    for (method, path, body) in [
        ("POST", &path, table("accounts", "notes", "Notes")),
        ("PUT", &one, renamed),
    ] {
        let answer = recette.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }
}

#[sqlx::test(migrations = false)]
async fn its_lines_live_in_the_record(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    both(&recette).await;
    let reader = json!({ "name": "Lecture", "permissions": ["m_sales:deal.read"],
                         "scopes": { "m_sales:deal.read": "own" } });
    let reader = recette.ok("POST", "/roles", reader).await;
    let accounts = json!({ "name": "Comptes", "permissions": ["accounts.write"] });
    let accounts = recette.ok("POST", "/roles", accounts).await;
    let lea = join_as(&recette, "lea", &reader["id"]).await;
    let ines = join_as(&recette, "ines", &accounts["id"]).await;
    close(&recette).await;

    let made = deal(&recette, "Site de Lyon").await;
    let path = rows(LINES, &made);
    assert_eq!(recette.ok("GET", &path, Value::Null).await, json!([]));
    let mut first = line("Abonnement", 12);
    first["extended"]["tags"] = json!(["web", "an"]);
    let first = recette.ok("POST", &path, first).await;
    assert_eq!(
        first["extended"],
        json!({ "product": "Abonnement", "quantity": 12, "tags": ["web", "an"] })
    );
    let second = recette.ok("POST", &path, line("Formation", 1)).await;
    let before = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true);

    // What is refused is told of its field.
    for (extended, field, reason) in [
        (json!({ "quantity": 2 }), "extended.product", "required"),
        (
            json!({ "product": "A", "quantity": 0 }),
            "extended.quantity",
            "number_out_of_range",
        ),
        (
            json!({ "product": "A", "color": "red" }),
            "extended.color",
            "unknown_property",
        ),
    ] {
        let answer = recette
            .send("POST", &path, json!({ "extended": extended }))
            .await;
        assert_eq!(why(&answer), refusal(422, field, reason));
    }

    let one = format!("{path}/{}", id(&first));
    let mut changed = line("Abonnement", 20);
    changed["extended"]["tags"] = json!(["web", "an"]);
    let answer = recette.ok("PUT", &one, changed.clone()).await;
    assert_eq!(answer["extended"]["quantity"], 20);
    // Nothing changed is nothing told.
    recette.ok("PUT", &one, changed.clone()).await;
    let gone = format!("{path}/{}", id(&second));
    assert_eq!(recette.status("DELETE", &gone, Value::Null).await, 204);
    assert_eq!(recette.status("DELETE", &gone, Value::Null).await, 404);
    let kept = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(kept.as_array().unwrap().len(), 1);

    // All in the history of the record, with what was there before.
    let record = format!("{DEALS}/{}", id(&made));
    let events = history(&recette, &record).await;
    assert_eq!(events.len(), 5, "{events:?}");
    let removed = &events[0]["changes"][0];
    assert_eq!(removed["table_name"], LINES);
    assert_eq!(removed["action"], "delete");
    let updated = &events[1]["changes"][0];
    assert_eq!(updated["action"], "update");
    assert_eq!(updated["before"]["x_quantity"], 12);
    assert_eq!(updated["after"]["x_quantity"], 20);
    // And as it was then.
    let past = format!("{path}?at={before}");
    let past = recette.ok("GET", &past, Value::Null).await;
    assert_eq!(past.as_array().unwrap().len(), 2, "{past}");
    assert_eq!(past[0], first);
    assert_eq!(past[1]["extended"]["product"], "Formation");

    // The rights are those of the object: what they do not see is not there.
    assert_eq!(lea.status("GET", &path, Value::Null).await, 404);
    let profiles = recette.ok("GET", "/users", Value::Null).await;
    let mut profiles = profiles.as_array().unwrap().iter();
    let lea_id = profiles.find(|one| one["name"] == "lea").unwrap()["id"].clone();
    let hers = json!({ "name": "Site de Brest", "assigned_user_id": lea_id });
    let hers = recette.ok("POST", DEALS, hers).await;
    let hers = rows(LINES, &hers);
    recette.ok("POST", &hers, line("Audit", 1)).await;
    let shown = lea.ok("GET", &hers, Value::Null).await;
    assert_eq!(shown[0]["extended"]["product"], "Audit");
    let answer = lea.send("POST", &hers, line("A", 1)).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    assert_eq!(ines.status("GET", &path, Value::Null).await, 403);
    // A line is only that of its record.
    let elsewhere = format!("{hers}/{}", id(&first));
    assert_eq!(
        recette.status("PUT", &elsewhere, changed.clone()).await,
        404
    );
    assert_eq!(recette.status("DELETE", &elsewhere, Value::Null).await, 404);
    let nowhere = format!("/linked/accounts.addresses/{}", id(&made));
    assert_eq!(recette.status("GET", &nowhere, Value::Null).await, 404);
    let other = norelia.client.send("GET", &path, Value::Null).await;
    assert_eq!(other.0, 404);

    // On an account, those who may change accounts may change its contracts.
    let account = json!({ "name": "Aciéries Durand", "status": "customer" });
    let account = ines.ok("POST", "/accounts", account).await;
    let contracts = rows(CONTRACTS, &account);
    let number = json!({ "extended": { "number": "C-1" } });
    ines.ok("POST", &contracts, number).await;
    let shown = history(&ines, &format!("/accounts/{}", id(&account))).await;
    assert_eq!(shown[0]["kind"], "account.updated");
    assert_eq!(shown[0]["changes"][0]["table_name"], CONTRACTS);
    // The row, then its properties, as for the tables of the program.
    let after = &shown[0]["changes"].as_array().unwrap().last().unwrap()["after"];
    assert!(after.to_string().contains("\"C-1\""), "{after}");

    // Archived, it only shows them.
    let away = format!("{record}/archive");
    recette.ok("POST", &away, Value::Null).await;
    let kept = recette.ok("GET", &path, Value::Null).await;
    assert_eq!(kept.as_array().unwrap().len(), 1);
    for (method, path, body) in [
        ("POST", &path, line("A", 1)),
        ("PUT", &one, changed),
        ("DELETE", &one, Value::Null),
    ] {
        let answer = recette.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "archived_record"));
    }
}

#[sqlx::test(migrations = false)]
async fn a_rule_reaches_its_lines(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let (of_lines, _) = both(&recette).await;
    let made = deal(&recette, "Site de Lyon");
    close(&recette).await;
    let made = made.await;
    deal(&recette, "Site de Brest").await;
    recette
        .ok("POST", &rows(LINES, &made), line("Abonnement", 2))
        .await;
    open(&recette).await;
    // Stricter now: the line stays as it is, and its record can be found.
    let fields = recette
        .ok("GET", of_lines.trim_end_matches("/fields"), Value::Null)
        .await;
    let mut all = fields["fields"].as_array().unwrap().iter();
    let quantity = all.find(|one| one["key"] == "quantity").unwrap();
    let stricter = json!({ "labels": { "fr": "Quantité" }, "multiple": false, "required": false, "minimum": 10,
                           "position": quantity["position"] });
    let path = format!("{of_lines}/{}", id(quantity));
    recette.ok("PUT", &path, stricter).await;
    let found = format!("{DEALS}?off_rule={}", id(quantity));
    let found = recette.ok("GET", &found, Value::Null).await;
    assert_eq!(found["total"], 1, "{found}");
    assert_eq!(found["items"][0]["name"], "Site de Lyon");
}

#[sqlx::test(migrations = false)]
async fn it_goes_to_production_and_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    close(&recette).await;
    put(claire, &copy, base + 1).await;
    let account = claire.create("Aciéries Durand", None).await;
    let account = json!({ "id": account });

    open(&recette).await;
    both(&recette).await;
    recette.ok("POST", CLOSE, json!({ "name": "Lignes" })).await;
    put(claire, &copy, base + 2).await;
    let kept = files(&pool, &norelia).await;
    let its = &kept["modules/sales/schemas.linked_tables.json"];
    assert!(its.to_string().contains("Contrats"), "{kept}");
    let made = deal(claire, "Site de Lyon").await;
    let mut wanted = line("Abonnement secret", 12);
    wanted["extended"]["tags"] = json!(["Jean"]);
    let path = rows(LINES, &made);
    let first = claire.ok("POST", &path, wanted).await;
    let contracts = rows(CONTRACTS, &account);
    let number = json!({ "extended": { "number": "C-1" } });
    claire.ok("POST", &contracts, number).await;

    // Another copy has the lines of the records that it takes, without what
    // tells who they are about.
    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    let copied = essais.ok("GET", &path, Value::Null).await;
    assert_eq!(copied[0]["id"], first["id"], "{copied}");
    assert_eq!(copied[0]["extended"]["quantity"], 12);
    assert!(!copied.to_string().contains("secret"), "{copied}");
    assert!(!copied.to_string().contains("Jean"), "{copied}");
    let copied = essais.ok("GET", &contracts, Value::Null).await;
    assert_eq!(copied.as_array().unwrap().len(), 1);
    assert!(!copied.to_string().contains("C-1"), "{copied}");

    // Back to before the tables, then forward again.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    let all = claire
        .ok("GET", "/schemas/linked_tables", Value::Null)
        .await;
    assert_eq!(all, json!([]));
    assert_eq!(claire.status("GET", &path, Value::Null).await, 404);
    let database = inside(&pool, "Norélia").await;
    let gone: Option<String> = sqlx::query_scalar("SELECT to_regclass($1)::text")
        .bind(LINES)
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(gone, None);
    put(claire, &copy, base + 2).await;
    claire
        .ok("POST", &contracts, json!({ "extended": {} }))
        .await;
    assert_eq!(count(&database, CONTRACTS).await, 1);

    // Given up, a new table leaves nothing.
    open(&recette).await;
    let notes = table("m_sales.deal", "notes", "Notes");
    recette.ok("POST", &tables("sales"), notes).await;
    recette.ok("DELETE", BATCH, Value::Null).await;
    let all = recette
        .ok("GET", "/schemas/linked_tables", Value::Null)
        .await;
    assert_eq!(all.as_array().unwrap().len(), 2);
}

/// The lines of a record of a module, as the record tells them: it also has what only some of
/// them have.
fn as_rows(lines: &Value) -> Value {
    let mut rows = lines.clone();
    for row in rows.as_array_mut().unwrap() {
        row["specializations"] = json!([]);
    }
    rows
}

#[sqlx::test(migrations = false)]
async fn a_module_brings_records_with_their_lines(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    both(&recette).await;
    let path = format!("{MODULES}/sales/objects/deal/reference");
    let data = |name: &str, lines: Value| json!({ "name": name, "linked": { "lines": lines } });

    // Checked line by line.
    let bad = data("A", json!([line("A", 1), line("B", 0)]));
    let answer = recette.send("POST", &path, bad).await;
    assert_eq!(
        why(&answer),
        refusal(
            422,
            "linked.lines[1].extended.quantity",
            "number_out_of_range"
        )
    );
    let bad = json!({ "name": "A", "linked": { "rows": [] } });
    let answer = recette.send("POST", &path, bad).await;
    assert_eq!(why(&answer), refusal(422, "linked.rows", "unknown_object"));

    let pack = recette
        .ok(
            "POST",
            &path,
            data(
                "Pack",
                json!([line("Abonnement", 12), line("Formation", 1)]),
            ),
        )
        .await;
    let kit = recette
        .ok("POST", &path, data("Kit", json!([line("Audit", 1)])))
        .await;
    // There at once, with the same lines.
    let of = |one: &Value| format!("/linked/{LINES}/{}", one["record_id"].as_str().unwrap());
    let there = recette.ok("GET", &of(&pack), Value::Null).await;
    let lines = as_rows(&pack["linked"]["lines"]);
    assert_eq!(there, lines);
    close(&recette).await;
    put(claire, &copy, 2).await;
    let there = claire.ok("GET", &of(&pack), Value::Null).await;
    assert_eq!(there, lines);

    // One of them changes a line, and keeps it.
    let mine = format!("{}/{}", of(&kit), id(&kit["linked"]["lines"][0]));
    claire.ok("PUT", &mine, line("Audit", 3)).await;
    let record = format!("{DEALS}/{}", kit["record_id"].as_str().unwrap());
    let shown = claire.ok("GET", &record, Value::Null).await;
    assert_eq!(shown["delivered"]["changed"], true, "{shown}");
    assert_eq!(shown["delivered"]["changed_tables"], json!(["lines"]));

    open(&recette).await;
    let kept = &pack["linked"]["lines"][0];
    let next = data(
        "Pack",
        json!([
            { "id": kept["id"], "extended": { "product": "Abonnement", "quantity": 24 } },
            line("Installation", 1),
        ]),
    );
    let one = |one: &Value| format!("{path}/{}", id(one));
    let next = recette.ok("PUT", &one(&pack), next).await;
    let lines = &next["linked"]["lines"];
    assert_eq!(lines[0]["id"], kept["id"]);
    recette
        .ok(
            "PUT",
            &one(&kit),
            data("Kit", json!([line("Audit", 1), line("Rapport", 1)])),
        )
        .await;
    close(&recette).await;
    let shown = claire.ok("GET", &update_of(&copy), Value::Null).await;
    let delivery = &shown["deliveries"][0];
    assert_eq!(delivery["corrected"][0]["name"], "Pack", "{shown}");
    let corrected = &delivery["corrected"][0]["fields"][0];
    assert_eq!(corrected["labels"]["fr"], "Lignes");
    assert_eq!(corrected["kind"], "table");
    assert_eq!(delivery["kept"][0]["name"], "Kit", "{shown}");
    put(claire, &copy, 3).await;
    let there = claire.ok("GET", &of(&pack), Value::Null).await;
    assert_eq!(there, as_rows(lines));
    let there = claire.ok("GET", &of(&kit), Value::Null).await;
    assert_eq!(there.as_array().unwrap().len(), 1);
    assert_eq!(there[0]["extended"]["quantity"], 3);

    // Given back, its lines are those of the module.
    let shown = claire.ok("GET", &record, Value::Null).await;
    let back = json!({ "version": shown["version"] });
    let shown = claire
        .ok("POST", &format!("{record}/delivered"), back)
        .await;
    assert_eq!(shown["delivered"]["changed"], false, "{shown}");
    let there = claire.ok("GET", &of(&kit), Value::Null).await;
    assert_eq!(there.as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = false)]
async fn an_object_and_its_table_are_told_as_one(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    both(&recette).await;
    add_object(&recette, "sales", object("order", "Commande", "Commandes")).await;
    // Their table is offered to the conditions, the widgets and the presets.
    let offered = recette.ok("GET", "/guards/objects", Value::Null).await;
    assert!(offered.to_string().contains("Quantité"), "{offered}");
    let offered = recette.ok("GET", "/presets/objects", Value::Null).await;
    assert!(offered.to_string().contains(LINES), "{offered}");
}
