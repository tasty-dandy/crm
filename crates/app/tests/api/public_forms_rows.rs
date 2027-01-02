//! A form that also asks for what the tables linked to a record have: a contact is found by
//! its e-mail, and only ever gets what it lacks. Nobody learns here who is known.

use std::time::{Duration, Instant};

use crm_kernel::Db;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, db};
use crate::copies::Company;
use crate::merging::merge;
use crate::modules::{MODULES, module, refusal, why};
use crate::objects::{add, close, field, id, object, ready as with_deals, schema_of};
use crate::public_forms::{FORMS, Visitor, at, deposits, question, set_open};
use crate::workflow_actions::settle;

const EMAILS: &str = "/schemas/tables/contacts.emails/duplicate_rules";
const CONTACTS: &str = "/schemas/tables/contacts/duplicate_rules";

fn rule(key: &str, label: &str, fields: &[&str]) -> Value {
    json!({ "key": key, "labels": { "fr": label }, "fields": fields, "loose": true })
}

/// « Site » asks who they are, for their e-mail and for their job. Settings are still open.
async fn site(db: &Db) -> (Company, Client) {
    let (norelia, _, recette) = with_deals(db).await;
    let made = module("site", "Site", &["base"]);
    recette.ok("POST", MODULES, made).await;
    let contacts = schema_of(&recette, "contacts").await;
    recette
        .ok("POST", &contacts, field("origin", "Origine", "text"))
        .await;
    let email = rule("email", "Même e-mail", &["value"]);
    recette.ok("POST", EMAILS, email).await;
    (norelia, recette)
}

fn changed(one: &mut Value, changes: &Value) {
    for (key, value) in changes.as_object().unwrap() {
        one[key] = value.clone();
    }
}

/// It finds people by their e-mail.
fn writing(changes: Value) -> Value {
    let mut form = json!({ "labels": { "fr": "Nous écrire" }, "object": "contact",
        "rule": "emails.email",
        "questions": [question("last_name", true), question("first_name", false),
                      question("extended.origin", false), question("emails.value", false)],
        "presets": {} });
    changed(&mut form, &changes);
    form
}

async fn make(client: &Client, form: Value) -> Value {
    let input = json!({ "module": "site", "key": "letter", "form": form });
    client.ok("POST", FORMS, input).await
}

async fn opened(db: &Db, client: &Client, form: Value) -> (Value, Visitor) {
    let form = make(client, form).await;
    set_open(client, &form, true).await;
    close(client).await;
    let visitor = Visitor::of(db, client, &form).await;
    (form, visitor)
}

async fn people(client: &Client) -> Vec<Value> {
    let all = client.ok("GET", "/contacts", Value::Null).await;
    let mut people = Vec::new();
    for one in all["items"].as_array().unwrap() {
        let path = format!("/contacts/{}", id(one));
        people.push(client.ok("GET", &path, Value::Null).await);
    }
    people
}

async fn person(client: &Client, name: &str, first: Option<&str>, emails: &[&str]) -> Value {
    let emails = emails.iter();
    let emails: Vec<_> = emails
        .map(|one| json!({ "value": one, "kind": "work" }))
        .collect();
    let contact = json!({ "contact": { "last_name": name, "first_name": first },
                          "emails": emails });
    client.another("POST", "/contacts", contact).await
}

fn emails(contact: &Value) -> Vec<&str> {
    let all = contact["emails"].as_array().unwrap().iter();
    all.map(|one| one["value"].as_str().unwrap()).collect()
}

fn ada(more: &Value) -> Value {
    let mut ada = json!({ "last_name": "Byron", "emails.value": "ada@example.com" });
    changed(&mut ada, more);
    ada
}

