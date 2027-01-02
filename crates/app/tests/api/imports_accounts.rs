//! Accounts and contacts from a file, with what goes with them on the same row: an address,
//! e-mails, phones and the account of a contact.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, inside};
use crate::imports::{IMPORTS, Shop, column, counts, off, row, run_path};
use crate::modules::{refusal, why};
use crate::objects::{field, id, schema_of};
use crate::removal::{ended_batch, get};

pub const ACCOUNTS: &str = "Nom;Pays;SIREN;Rue;Complément;Code postal;Ville";
const CONTACTS: &str = "Prénom;Nom;Email;Email privé;Mobile;Société;Fonction";

/// The rules are those of the company: nothing is settled in the import.
pub async fn shop(pool: &PgPool) -> Shop {
    let shop = Shop::open(pool).await;
    let claire = &shop.claire;
    let kind = field("relation", "Relation", "list");
    let mut kind = kind;
    kind["new_list"] = json!({ "labels": { "fr": "Relations" }, "tree": false });
    let fields = schema_of(claire, "accounts").await;
    claire.ok("POST", &fields, kind).await;
    let lists = get(claire, "/schemas/lists").await;
    let mut lists = lists.as_array().unwrap().iter();
    let list = lists.find(|list| list["labels"]["fr"] == "Relations");
    let values = list.unwrap()["key"].as_str().unwrap();
    let values = format!("/schemas/lists/{values}/values");
    for (key, name) in [("customer", "Client"), ("supplier", "Fournisseur")] {
        let value = json!({ "key": key, "labels": { "fr": name }, "parent_id": null });
        claire.ok("POST", &values, value).await;
    }
    for (table, key, name, fields) in [
        (
            "accounts",
            "siren",
            "Même SIREN et même relation",
            &["registration_number", "extended.relation"][..],
        ),
        (
            "contacts",
            "person",
            "Même nom et prénom",
            &["last_name", "first_name"],
        ),
    ] {
        let rule = json!({ "key": key, "labels": { "fr": name }, "fields": fields,
                           "loose": true });
        let path = format!("/schemas/tables/{table}/duplicate_rules");
        claire.ok("POST", &path, rule).await;
    }
    ended_batch(claire).await;
    shop
}

pub fn customers(name: &str, relation: &str) -> Value {
    json!({
        "name": name, "object": "account", "sheet": null, "on_existing": "update",
        "version": null,
        "fixed": { "extended.relation": relation, "addresses.kind": "billing",
                   "status": "customer" },
        "columns": [
            column("Nom", "name", json!({})),
            column("Pays", "country", json!({})),
            column("SIREN", "registration_number", json!({})),
            column("Rue", "addresses.line1", json!({})),
            column("Complément", "addresses.line2", json!({ "clear": true })),
            column("Code postal", "addresses.postal_code", json!({})),
            column("Ville", "addresses.city", json!({})),
        ],
    })
}

fn people() -> Value {
    json!({
        "name": "Contacts", "object": "contact", "sheet": null, "on_existing": "update",
        "version": null,
        "columns": [
            column("Prénom", "first_name", json!({})),
            column("Nom", "last_name", json!({})),
            column("Email", "emails.work", json!({})),
            column("Email privé", "emails.personal", json!({})),
            column("Mobile", "phones.mobile", json!({})),
            column("Société", "accounts.account_id", json!({ "by": "name" })),
            column("Fonction", "accounts.job_title", json!({})),
        ],
    })
}

pub fn file(titles: &str, rows: &[&str]) -> Vec<u8> {
    format!("{titles}\n{}\n", rows.join("\n")).into_bytes()
}

async fn all(client: &Client, path: &str) -> Vec<Value> {
    let page = get(client, &format!("{path}?sort=name&limit=100")).await;
    page["items"].as_array().unwrap().clone()
}

async fn account(client: &Client, name: &str) -> Value {
    let all = all(client, "/accounts").await;
    let found = all.iter().find(|one| one["name"] == name);
    let found = found.unwrap_or_else(|| panic!("no {name} in {all:?}"));
    get(client, &format!("/accounts/{}", id(found))).await
}

async fn contact(client: &Client, name: &str) -> Value {
    let all = all(client, "/contacts").await;
    let found = all.iter().find(|one| one["last_name"] == name);
    let found = found.unwrap_or_else(|| panic!("no {name} in {all:?}"));
    get(client, &format!("/contacts/{}", id(found))).await
}

