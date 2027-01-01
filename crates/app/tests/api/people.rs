//! Someone asks not to be recognised any more: their record stays, and nothing tells who
//! they were, wherever it was.

use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};

use crate::backups::{BACKUPS, go_back, join, put};
use crate::batches::{CLOSE, open};
use crate::business_events::{self, requested};
use crate::common::{Client, db, inside};
use crate::copies::reason;
use crate::incoming::{SECRET, Shop, event, give, service};
use crate::objects::id;
use crate::updates::{change, prepared};

async fn field(client: &Client, target: &str, field: Value) -> String {
    let path = format!("/schemas/tables/{target}");
    let schema = client.ok("PUT", &path, Value::Null).await;
    let path = format!("/schemas/{}/fields", id(&schema));
    let made = client.ok("POST", &path, field).await;
    format!("{path}/{}", id(&made))
}

fn text(key: &str, name: &str) -> Value {
    json!({ "key": key, "labels": { "fr": name }, "type": "text", "multiple": false })
}

/// The tables of a tenant where one of these words is still, whatever the column.
async fn still_said(own: &PgPool, words: &[&str]) -> Vec<String> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', schemaname, tablename) FROM pg_tables
         WHERE schemaname NOT IN ('pg_catalog', 'information_schema')
             AND format('%I.%I', schemaname, tablename) <> 'kernel.migrations' ORDER BY 1",
    )
    .fetch_all(own)
    .await
    .unwrap();
    let mut found = Vec::new();
    for table in tables {
        for word in words {
            let sql = format!(
                "SELECT count(*) FROM {table} t WHERE strpos(lower(to_jsonb(t)::text), $1) > 0"
            );
            let count: i64 = sqlx::query_scalar(AssertSqlSafe(sql))
                .bind(word.to_lowercase())
                .fetch_one(own)
                .await
                .unwrap();
            if count > 0 {
                found.push(format!("{table}: {word}"));
            }
        }
    }
    found
}

async fn anonymise(client: &Client, contact: &Value) -> u16 {
    let path = format!("/contacts/{}/anonymise", id(contact));
    client.status("POST", &path, Value::Null).await
}

/// The button of the page of a contact.
async fn anonymising(client: &Client, contact: &Value) -> Value {
    let path = format!("/views/contact/records/{}/actions", id(contact));
    let all = client.ok("GET", &path, Value::Null).await;
    let mut all = all.as_array().unwrap().iter();
    all.find(|one| one["key"] == "anonymise").unwrap().clone()
}

fn julie(account: &str) -> Value {
    json!({
        "contact": { "first_name": "Julie", "last_name": "Lambert",
                     "extended": { "birthday": "Le 3 mars", "size": "M",
                                   "nicknames": ["Juju", "Lili"] } },
        "emails": [{ "kind": "work", "value": "Julie.Lambert@example.com" }],
        "phones": [{ "kind": "mobile", "value": "06 12 34 56 78" }],
        "account": { "account_id": account, "job_title": "Directrice du port" },
    })
}

