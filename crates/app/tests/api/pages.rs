//! The pages that a tenant makes in its modules, from no record.

use axum::http::StatusCode;
use crm_kernel::SettingsState;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join, join_as, put};
use crate::batches::{BATCH, hold, lines, open};
use crate::common::{Client, app, client, db, inside};
use crate::modules::{MODULES, change, files, hugo, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, field, id, object, ready, schema_of};
use crate::removal::apply;

const PAGES: &str = "/widgets/pages";
const SALES: &str = "/widgets/pages/sales";
const FOLLOW_UP: &str = "/widgets/pages/sales/follow_up";
const SCREEN: &str = "/widgets/screens/m_sales:page:follow_up";

fn new(key: &str, name: &str) -> Value {
    json!({ "key": key, "labels": { "fr": name } })
}

/// Number of records of a type.
fn number(key: &str, object: &str) -> Value {
    json!({ "key": key, "labels": { "fr": key }, "component": "number", "object": object,
            "definition": { "places": { "value": [
                { "type": "calculation", "calculation": "count" }] } } })
}

fn placed(widgets: &[(&str, &str)]) -> Value {
    let content = widgets.iter().map(|(widget, from)| {
        json!({ "type": "widget", "key": widget, "widget": widget, "path": [], "from": from })
    });
    json!([{ "key": "top", "width": "full", "arrangement": "left",
             "content": content.collect::<Vec<_>>() }])
}

async fn read(client: &Client) -> Value {
    let all = client.ok("GET", PAGES, Value::Null).await;
    all[0].clone()
}

/// What to send to change what is there.
async fn changed(client: &Client, more: Value) -> Value {
    let page = read(client).await;
    let screen = format!("/widgets/screens/{}", page["screen"].as_str().unwrap());
    let layout = client
        .ok("GET", &format!("{screen}/layout"), Value::Null)
        .await;
    let mut input = json!({
        "version": page["version"], "labels": page["labels"], "in_menu": page["in_menu"],
        "follows": page["follows"], "roles": page["roles"],
        "layout": { "version": layout["version"], "sections": layout["sections"] },
    });
    for (key, value) in more.as_object().unwrap() {
        match key.as_str() {
            "sections" => input["layout"]["sections"] = value.clone(),
            _ => input[key] = value.clone(),
        }
    }
    input
}

async fn save(client: &Client, more: Value) -> Value {
    let input = changed(client, more).await;
    client.ok("PUT", FOLLOW_UP, input).await
}

/// Keys of the widgets that this person sees there.
async fn seen(client: &Client) -> (Vec<String>, bool) {
    let page = client
        .ok("GET", &format!("{SCREEN}/page"), Value::Null)
        .await;
    let sections = page["sections"].as_array().unwrap().iter();
    let content = sections.flat_map(|section| section["content"].as_array().unwrap());
    let keys = content.map(|item| item["key"].as_str().unwrap().to_owned());
    (keys.collect(), page["placed"].as_bool().unwrap())
}

async fn role(client: &Client, name: &str, permissions: Value) -> Value {
    let role = json!({ "name": name, "permissions": permissions });
    client.ok("POST", "/roles", role).await["id"].clone()
}