#[sqlx::test(migrations = false)]
async fn a_contact_is_found_by_any_of_its_e_mails(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let (form, visitor) = opened(&db, &recette, writing(json!({}))).await;
    let shown = visitor.read().await;
    let asked = shown["questions"].as_array().unwrap().iter();
    let asked: Vec<_> = asked
        .map(|one| (one["field"].as_str().unwrap(), one["label"].clone()))
        .collect();
    assert_eq!(asked[3].0, "emails.value", "{shown}");

    let there = person(
        &recette,
        "Lovelace",
        None,
        &["ada@example.com", "ada.l@example.com"],
    )
    .await;
    // With other capitals, and by the second one: the same person.
    let answers = json!({ "first_name": "Ada", "emails.value": " ADA.L@Example.com " });
    visitor.sends(ada(&answers)).await;
    let all = people(&recette).await;
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["id"], there["id"]);
    // What is there stays, and what was empty is filled in.
    assert_eq!(all[0]["last_name"], "Lovelace");
    assert_eq!(all[0]["first_name"], "Ada");
    assert_eq!(emails(&all[0]), ["ada@example.com", "ada.l@example.com"]);
    let came = deposits(&recette, &form).await;
    assert_eq!(came[0]["state"], "found", "{came:?}");

    visitor
        .sends(ada(
            &json!({ "first_name": "Other", "extended.origin": "Salon" }),
        ))
        .await;
    let all = people(&recette).await;
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["first_name"], "Ada");
    assert_eq!(all[0]["extended"]["origin"], "Salon");
}

#[sqlx::test(migrations = false)]
async fn someone_new_is_made_with_their_e_mail_or_not_at_all(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let (form, visitor) = opened(&db, &recette, writing(json!({}))).await;
    visitor.sends(ada(&json!({}))).await;
    let all = people(&recette).await;
    assert_eq!(all.len(), 1);
    assert_eq!(emails(&all[0]), ["ada@example.com"]);
    // Made once, with its e-mail: nothing else changed it.
    let history = format!("/contacts/{}/history", id(&all[0]));
    let history = recette.ok("GET", &history, Value::Null).await;
    let history = history.as_array().unwrap().iter();
    let kinds: Vec<_> = history.map(|one| one["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["event.site.letter_submitted", "contact.created"]);

    // What is no e-mail is told at once.
    let wrong = ada(&json!({ "emails.value": "ada" }));
    let answer = visitor.send(&visitor.page(wrong)).await;
    assert_eq!(answer.status, 422, "{}", answer.body);
    assert!(answer.body["error"]["fields"]["emails.value"].is_object());

    // No e-mail: nobody is found by it, even among those who have none.
    for _ in 0..2 {
        visitor
            .sends(json!({ "last_name": "Byron", "emails.value": "  " }))
            .await;
    }
    let all = people(&recette).await;
    assert_eq!(all.len(), 3);
    assert_eq!(
        all.iter().filter(|one| emails(one).is_empty()).count(),
        2,
        "{all:?}"
    );
    let states = deposits(&recette, &form).await;
    assert!(states.iter().all(|one| one["state"] == "created"));
}

#[sqlx::test(migrations = false)]
async fn two_at_once_make_one_person(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let (form, visitor) = opened(&db, &recette, writing(json!({}))).await;
    let other = Visitor::of(&db, &recette, &form).await;
    let (one, two) = (
        visitor.page(ada(&json!({ "first_name": "Ada" }))),
        other.page(ada(
            &json!({ "extended.origin": "Salon", "emails.value": "ADA@example.com" }),
        )),
    );
    let (one, two) = tokio::join!(visitor.send(&one), other.send(&two));
    assert_eq!((one.status, two.status), (200, 200));
    // Several programs do what came, at the same time.
    tokio::join!(settle(&db), settle(&db), settle(&db));
    settle(&db).await;
    let all = people(&recette).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["first_name"], "Ada");
    assert_eq!(all[0]["extended"]["origin"], "Salon");
    assert_eq!(emails(&all[0]).len(), 1);
}

#[sqlx::test(migrations = false)]
async fn two_rules_about_two_people_write_nothing(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let names = rule("name", "Même nom", &["last_name", "first_name"]);
    recette.ok("POST", CONTACTS, names).await;
    let (form, visitor) = opened(&db, &recette, writing(json!({}))).await;
    person(&recette, "Byron", Some("Ada"), &["byron@example.com"]).await;
    person(&recette, "Lovelace", None, &["ada@example.com"]).await;
    let before = people(&recette).await;
    visitor
        .sends(ada(
            &json!({ "first_name": "Ada", "extended.origin": "Salon" }),
        ))
        .await;
    assert_eq!(people(&recette).await, before);
    let came = deposits(&recette, &form).await;
    assert_eq!(came[0]["state"], "waiting", "{came:?}");
    assert_eq!(came[0]["error"]["failure"]["why"], "several", "{came:?}");

    // Someone known by their name, with an e-mail that nobody has: the rule of the form finds
    // nobody, and the other one refuses a second person. Nothing is written in the first one.
    let answers = json!({ "first_name": "Ada", "emails.value": "new@example.com" });
    visitor.sends(ada(&answers)).await;
    assert_eq!(people(&recette).await, before);
    let came = deposits(&recette, &form).await;
    assert_eq!(came[0]["state"], "waiting", "{came:?}");
}

#[sqlx::test(migrations = false)]
async fn nothing_is_written_in_an_archived_person(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let (form, visitor) = opened(&db, &recette, writing(json!({}))).await;
    let old = person(&recette, "Lovelace", None, &["ada@example.com"]).await;
    let old = format!("/contacts/{}", id(&old));
    recette
        .ok("POST", &format!("{old}/archive"), Value::Null)
        .await;
    let before = recette.ok("GET", &old, Value::Null).await;
    visitor.sends(ada(&json!({ "first_name": "Ada" }))).await;
    assert_eq!(recette.ok("GET", &old, Value::Null).await, before);
    let all = people(&recette).await;
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["last_name"], "Byron");
    let came = deposits(&recette, &form).await;
    assert_eq!(
        (&came[0]["state"], &came[0]["alike"]),
        (&json!("created"), &json!(1))
    );
}

