//! The pages that a tenant makes in its modules, from no record.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join, join_as, put};
use crate::batches::{BATCH, lines};
use crate::common::{Client, app, client, db};
use crate::modules::{MODULES, change, files, hugo, module, refusal, why};
use crate::objects::{DEALS, close, id, ready};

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