#[sqlx::test(migrations = false)]
async fn a_page_is_made_and_composed(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    // Whoever makes modules needs nothing more.
    let (hugo, _) = hugo(&recette, json!(["schemas.create_modules"])).await;
    let made = hugo.ok("POST", SALES, new("follow_up", "Suivi")).await;
    assert_eq!(made["screen"], "m_sales:page:follow_up");
    assert_eq!(made["read"], "m_sales:page:follow_up.read");
    // Only in the menu when asked.
    assert_eq!(made["in_menu"], false);
    assert_eq!(made["roles"], json!([]));
    for (key, name, status, field, reason) in [
        ("", "A", 422, "key", "required"),
        ("Page", "A", 422, "key", "key_format"),
        (&"d".repeat(41), "A", 422, "key", "too_long"),
        ("follow_up", "A", 409, "key", "page_key_taken"),
        ("other", " suivi ", 409, "labels.fr", "page_exists"),
        ("other", "", 422, "labels.fr", "required"),
    ] {
        let answer = hugo.send("POST", SALES, new(key, name)).await;
        assert_eq!(why(&answer), refusal(status, field, reason), "{key}");
    }
    let nowhere = format!("{PAGES}/nowhere");
    assert_eq!(hugo.status("POST", &nowhere, new("a", "A")).await, 404);

    // Its widgets are those of its module, and of those that this one needs.
    for one in [
        number("deals", "m_sales:deal"),
        number("accounts", "account"),
    ] {
        hugo.ok("POST", "/widgets", one).await;
    }
    let steps = json!({ "key": "steps", "labels": { "fr": "Étapes" }, "component": "rail",
        "object": "account", "definition": { "steps":
            { "type": "choice", "information": "status" } } });
    hugo.ok("POST", "/widgets", steps).await;
    let both = placed(&[("deals", "m_sales:deal"), ("accounts", "account")]);
    let input = changed(&hugo, json!({ "sections": both })).await;
    let answer = hugo.send("PUT", FOLLOW_UP, input.clone()).await;
    assert_eq!(
        why(&answer),
        refusal(422, "layout.sections", "widget_out_of_reach")
    );
    assert_eq!(answer.1["error"]["module"], "base");
    let sales = format!("{MODULES}/sales");
    hugo.ok("PUT", &sales, change("Ventes", &["base"])).await;
    hugo.ok("PUT", FOLLOW_UP, input).await;
    let one = changed(
        &hugo,
        json!({ "sections": placed(&[("steps", "account")]) }),
    )
    .await;
    let answer = hugo.send("PUT", FOLLOW_UP, one).await;
    assert_eq!(
        why(&answer).2,
        "single_record_needed",
        "it needs one account: {}",
        answer.1
    );
    let answer = hugo.send("PUT", &sales, change("Ventes", &[])).await;
    assert_eq!(why(&answer), refusal(409, "needs.base", "module_in_use"));
    assert_eq!(
        answer.1["error"]["uses"],
        json!([{ "page": { "fr": "Suivi" } }])
    );

    // Where it is in the menu.
    for (follows, status) in [
        ("contact", 200),
        ("m_sales:deal", 200),
        ("nothing", 422),
        ("m_sales:page:follow_up", 422),
    ] {
        let input = changed(&hugo, json!({ "follows": follows })).await;
        assert_eq!(
            hugo.status("PUT", FOLLOW_UP, input).await,
            status,
            "{follows}"
        );
    }

    // The second one of two people replaces nothing, whatever each one changed.
    let first = changed(
        &hugo,
        json!({ "sections": placed(&[("deals", "m_sales:deal")]) }),
    )
    .await;
    let second = changed(&recette, json!({ "sections": [] })).await;
    let renamed = changed(&recette, json!({ "labels": { "fr": "Autre" } })).await;
    let reader = role(&recette, "Lecture", json!([])).await;
    let opened = changed(&recette, json!({ "roles": [reader] })).await;
    hugo.ok("PUT", FOLLOW_UP, first).await;
    for late in [second, renamed.clone(), opened] {
        let answer = recette.send("PUT", FOLLOW_UP, late).await;
        assert_eq!(why(&answer).2, "layout_changed");
        assert_eq!(answer.1["error"]["by"], "hugo", "{}", answer.1);
    }
    save(&hugo, json!({ "labels": { "fr": "Suivi commercial" } })).await;
    let answer = recette.send("PUT", FOLLOW_UP, renamed).await;
    assert_eq!(why(&answer).2, "layout_changed");
    assert_eq!(answer.1["error"]["by"], "hugo");
    // Nor on its own: who sees it goes with the rest.
    let path = format!("{SCREEN}/layout");
    let layout = json!({ "version": null, "sections": [] });
    assert_eq!(hugo.status("PUT", &path, layout).await, 404);

    let shown = recette.ok("GET", BATCH, Value::Null).await;
    let told = lines(&shown);
    assert!(
        told.contains(&"added Page Suivi commercial".to_owned()),
        "{told:?}"
    );

    // Not without the right, nor in production, nor while the settings are locked.
    let fields = role(&recette, "Champs", json!(["schemas.write"])).await;
    let ines = join_as(&recette, "ines", &fields).await;
    let answer = ines.send("POST", SALES, new("b", "B")).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    let answer = norelia.client.send("POST", SALES, new("b", "B")).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    let input = changed(&hugo, json!({})).await;
    close(&recette).await;
    hold(&pool, "Recette").await;
    for (method, path, body) in [
        ("POST", SALES, new("b", "B")),
        ("PUT", FOLLOW_UP, input),
        ("DELETE", FOLLOW_UP, Value::Null),
    ] {
        let answer = hugo.send(method, path, body).await;
        assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
    }
}