#[sqlx::test(migrations = false)]
async fn nothing_tells_who_it_was(pool: PgPool) {
    let place = business_events::ready(&pool).await;
    let client = &place.recette;
    let sent = requested(client).await;
    field(client, "contacts", text("birthday", "Anniversaire")).await;
    let mut size = text("size", "Taille");
    size["personal"] = json!(false);
    let size = field(client, "contacts", size).await;
    let mut nicknames = text("nicknames", "Surnoms");
    nicknames["multiple"] = json!(true);
    field(client, "contacts", nicknames).await;
    let shop = service(
        client,
        "Boutique",
        json!({ "personal": { "#/components/schemas/Client": ["nom"] } }),
    );
    let shop_service = shop.await;
    give(client, &shop_service, SECRET).await;
    client
        .ok("POST", CLOSE, json!({ "name": "Boutique" }))
        .await;
    let shop = Shop::of(client, &shop_service, SECRET).await;

    let account = client.create("Brasserie du Port", None).await;
    let contact = client.ok("POST", "/contacts", julie(&account)).await;
    let path = format!("/contacts/{}", id(&contact));
    let detail = client.ok("GET", &path, Value::Null).await;
    assert_eq!(detail["anonymised"], Value::Null);
    assert_eq!(anonymising(client, &contact).await["off"], Value::Null);
    // She had others before.
    let email = format!("{path}/emails/{}", id(&detail["emails"][0]));
    let other = json!({ "kind": "work", "value": "j.martin@example.com" });
    client.ok("PUT", &email, other).await;
    let other = json!({ "contact": { "last_name": "Morvan" },
        "emails": [{ "kind": "work", "value": "paul.morvan@example.com" }] });
    client.ok("POST", "/contacts", other).await;

    // Two events: from her record, and from that of the account with one of her e-mails.
    let values = json!({ "wished_date": "2027-02-01", "email": "someone@example.com" });
    let by_her = json!({ "event": sent["key"], "object": "contact", "record": id(&contact),
                         "values": values });
    let by_her = client.ok("POST", "/sender/send", by_her).await;
    let values = json!({ "wished_date": "2027-02-01", "email": "julie.lambert@example.com" });
    let by_account = json!({ "event": sent["key"], "object": "account", "record": account,
                             "values": values });
    let by_account = client.ok("POST", "/sender/send", by_account).await;

    // Two messages with her e-mail or her phone, one of them about someone else too, and
    // another one about neither.
    let order = |number: &str, email: &str, name: &str, more: &str| {
        format!(
            r#"{{ "_type": "commande.creee", "numero": "{number}",
                 "client": {{ "email": "{email}", "nom": "{name}" }}, {more}
                 "lignes": [{{ "quantite": 12 }}] }}"#
        )
    };
    let alone = order("C-1", "j.martin@example.com", "Julie Lambert", "");
    let alone = shop.kept(&alone).await;
    let both = r#""note": "Appeler Julie au +33 6.12.34.56.78", "#;
    let both = order("Pour julie", "paul.morvan@example.com", "Paul", both);
    let both = shop.kept(&both).await;
    let neither = order("C-3", "paul.morvan@example.com", "Paul", "");
    let neither = shop.kept(&neither).await;
    let before = event(client, &neither).await;

    let preview = format!("{path}/anonymise");
    let coming = client.ok("GET", &preview, Value::Null).await;
    assert_eq!(coming["messages"], 2, "{coming}");
    assert_eq!(coming["shared"].as_array().unwrap().len(), 1);
    assert_eq!(coming["shared"][0]["id"], both);

    let day = chrono::Utc::now().to_rfc3339().replace('+', "%2B");
    assert_eq!(anonymise(client, &contact).await, 204);
    let own = inside(&pool, "Recette").await;
    let words = [
        "Julie",
        "Lambert",
        "martin@",
        "612345678",
        "06 12 34",
        "6.12.34",
        "3 mars",
        "Juju",
        "Directrice du port",
        "someone@example.com",
    ];
    assert_eq!(still_said(&own, &words).await, Vec::<String>::new());

    // The record stays, with what it leads to.
    let after = client.ok("GET", &path, Value::Null).await;
    assert_eq!(after["last_name"], "Personne anonymisée");
    assert_eq!(after["first_name"], Value::Null);
    assert_eq!(after["extended"], json!({ "size": "M" }));
    assert_eq!(
        (&after["emails"], &after["phones"]),
        (&json!([]), &json!([]))
    );
    assert_eq!(after["accounts"][0]["name"], "Brasserie du Port");
    assert_ne!(after["archived_at"], Value::Null);
    assert_eq!(after["anonymised"]["by"], "Claire");
    let actions = format!("/views/contact/records/{}/actions", id(&contact));
    assert_eq!(client.ok("GET", &actions, Value::Null).await, json!([]));
    let past = client
        .ok("GET", &format!("{path}?at={day}"), Value::Null)
        .await;
    assert_eq!(past["last_name"], "Personne anonymisée");
    assert_eq!(past["extended"], json!({ "size": "M" }));
    assert_eq!((&past["emails"], &past["phones"]), (&json!([]), &json!([])));
    for search in ["Lambert", "martin@example.com", "0612345678"] {
        for archived in [false, true] {
            let found = format!("/contacts?search={search}&archived={archived}");
            let found = client.ok("GET", &found, Value::Null).await;
            assert_eq!(found["total"], 0, "{search}");
        }
    }
    let history = client
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    assert_eq!(history[0]["kind"], "contact.anonymised", "{history}");

    // The events and the messages too, but for what tells nobody.
    for one in [&by_her, &by_account] {
        let told = event(client, one.as_str().unwrap()).await.to_string();
        assert!(!told.contains("@example.com"), "{told}");
    }
    let alone = event(client, &alone).await;
    // As at its date: it is told, and nobody has it done again.
    let retention = &alone["incoming"]["retention"];
    assert_eq!(retention["done"], "anonymised", "{alone}");
    assert_eq!(alone["personal"]["marked"], json!(["client.nom"]));
    assert_eq!(alone["personal"]["undescribed"], json!([]));
    let alone = alone["received"].clone();
    assert_eq!(alone["numero"], "C-1");
    assert_eq!(alone["client"], json!({ "email": null, "nom": null }));
    assert_eq!(alone["lignes"], json!([{ "quantite": 12 }]));
    let both = event(client, &both).await["received"].clone();
    assert_eq!(both["client"]["nom"], Value::Null);
    assert!(both.get("note").is_none());
    // Her name goes from there, even where nobody said that someone could be told by it.
    assert_eq!(both["numero"], Value::Null);
    assert_eq!(event(client, &neither).await, before);

    // Nothing of it changes any more.
    assert_eq!(anonymise(client, &contact).await, 204);
    assert_eq!(client.ok("GET", &path, Value::Null).await, after);
    let add = json!({ "kind": "work", "value": "new@example.com" });
    let name = json!({ "version": after["version"], "contact": { "last_name": "Lambert" } });
    let link = json!({ "account_id": client.create("Autre", None).await });
    for (method, path, body) in [
        ("POST", format!("{path}/emails"), add),
        ("PUT", path.clone(), name),
        ("POST", format!("{path}/accounts"), link),
        ("DELETE", format!("{path}/accounts/{account}"), Value::Null),
        ("POST", format!("{path}/restore"), Value::Null),
    ] {
        let answer = client.send(method, &path, body).await;
        assert_eq!(reason(&answer), (409, "anonymised"), "{method} {path}");
    }

    // Someone says that the size tells too much: it is no reason to lose the others.
    open(client).await;
    let change = json!({ "labels": { "fr": "Taille" }, "required": false,
                         "multiple": false, "position": 1, "personal": true });
    let saved = client.ok("PUT", &size, change).await;
    assert_eq!(saved["personal"], true);
}

