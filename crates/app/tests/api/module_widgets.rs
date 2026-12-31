//! The widgets that a module of the tenant brings: where they go, what a version
//! says of them, and how they leave the screens and come back.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as};
use crate::batches::open;
use crate::common::{Client, db};
use crate::copies::Company;
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{DEAL, DEALS, add, close, field, id, object, ready, schema_of};
use crate::removal::{CONTRACTS, SALES, apply, delete, ended_batch, get, record, sold};
use crate::updates::update_of;

const WIDGETS: &str = "/widgets";
const ACCOUNT: &str = "/widgets/screens/account/layout";
/// The way from an account to the opportunities that lead to it.
const ITS_DEALS: &str = "m_sales:deal.account";

fn number(key: &str, name: &str, object: &str) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "component": "number", "object": object,
            "definition": { "places": { "value": [
                { "type": "calculation", "calculation": "count" }] } } })
}

/// A widget where it is placed.
fn at(key: &str, widget: &str, path: &[&str]) -> Value {
    json!({ "type": "widget", "key": key, "widget": widget, "path": path })
}

fn section(key: &str, content: &[Value]) -> Value {
    json!({ "key": key, "width": "full", "arrangement": "top", "content": content })
}

/// Over whatever is there.
async fn arrange(client: &Client, layout: &str, sections: Value) -> (u16, Value) {
    let version = get(client, layout).await["version"].clone();
    let input = json!({ "version": version, "sections": sections });
    let (status, answer) = client.send("PUT", layout, input).await;
    (status.as_u16(), answer)
}

async fn arranged(client: &Client, layout: &str, sections: Value) {
    let answer = arrange(client, layout, sections).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
}

/// « top: a, b » for each section of a screen, without what the modules supply.
async fn content(client: &Client, layout: &str) -> Vec<String> {
    let layout = get(client, layout).await;
    let sections = layout["sections"].as_array().unwrap().iter();
    let told = |section: &Value| {
        let items = section["content"].as_array().into_iter().flatten();
        let widgets = items.filter(|item| item["type"] == "widget");
        let keys: Vec<_> = widgets.map(|item| item["key"].as_str().unwrap()).collect();
        format!("{}: {}", section["key"].as_str().unwrap(), keys.join(", "))
    };
    sections.map(told).collect()
}

/// « Compte » of an opportunity, and two widgets about these.
async fn dressed(recette: &Client) -> String {
    recette.ok("PUT", SALES, change("Ventes", &["base"])).await;
    let fields = schema_of(recette, "m_sales.deal").await;
    let mut link = field("account", "Compte", "link");
    link["target"] = json!("accounts");
    let link = recette.ok("POST", &fields, link).await;
    for widget in [
        number("open_deals", "Opportunités en cours", DEAL),
        number("amounts", "Montant en cours", DEAL),
        number("accounts", "Comptes", "account"),
    ] {
        recette.ok("POST", WIDGETS, widget).await;
    }
    format!("{fields}/{}", id(&link))
}

async fn count_on(client: &Client, screen: &str, key: &str, record: &str) -> Value {
    let path = format!("/widgets/screens/{screen}/data/{key}?record={record}");
    get(client, &path).await["rows"][0]["values"][0].clone()
}

/// In production, on the screen of an account, with the batch of the copy open again.
async fn placed(db: &crm_kernel::Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = ready(db).await;
    dressed(&recette).await;
    let sections = json!([
        section(
            "top",
            &[
                at("first", "accounts", &[]),
                at("deals", "open_deals", &[ITS_DEALS]),
                at("last", "accounts", &[]),
            ]
        ),
        section("below", &[]),
    ]);
    arranged(&recette, ACCOUNT, sections).await;
    apply(&norelia, &copy, &recette, "erase").await;
    // Otherwise nothing is kept of the module.
    record(&norelia.client, "Toiture").await;
    open(&recette).await;
    (norelia, copy, recette)
}

/// The module archived everywhere, then the batch open again.
async fn put_away(norelia: &Company, copy: &Value, recette: &Client) {
    delete(recette, SALES).await;
    apply(norelia, copy, recette, "keep").await;
    open(recette).await;
}

async fn restore(recette: &Client) {
    recette
        .ok("POST", &format!("{SALES}/restore"), Value::Null)
        .await;
}