#[sqlx::test(migrations = false)]
async fn only_those_who_may_open_it_see_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let sales = format!("{MODULES}/sales");
    recette.ok("PUT", &sales, change("Ventes", &["base"])).await;
    let sellers = role(&recette, "Ventes", json!(["accounts.read"])).await;
    let readers = role(&recette, "Lecture", json!([])).await;
    let lea = join_as(&recette, "lea", &sellers).await;
    let ines = join_as(&recette, "ines", &readers).await;
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    for one in [
        number("deals", "m_sales:deal"),
        number("accounts", "account"),
    ] {
        recette.ok("POST", "/widgets", one).await;
    }
    let sections = placed(&[("deals", "m_sales:deal"), ("accounts", "account")]);
    save(&recette, json!({ "sections": sections })).await;

    // At first, only the administrator, even by its address.
    assert_eq!(seen(&recette).await.0, ["deals", "accounts"]);
    let accounts = format!("{SCREEN}/data/accounts");
    for path in [
        &format!("{SCREEN}/page"),
        &format!("{SCREEN}/layout"),
        &accounts,
    ] {
        let answer = lea.send("GET", path, Value::Null).await;
        assert_eq!(
            why(&answer),
            refusal(403, "-", "missing_permission"),
            "{path}"
        );
    }
    for path in [PAGES, "/widgets", "/widgets/screens"] {
        let told = lea.ok("GET", path, Value::Null).await.to_string();
        assert!(!told.contains("Suivi"), "{path} {told}");
    }

    // It gives no right on what it shows.
    let page = save(&recette, json!({ "roles": [sellers, readers] })).await;
    assert_eq!(page["roles"].as_array().unwrap().len(), 2);
    assert_eq!(seen(&lea).await, (vec!["accounts".to_owned()], true));
    assert_eq!(seen(&ines).await, (vec![], true));
    lea.ok("GET", &accounts, Value::Null).await;
    assert_eq!(ines.status("GET", &accounts, Value::Null).await, 403);
    let deals = format!("{SCREEN}/data/deals");
    assert_eq!(lea.status("GET", &deals, Value::Null).await, 403);
    assert_eq!(id(&read(&ines).await), id(&page));

    // The screen of the roles tells the same.
    let roles = recette.ok("GET", "/roles", Value::Null).await;
    let mut roles = roles.as_array().unwrap().iter();
    let role = roles.find(|role| role["id"] == sellers).unwrap();
    assert_eq!(
        role["permissions"],
        json!(["accounts.read", "m_sales:page:follow_up.read"])
    );
    let input = json!({ "name": "Ventes", "permissions": ["accounts.read"] });
    let path = format!("/roles/{}", sellers.as_str().unwrap());
    recette.ok("PUT", &path, input).await;
    assert_eq!(read(&recette).await["roles"], json!([readers]));
    // Those that every tenant has never change.
    let all = recette.ok("GET", "/roles", Value::Null).await;
    let input = changed(&recette, json!({ "roles": [all[0]["id"]] })).await;
    let answer = recette.send("PUT", FOLLOW_UP, input).await;
    assert_eq!(why(&answer), refusal(422, "roles", "unknown_role"));

    // Once deleted, its widgets stay, and nobody keeps a right to it.
    recette.ok("POST", SALES, new("next", "Suite")).await;
    let next = json!({ "version": recette.ok("GET", PAGES, Value::Null).await[1]["version"],
        "labels": { "fr": "Suite" }, "in_menu": false, "follows": "m_sales:page:follow_up",
        "roles": [], "layout": { "version": null, "sections": [] } });
    recette.ok("PUT", &format!("{SALES}/next"), next).await;
    save(&recette, json!({ "follows": "contact" })).await;
    recette.ok("DELETE", FOLLOW_UP, Value::Null).await;
    let left = read(&recette).await;
    assert_eq!(
        (&left["key"], &left["follows"]),
        (&json!("next"), &json!("contact"))
    );
    assert_eq!(recette.status("DELETE", FOLLOW_UP, Value::Null).await, 404);
    assert_eq!(
        ines.status("GET", &format!("{SCREEN}/page"), Value::Null)
            .await,
        404
    );
    let widgets = recette.ok("GET", "/widgets", Value::Null).await;
    assert_eq!(widgets.as_array().unwrap().len(), 2);
    assert_eq!(widgets[0]["used_by"], json!([]));
    let roles = recette.ok("GET", "/roles", Value::Null).await.to_string();
    assert!(!roles.contains("page"), "{roles}");
}

#[sqlx::test(migrations = false)]
async fn a_page_goes_to_production_with_its_module(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    let sellers = role(&recette, "Ventes", json!(["m_sales:deal.read"])).await;
    let sale = json!({ "name": "Vendeur", "role_id": sellers });
    let sale = recette.ok("POST", "/profiles", sale).await;
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    recette
        .ok("POST", "/widgets", number("deals", "m_sales:deal"))
        .await;
    let sections = placed(&[("deals", "m_sales:deal")]);
    let more = json!({ "sections": sections, "roles": [sellers], "follows": "contact" });
    save(&recette, more).await;
    close(&recette).await;
    hold(&pool, "Recette").await;
    let stored = files(&pool, &norelia).await;
    for table in ["pages", "layouts", "widgets"] {
        let path = format!("modules/sales/widgets.{table}.json");
        assert!(stored[&path].is_string(), "{path}");
    }
    assert!(stored["settings/widgets.pages.json"].is_null());

    put(claire, &copy, base + 1).await;
    let there = read(claire).await;
    assert_eq!(there, read(&recette).await);
    assert_eq!(seen(claire).await.0, ["deals"]);
    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    claire.ok("POST", DEALS, deal).await;
    let shown = claire
        .ok("GET", &format!("{SCREEN}/data/deals"), Value::Null)
        .await;
    assert_eq!(shown["rows"][0]["values"][0], 1, "{shown}");
    let lea = join(claire, "lea", &sale["id"]).await;
    assert_eq!(seen(&lea).await.0, ["deals"]);

    // Another company knows nothing of it.
    let other = client(&db, &app(&db), "Ailleurs").await;
    assert_eq!(other.ok("GET", PAGES, Value::Null).await, json!([]));
    assert_eq!(
        other
            .status("GET", &format!("{SCREEN}/page"), Value::Null)
            .await,
        404
    );
    let told = other.ok("GET", "/permissions", Value::Null).await;
    assert!(!told.to_string().contains("page"), "{told}");

    // Another copy has it, and going back to a backup takes it away, and forth.
    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    hold(&pool, "Essais").await;
    assert_eq!(read(&essais).await, there);
    assert_eq!(seen(&essais).await.0, ["deals"]);
    for expected in [Value::Null, there] {
        let backups = claire.ok("GET", BACKUPS, Value::Null).await;
        go_back(claire, &backups[0]).await;
        assert_eq!(read(claire).await, expected);
    }
}

