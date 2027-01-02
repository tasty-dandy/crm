//! Accounts and contacts from the messages of another program: the same rules as on the
//! screens and as from a file.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::batches::open;
use crate::common::Client;
use crate::modules::{MODULES, change, refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};
use crate::transactions::{CREATED, LINES, ORDER, SALES, Sales, failed, input, step};

const ACCOUNT: &str = r#"{ "name": $.event.societe, "country": "FR",
  "registration_number": $.event.siren }"#;
const ADDRESS: &str = r#"{ "kind": "billing", "line1": $.event.rue, "city": $.event.ville,
  "country": "FR", "is_primary": true }"#;
const CONTACT: &str = r#"{ "last_name": $.event.nom, "first_name": $.event.prenom }"#;
const EMAIL: &str = r#"{ "kind": "work", "value": $.event.email }"#;
const LINK: &str = r#"{ "account_id": $.step_1.id, "job_title": "Acheteuse" }"#;
const ITS_ORDER: &str = r#"{ "name": "Commande " + $.event.numero, "number": $.event.numero,
  "customer": $.step_1.id }"#;

fn steps() -> Value {
    json!([
        step("accounts", "upsert", &[], ACCOUNT),
        step("accounts.addresses", "upsert", &["kind"], ADDRESS),
        step("contacts", "upsert", &["last_name", "first_name"], CONTACT),
        step("contacts.emails", "upsert", &["value"], EMAIL),
        step("contacts.links", "upsert", &["account_id"], LINK),
        step(ORDER, "upsert", &["number"], ITS_ORDER),
    ])
}

fn message(number: &str, siren: &str, street: &str) -> Value {
    json!({ "_type": CREATED, "numero": number, "societe": "Lumen", "siren": siren,
            "rue": street, "ville": "Lyon", "nom": "Byron", "prenom": "Ada",
            "email": "Ada@Example.com" })
}

async fn ready(pool: &PgPool) -> Sales {
    let sales = Sales::ready(pool).await;
    let recette = &sales.recette;
    // Not before the module says that it needs them.
    let refused = recette
        .send("POST", SALES, input(&sales.made, &steps()))
        .await;
    assert_eq!(
        why(&refused),
        refusal(422, "steps[0].table", "object_out_of_reach")
    );
    let needs = change("Ventes", &["base"]);
    recette.ok("PUT", &format!("{MODULES}/sales"), needs).await;
    let mut customer = field("customer", "Client", "link");
    customer["target"] = json!("accounts");
    let fields = schema_of(recette, ORDER).await;
    recette.ok("POST", &fields, customer).await;
    // Nothing says yet when two accounts are the same one.
    let refused = recette
        .send("POST", SALES, input(&sales.made, &steps()))
        .await;
    assert_eq!(why(&refused), refusal(422, "steps[0].key", "required"));
    let rule = json!({ "key": "siren", "labels": { "fr": "Même SIREN" },
                       "fields": ["registration_number"], "loose": true });
    let path = "/schemas/tables/accounts/duplicate_rules";
    recette.ok("POST", path, rule).await;
    sales.saved(&steps()).await;
    ended_batch(recette).await;
    sales
}

#[sqlx::test(migrations = false)]
async fn a_message_finds_or_makes_its_account_and_its_contact(pool: PgPool) {
    let sales = ready(&pool).await;
    let recette = &sales.recette;
    sales
        .done(&message("C-1", "732 829 320", "12 rue des Lilas"))
        .await;
    // The same number, however it is written, is the same account.
    sales
        .done(&message("C-2", "732829320", "14 rue des Lilas"))
        .await;
    let accounts = get(recette, "/accounts").await;
    assert_eq!(accounts["total"], 1, "{accounts}");
    let account = format!("/accounts/{}", id(&accounts["items"][0]));
    let account = get(recette, &account).await;
    assert_eq!(account["registration_number"], "732829320");
    assert_eq!(account["status"], "prospect");
    let addresses = account["addresses"].as_array().unwrap();
    assert_eq!(addresses.len(), 1);
    assert_eq!(addresses[0]["line1"], "14 rue des Lilas");
    let contacts = get(recette, "/contacts").await;
    assert_eq!(contacts["total"], 1, "{contacts}");
    let contact = format!("/contacts/{}", id(&contacts["items"][0]));
    let contact = get(recette, &contact).await;
    assert_eq!(contact["emails"][0]["value"], "ada@example.com");
    assert_eq!(contact["emails"].as_array().unwrap().len(), 1);
    assert_eq!(contact["accounts"][0]["job_title"], "Acheteuse");
    let orders = sales.orders().await;
    assert_eq!(orders.len(), 2);
    for order in &orders {
        assert_eq!(order["extended"]["customer"], account["id"]);
    }

    // What the screen refuses is refused here too, and nothing of the message is left.
    let error = sales.stuck(&message("C-3", "732 829 321", "1 rue A")).await;
    assert_eq!(
        (&error["step"], &error["table"]),
        (&json!(1), &json!("accounts"))
    );
    assert_eq!(error["failure"]["field"], "registration_number", "{error}");
    assert_eq!(sales.orders().await.len(), 2);

    // Nobody brings back by themselves an account that was put aside.
    let archive = format!("/accounts/{}/archive", id(&account));
    recette.ok("POST", &archive, Value::Null).await;
    let error = sales.stuck(&message("C-4", "732 829 320", "1 rue A")).await;
    let why = json!({ "why": "archived", "object": "account", "id": account["id"] });
    let mut expected = failed(1, Value::Null, &why);
    expected["table"] = json!("accounts");
    assert_eq!(error, expected);
}