#[sqlx::test(migrations = false)]
async fn a_module_brings_its_widgets(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    dressed(&recette).await;
    let own = "/widgets/screens/m_sales:deal/layout";
    arranged(
        &recette,
        own,
        json!([section("top", &[at("amounts", "amounts", &[])])]),
    )
    .await;
    arranged(
        &recette,
        ACCOUNT,
        json!([section("top", &[at("deals", "open_deals", &[ITS_DEALS])])]),
    )
    .await;
    recette
        .ok("POST", WIDGETS, number("won", "Gagnées", DEAL))
        .await;
    let version = ended_batch(&recette).await;

    // How many come, where they are, and those that are still to be placed.
    let shown = get(claire, &update_of(&copy)).await;
    let told = shown["widgets"].as_array().unwrap();
    assert_eq!(told.len(), 1, "{shown}");
    assert_eq!(told[0]["labels"]["fr"], "Ventes");
    assert_eq!(told[0]["corrected"], json!([]));
    let screens = |of: &Value| -> Vec<(String, Vec<String>)> {
        let text = |labels: &Value| labels["fr"].as_str().unwrap().to_owned();
        let mut all: Vec<_> = of.as_array().unwrap().iter().collect();
        all.sort_by_key(|one| text(&one["labels"]));
        let on = |one: &Value| {
            let screens = one["screens"].as_array().unwrap().iter();
            (text(&one["labels"]), screens.map(text).collect())
        };
        all.into_iter().map(on).collect()
    };
    let added = screens(&told[0]["added"]);
    let names: Vec<_> = added.iter().map(|(name, on)| (&**name, on.len())).collect();
    assert_eq!(
        names,
        [
            ("Gagnées", 0),
            ("Montant en cours", 1),
            ("Opportunités en cours", 1)
        ]
    );
    assert_eq!(added[1].1, ["Opportunité"]);
    let input = json!({ "version": version, "choices": {} });
    claire.ok("POST", &update_of(&copy), input).await;
    crate::updates::ended(claire).await;

    // The screen of its object comes arranged, and the one of an account has it.
    assert_eq!(content(claire, own).await, ["top: amounts"]);
    let durand = claire.create("Durand", None).await;
    for (name, account) in [("Toiture", Some(&durand)), ("Charpente", None)] {
        let extended = account.map_or(json!({}), |account| json!({ "account": account }));
        let deal = json!({ "name": name, "assigned_user_id": null, "extended": extended });
        claire.ok("POST", DEALS, deal).await;
    }
    assert_eq!(count_on(claire, "account", "deals", &durand).await, 1);

    // The company arranges it as it wants afterwards. What it changes is told.
    open(&recette).await;
    arranged(&recette, own, json!([section("mine", &[])])).await;
    let widgets = get(&recette, WIDGETS).await;
    let widgets = widgets.as_array().unwrap().iter();
    let amounts = widgets.clone().find(|one| one["key"] == "amounts").unwrap();
    let mut other = number("amounts", "Montant total", DEAL);
    other.as_object_mut().unwrap().remove("key");
    recette
        .ok("PUT", &format!("{WIDGETS}/{}", id(amounts)), other)
        .await;
    close(&recette).await;
    let shown = get(claire, &update_of(&copy)).await;
    let told = &shown["widgets"];
    assert_eq!(told[0]["added"], json!([]));
    let corrected = screens(&told[0]["corrected"]);
    assert_eq!(corrected, [("Montant total".to_owned(), vec![])]);
}

/// As for the other fields: what is there stays, and goes on working.
#[sqlx::test(migrations = false)]
async fn a_link_that_a_screen_follows_is_put_away(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let link = dressed(&recette).await;
    let sections = json!([section("top", &[at("deals", "open_deals", &[ITS_DEALS])])]);
    arranged(&recette, ACCOUNT, sections.clone()).await;
    recette
        .ok("POST", &format!("{link}/archive"), Value::Null)
        .await;
    arranged(&recette, ACCOUNT, sections).await;
    close(&recette).await;
    let durand = recette.create("Durand", None).await;
    assert_eq!(count_on(&recette, "account", "deals", &durand).await, 0);
    let objects = get(&recette, "/widgets/objects").await;
    let account = objects.as_array().unwrap().iter();
    let account = account
        .clone()
        .find(|one| one["object"] == "account")
        .unwrap();
    let ways = account["relations"].as_array().unwrap().iter();
    let ways: Vec<_> = ways.filter(|way| way["key"] == ITS_DEALS).collect();
    assert_eq!(ways[0]["archived"], true);
    assert_eq!(ways[0]["labels"]["fr"], "Opportunités");
}