fn told(all: &Value, keys: &[&str]) -> Vec<Vec<String>> {
    let all = all.as_array().unwrap().iter();
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    all.map(|one| keys.iter().map(|key| text(&one[*key])).collect())
        .collect()
}

fn of<'a>(row: &'a Value, field: &str) -> &'a Value {
    let mut fields = row["fields"].as_array().unwrap().iter();
    let found = fields.find(|one| one["field"] == field);
    found.unwrap_or_else(|| panic!("no {field} in {row}"))
}

async fn opened(client: &Client, run: &Value, number: i32) -> Value {
    get(client, &format!("{}/preview/rows/{number}", run_path(run))).await
}

#[sqlx::test(migrations = false)]
async fn accounts_enter_with_their_address_and_follow_the_rules(pool: PgPool) {
    let shop = shop(&pool).await;
    let claire = &shop.claire;
    let customers_in = customers("Clients", "customer");
    let import = claire.ok("POST", IMPORTS, customers_in).await;
    let rows = [
        "Lumen;France;732 829 320;12 rue des Lilas;;69003;Lyon",
        "Orme;France;552 100 554;3 quai Sud;Bât. B;13002;Marseille",
        // Refused as on the screen.
        "Faux;France;732 829 321;1 rue A;;75001;Paris",
        "Nord;France;542 051 180;5 rue B;;750;Paris",
        "Sans ville;France;;5 rue B;;75001;",
        // None at all is no address.
        "Sans adresse;be;;;;;",
    ];
    let run = shop.send(&import, true, file(ACCOUNTS, &rows)).await;
    assert_eq!(counts(&run), [3, 0, 0, 3], "{run}");
    let new = opened(claire, &run, 3).await;
    assert_eq!(new["name"], "Orme");
    assert_eq!(of(&new, "addresses.city")["after"], "Marseille");
    assert_eq!(of(&new, "addresses.city")["column"], "Ville");
    let country = of(&new, "addresses.country");
    assert_eq!(country["after"], "FR");
    assert_eq!(country["words"]["FR"]["de"], "Frankreich");
    assert_eq!(of(&new, "addresses.is_primary")["after"], true);
    // Nobody is in charge unless the file or the import says who.
    assert_eq!(of(&new, "assigned_user_id")["after"], Value::Null);
    assert!(all(claire, "/accounts").await.is_empty());

    let run = shop.send(&import, false, file(ACCOUNTS, &rows)).await;
    assert_eq!(counts(&run), [3, 0, 0, 3]);
    let refused = shop.refused(&run).await;
    let columns: Vec<_> = refused
        .iter()
        .map(|(number, texts)| (*number, texts[0].split(" : ").next().unwrap().to_owned()))
        .collect();
    let expected = [(4, "SIREN"), (5, "Code postal"), (6, "Ville")];
    assert_eq!(
        columns,
        expected.map(|(number, column)| (number, column.to_owned())),
        "{refused:?}"
    );
    let orme = account(claire, "Orme").await;
    assert_eq!(orme["registration_number"], "552100554");
    assert_eq!(orme["status"], "customer");
    assert_eq!(orme["assigned_user_id"], Value::Null);
    assert_eq!(orme["extended"]["relation"], "customer");
    let keys = [
        "kind",
        "line1",
        "line2",
        "postal_code",
        "city",
        "country",
        "is_primary",
    ];
    assert_eq!(
        told(&orme["addresses"], &keys),
        [[
            "billing",
            "3 quai Sud",
            "Bât. B",
            "13002",
            "Marseille",
            "FR",
            "true"
        ]]
    );
    let none = account(claire, "Sans adresse").await;
    assert_eq!(
        (&none["country"], &none["addresses"]),
        (&json!("BE"), &json!([]))
    );

    // The same number is the same customer, and another one among the suppliers.
    let moved = ["Lumen SAS;France;732829320;14 rue des Lilas;;69003;Lyon"];
    let run = shop.send(&import, true, file(ACCOUNTS, &moved)).await;
    assert_eq!(counts(&run), [0, 1, 0, 0], "{run}");
    let changed = opened(claire, &run, 2).await;
    assert_eq!(changed["changes"], 2, "{changed}");
    let street = of(&changed, "addresses.line1");
    assert_eq!(
        (&street["before"], &street["after"]),
        (&json!("12 rue des Lilas"), &json!("14 rue des Lilas"))
    );
    let import = claire
        .ok("POST", IMPORTS, customers("Fournisseurs", "supplier"))
        .await;
    let run = shop.send(&import, false, file(ACCOUNTS, &moved)).await;
    assert_eq!(counts(&run), [1, 0, 0, 0]);
    let lumen = account(claire, "Lumen").await;
    assert_eq!(lumen["addresses"][0]["line1"], "12 rue des Lilas");
    let other = account(claire, "Lumen SAS").await;
    assert_eq!(other["extended"]["relation"], "supplier");
}