#[sqlx::test(migrations = false)]
async fn a_page_never_goes_without_what_it_needs(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette
        .ok("POST", MODULES, module("claims", "Réclamations", &[]))
        .await;
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    let widget = recette
        .ok("POST", "/widgets", number("deals", "m_sales:deal"))
        .await;
    save(
        &recette,
        json!({ "sections": placed(&[("deals", "m_sales:deal")]) }),
    )
    .await;
    // Its widget cannot leave, nor go elsewhere.
    let path = format!("/widgets/{}", id(&widget));
    let answer = recette.send("DELETE", &path, Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used");
    let mut elsewhere = number("deals", "account");
    elsewhere.as_object_mut().unwrap().remove("key");
    let answer = recette.send("PUT", &path, elsewhere).await;
    assert_eq!(answer.0, 422, "{}", answer.1);
    // The journal tells who made it.
    let found = recette
        .ok("GET", "/events?kind=page.created", Value::Null)
        .await;
    assert!(found.to_string().contains("Suivi"), "{found}");
}

/// One section with the list of a type of record.
fn list(object: &str) -> Value {
    json!([{ "key": "main", "width": "full", "arrangement": "top", "content": [
        { "type": "list", "key": "list", "object": object }] }])
}

fn title(key: &str, name: &str) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "kind": "title" })
}

fn at(key: &str) -> String {
    format!("{SALES}/{key}")
}

/// All of them, by key.
async fn page(client: &Client, key: &str) -> Value {
    let all = client.ok("GET", PAGES, Value::Null).await;
    let mut all = all.as_array().unwrap().iter();
    all.find(|page| page["key"] == key)
        .cloned()
        .unwrap_or_default()
}

/// Changes one that has no widgets, or an empty one.
async fn set(client: &Client, key: &str, more: Value) -> (StatusCode, Value) {
    let page = page(client, key).await;
    let mut input = json!({
        "version": page["version"], "labels": page["labels"], "in_menu": page["in_menu"],
        "under": page["under"], "follows": page["follows"], "roles": page["roles"],
    });
    if page["kind"] == "widgets" {
        let path = format!(
            "/widgets/screens/{}/layout",
            page["screen"].as_str().unwrap()
        );
        let layout = client.ok("GET", &path, Value::Null).await;
        input["layout"] = json!({ "version": layout["version"], "sections": [] });
    }
    for (key, value) in more.as_object().unwrap() {
        input[key] = value.clone();
    }
    client.send("PUT", &at(key), input).await
}

#[sqlx::test(migrations = false)]
async fn a_list_is_placed_on_a_page(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    // There is only one kind of page.
    let former = json!({ "key": "a", "labels": { "fr": "A" }, "kind": "list" });
    assert_eq!(recette.status("POST", SALES, former).await, 422);
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    let field = "layout.sections[0].content[0].object";
    let refused = async |object: &str| {
        let input = changed(&recette, json!({ "sections": list(object) })).await;
        let answer = recette.send("PUT", FOLLOW_UP, input).await;
        assert_eq!(why(&answer), refusal(422, field, "unknown_object"));
    };
    refused("m_sales:nothing").await;
    // That of another module is in reach once this one needs it.
    recette
        .ok("POST", MODULES, module("claims", "Réclamations", &[]))
        .await;
    add(&recette, "claims", object("claim", "Plainte", "Plaintes")).await;
    let far = changed(&recette, json!({ "sections": list("m_claims:claim") })).await;
    let answer = recette.send("PUT", FOLLOW_UP, far.clone()).await;
    assert_eq!(why(&answer).2, "widget_out_of_reach");
    let sales = format!("{MODULES}/sales");
    recette
        .ok("PUT", &sales, change("Ventes", &["base", "claims"]))
        .await;
    recette.ok("PUT", FOLLOW_UP, far).await;
    // Those of the CRM have their own page.
    refused("account").await;
    let answer = recette
        .send("PUT", &sales, change("Ventes", &["base"]))
        .await;
    assert_eq!(why(&answer).2, "module_in_use");
    // Not on the screen of a record: it starts from none.
    let path = "/widgets/screens/m_sales:deal/layout";
    let layout = json!({ "version": null, "sections": list(DEAL) });
    let answer = recette.send("PUT", path, layout).await;
    assert_eq!(why(&answer).2, "unsuited_setting", "{}", answer.1);

    // It is with other widgets, and gives no right on the records.
    recette.ok("POST", "/widgets", number("deals", DEAL)).await;
    let mut both = list(DEAL);
    let content = both[0]["content"].as_array_mut().unwrap();
    content.push(placed(&[("deals", DEAL)])[0]["content"][0].clone());
    let readers = role(&recette, "Lecture", json!([])).await;
    let sellers = role(&recette, "Ventes", json!(["m_sales:deal.read"])).await;
    let lea = join_as(&recette, "lea", &readers).await;
    let ines = join_as(&recette, "ines", &sellers).await;
    save(
        &recette,
        json!({ "sections": both, "roles": [readers, sellers] }),
    )
    .await;
    assert_eq!(seen(&recette).await.0, ["list", "deals"]);
    assert_eq!(seen(&ines).await.0, ["list", "deals"]);
    assert_eq!(seen(&lea).await, (vec![], true));
    save(&recette, json!({ "sections": list(DEAL) })).await;
    assert_eq!(seen(&lea).await, (vec![], true));
    assert_eq!(lea.status("GET", DEALS, Value::Null).await, 403);

    // It goes with its object. The page stays.
    let path = format!("{MODULES}/sales/objects/deal");
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(page(&recette, "follow_up").await["labels"]["fr"], "Suivi");
    assert_eq!(seen(&recette).await, (vec![], false));
}