#[sqlx::test(migrations = false)]
async fn a_module_keeps_what_its_messages_write_in(pool: PgPool) {
    let sales = ready(&pool).await;
    let recette = &sales.recette;
    crate::batches::open(recette).await;
    let trial = json!({
        "service_id": sales.made["id"], "contract_version": "v1", "method": CREATED,
        "steps": steps(), "message": message("C-1", "732829320", "1 rue A").to_string(),
    });
    let told = recette.ok("POST", &format!("{SALES}/trial"), trial).await;
    assert_eq!(told["error"], Value::Null, "{told}");
    let rows = told["rows"].as_array().unwrap();
    let tables: Vec<_> = rows.iter().map(|row| &row["table"]).collect();
    let expected = [
        "accounts",
        "accounts.addresses",
        "contacts",
        "contacts.emails",
        "contacts.links",
        ORDER,
    ];
    assert_eq!(tables, expected);
    assert!(rows.iter().all(|row| row["effect"] == "added"), "{told}");
    assert_eq!(rows[0]["after"]["name"], "Lumen");
    assert_eq!(rows[3]["after"]["value"], "ada@example.com");
    assert_eq!(get(recette, "/accounts").await["total"], 0);

    // Its orders lead to accounts, and its transaction writes some.
    let less = change("Ventes", &[]);
    let refused = recette.send("PUT", &format!("{MODULES}/sales"), less).await;
    assert_eq!(refused.0, 409, "{}", refused.1);
    let mut wrong = steps();
    wrong[0]["key"] = json!(["status"]);
    let refused = recette
        .send("POST", SALES, input(&sales.made, &wrong))
        .await;
    assert!(refused.0 == 422 || refused.0 == 409, "{}", refused.1);
}

#[sqlx::test(migrations = false)]
async fn a_message_tells_what_its_account_looks_like(pool: PgPool) {
    let sales = ready(&pool).await;
    let recette = &sales.recette;
    open(recette).await;
    let near = json!({ "key": "near", "labels": { "fr": "Noms proches" }, "fields": ["name"],
                       "loose": true, "alike": { "name": { "level": "normal" } } });
    let path = "/schemas/tables/accounts/duplicate_rules";
    recette.ok("POST", path, near).await;
    ended_batch(recette).await;
    sales.done(&message("C-1", "732 829 320", "1 rue A")).await;
    let first = get(recette, "/accounts").await["items"][0]["id"].clone();
    // Another number: another account, that is made all the same.
    let mut second = message("C-2", "552 100 554", "1 rue A");
    second["societe"] = json!("Lumens");
    let second = sales.done(&second).await;
    assert_eq!(
        second["warnings"]["similar"],
        json!([{ "step": 1, "table": "accounts", "row": null, "object": "account",
                 "records": [first] }]),
        "{second}"
    );
    assert_eq!(get(recette, "/accounts").await["total"], 2);
}

/// A contact and its e-mail, and nothing else. No key says which contact it is.
fn by_email() -> Value {
    json!([
        step("contacts", "upsert", &[], CONTACT),
        step("contacts.emails", "upsert", &["value"], EMAIL),
    ])
}

fn from(name: &str, first: &str, email: &str) -> Value {
    json!({ "_type": CREATED, "numero": email, "nom": name, "prenom": first, "email": email })
}

async fn needing(pool: &PgPool) -> Sales {
    let sales = Sales::ready(pool).await;
    let needs = change("Ventes", &["base"]);
    let path = format!("{MODULES}/sales");
    sales.recette.ok("PUT", &path, needs).await;
    sales
}

async fn rule(client: &Client, table: &str, key: &str, fields: &[&str]) {
    let rule = json!({ "key": key, "labels": { "fr": key }, "fields": fields, "loose": true });
    let path = format!("/schemas/tables/{table}/duplicate_rules");
    client.ok("POST", &path, rule).await;
}

async fn contacts(client: &Client) -> Vec<Value> {
    let all = get(client, "/contacts").await;
    let mut contacts = Vec::new();
    for one in all["items"].as_array().unwrap() {
        contacts.push(get(client, &format!("/contacts/{}", id(one))).await);
    }
    contacts
}