#[sqlx::test(migrations = false)]
async fn only_an_administrator_anonymises(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _) = prepared(&db).await;
    let claire = &norelia.client;
    let contact = json!({ "contact": { "last_name": "Lambert" } });
    let contact = claire.ok("POST", "/contacts", contact).await;
    let path = format!("/contacts/{}", id(&contact));
    let profiles = claire.ok("GET", "/profiles", Value::Null).await;
    let paul = join(claire, "paul", &profiles[1]["id"]).await;
    let shown = anonymising(&paul, &contact).await;
    assert_eq!(shown["off"]["reason"], "missing_permission");
    assert_eq!(anonymise(&paul, &contact).await, 403);
    let preview = format!("{path}/anonymise");
    assert_eq!(paul.status("GET", &preview, Value::Null).await, 403);
    assert_eq!(
        claire.ok("GET", &path, Value::Null).await["last_name"],
        "Lambert"
    );
    let nowhere = json!({ "id": uuid::Uuid::now_v7() });
    assert_eq!(anonymise(claire, &nowhere).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_backup_does_not_bring_anyone_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy) = prepared(&db).await;
    let claire = &norelia.client;
    let base = copy["version"]["number"].as_i64().unwrap();
    let julie = json!({ "contact": { "last_name": "Lambert" },
        "emails": [{ "kind": "work", "value": "julie@example.com" }] });
    let julie = claire.ok("POST", "/contacts", julie).await;
    change(&pool, &norelia.within(&copy)).await;
    // It saves the production first.
    put(claire, &copy, base + 1).await;
    // Nobody in the backup has this one.
    let later = json!({ "contact": { "last_name": "Morvan" } });
    let later = claire.ok("POST", "/contacts", later).await;
    for one in [&julie, &later] {
        assert_eq!(anonymise(claire, one).await, 204);
    }
    let path = format!("/contacts/{}", id(&julie));
    let before = claire.ok("GET", &path, Value::Null).await;

    let backup = claire.ok("GET", BACKUPS, Value::Null).await[0].clone();
    go_back(claire, &backup).await;
    let after = claire.ok("GET", &path, Value::Null).await;
    assert_eq!(after["last_name"], "Personne anonymisée");
    assert_eq!(after["anonymised"], before["anonymised"]);
    assert_eq!(after["emails"], json!([]));
    let own = inside(&pool, "Norélia").await;
    assert_eq!(
        still_said(&own, &["Lambert", "julie@"]).await,
        Vec::<String>::new()
    );
}
