//! What only some rows of a linked table have: an address in France, the link of someone with
//! a supplier, a line of an order.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::{Client, db, inside};
use crate::copies::count;
use crate::modules::{MODULES, change, refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::removal::{apply, delete, get, record};
use crate::specializations::{guard, when};
use crate::views::program;

const TABLES: &str = "/schemas/modules/sales/linked_tables";
const ADDRESSES: &str = "accounts.addresses";
const ESTABLISHMENT: &str = "m_sales.base__accounts__establishment";
const LINES: &str = "m_sales.deal__lines";

/// One with this field, for the rows of `host`.
async fn specialize(
    client: &Client,
    (object, host): (&str, &str),
    (key, name): (&str, &str),
    of: Option<&str>,
    one: Value,
) {
    let input = json!({ "object": object, "host": host, "key": key, "labels": { "fr": name },
                        "kind": "specialization", "guard": of });
    let made = client.ok("POST", TABLES, input).await;
    assert_eq!(made["host"], host);
    let object = object.strip_prefix("m_sales.").map_or_else(
        || format!("base__{}", object.replace('.', "__")),
        ToOwned::to_owned,
    );
    let fields = schema_of(client, &format!("m_sales.{object}__{key}")).await;
    client.ok("POST", &fields, one).await;
}

/// « Établissement », with a number, for the addresses in France.
async fn establishment(recette: &Client) {
    let needs = change("Ventes", &["base"]);
    let path = format!("{MODULES}/sales");
    recette.ok("PUT", &path, needs).await;
    let france = when("country", "FR");
    guard(recette, "france", "Pays est France", ADDRESSES, france).await;
    let on = ("accounts", ADDRESSES);
    let named = ("establishment", "Établissement");
    let siret = field("siret", "SIRET", "text");
    specialize(recette, on, named, Some("france"), siret).await;
}

fn address(city: &str, country: &str, siret: Option<&str>) -> Value {
    let theirs = siret.map(|siret| json!({ "establishment": { "siret": siret } }));
    json!({ "kind": "billing", "line1": "1 rue", "city": city, "country": country,
            "specializations": theirs.unwrap_or(json!({})) })
}

async fn account(client: &Client, name: &str) -> String {
    let made = json!({ "name": name, "status": "customer" });
    let made = client.ok("POST", "/accounts", made).await;
    format!("/accounts/{}", id(&made))
}

/// For each address: its city, whether it has one, and its number.
fn told(account: &Value) -> Vec<(&str, bool, &Value)> {
    let all = account["addresses"].as_array().unwrap().iter();
    let mut all: Vec<_> = all
        .map(|one| {
            let theirs = &one["specializations"][0];
            let active = theirs["active"].as_bool().unwrap();
            (
                one["city"].as_str().unwrap(),
                active,
                &theirs["extended"]["siret"],
            )
        })
        .collect();
    all.sort_by_key(|(city, ..)| *city);
    all
}

#[sqlx::test(migrations = false)]
async fn each_address_has_its_own(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    establishment(&recette).await;
    close(&recette).await;
    let durand = account(&recette, "Durand").await;
    let addresses = format!("{durand}/addresses");
    let lyon = address("Lyon", "FR", Some("111"));
    let lyon = recette.ok("POST", &addresses, lyon).await;
    assert_eq!(lyon["specializations"][0]["extended"]["siret"], "111");
    let paris = address("Paris", "FR", Some("222"));
    recette.ok("POST", &addresses, paris).await;
    // The address and what it has are saved together or not at all.
    let berlin = address("Berlin", "DE", Some("333"));
    let answer = recette.send("POST", &addresses, berlin).await;
    let inactive = refusal(
        409,
        "specializations.establishment",
        "specialization_inactive",
    );
    assert_eq!(why(&answer), inactive);
    let berlin = address("Berlin", "DE", None);
    recette.ok("POST", &addresses, berlin).await;
    let shown = get(&recette, &durand).await;
    let (one, two) = (json!("111"), json!("222"));
    let all = [
        ("Berlin", false, &Value::Null),
        ("Lyon", true, &one),
        ("Paris", true, &two),
    ];
    assert_eq!(told(&shown), all);

    // As soon as the country is chosen.
    let path = format!("/schemas/specializations/{ADDRESSES}/active");
    for (country, expected) in [("FR", json!(["establishment"])), ("DE", json!([]))] {
        let typed = json!({ "record": { "country": country, "city": "X" } });
        assert_eq!(recette.ok("POST", &path, typed).await, expected);
    }
    let counted = get(
        &recette,
        "/schemas/specializations/accounts.addresses/concerned?key=establishment&guard=france",
    )
    .await;
    assert_eq!(
        (&counted["total"], &counted["concerned"]),
        (&json!(3), &json!(2))
    );

    // It stays with the address, and is told with the account.
    let before = chrono::Utc::now().to_rfc3339().replace('+', "%2B");
    let one = format!("{addresses}/{}", id(&lyon));
    let moved = address("Lyon", "DE", None);
    let moved = recette.ok("PUT", &one, moved).await;
    assert_eq!(moved["specializations"][0]["active"], false);
    assert_eq!(moved["specializations"][0]["extended"]["siret"], "111");
    let back = address("Lyon", "FR", Some("444"));
    recette.ok("PUT", &one, back).await;
    let past = get(&recette, &format!("{durand}?at={before}")).await;
    assert_eq!(told(&past), all);
    let history = get(&recette, &format!("{durand}/history")).await;
    let changes = history[0]["changes"].as_array().unwrap().iter();
    let tables: Vec<_> = changes
        .map(|one| one["table_name"].as_str().unwrap())
        .collect();
    assert!(tables.contains(&ESTABLISHMENT), "{history}");
    let events = history.as_array().unwrap().len();
    let same = address("Lyon", "FR", Some("444"));
    recette.ok("PUT", &one, same).await;
    let history = get(&recette, &format!("{durand}/history")).await;
    assert_eq!(history.as_array().unwrap().len(), events);

    // It goes with its address. What it had stays in the history.
    recette.ok("DELETE", &one, Value::Null).await;
    let shown = get(&recette, &durand).await;
    assert_eq!(told(&shown).len(), 2);
    let inside = inside(&pool, "Recette").await;
    assert_eq!(count(&inside, ESTABLISHMENT).await, 1);
    let history = get(&recette, &format!("{durand}/history")).await;
    assert!(history[0].to_string().contains("444"), "{}", history[0]);

    // And is copied with it.
    let copy = json!({ "name": "Durand 2", "status": "customer" });
    let from = durand.rsplit('/').next().unwrap();
    let copy = recette
        .ok("POST", &format!("/accounts?rows_of={from}"), copy)
        .await;
    let copy = get(&recette, &format!("/accounts/{}", id(&copy))).await;
    assert_eq!(told(&copy), [all[0], all[2]]);
}

#[sqlx::test(migrations = false)]
async fn programs_read_it_and_write_it(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    establishment(&recette).await;
    close(&recette).await;
    let agent = program(&recette, &["accounts.write"]).await;
    let durand = account(&recette, "Durand").await;
    let path = format!(
        "/v1/views{}",
        durand.replace("/accounts/", "/accounts/records/")
    );
    let told_by = get(&agent, &format!("{path}/actions/add_address")).await;
    let parameters = told_by["parameters"].as_array().unwrap().iter();
    let siret = "specializations.establishment.siret";
    let parameter = parameters.clone().find(|one| one["name"] == siret).unwrap();
    assert_eq!(parameter["label"], "Établissement – SIRET");
    assert_ne!(parameter["required"], true);
    let act = async |action: &str, values: Value| {
        let path = format!("{path}/actions/{action}");
        agent.ok("POST", &path, json!({ "values": values })).await
    };
    let lyon = json!({ "line1": "1 rue", "city": "Lyon", "country": "FR", siret: "111" });
    act("add_address", lyon).await;
    let shown = get(&recette, &durand).await;
    assert_eq!(told(&shown), [("Lyon", true, &json!("111"))]);
    let line = shown["addresses"][0]["id"].clone();
    // What is not said stays, and null empties.
    act("edit_address", json!({ "line": line, "city": "Lyon 2" })).await;
    let shown = get(&recette, &durand).await;
    assert_eq!(told(&shown), [("Lyon 2", true, &json!("111"))]);
    act("edit_address", json!({ "line": line, siret: null })).await;
    let shown = get(&recette, &durand).await;
    assert_eq!(told(&shown), [("Lyon 2", true, &Value::Null)]);
}

#[sqlx::test(migrations = false)]
async fn a_link_an_email_and_a_line_have_some_too(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let needs = change("Ventes", &["base"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), needs).await;
    // About what a row leads to: the account of a link, the record of a line.
    let of = |relation: &str, field: &str, value: &str| {
        let about = json!([{ "type": "field", "field": field, "is": "is", "value": value }]);
        json!({ "matching": "all", "conditions": [
            { "type": "related", "relation": relation, "quantity": "some",
              "matching": "all", "conditions": about }] })
    };
    let links = "contacts.links";
    let supplier = of("account_id", "status", "prospect");
    guard(&recette, "supplier", "Prospect", links, supplier).await;
    let on = ("contacts", links);
    let billing = field("code", "Code", "text");
    specialize(
        &recette,
        on,
        ("billing", "Facturation"),
        Some("supplier"),
        billing,
    )
    .await;
    let on = ("contacts", "contacts.emails");
    let bounce = field("reason", "Raison", "text");
    specialize(&recette, on, ("bounce", "Retour"), None, bounce).await;
    let lines = json!({ "object": "m_sales.deal", "key": "lines", "labels": { "fr": "Lignes" } });
    recette.ok("POST", TABLES, lines).await;
    let fields = schema_of(&recette, LINES).await;
    let product = field("product", "Produit", "text");
    recette.ok("POST", &fields, product).await;
    let roof = of("record", "name", "Toiture");
    guard(&recette, "roof", "Toiture", LINES, roof).await;
    let on = ("m_sales.deal", LINES);
    let tile = field("color", "Couleur", "text");
    specialize(&recette, on, ("tile", "Tuile"), Some("roof"), tile).await;
    // Nothing is about what only some have already.
    let twice = json!({ "object": "m_sales.deal", "host": "m_sales.deal__tile", "key": "again",
        "labels": { "fr": "Encore" }, "kind": "specialization", "guard": null });
    let answer = recette.send("POST", TABLES, twice).await;
    assert_eq!(why(&answer), refusal(422, "host", "unknown_object"));
    close(&recette).await;

    let prospect = json!({ "name": "Durand", "status": "prospect" });
    let prospect = recette.ok("POST", "/accounts", prospect).await;
    let customer = json!({ "name": "Morvan", "status": "customer" });
    let customer = recette.ok("POST", "/accounts", customer).await;
    let code = json!({ "billing": { "code": "B1" } });
    let reason = json!({ "bounce": { "reason": "Plein" } });
    let email = json!({ "kind": "work", "value": "zoe@example.com", "specializations": reason });
    let contact = json!({ "contact": { "last_name": "Martin" }, "emails": [email],
        "account": { "account_id": prospect["id"], "specializations": code } });
    let contact = recette.ok("POST", "/contacts", contact).await;
    let one = format!("/contacts/{}", id(&contact));
    let shown = get(&recette, &one).await;
    let link = &shown["accounts"][0]["specializations"][0];
    assert_eq!(
        (&link["active"], &link["extended"]),
        (&json!(true), &json!({ "code": "B1" }))
    );
    let email = &shown["emails"][0]["specializations"][0];
    assert_eq!(email["extended"], json!({ "reason": "Plein" }));
    let other = json!({ "account_id": customer["id"], "specializations": code });
    let accounts = format!("{one}/accounts");
    let answer = recette.send("POST", &accounts, other).await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    let link = format!("{accounts}/{}", id(&prospect));
    let now = json!({ "job_title": "Achats", "specializations": { "billing": { "code": "B2" } } });
    recette.ok("PUT", &link, now).await;
    let shown = get(&recette, &one).await;
    let code = &shown["accounts"][0]["specializations"][0]["extended"]["code"];
    assert_eq!(code, "B2");
    recette.ok("DELETE", &link, Value::Null).await;
    let inside = inside(&pool, "Recette").await;
    assert_eq!(count(&inside, "m_sales.base__contacts__billing").await, 0);
    assert_eq!(count(&inside, "m_sales.base__contacts__bounce").await, 1);

    let red = json!({ "extended": { "product": "Tuile" },
                      "specializations": { "tile": { "color": "Rouge" } } });
    for (name, status) in [("Toiture", 201), ("Charpente", 409)] {
        let deal = record(&recette, name).await;
        let rows = format!("/linked/{LINES}/{}", id(&deal));
        let answer = recette.send("POST", &rows, red.clone()).await;
        assert_eq!(answer.0, status, "{}", answer.1);
        let kept = get(&recette, &rows).await;
        assert_eq!(kept.as_array().unwrap().len(), usize::from(status == 201));
    }
}

#[sqlx::test(migrations = false)]
async fn without_its_module_the_addresses_stay(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    // Older than what some of them will have.
    let fields = schema_of(&recette, ADDRESSES).await;
    let door = field("door", "Porte", "text");
    establishment(&recette).await;
    recette.ok("POST", &fields, door).await;
    apply(&norelia, &copy, &recette, "keep").await;
    let durand = account(claire, "Durand").await;
    let mut lyon = address("Lyon", "FR", Some("111"));
    lyon["extended"] = json!({ "door": "3" });
    claire
        .ok("POST", &format!("{durand}/addresses"), lyon)
        .await;

    open(&recette).await;
    delete(&recette, "/schemas/modules/sales").await;
    apply(&norelia, &copy, &recette, "keep").await;
    let shown = get(claire, &durand).await;
    assert_eq!(shown["addresses"][0]["city"], "Lyon");
    assert_eq!(shown["addresses"][0]["specializations"], json!([]));
    open(&recette).await;
    let back = "/schemas/modules/sales/restore";
    recette.ok("POST", back, Value::Null).await;
    apply(&norelia, &copy, &recette, "keep").await;
    let shown = get(claire, &durand).await;
    assert_eq!(told(&shown), [("Lyon", true, &json!("111"))]);
    assert_eq!(shown["addresses"][0]["extended"]["door"], "3");
    assert_eq!(get(claire, DEALS).await["total"], 0);
}
