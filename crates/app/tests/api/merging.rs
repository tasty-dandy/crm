//! Two records of any object become one.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::actions::parameters;
use crate::backups::join_as;
use crate::common::{Client, app, db};
use crate::guards::percent;
use crate::imports::IMPORTS;
use crate::imports_accounts as imports;
use crate::modules::{MODULES, change, refusal, why};
use crate::objects::{close, field, id, ready, schema_of};
use crate::relations;
use crate::removal::{ended_batch, get};
use crate::transactions::{CREATED, ORDER, ORDERS, Sales, step};
use crate::users::tenant;
use crate::views::program;
use crate::workflows;

fn of(object: &str, one: &str) -> String {
    format!("/views/{object}/records/{one}")
}

/// What would happen, from the page of a record.
async fn asked(client: &Client, object: &str, one: &str, given: &Value) -> (u16, Value) {
    let path = format!(
        "{}/merge?given={}",
        of(object, one),
        percent(&given.to_string())
    );
    let (status, body) = client.get(&path).await;
    (status.as_u16(), body)
}

async fn preview(client: &Client, object: &str, one: &str, given: &Value) -> Value {
    let (status, body) = asked(client, object, one, given).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// Merges them as someone does who read what would happen first.
pub async fn merge(
    client: &Client,
    object: &str,
    one: &str,
    given: &Value,
) -> (axum::http::StatusCode, Value) {
    let shown = preview(client, object, one, given).await;
    let body = json!({ "given": given, "version": shown["version"] });
    client
        .send("POST", &format!("{}/merge", of(object, one)), body)
        .await
}

/// What differs: the label, what each one has, and the side that is proposed.
fn differing(shown: &Value) -> Vec<String> {
    let fields = shown["fields"].as_array().unwrap().iter();
    let text = |items: &Value| {
        let items = items.as_array().unwrap().iter();
        let items = items.map(|item| match &item["value"] {
            Value::String(text) => text.clone(),
            value => value.to_string(),
        });
        items.collect::<Vec<_>>().join("+")
    };
    fields
        .map(|one| {
            let side = one["side"].as_str().unwrap_or("both");
            format!(
                "{}: {} | {} > {side}",
                one["labels"]["fr"].as_str().unwrap(),
                text(&one["kept"]),
                text(&one["other"])
            )
        })
        .collect()
}

/// What moves: how many, how many are the same, the total and how many stop.
fn moving(shown: &Value) -> Vec<String> {
    let moved = shown["moved"].as_array().unwrap().iter();
    moved
        .map(|one| {
            format!(
                "{} {}/{}/{}/{}",
                one["labels"]["fr"].as_str().unwrap(),
                one["moved"],
                one["same"],
                one["total"],
                one["stopped"]
            )
        })
        .collect()
}

fn wrongs(shown: &Value) -> Vec<String> {
    let wrong = shown["wrong"].as_array().unwrap().iter();
    wrong
        .map(|one| {
            let field = one["labels"]["fr"].as_str().unwrap_or("-");
            format!("{field}: {}", one["error"]["reason"].as_str().unwrap())
        })
        .collect()
}

fn address(city: &str, line: &str, primary: bool) -> Value {
    json!({ "kind": "billing", "line1": line, "postal_code": "69001", "city": city,
            "country": "FR", "is_primary": primary })
}

async fn account(client: &Client, more: Value) -> String {
    let mut account = json!({ "status": "customer" });
    for (key, value) in more.as_object().unwrap() {
        account[key] = value.clone();
    }
    id(&client.ok("POST", "/accounts", account).await).to_owned()
}

async fn fields(client: &Client, target: &str, all: &[Value]) {
    let schema = client
        .ok("PUT", &format!("/schemas/tables/{target}"), Value::Null)
        .await;
    let path = format!("/schemas/{}/fields", id(&schema));
    for one in all {
        client.ok("POST", &path, one.clone()).await;
    }
}

/// « Brasserie du Quai » and « Le Quai », that have an address in common.
async fn two(ada: &Client) -> (String, String) {
    let quai = account(ada, json!({ "name": "Brasserie du Quai" })).await;
    let other = json!({ "name": "Le Quai", "website": "https://lequai.example",
                        "registration_number": "732829320" });
    let other = account(ada, other).await;
    for (one, city, line, primary) in [
        (&quai, "Lyon", "1 quai Perrache", true),
        (&other, "Lyon", "1 quai Perrache", false),
        (&other, "Paris", "2 rue de Rivoli", true),
    ] {
        let path = format!("/accounts/{one}/addresses");
        ada.ok("POST", &path, address(city, line, primary)).await;
    }
    (quai, other)
}

#[sqlx::test(migrations = false)]
async fn two_accounts_become_one(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let mut tags = field("tags", "Étiquettes", "text");
    tags["multiple"] = json!(true);
    fields(&ada, "accounts", &[field("size", "Taille", "number"), tags]).await;
    let (quai, other) = two(&ada).await;
    for (one, extended) in [
        (&quai, json!({ "size": 12, "tags": ["Bar", "Terrasse"] })),
        (&other, json!({ "size": 30, "tags": ["Terrasse", "Quai"] })),
    ] {
        let path = format!("/accounts/{one}");
        let now = get(&ada, &path).await;
        let mut account = json!({ "extended": extended });
        for key in ["name", "status", "website", "registration_number"] {
            account[key] = now[key].clone();
        }
        let body = json!({ "version": now["version"], "account": account });
        ada.ok("PUT", &path, body).await;
    }
    let riou = json!({ "contact": { "last_name": "Riou" },
                       "account": { "account_id": other, "job_title": "Directrice" } });
    let riou = ada.ok("POST", "/contacts", riou).await;
    let child = account(&ada, json!({ "name": "Annexe", "parent_id": other })).await;

    let given = json!({ "with": other });
    let shown = preview(&ada, "account", &quai, &given).await;
    assert_eq!(shown["merge"]["key"], "merge");
    assert_eq!(
        (&shown["kept"]["name"], &shown["other"]["name"]),
        (&json!("Brasserie du Quai"), &json!("Le Quai"))
    );
    assert_eq!(
        differing(&shown),
        [
            "Nom: Brasserie du Quai | Le Quai > kept",
            "Site web:  | https://lequai.example > other",
            "Numéro d'entreprise:  | 732829320 > other",
            "Taille: 12.0 | 30.0 > kept",
            "Étiquettes: Bar+Terrasse | Terrasse+Quai > both",
        ]
    );
    assert_eq!(wrongs(&shown), [""; 0]);
    assert_eq!(
        moving(&shown),
        [
            "Adresses 1/1/2/0",
            "Comptes rattachés 1/0/null/0",
            "Contacts 1/0/1/0",
        ]
    );
    // Nothing is done yet.
    assert_eq!(
        get(&ada, &format!("/accounts/{other}")).await["archived_at"],
        Value::Null
    );

    // Without « Bar », and with the size of the other one.
    let given = json!({ "with": other, "fields.extended.size": "other",
                        "fields.extended.tags": ["1", "2"] });
    let body = json!({ "given": given, "version": shown["version"] });
    let path = format!("{}/merge", of("account", &quai));
    let done = ada.ok("POST", &path, body.clone()).await;
    assert_eq!(done["id"], json!(quai));
    let now = get(&ada, &format!("/accounts/{quai}")).await;
    assert_eq!(now["name"], "Brasserie du Quai");
    assert_eq!(now["website"], "https://lequai.example");
    assert_eq!(now["registration_number"], "732829320");
    assert_eq!(
        now["extended"],
        json!({ "size": 30, "tags": ["Terrasse", "Quai"] })
    );
    let addresses = now["addresses"].as_array().unwrap();
    assert_eq!(addresses.len(), 2, "{now}");
    let primary = addresses.iter().filter(|one| one["is_primary"] == true);
    let primary: Vec<_> = primary.map(|one| &one["city"]).collect();
    assert_eq!(primary, ["Lyon"]);
    let contact = get(&ada, &format!("/contacts/{}", id(&riou))).await;
    assert_eq!(
        contact["accounts"][0]["account_id"],
        json!(quai),
        "{contact}"
    );
    let child = get(&ada, &format!("/accounts/{child}")).await;
    assert_eq!(child["parent_id"], json!(quai));

    // Twice in a row merges once.
    let again = ada.send("POST", &path, body).await;
    assert_eq!(why(&again), refusal(409, "-", "record_merged"));

    // The other one is only read, and tells where it went.
    let old = get(&ada, &format!("/accounts/{other}")).await;
    assert_ne!(old["archived_at"], Value::Null);
    let told = get(&ada, &format!("{}/merged", of("account", &other))).await;
    assert_eq!(
        (&told["id"], &told["merged_by"]),
        (&json!(quai), &json!("Ada"))
    );
    assert_eq!(
        get(&ada, &format!("{}/merged", of("account", &quai))).await,
        Value::Null
    );
    let account = json!({ "name": "Autre", "status": "customer" });
    let body = json!({ "version": old["version"], "account": account });
    let path = format!("/accounts/{other}");
    for (method, path, body) in [
        ("PUT", path.clone(), body),
        ("POST", format!("{path}/restore"), Value::Null),
        (
            "POST",
            format!("{path}/addresses"),
            address("Nice", "3 rue A", false),
        ),
    ] {
        let answer = ada.send(method, &path, body).await;
        assert_eq!(why(&answer).2, "record_merged", "{path}");
    }
    let given = json!({ "with": quai });
    let (status, body) = asked(&ada, "account", &other, &given).await;
    assert_eq!(
        (status, &body["error"]["reason"]),
        (409, &json!("record_merged"))
    );
    for one in [&quai, &other] {
        let history = get(&ada, &format!("/accounts/{one}/history")).await;
        let mut events = history.as_array().unwrap().iter();
        assert!(
            events.any(|event| event["kind"] == "account.merged"),
            "{history}"
        );
    }

    // A program that has its key gets the one that was kept, and is told.
    let agent = program(&ada, &["accounts.write"]).await;
    let found = get(&agent, &format!("/v1/views/accounts/records/{other}")).await;
    assert_eq!(
        (&found["key"], &found["merged_key"]),
        (&json!(quai), &json!(other))
    );
    let found = get(&agent, &format!("/v1/views/accounts/records/{quai}")).await;
    assert_eq!(found["merged_key"], Value::Null);

    // And the one that was kept can be merged too: both lead to the last one.
    let last = account_named(&ada, "Le Grand Quai").await;
    let given = json!({ "with": last, "kept": last });
    let done = merge(&ada, "account", &quai, &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let told = get(&ada, &format!("{}/merged", of("account", &other))).await;
    assert_eq!(told["id"], json!(last));
}

async fn account_named(client: &Client, name: &str) -> String {
    account(client, json!({ "name": name })).await
}

#[sqlx::test(migrations = false)]
async fn what_cannot_be_merged_is_told_and_nothing_changes(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (quai, other) = two(&ada).await;
    let refused = async |client: &Client, one: &str, given: Value| {
        let (status, body) = asked(client, "account", one, &given).await;
        let reason = body["error"]["reason"].as_str().unwrap_or("-").to_owned();
        let path = format!("{}/merge", of("account", one));
        let body = json!({ "given": given, "version": "1.1" });
        let direct = client.send("POST", &path, body).await;
        assert_eq!(why(&direct).2, reason, "{}", direct.1);
        (status, reason)
    };
    let same = refused(&ada, &quai, json!({ "with": quai })).await;
    assert_eq!(same, (422, "merge_same_record".to_owned()));
    let riou = json!({ "contact": { "last_name": "Riou" } });
    let riou = ada.ok("POST", "/contacts", riou).await;
    let contact = refused(&ada, &quai, json!({ "with": riou["id"] })).await;
    assert_eq!(contact, (422, "unknown_record".to_owned()));
    let gone = account_named(&ada, "Parti").await;
    ada.ok("POST", &format!("/accounts/{gone}/archive"), Value::Null)
        .await;
    let archived = refused(&ada, &quai, json!({ "with": gone })).await;
    assert_eq!(archived, (409, "merge_archived".to_owned()));

    // One is the group of the other one.
    let child = account(&ada, json!({ "name": "Annexe", "parent_id": quai })).await;
    for (one, with) in [(&quai, &child), (&child, &quai)] {
        let given = json!({ "with": with });
        let shown = preview(&ada, "account", one, &given).await;
        assert_eq!(wrongs(&shown).len(), 1);
        assert!(wrongs(&shown)[0].ends_with("merged_with_its_group"));
        let done = merge(&ada, "account", one, &given).await;
        assert_eq!(why(&done).2, "merged_with_its_group");
    }

    // Someone changed one of the two meanwhile.
    let given = json!({ "with": other });
    let shown = preview(&ada, "account", &quai, &given).await;
    let path = format!("/accounts/{other}/addresses");
    ada.ok("POST", &path, address("Nice", "3 rue A", false))
        .await;
    let now = get(&ada, &format!("/accounts/{other}")).await;
    let account = json!({ "name": "Le Quai bis", "status": "customer" });
    let body = json!({ "version": now["version"], "account": account });
    ada.ok("PUT", &format!("/accounts/{other}"), body).await;
    let body = json!({ "given": given, "version": shown["version"] });
    let path = format!("{}/merge", of("account", &quai));
    let done = ada.send("POST", &path, body).await;
    assert_eq!(why(&done), refusal(409, "-", "record_changed"));

    // Who may change accounts does not merge them for all that.
    for (name, permissions, allowed) in [
        ("hugo", &["accounts.write"][..], false),
        (
            "lea",
            &["accounts.write", "accounts.archive", "accounts.merge"],
            true,
        ),
    ] {
        let role = json!({ "name": name, "permissions": permissions });
        let role = ada.ok("POST", "/roles", role).await;
        let person = join_as(&ada, name, &role["id"]).await;
        let actions = get(&person, &format!("{}/actions", of("account", &quai))).await;
        assert_eq!(actions.to_string().contains("\"merge\""), allowed);
        let (status, _) = asked(&person, "account", &quai, &given).await;
        assert_eq!(status, if allowed { 200 } else { 403 });
        if !allowed {
            let body = json!({ "given": given, "version": "1.1" });
            assert_eq!(person.status("POST", &path, body).await, 403);
        }
    }
    let now = get(&ada, &format!("/accounts/{other}")).await;
    assert_eq!(now["archived_at"], Value::Null);
}

/// A rule can look at both records, whichever is opened.
#[sqlx::test(migrations = false)]
async fn a_rule_keeps_two_records_apart(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    fields(&ada, "accounts", &[field("brand", "Enseigne", "text")]).await;
    let supplier = json!({ "type": "field", "field": "status", "is": "is", "value": "inactive" });
    let differ = json!({ "type": "field", "field": "name", "is": "is", "other": "extended.brand" });
    for (name, other, condition) in [
        ("Inactif", Value::Null, supplier),
        ("Nom commercial de l'autre", json!("account"), differ),
    ] {
        let guard = json!({ "labels": { "fr": name }, "object": "account", "other": other,
            "definition": { "matching": "all", "conditions": [condition] } });
        ada.ok("POST", "/guards", guard).await;
    }
    let guards = get(&ada, "/guards").await;
    for guard in guards.as_array().unwrap() {
        let rule = crate::refusals::rule(
            "account",
            guard["labels"]["fr"].as_str().unwrap(),
            "merge",
            guard["key"].as_str().unwrap(),
        );
        ada.ok("POST", "/refusals/rules", rule).await;
    }
    let (quai, other) = two(&ada).await;
    let asleep = account(&ada, json!({ "name": "Dort", "status": "inactive" })).await;
    let brand = json!({ "name": "Groupe", "extended": { "brand": "Le Quai" } });
    let brand = account(&ada, brand).await;
    for (one, with, count) in [
        (&quai, &other, 0),
        (&quai, &asleep, 1),
        (&asleep, &quai, 1),
        (&other, &brand, 1),
        (&brand, &other, 1),
    ] {
        let given = json!({ "with": with });
        let shown = preview(&ada, "account", one, &given).await;
        assert_eq!(wrongs(&shown).len(), count, "{}", shown["wrong"]);
        if count > 0 {
            let done = merge(&ada, "account", one, &given).await;
            assert_eq!(why(&done), refusal(409, "-", "refused_by_rules"));
        }
    }
}

/// Nobody loses what they do not see without knowing, and nothing tells what it is.
#[sqlx::test(migrations = false)]
async fn what_someone_does_not_see_is_never_lost(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, admin) = ready(&db).await;
    let sales = change("Ventes", &["base"]);
    admin.ok("PUT", &format!("{MODULES}/sales"), sales).await;
    let terms = json!({ "object": "accounts", "key": "terms", "labels": { "fr": "Conditions" },
                        "kind": "specialization", "guard": null, "own_rights": true });
    let path = format!("{MODULES}/sales/linked_tables");
    admin.ok("POST", &path, terms).await;
    let schema = schema_of(&admin, "m_sales.base__accounts__terms").await;
    admin
        .ok("POST", &schema, field("payment", "Paiement", "text"))
        .await;
    let role = json!({ "name": "Ventes",
        "permissions": ["accounts.write", "accounts.archive", "accounts.merge"] });
    let role = admin.ok("POST", "/roles", role).await;
    let hugo = join_as(&admin, "hugo", &role["id"]).await;
    close(&admin).await;
    let with = async |name: &str, payment: Value| {
        let terms = json!({ "name": name, "specializations": { "terms": { "payment": payment } } });
        account(&admin, terms).await
    };
    let quai = with("Quai", json!("30 jours")).await;
    let same = with("Le Quai", json!("30 jours")).await;
    let none = with("Au Quai", Value::Null).await;
    let lost = with("Du Quai", json!("60 jours")).await;

    let (status, body) = asked(&hugo, "account", &quai, &json!({ "with": lost })).await;
    assert_eq!(
        (status, &body["error"]["reason"]),
        (409, &json!("merge_unseen"))
    );
    let text = body.to_string();
    assert!(!text.contains("terms") && !text.contains("jours"), "{text}");
    // The one that has nothing there would lose what the other one has.
    let given = json!({ "with": none, "kept": none });
    let (status, _) = asked(&hugo, "account", &quai, &given).await;
    assert_eq!(status, 409);
    for with in [&same, &none] {
        let given = json!({ "with": with });
        let shown = preview(&hugo, "account", &quai, &given).await;
        assert!(!shown.to_string().contains("terms"), "{shown}");
        let done = merge(&hugo, "account", &quai, &given).await;
        assert_eq!(why(&done).0, 200, "{}", done.1);
    }
    let given = json!({ "with": lost, "fields.specializations.terms.payment": "other" });
    let shown = preview(&admin, "account", &quai, &given).await;
    assert_eq!(
        differing(&shown),
        [
            "Nom: Quai | Du Quai > kept",
            "Conditions – Paiement: 30 jours | 60 jours > other"
        ]
    );
    let done = merge(&admin, "account", &quai, &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let now = get(&admin, &format!("/accounts/{quai}")).await;
    assert_eq!(now["specializations"][0]["extended"]["payment"], "60 jours");
}

/// The whole value goes from one to the other without being told.
#[sqlx::test(migrations = false)]
async fn a_masked_value_is_chosen_without_being_told(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let mut iban = field("iban", "IBAN", "text");
    iban["masked"] = json!(true);
    iban["seen_by"] = json!([]);
    fields(&ada, "accounts", &[iban]).await;
    let of = |iban: &str| json!({ "name": "Quai", "extended": { "iban": iban } });
    // Both end the same way.
    let quai = account(&ada, of("FR7630006000011234567890189")).await;
    let other = account(&ada, of("FR9920041010050500013M00189")).await;
    let given = json!({ "with": other, "fields.extended.iban": "other" });
    let shown = preview(&ada, "account", &quai, &given).await;
    let text = shown.to_string();
    assert!(!text.contains("30006") && !text.contains("20041"), "{text}");
    assert_eq!(shown["fields"][0]["side"], "other", "{shown}");
    assert_ne!(shown["fields"][0]["kept"], shown["fields"][0]["other"]);
    let done = merge(&ada, "account", &quai, &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let database = crate::common::inside(&pool, "Tenant").await;
    let rows: Vec<String> =
        sqlx::query_scalar("SELECT to_jsonb(a)::text FROM accounts.accounts a WHERE id = $1::uuid")
            .bind(&quai)
            .fetch_all(&database)
            .await
            .unwrap();
    assert!(rows[0].contains("FR9920041010050500013M00189"), "{rows:?}");
}

#[sqlx::test(migrations = false)]
async fn two_contacts_become_one_person(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (quai, other) = two(&ada).await;
    let mut people = Vec::new();
    for (first, email, accounts) in [
        ("Léa", "lea@example.com", vec![&quai]),
        ("Léa-Marie", "lea.riou@example.com", vec![&quai, &other]),
    ] {
        let emails = json!([{ "kind": "work", "value": email },
                            { "kind": "personal", "value": "perso@example.com" }]);
        let input = json!({ "contact": { "last_name": "Riou", "first_name": first },
                            "emails": emails });
        let made = ada.ok("POST", "/contacts", input).await;
        let path = format!("/contacts/{}/accounts", id(&made));
        for account in accounts {
            let link = json!({ "account_id": account, "job_title": "Directrice" });
            ada.ok("POST", &path, link).await;
        }
        people.push(id(&made).to_owned());
    }
    let given = json!({ "with": people[1] });
    let shown = preview(&ada, "contact", &people[0], &given).await;
    assert_eq!(differing(&shown), ["Prénom: Léa | Léa-Marie > kept"]);
    assert_eq!(
        moving(&shown),
        ["E-mails 1/1/3/0", "Liens avec un compte 1/1/2/0"],
        "{}",
        shown["moved"]
    );
    let done = merge(&ada, "contact", &people[0], &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let now = get(&ada, &format!("/contacts/{}", people[0])).await;
    let emails = now["emails"].as_array().unwrap();
    assert_eq!(emails.len(), 3, "{now}");
    assert_eq!(emails[0]["value"], "lea@example.com");
    assert_eq!(now["accounts"].as_array().unwrap().len(), 2);

    // Merging the accounts leaves one link of the person with the one that stays.
    let given = json!({ "with": other });
    let done = merge(&ada, "account", &quai, &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let now = get(&ada, &format!("/contacts/{}", people[0])).await;
    assert_eq!(now["accounts"].as_array().unwrap().len(), 1, "{now}");

    // Once the person is anonymised, nothing of them is left in the one that was merged.
    let path = format!("/contacts/{}/anonymise", people[0]);
    let (status, body) = ada
        .send("POST", &path, json!({ "version": now["version"] }))
        .await;
    assert!(status.is_success(), "{status} {body}");
    let old = get(&ada, &format!("/contacts/{}", people[1])).await;
    assert!(!old.to_string().contains("Riou"), "{old}");
}

/// An order, of an object of the company, found by the number that another program knows.
#[sqlx::test(migrations = false)]
async fn a_message_about_the_old_one_goes_to_the_one_that_stays(pool: PgPool) {
    const SCRIPT: &str = r#"{ "name": "Commande", "number": $.event.numero,
      "note": $.event.note }"#;
    let steps = |action: &str| json!([step(ORDER, action, &["number"], SCRIPT)]);
    let sales = Sales::ready(&pool).await;
    let recette = &sales.recette;
    let mut last = field("last_order", "Dernière commande", "link");
    last["target"] = json!(ORDER);
    let schema = schema_of(recette, ORDER).await;
    recette.ok("POST", &schema, last).await;
    sales.saved(&steps("upsert")).await;
    ended_batch(recette).await;
    let message =
        |number: &str, note: &str| json!({ "_type": CREATED, "numero": number, "note": note });
    sales.done(&message("A-1", "un")).await;
    sales.done(&message("B-1", "deux")).await;
    let of = async |number: &str| {
        let all = get(recette, ORDERS).await;
        let mut all = all["items"].as_array().unwrap().clone().into_iter();
        let found = all.find(|one| one["extended"]["number"] == number);
        found.map(|one| id(&one).to_owned())
    };
    let (kept, other) = (of("A-1").await.unwrap(), of("B-1").await.unwrap());
    let leads = json!({ "name": "Suite", "extended": { "last_order": other } });
    let leads = recette.ok("POST", ORDERS, leads).await;
    let done = merge(recette, "m_sales:order", &kept, &json!({ "with": other })).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let leads = get(recette, &format!("{ORDERS}/{}", id(&leads))).await;
    assert_eq!(leads["extended"]["last_order"], json!(kept));

    sales.done(&message("B-1", "trois")).await;
    let now = get(recette, &format!("{ORDERS}/{kept}")).await;
    assert_eq!(
        (&now["extended"]["note"], &now["extended"]["number"]),
        (&json!("trois"), &json!("A-1"))
    );
    assert_eq!(get(recette, ORDERS).await["total"], 2);
}

/// Both follow the same workflow, and both have the only relation that they can have.
#[sqlx::test(migrations = false)]
async fn what_only_one_can_have_is_asked(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, ..) = relations::in_production(&db).await;
    let claire = &norelia.client;
    let mut pair = Vec::new();
    for name in ["Quai", "Le Quai", "Durand", "Martin", "Petit"] {
        pair.push(account_named(claire, name).await);
    }
    let brought = relations::kind(
        "Brought by",
        "Brought",
        ["account", "account"],
        ["many", "one"],
    );
    let brought = claire.ok("POST", relations::TYPES, brought).await;
    let near = relations::kind("Near", "Near", ["account", "account"], ["many", "many"]);
    let near = claire.ok("POST", relations::TYPES, near).await;
    for (kind, one, with) in [
        (&brought, 0, 2),
        (&brought, 1, 3),
        (&near, 0, 4),
        (&near, 1, 4),
        (&near, 0, 1),
    ] {
        let body = relations::relation(kind, "forward", &pair[with]);
        let path = relations::of("account", &pair[one]);
        claire.ok("POST", &path, body).await;
    }
    let given = json!({ "with": pair[1] });
    let shown = preview(claire, "account", &pair[0], &given).await;
    let question = &shown["questions"][0];
    assert_eq!(shown["questions"].as_array().unwrap().len(), 1, "{shown}");
    assert_eq!(
        (
            &question["labels"]["fr"],
            &question["kept"]["fr"],
            &question["other"]["fr"]
        ),
        (&json!("Brought by"), &json!("Durand"), &json!("Martin"))
    );
    // Nobody chose: nothing is done.
    let done = merge(claire, "account", &pair[0], &given).await;
    let key = format!("answers.{}", question["key"].as_str().unwrap());
    assert_eq!(why(&done), refusal(409, &key, "merge_choice"));
    let old = get(claire, &format!("/accounts/{}", pair[1])).await;
    assert_eq!(old["archived_at"], Value::Null);
    let given = json!({ "with": pair[1], key: "other" });
    let done = merge(claire, "account", &pair[0], &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let mut told: Vec<_> = relations::told(claire, &relations::of("account", &pair[0])).await;
    told.sort();
    let told: Vec<_> = told
        .iter()
        .map(|(kind, name, _)| (&kind[..], &name[..]))
        .collect();
    assert_eq!(told, [("Brought by", "Martin"), ("Near", "Petit")]);
}

#[sqlx::test(migrations = false)]
async fn a_workflow_goes_on_with_the_one_that_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = workflows::ready(&db).await;
    recette
        .ok("POST", workflows::SALES, workflows::installation())
        .await;
    close(&recette).await;
    let alone = workflows::account(&recette, "Seul", "prospect", 5).await;
    let one = workflows::account(&recette, "Un", "customer", 5).await;
    let two = workflows::account(&recette, "Deux", "customer", 7).await;
    workflows::settle(&db).await;
    let shown = workflows::followed(&recette, "account", &two).await;
    workflows::press(&recette, &shown["workflows"][0], 0).await;

    // Only one of the two follows it: it goes on at the same step.
    let given = json!({ "with": one });
    let shown = preview(&recette, "account", &alone, &given).await;
    assert_eq!(moving(&shown), ["Workflows en cours 1/0/null/0"]);
    let done = merge(&recette, "account", &alone, &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let step = |all: Vec<(String, String, i64)>| -> Vec<String> {
        all.into_iter().map(|(_, step, _)| step).collect()
    };
    let now = workflows::steps(&recette, &alone).await;
    assert_eq!(step(now), ["ready"]);

    // Both do.
    let given = json!({ "with": two });
    let shown = preview(&recette, "account", &alone, &given).await;
    let question = &shown["questions"][0];
    assert_eq!(
        (&question["kept"]["fr"], &question["other"]["fr"]),
        (&json!("Étape « À préparer »"), &json!("Étape « En cours »"))
    );
    let key = format!("answers.{}", question["key"].as_str().unwrap());
    let given = json!({ "with": two, key: "other" });
    let shown = preview(&recette, "account", &alone, &given).await;
    assert_eq!(moving(&shown), ["Workflows en cours 1/0/null/1"]);
    let done = merge(&recette, "account", &alone, &given).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let now = workflows::steps(&recette, &alone).await;
    assert_eq!(step(now), ["running"]);
    let history = get(&recette, &format!("/accounts/{alone}/history")).await;
    assert!(
        history.to_string().contains("workflow_instance.stopped"),
        "{history}"
    );
}

/// The number of the one that was merged leads to the one that stays, that keeps its own.
#[sqlx::test(migrations = false)]
async fn a_file_about_the_old_one_changes_the_one_that_stays(pool: PgPool) {
    let shop = imports::shop(&pool).await;
    let claire = &shop.claire;
    let input = imports::customers("Clients", "customer");
    let import = claire.ok("POST", IMPORTS, input).await;
    let rows = [
        "Lumen;France;732 829 320;12 rue des Lilas;;69003;Lyon",
        "Orme;France;552 100 554;3 quai Sud;;13002;Marseille",
    ];
    shop.send(&import, false, imports::file(imports::ACCOUNTS, &rows))
        .await;
    let all = get(claire, "/accounts").await;
    let of = |name: &str| {
        let mut all = all["items"].as_array().unwrap().iter();
        id(all.find(|one| one["name"] == name).unwrap()).to_owned()
    };
    let (lumen, orme) = (of("Lumen"), of("Orme"));
    let done = merge(claire, "account", &lumen, &json!({ "with": orme })).await;
    assert_eq!(why(&done).0, 200, "{}", done.1);
    let rows = ["Orme SA;France;552 100 554;;;;"];
    shop.send(&import, false, imports::file(imports::ACCOUNTS, &rows))
        .await;
    let all = get(claire, "/accounts").await;
    assert_eq!(all["total"], 1, "{all}");
    let now = get(claire, &format!("/accounts/{lumen}")).await;
    assert_eq!(
        (&now["name"], &now["registration_number"]),
        (&json!("Orme SA"), &json!("732829320"))
    );
    // Someone else can have its number from then on: it is then the right one.
    let new = json!({ "name": "Orme neuve", "registration_number": "552100554",
                      "extended": { "relation": "customer" } });
    let new = account(claire, new).await;
    let rows = ["Orme neuve et fils;France;552 100 554;;;;"];
    shop.send(&import, false, imports::file(imports::ACCOUNTS, &rows))
        .await;
    let now = get(claire, &format!("/accounts/{new}")).await;
    assert_eq!(now["name"], "Orme neuve et fils");
}

/// A program describes it first, as any other action, and gives a side for each field.
#[sqlx::test(migrations = false)]
async fn a_program_merges_as_a_person_does(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let (quai, other) = two(&ada).await;
    let agent = program(
        &ada,
        &["accounts.write", "accounts.archive", "accounts.merge"],
    )
    .await;
    let path = format!("/v1/views/accounts/records/{quai}/actions/merge");
    let first = get(&agent, &path).await;
    assert_eq!(parameters(&first), json!({ "with*": null }), "{first}");
    let path_with = format!(
        "{path}?given={}",
        percent(&json!({ "with": other }).to_string())
    );
    let described = get(&agent, &path_with).await;
    assert_eq!(
        parameters(&described),
        json!({
            "with*": other,
            "kept*": quai,
            "fields.name*": "kept",
            "fields.website*": "other",
            "fields.registration_number*": "other",
        }),
        "{described}"
    );
    let values = json!({ "with": other, "kept": quai, "fields.name": "other" });
    let body = json!({ "values": values, "request": described["request"] });
    let (status, body) = agent.send("POST", &path, body).await;
    assert_eq!(status, 200, "{body}");
    let now = get(&ada, &format!("/accounts/{quai}")).await;
    assert_eq!(
        (&now["name"], &now["website"]),
        (&json!("Le Quai"), &json!("https://lequai.example"))
    );
}

/// What was merged is nothing by itself any more: nobody is asked about it again.
#[sqlx::test(migrations = false)]
async fn the_one_that_was_merged_looks_like_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "One", "ada@example.com").await;
    let quai = account_named(&ada, "Brasserie du Quai").await;
    let quais = account_named(&ada, "Brasserie des Quais").await;
    let rule = json!({ "key": "near", "labels": { "fr": "Proches" }, "fields": ["name"],
                       "loose": true, "alike": { "name": { "level": "normal", "ignored": null } } });
    ada.ok("POST", "/schemas/tables/accounts/duplicate_rules", rule)
        .await;
    let renamed = |shown: &Value| {
        json!({ "version": shown["version"],
                "account": { "name": "Brasserie du Quais", "status": "prospect" } })
    };
    let path = format!("/accounts/{quai}?ask=true");
    let shown = ada
        .ok("GET", &format!("/accounts/{quai}"), Value::Null)
        .await;
    let (status, body) = ada.send("PUT", &path, renamed(&shown)).await;
    assert_eq!(status.as_u16(), 409, "{body}");
    assert_eq!(body["error"]["reason"], "similar_records", "{body}");

    let (status, body) = merge(&ada, "account", &quai, &json!({ "with": quais })).await;
    assert_eq!(status.as_u16(), 200, "{body}");
    let shown = ada
        .ok("GET", &format!("/accounts/{quai}"), Value::Null)
        .await;
    ada.ok("PUT", &path, renamed(&shown)).await;
}

/// The result is checked as any other change of the record that stays.
#[sqlx::test(migrations = false)]
async fn what_stays_follows_the_rules_of_its_object(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "One", "ada@example.com").await;
    let rule = json!({ "key": "number", "labels": { "fr": "Numéro" }, "loose": false,
                       "fields": ["registration_number"] });
    ada.ok("POST", "/schemas/tables/accounts/duplicate_rules", rule)
        .await;
    let (quai, other) = two(&ada).await;
    let mut origin = field("origin", "Origine", "text");
    origin["required"] = json!(true);
    origin["confirmed"] = json!(true);
    fields(&ada, "accounts", &[origin]).await;

    // Neither of them has the field that is required since then.
    let given = json!({ "with": other });
    let shown = preview(&ada, "account", &quai, &given).await;
    assert_eq!(wrongs(&shown).len(), 1, "{}", shown["wrong"]);
    assert_ne!(merge(&ada, "account", &quai, &given).await.0.as_u16(), 200);
    let old = get(&ada, &format!("/accounts/{other}")).await;
    assert_eq!(old["archived_at"], Value::Null);

    let account = json!({ "name": "Brasserie du Quai", "status": "prospect",
                          "extended": { "origin": "Salon" } });
    let path = format!("/accounts/{quai}");
    let now = get(&ada, &path).await;
    let body = json!({ "version": now["version"], "account": account });
    ada.ok("PUT", &path, body).await;
    let history = get(&ada, &format!("{path}/history")).await;
    let before = history[0]["occurred_at"].as_str().unwrap();

    // The number of the other one, that only one record can have.
    let done = merge(&ada, "account", &quai, &given).await;
    assert_eq!(done.0.as_u16(), 200, "{}", done.1);
    let now = get(&ada, &path).await;
    assert_eq!(now["registration_number"], "732829320");
    // What it was before is still there.
    let then = get(&ada, &format!("{path}?at={before}")).await;
    assert_eq!(then["registration_number"], Value::Null, "{then}");
}