#[sqlx::test(migrations = false)]
async fn the_one_that_stands_for_a_merged_person_is_found(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let (_, visitor) = opened(&db, &recette, writing(json!({}))).await;
    let kept = person(&recette, "Lovelace", None, &["l@example.com"]).await;
    let gone = person(&recette, "Byron", None, &["ada@example.com"]).await;
    let given = json!({ "with": gone["id"], "kept": kept["id"] });
    let (status, answer) = merge(&recette, "contact", id(&kept), &given).await;
    assert!(status.is_success(), "{answer}");
    visitor.sends(ada(&json!({ "first_name": "Ada" }))).await;
    let all = people(&recette).await;
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["id"], kept["id"]);
    assert_eq!(all[0]["first_name"], "Ada");
    let mut has = emails(&all[0]);
    has.sort_unstable();
    assert_eq!(has, ["ada@example.com", "l@example.com"]);
}

/// Found by another rule, a person gets the rows that they do not have, once each.
#[sqlx::test(migrations = false)]
async fn a_row_that_is_there_is_never_added_twice(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let names = rule("name", "Même nom", &["last_name"]);
    recette.ok("POST", CONTACTS, names).await;
    let asked = json!({ "rule": "name", "questions": [question("last_name", true),
        question("emails.value", false), question("phones.value", false)] });
    let (_, visitor) = opened(&db, &recette, writing(asked)).await;
    person(&recette, "Byron", None, &["ada@example.com"]).await;
    for phone in ["06 01 02 03 04", "0601020304"] {
        let answers = json!({ "emails.value": "Ada@example.com", "phones.value": phone });
        visitor.sends(ada(&answers)).await;
    }
    let answers = json!({ "emails.value": "ada@work.example" });
    visitor.sends(ada(&answers)).await;
    let all = people(&recette).await;
    assert_eq!(all.len(), 1);
    assert_eq!(emails(&all[0]), ["ada@example.com", "ada@work.example"]);
    assert_eq!(all[0]["phones"].as_array().unwrap().len(), 1, "{all:?}");
}