#[sqlx::test(migrations = false)]
async fn undoing_gives_back_the_addresses_as_they_were(pool: PgPool) {
    let shop = shop(&pool).await;
    let claire = &shop.claire;
    let mut settings = customers("Clients", "customer");
    let import = claire.ok("POST", IMPORTS, settings.clone()).await;
    let first = ["Lumen;France;732829320;12 rue des Lilas;Bât. A;69003;Lyon"];
    shop.send(&import, false, file(ACCOUNTS, &first)).await;
    let before = account(claire, "Lumen").await;

    // The same type changes the address, and an empty cell empties what it was asked to.
    let moved = [
        "Lumen;France;732829320;14 rue des Lilas;;69003;Lyon",
        "Orme;France;552100554;3 quai Sud;;13002;Marseille",
    ];
    let run = shop.send(&import, false, file(ACCOUNTS, &moved)).await;
    assert_eq!(counts(&run), [1, 1, 0, 0], "{run}");
    let after = account(claire, "Lumen").await;
    assert_eq!(after["addresses"].as_array().unwrap().len(), 1);
    assert_eq!(after["addresses"][0]["line1"], "14 rue des Lilas");
    assert_eq!(after["addresses"][0]["line2"], Value::Null);
    let again = shop.send(&import, true, file(ACCOUNTS, &moved)).await;
    assert_eq!(counts(&again), [0, 0, 2, 0]);
    let undone = shop.undo(&run).await;
    let numbers = ["archived", "restored", "kept"].map(|key| undone[key].as_i64().unwrap());
    assert_eq!(numbers, [1, 1, 0], "{undone}");
    let back = account(claire, "Lumen").await;
    assert_eq!(back["addresses"], before["addresses"]);
    assert_eq!(all(claire, "/accounts").await.len(), 1);

    // Another type is another address. Here it takes the first place, until it is undone.
    settings["name"] = json!("Livraisons");
    settings["fixed"]["addresses.kind"] = json!("shipping");
    let columns = settings["columns"].as_array_mut().unwrap();
    columns.push(column("Principale", "addresses.is_primary", json!({})));
    let import = claire.ok("POST", IMPORTS, settings).await;
    let titles = format!("{ACCOUNTS};Principale");
    let second = ["Lumen;France;732829320;8 rue du Port;;69002;Lyon;oui"];
    let run = shop.send(&import, false, file(&titles, &second)).await;
    assert_eq!(counts(&run), [0, 1, 0, 0], "{run}");
    let both = account(claire, "Lumen").await;
    let mut shown = told(&both["addresses"], &["kind", "is_primary"]);
    shown.sort();
    assert_eq!(shown, [["billing", "false"], ["shipping", "true"]]);
    let undone = shop.undo(&run).await;
    assert_eq!(undone["restored"], 1, "{undone}");
    let back = account(claire, "Lumen").await;
    assert_eq!(back["addresses"], before["addresses"]);

    // An address that someone changed since is not touched.
    let run = shop.send(&import, false, file(&titles, &second)).await;
    let now = account(claire, "Lumen").await;
    let addresses = now["addresses"].as_array().unwrap();
    let added = addresses.iter().find(|one| one["kind"] == "shipping");
    let path = format!("/accounts/{}/addresses/{}", id(&now), id(added.unwrap()));
    let input = json!({ "kind": "shipping", "line1": "9 rue du Port", "city": "Lyon",
                        "country": "FR", "is_primary": true });
    claire.ok("PUT", &path, input).await;
    let undone = shop.undo(&run).await;
    assert_eq!(
        (&undone["restored"], &undone["kept"]),
        (&json!(0), &json!(1))
    );
    let now = account(claire, "Lumen").await;
    assert_eq!(now["addresses"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = false)]
async fn contacts_enter_with_their_emails_phones_and_account(pool: PgPool) {
    let shop = shop(&pool).await;
    let claire = &shop.claire;
    for name in ["Lumen", "Orme", "Double", "Double"] {
        let account = json!({ "name": name, "status": "customer" });
        claire.ok("POST", "/accounts", account).await;
    }
    let import = claire.ok("POST", IMPORTS, people()).await;
    let first = [
        "Ada;Byron;Ada@Example.com;;06 12 34 56 78;Lumen;Directrice",
        "Paul;Petit;paul@example.com;paul@home.test;;;",
        // Found by nothing, or by too much.
        "Zoé;Martin;;;;Inconnu;",
        "Léa;Roux;;;;Double;",
        "Max;Noir;pas un e-mail;;;;",
        "Eva;Blanc;;;;;Acheteuse",
    ];
    let run = shop.send(&import, false, file(CONTACTS, &first)).await;
    let refused = shop.refused(&run).await;
    assert_eq!(counts(&run), [2, 0, 0, 4], "{refused:?}");
    assert_eq!(refused[2].0, 6);
    assert!(refused[0].1[0].starts_with("Société : "), "{refused:?}");
    assert!(refused[1].1[0].starts_with("Société : "), "{refused:?}");
    assert_eq!(
        refused[2].1[0],
        "Email : ce n'est pas une adresse e-mail valide"
    );
    assert_eq!(refused[3], row(7, &["Société : à remplir"]));
    let ada = contact(claire, "Byron").await;
    let reach = ["kind", "value"];
    assert_eq!(told(&ada["emails"], &reach), [["work", "ada@example.com"]]);
    assert_eq!(told(&ada["phones"], &reach), [["mobile", "06 12 34 56 78"]]);
    assert_eq!(
        told(&ada["accounts"], &["name", "job_title"]),
        [["Lumen", "Directrice"]]
    );
    let paul = contact(claire, "Petit").await;
    assert_eq!(paul["emails"].as_array().unwrap().len(), 2);

    // A new e-mail goes beside the old one, and another account beside the first one.
    let second = [
        "Ada;Byron;a.byron@lumen.test;;;Orme;Conseil",
        "Paul;Petit;PAUL@example.com;paul@home.test;;;",
    ];
    let tried = shop.send(&import, true, file(CONTACTS, &second)).await;
    assert_eq!(counts(&tried), [0, 1, 1, 0], "{tried}");
    assert_eq!(tried["people"], true);
    let shown = opened(claire, &tried, 2).await;
    assert_eq!(shown["name"], "Ada Byron");
    let emails = of(&shown, "emails.work");
    assert_eq!(
        (&emails["before"], &emails["after"]),
        (
            &json!("ada@example.com"),
            &json!("ada@example.com, a.byron@lumen.test")
        )
    );
    assert_eq!(of(&shown, "phones.mobile")["changed"], false);
    let company = of(&shown, "accounts.account_id");
    assert_eq!(
        (&company["before"], &company["after"]["name"]),
        (&Value::Null, &json!("Orme"))
    );
    let run = shop.send(&import, false, file(CONTACTS, &second)).await;
    assert_eq!(counts(&run), [0, 1, 1, 0]);
    let now = contact(claire, "Byron").await;
    assert_eq!(now["emails"].as_array().unwrap().len(), 2);
    assert_eq!(now["accounts"].as_array().unwrap().len(), 2);

    // Taken back: only what the import added.
    let undone = shop.undo(&run).await;
    assert_eq!(undone["restored"], 1, "{undone}");
    let back = contact(claire, "Byron").await;
    for part in ["emails", "phones", "accounts"] {
        assert_eq!(back[part], ada[part]);
    }

    // The same account: what they do there changes, and comes back.
    let third = ["Ada;Byron;;;;Lumen;Présidente"];
    let run = shop.send(&import, false, file(CONTACTS, &third)).await;
    assert_eq!(counts(&run), [0, 1, 0, 0]);
    let now = contact(claire, "Byron").await;
    assert_eq!(
        told(&now["accounts"], &["name", "job_title"]),
        [["Lumen", "Présidente"]]
    );
    shop.undo(&run).await;
    let back = contact(claire, "Byron").await;
    assert_eq!(back["accounts"], ada["accounts"]);
}

#[sqlx::test(migrations = false)]
async fn someone_is_recognised_by_an_email_but_never_once_anonymised(pool: PgPool) {
    let shop = shop(&pool).await;
    let claire = &shop.claire;
    crate::batches::open(claire).await;
    let rule = json!({ "key": "email", "labels": { "fr": "Même e-mail" }, "fields": ["value"],
                       "loose": true });
    let path = "/schemas/tables/contacts.emails/duplicate_rules";
    claire.ok("POST", path, rule).await;
    ended_batch(claire).await;
    let objects = get(claire, "/imports/objects").await;
    let mut objects = objects.as_array().unwrap().iter();
    let object = objects.find(|one| one["name"] == "contact").unwrap();
    assert_eq!(object["people"], true);
    let rules = object["rules"].as_array().unwrap();
    let on_emails = rules
        .iter()
        .filter(|one| one["labels"]["fr"] == "Même e-mail");
    assert!(
        on_emails
            .clone()
            .any(|one| one["fields"] == json!(["emails.work"])),
        "{rules:?}"
    );

    let import = claire.ok("POST", IMPORTS, people()).await;
    let ada = ["Ada;Byron;ada@example.com;;06 12 34 56 78;;"];
    let run = shop.send(&import, false, file(CONTACTS, &ada)).await;
    assert_eq!(counts(&run), [1, 0, 0, 0], "{run}");
    // Married since: her e-mail says who she is.
    let renamed = ["Ada;King;ada@example.com;;;;"];
    let run = shop.send(&import, false, file(CONTACTS, &renamed)).await;
    assert_eq!(counts(&run), [0, 1, 0, 0], "{run}");
    let king = contact(claire, "King").await;
    assert_eq!(king["emails"].as_array().unwrap().len(), 1);
    let twice = [
        "Ada;King;ada@example.com;;;;",
        "Zoé;Martin;ADA@example.com;;;;",
    ];
    let tried = shop.send(&import, true, file(CONTACTS, &twice)).await;
    assert_eq!(counts(&tried), [0, 0, 1, 1]);

    // Nothing is left of her: neither in the rows, nor to recognise her.
    let path = format!("/contacts/{}/anonymise", id(&king));
    claire.ok("POST", &path, json!({})).await;
    let pool = inside(&pool, "Recette").await;
    let kept: Vec<String> =
        sqlx::query_scalar("SELECT concat_ws(' ', cells, before, after, parts) FROM imports.rows")
            .fetch_all(&pool)
            .await
            .unwrap();
    for text in kept {
        for word in ["King", "Byron", "example.com", "06 12"] {
            assert!(!text.contains(word), "{word} in {text}");
        }
    }
    let run = shop.send(&import, false, file(CONTACTS, &ada)).await;
    assert_eq!(counts(&run), [1, 0, 0, 0], "{run}");
    assert_ne!(contact(claire, "Byron").await["id"], king["id"]);
}

#[sqlx::test(migrations = false)]
async fn what_the_import_says_for_all_has_to_be_there(pool: PgPool) {
    let shop = shop(&pool).await;
    let claire = &shop.claire;
    let members = get(claire, "/users").await;
    let mut members = members.as_array().unwrap().iter();
    let me = members.find(|one| one["name"] == "Claire").unwrap()["id"].clone();
    let refused = async |settings: Value| why(&claire.send("POST", IMPORTS, settings).await);
    let mut settings = customers("Clients", "customer");
    settings["fixed"]["addresses.kind"] = json!("nowhere");
    assert_eq!(
        refused(settings.clone()).await,
        refusal(409, "fixed", "fixed_gone")
    );
    settings["fixed"]["addresses.kind"] = json!("billing");
    // Only who is in charge and the values of a list are the same for all.
    settings["fixed"]["vat_number"] = json!("FR40303265045");
    assert_eq!(
        refused(settings.clone()).await,
        refusal(409, "fixed", "fixed_gone")
    );
    settings["fixed"] = json!({});
    // An address has a type.
    assert_eq!(
        refused(settings.clone()).await,
        refusal(409, "columns", "required_without_column")
    );
    settings["fixed"] = json!({ "addresses.kind": "billing", "assigned_user_id": me });
    let import = claire.ok("POST", IMPORTS, settings).await;
    let rows = ["Lumen;France;;1 rue A;;75001;Paris"];
    let run = shop.send(&import, false, file(ACCOUNTS, &rows)).await;
    assert_eq!(counts(&run), [1, 0, 0, 0], "{run}");
    assert_eq!(off(&run, "undo"), &Value::Null);
    assert_eq!(account(claire, "Lumen").await["assigned_user_id"], me);

    // A job without an account says nothing.
    let mut settings = people();
    settings["columns"].as_array_mut().unwrap().remove(5);
    assert_eq!(
        refused(settings).await,
        refusal(409, "columns", "required_without_column")
    );
}