/// The screen of an object is in its module: it only shows what this one needs.
#[sqlx::test(migrations = false)]
async fn its_screens_only_show_what_it_needs(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    dressed(&recette).await;
    recette
        .ok("POST", MODULES, module("claims", "Réclamations", &["base"]))
        .await;
    add(
        &recette,
        "claims",
        object("claim", "Réclamation", "Réclamations"),
    )
    .await;
    let fields = schema_of(&recette, "m_claims.claim").await;
    let mut link = field("account", "Compte", "link");
    link["target"] = json!("accounts");
    recette.ok("POST", &fields, link).await;
    recette
        .ok(
            "POST",
            WIDGETS,
            number("claims", "Réclamations", "m_claims:claim"),
        )
        .await;
    let own = "/widgets/screens/m_sales:deal/layout";
    let path = ["extended.account", "m_claims:claim.account"];
    let sections = json!([section("top", &[at("claims", "claims", &path)])]);
    let answer = arrange(&recette, own, sections.clone()).await;
    assert_eq!(answer.1["error"]["reason"], "widget_out_of_reach");
    assert_eq!(answer.1["error"]["module"], "claims");
    // The screen of an account is that of the company: anything goes there.
    let there = json!([section(
        "top",
        &[at("claims", "claims", &["m_claims:claim.account"])]
    )]);
    arranged(&recette, ACCOUNT, there).await;

    recette
        .ok("PUT", SALES, change("Ventes", &["base", "claims"]))
        .await;
    arranged(&recette, own, sections).await;
    let answer = recette
        .send("PUT", SALES, change("Ventes", &["base"]))
        .await;
    assert_eq!(why(&answer).0, 409, "{}", answer.1);
}

#[sqlx::test(migrations = false)]
async fn they_come_back_to_their_place(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = placed(&db).await;
    let claire = &norelia.client;
    // The screen is told to change before anything does.
    let told = get(&recette, &format!("{SALES}/removal")).await;
    let changes = told["changes"].as_array().unwrap().iter();
    let objects: Vec<_> = changes.map(|c| c["object"].as_str().unwrap()).collect();
    assert!(objects.contains(&"screen_layout"), "{told}");
    put_away(&norelia, &copy, &recette).await;
    for client in [claire, &recette] {
        assert_eq!(
            content(client, ACCOUNT).await,
            ["top: first, last", "below: "]
        );
    }

    // People go on arranging the rest: nothing of that moves.
    let sections = json!([
        section("new", &[at("other", "accounts", &[])]),
        section(
            "top",
            &[at("last", "accounts", &[]), at("first", "accounts", &[])]
        ),
    ]);
    arranged(&recette, ACCOUNT, sections).await;
    restore(&recette).await;
    let back = ["new: other", "top: last, first, deals"];
    assert_eq!(content(&recette, ACCOUNT).await, back);
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(content(claire, ACCOUNT).await, back);
    let durand = claire.create("Durand", None).await;
    assert_eq!(count_on(claire, "account", "deals", &durand).await, 0);
    // It is there for good: nothing brings it back a second time.
    open(&recette).await;
    arranged(&recette, ACCOUNT, json!([section("top", &[])])).await;
    apply(&norelia, &copy, &recette, "erase").await;
    open(&recette).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    open(&recette).await;
    restore(&recette).await;
    assert_eq!(content(&recette, ACCOUNT).await, ["top: "]);
}

#[sqlx::test(migrations = false)]
async fn their_place_outlives_a_screen_that_is_reset(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = placed(&db).await;
    put_away(&norelia, &copy, &recette).await;
    let version = get(&recette, ACCOUNT).await["version"].clone();
    let version = version.as_str().unwrap();
    delete(&recette, &format!("{ACCOUNT}?version={version}")).await;
    assert_eq!(get(&recette, ACCOUNT).await["version"], Value::Null);
    let before = content(&recette, ACCOUNT).await;
    restore(&recette).await;
    let after = content(&recette, ACCOUNT).await;
    assert_eq!(before.len(), after.len(), "{after:?}");
    assert_eq!(after.join(" ").matches("deals").count(), 1, "{after:?}");
}

/// What it relied on is gone: it is still in its module, to be placed again.
#[sqlx::test(migrations = false)]
async fn a_place_that_means_nothing_any_more_is_left(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    dressed(&recette).await;
    let condition = json!({ "type": "field", "field": "name", "is": "filled" });
    let guard = json!({ "key": "named", "labels": { "fr": "Nommé" }, "object": "account",
        "definition": { "matching": "all", "conditions": [condition] } });
    let guard = recette.ok("POST", "/guards", guard).await;
    let mut deals = at("deals", "open_deals", &[ITS_DEALS]);
    deals["guard"] = json!("named");
    arranged(
        &recette,
        ACCOUNT,
        json!([section("top", &[at("first", "accounts", &[]), deals])]),
    )
    .await;
    apply(&norelia, &copy, &recette, "erase").await;
    record(&norelia.client, "Toiture").await;
    open(&recette).await;
    put_away(&norelia, &copy, &recette).await;
    delete(&recette, &format!("/guards/{}", id(&guard))).await;
    restore(&recette).await;
    assert_eq!(content(&recette, ACCOUNT).await, ["top: first"]);
    let widgets = get(&recette, WIDGETS).await.to_string();
    assert!(widgets.contains("open_deals"), "{widgets}");
}