#[sqlx::test(migrations = false)]
async fn nobody_learns_who_has_an_e_mail(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let names = rule("name", "Même nom", &["last_name", "first_name"]);
    recette.ok("POST", CONTACTS, names).await;
    let (_, visitor) = opened(&db, &recette, writing(json!({}))).await;
    person(&recette, "Lovelace", Some("Ada"), &["ada@example.com"]).await;
    person(&recette, "Byron", Some("Ada"), &["byron@example.com"]).await;
    let old = person(&recette, "Old", None, &["old@example.com"]).await;
    let archive = format!("/contacts/{}/archive", id(&old));
    recette.ok("POST", &archive, Value::Null).await;
    let page = visitor.read().await["questions"].clone();
    // Known, unknown, archived, and a name and an e-mail that are those of two people.
    for answers in [
        json!({}),
        json!({ "emails.value": "new@example.com" }),
        json!({ "emails.value": "old@example.com" }),
        json!({ "first_name": "Ada" }),
    ] {
        let sent = visitor.page(ada(&answers));
        let start = Instant::now();
        let answer = visitor.send(&sent).await;
        let took = start.elapsed();
        assert_eq!((answer.status, answer.body), (200, json!({ "sent": true })));
        assert!(
            took >= Duration::from_millis(250) && took < Duration::from_millis(500),
            "{took:?}"
        );
    }
    settle(&db).await;
    assert_eq!(visitor.read().await["questions"], page);
}

/// What they typed for a row goes away with them too.
#[sqlx::test(migrations = false)]
async fn nothing_is_left_of_an_e_mail_once_anonymised(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let (form, visitor) = opened(&db, &recette, writing(json!({}))).await;
    visitor.sends(ada(&json!({}))).await;
    let ada = people(&recette).await.remove(0);
    let path = format!("/contacts/{}", id(&ada));
    let history = format!("{path}/history");
    let before = recette.ok("GET", &history, Value::Null).await;
    assert!(before.to_string().contains("ada@example.com"), "{before}");
    let sure = json!({ "version": ada["version"] });
    recette.ok("POST", &format!("{path}/anonymise"), sure).await;
    settle(&db).await;
    let came = json!(deposits(&recette, &form).await);
    let message = format!("/events/{}", came[0]["id"].as_str().unwrap());
    for told in [
        recette.ok("GET", &history, Value::Null).await,
        recette.ok("GET", &message, Value::Null).await,
        came,
    ] {
        assert!(!told.to_string().contains("ada@example.com"), "{told}");
    }
}