#[sqlx::test(migrations = false)]
async fn a_message_finds_a_contact_by_its_e_mail(pool: PgPool) {
    let sales = needing(&pool).await;
    let recette = &sales.recette;
    // Nothing says yet when two contacts are the same one.
    let refused = recette
        .send("POST", SALES, input(&sales.made, &by_email()))
        .await;
    assert_eq!(why(&refused), refusal(422, "steps[0].key", "required"));
    rule(recette, "contacts.emails", "email", &["value"]).await;
    // Its step still has to give the e-mail.
    let refused = json!([by_email()[0]]);
    let refused = recette
        .send("POST", SALES, input(&sales.made, &refused))
        .await;
    assert_eq!(why(&refused), refusal(422, "steps[0].key", "required"));
    sales.saved(&by_email()).await;
    ended_batch(recette).await;

    sales.done(&from("Byron", "Ada", "ada@example.com")).await;
    sales
        .done(&from("Lovelace", "Ada", "Ada@Example.com"))
        .await;
    let all = contacts(recette).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["last_name"], "Lovelace");
    assert_eq!(all[0]["emails"].as_array().unwrap().len(), 1);
    // Another e-mail is someone else.
    sales.done(&from("Lovelace", "Ada", "l@example.com")).await;
    assert_eq!(contacts(recette).await.len(), 2);

    // Nobody brings back by themselves someone who was put aside.
    let lovelace = all[0]["id"].as_str().unwrap();
    let archive = format!("/contacts/{lovelace}/archive");
    recette.ok("POST", &archive, Value::Null).await;
    let error = sales.stuck(&from("Byron", "Paul", "ada@example.com")).await;
    assert_eq!(error["failure"]["why"], "archived", "{error}");
    assert_eq!(error["failure"]["id"], lovelace);
    assert_eq!(contacts(recette).await.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_name_and_an_e_mail_of_two_people_write_nothing(pool: PgPool) {
    let sales = needing(&pool).await;
    let recette = &sales.recette;
    rule(recette, "contacts.emails", "email", &["value"]).await;
    rule(recette, "contacts", "name", &["last_name", "first_name"]).await;
    sales.saved(&by_email()).await;
    ended_batch(recette).await;
    sales.done(&from("Byron", "Ada", "ada@example.com")).await;
    sales.done(&from("Riou", "Paul", "paul@example.com")).await;
    let before = contacts(recette).await;
    let error = sales.stuck(&from("Riou", "Paul", "ada@example.com")).await;
    assert_eq!(error["step"], 1, "{error}");
    assert_eq!(error["failure"]["why"], "several", "{error}");
    assert_eq!(contacts(recette).await, before);
    // By their name, they get the e-mail that they did not have.
    sales.done(&from("Riou", "Paul", "riou@example.com")).await;
    let all = contacts(recette).await;
    assert_eq!(all.len(), 2);
    let riou = all.iter().find(|one| one["last_name"] == "Riou").unwrap();
    assert_eq!(riou["emails"].as_array().unwrap().len(), 2);
}

/// Two messages at once: the same person is made once.
#[sqlx::test(migrations = false)]
async fn messages_at_once_make_one_contact(pool: PgPool) {
    let sales = needing(&pool).await;
    let recette = &sales.recette;
    rule(recette, "contacts.emails", "email", &["value"]).await;
    sales.saved(&by_email()).await;
    ended_batch(recette).await;
    for first in ["Ada", "Augusta", "King"] {
        let message = from("Byron", first, "ada@example.com");
        sales.shop.kept(&message.to_string()).await;
    }
    let work = || async { sales.work.run_pending().await.unwrap() };
    tokio::join!(work(), work(), work());
    work().await;
    let all = contacts(recette).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["emails"].as_array().unwrap().len(), 1);
}

/// The same for an object and its table that only this company has.
#[sqlx::test(migrations = false)]
async fn a_message_finds_an_order_by_one_of_its_lines(pool: PgPool) {
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let steps = json!([
        step(
            ORDER,
            "upsert",
            &[],
            r#"{ "name": $.event.nom, "note": $.event.nom }"#
        ),
        step(
            LINES,
            "upsert",
            &["article"],
            r#"{ "article": $.event.article }"#
        ),
    ]);
    let refused = recette
        .send("POST", SALES, input(&sales.made, &steps))
        .await;
    assert_eq!(why(&refused), refusal(422, "steps[0].key", "required"));
    rule(recette, LINES, "article", &["extended.article"]).await;
    sales.saved(&steps).await;
    ended_batch(recette).await;
    let message = |name: &str, article: &str| json!({ "_type": CREATED, "numero": name, "nom": name, "article": article });
    sales.done(&message("Un", "Tuiles")).await;
    sales.done(&message("Deux", "Tuiles")).await;
    sales.done(&message("Trois", "Pose")).await;
    let orders = sales.orders().await;
    let mut names: Vec<_> = orders.iter().map(|one| &one["name"]).collect();
    names.sort_by_key(|name| name.as_str());
    assert_eq!(names, ["Deux", "Trois"]);
    for order in &orders {
        assert_eq!(sales.lines(order).await.len(), 1);
    }
}