#[sqlx::test(migrations = false)]
async fn a_list_shows_the_columns_that_people_choose(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    let deals = "/schemas/tables/m_sales.deal";
    let deals = recette.ok("PUT", deals, Value::Null).await;
    let fields = format!("/schemas/{}/fields", id(&deals));
    let mut made = Vec::new();
    for key in ["amount", "stage"] {
        let field = json!({ "key": key, "labels": { "fr": key }, "type": "text",
                            "multiple": false });
        made.push(recette.ok("POST", &fields, field).await);
    }
    let with = |columns: &[&str]| {
        let mut list = list(DEAL);
        list[0]["content"][0]["columns"] = json!(columns);
        json!({ "sections": list })
    };
    let refused = async |columns: &[&str], at: usize, reason: &str| {
        let input = changed(&recette, with(columns)).await;
        let answer = recette.send("PUT", FOLLOW_UP, input).await;
        let field = format!("layout.sections[0].content[0].columns[{at}]");
        assert_eq!(why(&answer), refusal(422, &field, reason));
    };
    refused(&["stage", "nothing"], 1, "unknown_information").await;
    refused(&["record.name"], 0, "unknown_information").await;
    refused(&["stage", "amount", "stage"], 2, "element_twice").await;

    let shown = async |client: &Client| {
        let path = format!("{SCREEN}/page");
        let page = client.ok("GET", &path, Value::Null).await;
        page["sections"][0]["content"][0]["columns"].clone()
    };
    save(&recette, json!({ "sections": list(DEAL) })).await;
    assert_eq!(shown(&recette).await, Value::Null, "all of them");
    save(&recette, with(&[])).await;
    assert_eq!(shown(&recette).await, json!([]), "only the name");
    let chosen = ["stage", "record.created_at"];
    save(&recette, with(&chosen)).await;
    assert_eq!(shown(&recette).await, json!(chosen));

    // One that is shown stays. The other one can go.
    let gone = |field: &Value| format!("{fields}/{}", id(field));
    let answer = recette.send("DELETE", &gone(&made[1]), Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used");
    recette.ok("DELETE", &gone(&made[0]), Value::Null).await;

    // They go to production with the page.
    close(&recette).await;
    let base = copy["version"]["number"].as_i64().unwrap();
    put(&norelia.client, &copy, base + 1).await;
    assert_eq!(shown(&norelia.client).await, json!(chosen));
}

/// Where the button of each widget of a screen leads, by key of the widget.
async fn adding(client: &Client, screen: &str) -> Vec<(String, Value)> {
    let page = client
        .ok("GET", &format!("/widgets/screens/{screen}"), Value::Null)
        .await;
    let content = page["sections"].as_array().unwrap().iter();
    let content = content.flat_map(|section| section["content"].as_array().unwrap());
    let widgets = content.filter(|item| item["type"] == "widget");
    widgets
        .map(|item| {
            let key = item["key"].as_str().unwrap().to_owned();
            (key, item["adds"].clone())
        })
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_widget_makes_a_record_linked_to_that_of_the_screen(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let sales = format!("{MODULES}/sales");
    recette.ok("PUT", &sales, change("Ventes", &["base"])).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut account = field("account", "Compte", "link");
    account["target"] = json!("accounts");
    recette.ok("POST", &fields, account).await;

    let name_of = |object: &str| {
        if object == DEAL {
            "name"
        } else {
            "record.name"
        }
    };
    let widget = |key: &str, component: &str, object: &str, place: &str, text: &str| {
        let shown = json!([match component {
            "number" => json!({ "type": "calculation", "calculation": "count" }),
            _ => json!({ "type": "information", "key": name_of(object) }),
        }]);
        json!({ "key": key, "labels": { "fr": key }, "component": component, "object": object,
                "definition": { "places": { place: shown }, "adds": { "labels": { "fr": text } } } })
    };
    let refused = async |widget: Value| why(&recette.send("POST", "/widgets", widget).await);
    // Only what shows several records of the company has one, and it says something.
    let unsuited = refusal(422, "definition.adds", "unsuited_setting");
    let number = widget("deals", "number", DEAL, "value", "Nouvelle vente");
    assert_eq!(refused(number).await, unsuited);
    let contacts = widget("contacts", "table", "contact", "columns", "Nouveau contact");
    assert_eq!(refused(contacts).await, unsuited);
    let mute = refused(widget("deals", "table", DEAL, "columns", " ")).await;
    assert_eq!(mute.1, "definition.adds.labels.fr");
    let deals = widget("deals", "table", DEAL, "columns", " Nouvelle vente ");
    recette.ok("POST", "/widgets", deals).await;

    // On the screen of an account, by the link and then by a longer way.
    let content = json!([
        { "type": "widget", "key": "direct", "widget": "deals", "path": ["m_sales:deal.account"] },
        { "type": "widget", "key": "far", "widget": "deals",
          "path": ["parent", "m_sales:deal.account"] }]);
    let layout = json!({ "version": null, "sections": [
        { "key": "top", "width": "full", "arrangement": "top", "content": content }] });
    let path = "/widgets/screens/account/layout";
    recette.ok("PUT", path, layout).await;
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    let readers = role(
        &recette,
        "Lecture",
        json!(["accounts.read", "m_sales:deal.read"]),
    )
    .await;
    let sections = placed(&[("deals", DEAL)]);
    save(
        &recette,
        json!({ "sections": sections, "roles": [readers] }),
    )
    .await;
    let lea = join_as(&recette, "lea", &readers).await;
    let writes = ["accounts.read", "m_sales:deal.write"];
    let agent = crate::views::program(&recette, &writes).await;
    let reads = ["accounts.read", "m_sales:deal.read"];
    let reads = crate::api_keys::profile(&recette, "Lecture seule", &reads).await;
    let reader = crate::api_keys::key(&recette, "Lecture seule", &reads)
        .await
        .0;
    close(&recette).await;
    let account = json!({ "name": "Brasserie du Quai", "status": "customer" });
    let account = recette.ok("POST", "/accounts", account).await;
    let screen = format!("account/page?record={}", id(&account));
    let text = json!({ "fr": "Nouvelle vente" });
    let found = [
        (
            "direct".to_owned(),
            json!({ "labels": text, "field": "account", "met": true, "otherwise": null }),
        ),
        ("far".to_owned(), Value::Null),
    ];
    assert_eq!(adding(&recette, &screen).await, found);
    // From no record, there is nothing to link it to.
    let page = "m_sales:page:follow_up/page";
    let found = [(
        "deals".to_owned(),
        json!({ "labels": text, "field": null, "met": true, "otherwise": null }),
    )];
    assert_eq!(adding(&recette, page).await, found);

    // Those who only look at them have no button.
    for (screen, count) in [(screen.as_str(), 2), (page, 1)] {
        let found = adding(&lea, screen).await;
        assert_eq!(found.len(), count);
        assert!(found.iter().all(|(_, adds)| adds.is_null()), "{found:?}");
    }

    // An agent has the same one, already linked to the account.
    let page = format!("/v1/views/accounts/records/{}", id(&account));
    let its = async |client: &Client| {
        let page = client.ok("GET", &page, Value::Null).await;
        let all = page["actions"].as_array().unwrap().clone();
        let mut all = all.into_iter();
        all.find(|one| one["name"].as_str().unwrap().starts_with("new_"))
    };
    assert_eq!(its(&reader).await, None);
    let one = its(&agent).await.unwrap();
    assert_eq!(
        (&one["name"], &one["label"]),
        (&json!("new_direct"), &json!("Nouvelle vente"))
    );
    let path = format!("{page}/actions/new_direct");
    let told = agent.ok("GET", &path, Value::Null).await;
    let asked = told["parameters"].as_array().unwrap().iter();
    let asked: Vec<_> = asked.map(|one| one["name"].as_str().unwrap()).collect();
    assert!(
        asked.contains(&"name") && !asked.contains(&"extended.account"),
        "{asked:?}"
    );
    let doing = json!({ "values": { "name": "Terrasse" }, "request": told["request"] });
    let done = agent.ok("POST", &path, doing.clone()).await;
    let deal = format!("{DEALS}/{}", done["key"].as_str().unwrap());
    let deal = recette.ok("GET", &deal, Value::Null).await;
    assert_eq!(deal["name"], "Terrasse");
    assert_eq!(deal["extended"]["account"], account["id"]);
    assert_eq!(agent.ok("POST", &path, doing).await, done);
}

#[sqlx::test(migrations = false)]
async fn a_list_comes_back_with_its_object(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    save(&recette, json!({ "sections": list(DEAL) })).await;
    close(&recette).await;
    put(claire, &copy, base + 1).await;
    assert_eq!(seen(claire).await.0, ["list"]);
    let deal = json!({ "name": "Usine", "assigned_user_id": null });
    claire.ok("POST", DEALS, deal).await;

    // Archived in production, since there is a record.
    let path = format!("{MODULES}/sales/objects/deal");
    open(&recette).await;
    recette.ok("DELETE", &path, Value::Null).await;
    apply(&norelia, &copy, &recette, "keep").await;
    assert_eq!(page(claire, "follow_up").await["labels"]["fr"], "Suivi");
    assert_eq!(seen(claire).await, (vec![], false));

    open(&recette).await;
    recette
        .ok("POST", &format!("{path}/restore"), Value::Null)
        .await;
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(seen(claire).await.0, ["list"]);
}

#[sqlx::test(migrations = false)]
async fn a_link_leads_to_another_page(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette.ok("POST", SALES, new("follow_up", "Suivi")).await;
    recette.ok("POST", SALES, new("detail", "Détail")).await;
    let to = |page: &str, labels: Option<&str>| {
        let mut link = json!({ "type": "link", "key": "link", "page": page });
        if let Some(name) = labels {
            link["labels"] = json!({ "fr": name });
        }
        json!([{ "key": "top", "width": "full", "arrangement": "left", "content": [link] }])
    };
    let detail = "m_sales:page:detail";
    let answer = {
        let nowhere = changed(&recette, json!({ "sections": to("m_sales:page:no", None) })).await;
        recette.send("PUT", FOLLOW_UP, nowhere).await
    };
    let field = "layout.sections[0].content[0].page";
    assert_eq!(why(&answer), refusal(422, field, "unknown_page"));

    let readers = role(&recette, "Lecture", json!([])).await;
    let lea = join_as(&recette, "lea", &readers).await;
    let more = json!({ "sections": to(detail, None), "roles": [readers] });
    save(&recette, more).await;
    let link = async |client: &Client| {
        let page = client
            .ok("GET", &format!("{SCREEN}/page"), Value::Null)
            .await;
        page["sections"][0]["content"][0].clone()
    };
    let shown = link(&recette).await;
    assert_eq!(shown["labels"]["fr"], "Détail", "the name of the page");
    assert_eq!(
        (&shown["module"], &shown["page"]),
        (&json!("sales"), &json!("detail"))
    );
    save(&recette, json!({ "sections": to(detail, Some("Voir")) })).await;
    assert_eq!(link(&recette).await["labels"]["fr"], "Voir");
    // Not to whom the page is closed.
    assert_eq!(link(&lea).await, Value::Null);
    set(&recette, "detail", json!({ "roles": [readers] })).await;
    assert_eq!(link(&lea).await["labels"]["fr"], "Voir");

    // The page stays while something leads to it.
    let answer = recette.send("DELETE", &at("detail"), Value::Null).await;
    assert_eq!(why(&answer).2, "setting_used");
    assert_eq!(answer.1["error"]["used_by"][0]["labels"]["fr"], "Suivi");

    // One of another module is in reach once this one needs it.
    recette
        .ok("POST", MODULES, module("claims", "Réclamations", &[]))
        .await;
    let claims = format!("{PAGES}/claims");
    recette.ok("POST", &claims, new("home", "Accueil")).await;
    let far = changed(
        &recette,
        json!({ "sections": to("m_claims:page:home", None) }),
    )
    .await;
    let answer = recette.send("PUT", FOLLOW_UP, far.clone()).await;
    assert_eq!(why(&answer).2, "widget_out_of_reach");
    let sales = format!("{MODULES}/sales");
    recette
        .ok("PUT", &sales, change("Ventes", &["claims"]))
        .await;
    recette.ok("PUT", FOLLOW_UP, far).await;
    recette.ok("DELETE", &at("detail"), Value::Null).await;
}

#[sqlx::test(migrations = false)]
async fn the_menu_has_one_more_level(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let made = recette.ok("POST", SALES, title("selling", "Ventes")).await;
    assert_eq!(made["in_menu"], true);
    for (key, name) in [("a", "A"), ("b", "B"), ("c", "C")] {
        recette.ok("POST", SALES, new(key, name)).await;
    }
    let selling = "m_sales:page:selling";
    for (key, under, reason) in [
        ("a", "contact", None),
        ("a", selling, None),
        ("b", "m_sales:page:a", Some("menu_one_level")),
        ("b", "m_sales:page:b", Some("unknown_menu_entry")),
        ("b", "nothing", Some("unknown_menu_entry")),
        ("b", "m_sales:page:c", None),
        // It has one under it.
        ("c", selling, Some("menu_one_level")),
        ("selling", "contact", Some("menu_one_level")),
    ] {
        let answer = set(&recette, key, json!({ "under": under })).await;
        match reason {
            None => assert_eq!(answer.0, 200, "{key} {under} {}", answer.1),
            Some(reason) => assert_eq!(why(&answer), refusal(422, "under", reason), "{key}"),
        }
    }

    // A title is no page: nobody opens it, and nothing leads to it.
    let screens = recette.ok("GET", "/widgets/screens", Value::Null).await;
    assert!(!screens.to_string().contains("selling"));
    let told = recette.ok("GET", "/permissions", Value::Null).await;
    assert!(!told.to_string().contains("selling"));
    let readers = role(&recette, "Lecture", json!([])).await;
    let answer = set(&recette, "selling", json!({ "roles": [readers] })).await;
    assert_eq!(why(&answer), refusal(422, "roles", "unsuited_setting"));
    // Known to those that have something under it.
    let lea = join_as(&recette, "lea", &readers).await;
    assert_eq!(page(&lea, "selling").await, Value::Null);
    set(&recette, "a", json!({ "roles": [readers] })).await;
    assert_eq!(page(&lea, "selling").await["labels"]["fr"], "Ventes");

    // What was under it takes its place.
    set(&recette, "selling", json!({ "follows": "contact" })).await;
    recette.ok("DELETE", &at("selling"), Value::Null).await;
    let left = page(&recette, "a").await;
    assert_eq!(
        (&left["under"], &left["follows"]),
        (&Value::Null, &json!("contact"))
    );
}

/// Some of the settings, as versions keep them.
async fn kept(pool: &PgPool) -> SettingsState {
    let mut state = SettingsState::new();
    for table in [
        "kernel.settings",
        "schemas.modules",
        "schemas.objects",
        "widgets.pages",
        "widgets.layouts",
    ] {
        let rows =
            format!("SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY t.id), '[]') FROM {table} t");
        let rows: Value = sqlx::query_scalar(sqlx::AssertSqlSafe(rows))
            .fetch_one(pool)
            .await
            .unwrap();
        state.insert(table.to_owned(), rows.as_array().unwrap().clone());
    }
    state
}

/// A page was a list, or had widgets. The tables and the versions that were kept
/// become the same, or a copy would differ from the production for no reason.
#[sqlx::test(migrations = false)]
async fn a_page_that_was_a_list_has_it_now(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    add(&recette, "sales", object("quote", "Devis", "Devis")).await;
    for one in [
        new("deals", "Affaires"),
        new("quotes", "Devis"),
        new("follow_up", "Suivi"),
        title("selling", "Ventes"),
    ] {
        recette.ok("POST", SALES, one).await;
    }
    let inside = inside(&pool, "Recette").await;
    let change = async |sql: &'static str| {
        let mut tx = inside.begin().await.unwrap();
        for sql in [
            "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                    set_config('app.actor', 'migration', true)",
            sql,
        ] {
            sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
    };
    change(
        "ALTER TABLE widgets.pages DROP CONSTRAINT pages_kind_check, ADD COLUMN object text,
             ADD CONSTRAINT pages_kind_check CHECK (kind IN ('widgets', 'list', 'title')),
             ADD CHECK ((kind = 'list') = (object IS NOT NULL))",
    )
    .await;
    change(
        "UPDATE widgets.pages SET kind = 'list', object = 'm_sales:deal' WHERE key = 'deals';
         UPDATE widgets.pages SET kind = 'list', object = 'm_sales:quote' WHERE key = 'quotes';
         UPDATE schemas.objects SET archived_at = now(), held = '{}'
             WHERE key = 'quote'",
    )
    .await;

    let mut former = kept(&inside).await;
    change(include_str!(
        "../../../modules/widgets/migrations/0005_lists_on_pages.sql"
    ))
    .await;
    for module in crm_app::modules() {
        module.upgrade_settings(&mut former);
    }
    let now = kept(&inside).await;
    for table in ["widgets.pages", "widgets.layouts"] {
        assert_eq!(former[table], now[table], "{table}");
    }
    let shown = async |key: &str| {
        let path = format!("/widgets/screens/m_sales:page:{key}/page");
        let page = recette.ok("GET", &path, Value::Null).await;
        page["sections"][0]["content"][0]["object"].clone()
    };
    assert_eq!(shown("deals").await, DEAL);
    assert_eq!(shown("quotes").await, Value::Null, "its place waits for it");
    assert_eq!(now["widgets.layouts"].len(), 2);
}

/// The name of a section had no language. The tables and the versions that were kept
/// become the same.
#[sqlx::test(migrations = false)]
async fn the_name_of_a_section_gets_the_language_of_the_tenant(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    recette.ok("POST", SALES, new("deals", "Affaires")).await;
    let inside = inside(&pool, "Recette").await;
    let change = async |sql: &'static str| {
        let mut tx = inside.begin().await.unwrap();
        for sql in [
            "SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
                    set_config('app.actor', 'migration', true)",
            sql,
        ] {
            sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
    };
    change(
        r#"INSERT INTO widgets.layouts (id, screen, definition)
           VALUES (gen_random_uuid(), 'm_sales:page:deals', '[
               {"key": "outer", "name": "Ventes", "width": "full", "arrangement": "top",
                "content": [
                   {"type": "section", "key": "inner", "name": "En cours", "width": "half",
                    "arrangement": "top",
                    "content": [{"type": "list", "key": "list", "object": "m_sales:deal"}]}]},
               {"key": "unnamed", "width": "full", "arrangement": "top"}]')"#,
    )
    .await;

    let mut former = kept(&inside).await;
    for _ in 0..2 {
        change(include_str!(
            "../../../modules/widgets/migrations/0006_section_names.sql"
        ))
        .await;
    }
    for module in crm_app::modules() {
        module.upgrade_settings(&mut former);
    }
    let now = kept(&inside).await;
    assert_eq!(former["widgets.layouts"], now["widgets.layouts"]);
    let path = "/widgets/screens/m_sales:page:deals/page";
    let page = recette.ok("GET", path, Value::Null).await;
    let outer = &page["sections"][0];
    assert_eq!(outer["labels"], json!({ "fr": "Ventes" }));
    assert_eq!(outer["content"][0]["labels"], json!({ "fr": "En cours" }));
}