#[sqlx::test(migrations = false)]
async fn what_a_form_uses_of_a_linked_table_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    let offered = "/public_forms/modules/site/objects";
    let offered = recette.ok("GET", offered, Value::Null).await;
    let contact = offered.as_array().unwrap().iter();
    let contact = contact
        .clone()
        .find(|one| one["object"] == "contact")
        .unwrap();
    let rules = contact["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{rules:?}");
    assert_eq!(rules[0]["key"], "emails.email");
    assert_eq!(rules[0]["labels"]["fr"], "E-mail – Même e-mail");
    let fields = contact["fields"].as_array().unwrap();
    let email = fields.iter().find(|one| one["field"] == "emails.value");
    let email = email.unwrap_or_else(|| panic!("{contact}"));
    assert_eq!(
        (&email["labels"]["fr"], &email["needed"]),
        (&json!("E-mail"), &json!(false))
    );

    for (changes, place, reason) in [
        (
            json!({ "rule": "phones.email" }),
            "rule",
            "unknown_duplicate_rule",
        ),
        (json!({ "rule": "email" }), "rule", "unknown_duplicate_rule"),
        (
            json!({ "questions": [question("links.job_title", false)] }),
            "questions[0].field",
            "field_not_asked",
        ),
        (
            json!({ "questions": [question("emails.is_primary", false)] }),
            "questions[0].field",
            "field_not_asked",
        ),
    ] {
        let input = json!({ "module": "site", "key": "letter", "form": writing(changes) });
        let answer = recette.send("POST", FORMS, input).await;
        assert_eq!(why(&answer), refusal(422, place, reason), "{answer:?}");
    }

    // The rule and the fields that it asks for cannot go away.
    let of_emails = schema_of(&recette, "contacts.emails").await;
    let note = field("note", "Remarque", "text");
    let note = recette.ok("POST", &of_emails, note).await;
    let asked = json!({ "questions": [question("last_name", true),
        question("emails.value", true), question("emails.extended.note", false)] });
    let form = make(&recette, writing(asked)).await;
    let rules = "/schemas/duplicate_rules";
    let all = recette.ok("GET", rules, Value::Null).await;
    let rule = all.as_array().unwrap().iter();
    let rule = rule.clone().find(|one| one["key"] == "email").unwrap();
    for path in [
        format!("{rules}/{}", id(rule)),
        format!("{of_emails}/{}", id(&note)),
    ] {
        let answer = recette.send("DELETE", &path, Value::Null).await;
        assert_eq!(answer.1["error"]["reason"], "setting_used", "{answer:?}");
        assert_eq!(answer.1["error"]["used_by"][0]["object"], "public_form");
    }
    recette.ok("DELETE", &at(&form, ""), Value::Null).await;
    recette
        .ok("DELETE", &format!("{rules}/{}", id(rule)), Value::Null)
        .await;
}

/// The same for an object and a table that only this company has.
#[sqlx::test(migrations = false)]
async fn an_object_of_the_company_is_found_by_its_own_rows(pool: PgPool) {
    let db = db(&pool).await;
    let (_, recette) = site(&db).await;
    add(&recette, "site", object("member", "Adhérent", "Adhérents")).await;
    let table = json!({ "object": "m_site.member", "key": "cards", "labels": { "fr": "Cartes" } });
    let path = format!("{MODULES}/site/linked_tables");
    recette.ok("POST", &path, table).await;
    let cards = "m_site.member__cards";
    let of_cards = schema_of(&recette, cards).await;
    for one in [
        field("number", "Numéro", "text"),
        field("place", "Lieu", "text"),
    ] {
        recette.ok("POST", &of_cards, one).await;
    }
    let number = rule("number", "Même carte", &["extended.number"]);
    let path = format!("/schemas/tables/{cards}/duplicate_rules");
    recette.ok("POST", &path, number).await;
    let form = json!({ "labels": { "fr": "Adhérer" }, "object": "m_site:member",
        "rule": "cards.number", "presets": {},
        "questions": [question("name", true), question("cards.extended.number", true),
                      question("cards.extended.place", false)] });
    let (form, visitor) = opened(&db, &recette, form).await;
    let card = |name: &str, number: &str, place: Value| json!({ "name": name, "cards.extended.number": number, "cards.extended.place": place });
    visitor.sends(card("Ada", "C-1", Value::Null)).await;
    visitor.sends(card("Autre", "c-1", json!("Lyon"))).await;
    visitor.sends(card("Autre", "C-1", json!("Paris"))).await;
    visitor.sends(card("Paul", "C-2", Value::Null)).await;
    let members = "/records/site/member";
    let all = recette.ok("GET", members, Value::Null).await;
    let all = all["items"].as_array().unwrap();
    let ada = all.iter().find(|one| one["name"] == "Ada").unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    let rows = format!("/linked/{cards}/{}", id(ada));
    let rows = recette.ok("GET", &rows, Value::Null).await;
    assert_eq!(rows.as_array().unwrap().len(), 1, "{rows}");
    assert_eq!(
        rows[0]["extended"],
        json!({ "number": "C-1", "place": "Lyon" })
    );
    let states: Vec<_> = deposits(&recette, &form).await;
    let states: Vec<_> = states.iter().map(|one| one["state"].clone()).collect();
    assert_eq!(states, ["created", "found", "found", "created"]);
}