#[sqlx::test(migrations = false)]
async fn a_table_comes_back_as_it_was_shown(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette, _) = sold(&db).await;
    let contracts = json!({ "type": "supplied", "key": format!("linked.{CONTRACTS}"),
                            "size": "medium" });
    let has = async |client: &Client| {
        let layout = get(client, ACCOUNT).await;
        let sections = layout["sections"].to_string().contains(CONTRACTS);
        (sections, layout["removed"].to_string().contains(CONTRACTS))
    };
    arranged(&recette, ACCOUNT, json!([section("mine", &[contracts])])).await;
    assert_eq!(has(&recette).await, (true, false));
    apply(&norelia, &copy, &recette, "erase").await;
    open(&recette).await;
    put_away(&norelia, &copy, &recette).await;
    assert_eq!(has(&recette).await, (false, false));
    restore(&recette).await;
    assert_eq!(has(&recette).await, (true, false));

    // Someone took it off: it stays off.
    let layout = get(&recette, ACCOUNT).await;
    let input = json!({ "version": layout["version"], "sections": [section("mine", &[])],
                        "removed": [format!("linked.{CONTRACTS}")] });
    recette.ok("PUT", ACCOUNT, input).await;
    apply(&norelia, &copy, &recette, "erase").await;
    open(&recette).await;
    put_away(&norelia, &copy, &recette).await;
    assert_eq!(has(&recette).await, (false, false));
    restore(&recette).await;
    assert_eq!(has(&recette).await, (false, true));
}

#[sqlx::test(migrations = false)]
async fn what_is_erased_leaves_no_place(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = placed(&db).await;
    let claire = &norelia.client;
    put_away(&norelia, &copy, &recette).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "erase").await;
    assert_eq!(
        content(claire, ACCOUNT).await,
        ["top: first, last", "below: "]
    );
    let database = crate::common::inside(&pool, "Norélia").await;
    let kept: Vec<String> = sqlx::query_scalar("SELECT definition::text FROM widgets.layouts")
        .fetch_all(&database)
        .await
        .unwrap();
    database.close().await;
    assert!(!kept.concat().contains("open_deals"), "{kept:?}");
    // A backup has it where it was.
    let backups = get(claire, BACKUPS).await;
    // The last one is from when it was archived.
    go_back(claire, &backups[1]).await;
    assert_eq!(content(claire, ACCOUNT).await[0], "top: first, deals, last");
    // So does another copy.
    let second = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&second);
    assert_eq!(
        content(&essais, ACCOUNT).await[0],
        "top: first, deals, last"
    );
}

#[sqlx::test(migrations = false)]
async fn its_version_is_taken_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = placed(&db).await;
    let widgets = get(&recette, WIDGETS).await;
    let mut widgets = widgets.as_array().unwrap().iter();
    let amounts = widgets.find(|one| one["key"] == "amounts").unwrap();
    let path = format!("{WIDGETS}/{}", id(amounts));
    let delivered = format!("{path}/delivered");
    assert_eq!(get(&recette, &delivered).await, Value::Null);
    let version = amounts["version"].as_str().unwrap();
    let answer = recette
        .send(
            "POST",
            &format!("{delivered}?version={version}"),
            Value::Null,
        )
        .await;
    assert_eq!(answer.0, 404);

    let mut other = number("amounts", "Le mien", DEAL);
    other.as_object_mut().unwrap().remove("key");
    let saved = recette.ok("PUT", &path, other).await;
    let was = get(&recette, &delivered).await;
    assert_eq!(was["labels"]["fr"], "Montant en cours");
    // Not over what someone else did meanwhile.
    let answer = recette
        .send(
            "POST",
            &format!("{delivered}?version={version}"),
            Value::Null,
        )
        .await;
    assert_eq!(why(&answer).2, "widget_changed");
    let version = saved["version"].as_str().unwrap();
    let back = recette
        .ok(
            "POST",
            &format!("{delivered}?version={version}"),
            Value::Null,
        )
        .await;
    assert_eq!(back["labels"], amounts["labels"]);
    assert_eq!(back["key"], "amounts");
    assert_eq!(get(&recette, &delivered).await, Value::Null);
    // In production, nothing is being changed.
    assert_eq!(get(&norelia.client, &delivered).await, Value::Null);
}

#[sqlx::test(migrations = false)]
async fn only_those_who_make_modules_change_its_widgets(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    dressed(&recette).await;
    let widgets = get(&recette, WIDGETS).await;
    let widgets = widgets.as_array().unwrap();
    let of = |key: &str| widgets.iter().find(|one| one["key"] == key).unwrap();
    let rights = json!(["schemas.write", "accounts.read", "m_sales:deal.read"]);
    let role = json!({ "name": "Écrans", "permissions": rights });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    let missing = refusal(403, "-", "missing_permission");

    let ours = format!("{WIDGETS}/{}", id(of("amounts")));
    let base = format!("{WIDGETS}/{}", id(of("accounts")));
    let unnamed = |name: &str, object: &str| {
        let mut widget = number("x", name, object);
        widget.as_object_mut().unwrap().remove("key");
        widget
    };
    let answer = lea.send("POST", WIDGETS, number("a", "A", DEAL)).await;
    assert_eq!(why(&answer), missing);
    for (path, object) in [(&ours, DEAL), (&ours, "account"), (&base, DEAL)] {
        let answer = lea.send("PUT", path, unnamed("A", object)).await;
        assert_eq!(why(&answer), missing, "{path} {object}");
    }
    let answer = lea.send("DELETE", &ours, Value::Null).await;
    assert_eq!(why(&answer), missing);
    let answer = lea
        .send("GET", &format!("{ours}/delivered"), Value::Null)
        .await;
    assert_eq!(why(&answer), missing);
    // Those of the CRM are theirs, and so is where any of them goes.
    lea.ok("PUT", &base, unnamed("Mes comptes", "account"))
        .await;
    lea.ok("POST", WIDGETS, number("b", "B", "account")).await;
    let sections = json!([section("top", &[at("deals", "open_deals", &[ITS_DEALS])])]);
    arranged(&lea, ACCOUNT, sections).await;
}

/// Two fields that lead to the same object make two ways, and each record counts
/// once whatever the way goes through.
#[sqlx::test(migrations = false)]
async fn each_link_is_followed_both_ways(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    dressed(&recette).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let mut link = field("partner", "Partenaire", "link");
    link["target"] = json!("accounts");
    recette.ok("POST", &fields, link).await;

    let objects = get(&recette, "/widgets/objects").await;
    let mut objects = objects.as_array().unwrap().iter();
    let account = objects.find(|one| one["object"] == "account").unwrap();
    let ways = account["relations"].as_array().unwrap().iter();
    let ways = ways.filter(|way| way["to"] == DEAL);
    let mut names: Vec<_> = ways
        .map(|way| way["labels"]["fr"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["Opportunités – Compte", "Opportunités – Partenaire"]
    );

    let sections = json!([section(
        "top",
        &[
            at("deals", "open_deals", &[ITS_DEALS]),
            at("shared", "open_deals", &["m_sales:deal.partner"]),
        ]
    )]);
    arranged(&recette, ACCOUNT, sections).await;
    let sections = json!([section(
        "top",
        &[
            at("partner", "accounts", &["extended.partner"]),
            at("around", "open_deals", &["extended.account", ITS_DEALS]),
        ]
    )]);
    arranged(&recette, "/widgets/screens/m_sales:deal/layout", sections).await;
    close(&recette).await;

    let durand = recette.create("Durand", None).await;
    let martin = recette.create("Martin", None).await;
    let mut deals = Vec::new();
    for (name, extended) in [
        ("Toiture", json!({ "account": durand, "partner": martin })),
        ("Charpente", json!({ "account": durand })),
        ("Façade", json!({ "account": martin, "partner": martin })),
    ] {
        let deal = json!({ "name": name, "assigned_user_id": null, "extended": extended });
        deals.push(id(&recette.ok("POST", DEALS, deal).await).to_owned());
    }
    for (screen, key, record, count) in [
        ("account", "deals", &durand, 2),
        ("account", "shared", &durand, 0),
        ("account", "deals", &martin, 1),
        ("account", "shared", &martin, 2),
        (DEAL, "partner", &deals[0], 1),
        (DEAL, "partner", &deals[1], 0),
        // The others of the same account, without the one that is shown.
        (DEAL, "around", &deals[0], 1),
        (DEAL, "around", &deals[2], 0),
    ] {
        let found = count_on(&recette, screen, key, record).await;
        assert_eq!(found, count, "{key} {record}");
    }
}
