//! How long the records of an object of the tenant are kept, and what becomes of them then.

use crm_kernel::Db;
use crm_kernel::retention::retire;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join, join_as};
use crate::batches::open;
use crate::common::{Client, db, db_of, inside, registry};
use crate::copies::{Company, reason};
use crate::merging::merge;
use crate::modules::{refusal, why};
use crate::modules_building::parameter;
use crate::modules_lists::{act, wrongs};
use crate::modules_menus::element;
use crate::objects::{close, field, id, schema_of};
use crate::public_forms::{
    FORMS, LEAD, Visitor, contact as contact_form, deposits, leads, make, set_open, submitted,
};
use crate::removal::{SALES, apply, delete, ended_batch, get};
use crate::retention::{contact, days, wait_with};
use crate::updates::{ended, update_of};
use crate::views::program;
use crate::widgets::{add, information, placed, save, section, widget};

const OBJECT: &str = "/schemas/modules/sales/objects/lead";
const LEADS: &str = "/records/sales/lead";
const TABLE: &str = "m_sales.lead";
const NOTES: &str = "m_sales.lead__notes";
const KEPT: &str = "/retention";
const OF_LEADS: &str = "/retention/m_sales:lead";

/// Leads with fields about people: an e-mail that is required, a phone, and a table of notes.
/// « Ville » says nothing of anyone.
async fn ready(db: &Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = leads(db).await;
    let fields = schema_of(&recette, TABLE).await;
    let schema = get(&recette, fields.trim_end_matches("/fields")).await;
    let email = schema["fields"].as_array().unwrap().iter();
    let email = email.clone().find(|one| one["key"] == "email").unwrap();
    let change = json!({ "labels": email["labels"], "personal": true, "required": true, "multiple": false, "position": 0,
                         "norm": "schemas.email" });
    let path = format!("{fields}/{}", id(email));
    recette.ok("PUT", &path, change).await;
    let mut phone = field("phone", "Téléphone", "text");
    phone["personal"] = json!(true);
    // What the search keeps of it goes too.
    phone["searchable"] = json!(true);
    recette.ok("POST", &fields, phone).await;
    recette
        .ok("POST", &fields, field("ends_on", "Date de fin", "date"))
        .await;
    let notes = json!({ "object": TABLE, "key": "notes", "labels": { "fr": "Notes" } });
    recette
        .ok("POST", &format!("{SALES}/linked_tables"), notes)
        .await;
    let fields = schema_of(&recette, NOTES).await;
    let mut said = field("said", "Dit", "text");
    said["personal"] = json!(true);
    recette.ok("POST", &fields, said).await;
    recette
        .ok("POST", &fields, field("place", "Lieu", "text"))
        .await;
    let rights = json!(["m_sales:lead.read", "m_sales:lead.write"]);
    let role = json!({ "name": "Vente", "permissions": rights });
    let role = recette.ok("POST", "/roles", role).await;
    let profile = json!({ "name": "Vente", "role_id": role["id"] });
    recette.ok("POST", "/profiles", profile).await;
    (norelia, copy, recette)
}

/// The same object, kept for so long.
async fn keep_for(client: &Client, years: Value, from: Value) -> (axum::http::StatusCode, Value) {
    let input = json!({ "labels": { "fr": "Lead" }, "plurals": { "fr": "Leads" },
                        "retention_years": years, "retention_from": from });
    client.send("PUT", OBJECT, input).await
}

/// In production, kept for three years after their last activity.
async fn sold(db: &Db) -> (Company, Value, Client) {
    let (norelia, copy, recette) = ready(db).await;
    assert_eq!(keep_for(&recette, json!(3), Value::Null).await.0, 200);
    apply(&norelia, &copy, &recette, "erase").await;
    (norelia, copy, recette)
}

/// « Name », whose e-mail is name@example.com.
async fn lead(client: &Client, name: &str, more: Value) -> String {
    let mut extended = json!({ "email": format!("{}@example.com", name.to_lowercase()),
                               "city": "Lyon" });
    for (key, value) in more.as_object().unwrap() {
        extended[key] = value.clone();
    }
    let input = json!({ "name": name, "assigned_user_id": null, "extended": extended });
    id(&client.ok("POST", LEADS, input).await).to_owned()
}

async fn change(client: &Client, lead: &str, extended: Value) -> (axum::http::StatusCode, Value) {
    let path = format!("{LEADS}/{lead}");
    let now = get(client, &path).await;
    let mut all = now["extended"].clone();
    for (key, value) in extended.as_object().unwrap() {
        all[key] = value.clone();
    }
    let record = json!({ "name": now["name"], "assigned_user_id": null, "extended": all });
    let body = json!({ "version": now["version"], "record": record });
    client.send("PUT", &path, body).await
}

async fn note(client: &Client, lead: &str, said: &str) -> Value {
    let path = format!("/linked/{NOTES}/{lead}");
    let input = json!({ "extended": { "said": said, "place": "Salon" } });
    client.ok("POST", &path, input).await
}

async fn wait(own: &PgPool, time: &str) {
    wait_with(own, time, &["contacts.contacts", TABLE]).await;
}

/// The names of those who leave.
async fn leaving(client: &Client) -> Vec<String> {
    let shown = get(client, OF_LEADS).await;
    let items = shown["items"].as_array().unwrap().iter();
    let mut names: Vec<_> = items
        .map(|one| one["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(shown["soon"], names.len());
    names.sort();
    names
}

async fn is_gone(client: &Client, lead: &str) -> bool {
    let shown = get(client, &format!("{LEADS}/{lead}")).await;
    let gone = shown["anonymised_at"].is_string();
    assert_eq!(gone, shown["extended"]["email"].is_null(), "{shown}");
    assert!(!gone || shown["archived_at"].is_string());
    gone
}

/// Everything that a database has of its tenant, as a text.
async fn all_that_says(own: &PgPool, what: &str) -> Vec<String> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', schemaname, tablename) FROM pg_tables
         WHERE schemaname NOT IN ('pg_catalog', 'information_schema') ORDER BY 1",
    )
    .fetch_all(own)
    .await
    .unwrap();
    let mut found = Vec::new();
    for table in tables {
        let sql = format!("SELECT count(*) FROM {table} t WHERE to_jsonb(t)::text ILIKE $1");
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(format!("%{what}%"))
            .fetch_one(own)
            .await
            .unwrap();
        if count > 0 {
            found.push(table);
        }
    }
    found
}

#[sqlx::test(migrations = false)]
async fn a_duration_is_a_setting_of_the_object(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;

    // What the screen asks comes from the server, after the other rules.
    let form = get(&recette, &format!("{OBJECT}/form")).await;
    let all = form["parameters"].as_array().unwrap().iter();
    let kept: Vec<_> = all.filter(|one| one["group"] == "retention").collect();
    assert_eq!(kept.len(), 2, "{form}");
    assert_eq!(kept[0]["key"], "retention_years");
    let choices = kept[0]["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 11);
    assert_eq!(choices[0]["names"]["fr"], "Sans limite");
    assert_eq!(choices[3]["names"]["fr"], "3 ans");
    let from = kept[1]["choices"].as_array().unwrap().iter();
    let from: Vec<_> = from.map(|one| &one["value"]).collect();
    assert_eq!(from, ["last_activity", "extended.ends_on"]);

    for (years, from, status, field, reason) in [
        (
            json!(0),
            Value::Null,
            422,
            "retention_years",
            "out_of_range",
        ),
        (
            json!(11),
            Value::Null,
            422,
            "retention_years",
            "out_of_range",
        ),
        (
            json!(3),
            json!("extended.city"),
            422,
            "retention_from",
            "retention_date_missing",
        ),
        (
            json!(3),
            json!("extended.nothing"),
            422,
            "retention_from",
            "retention_date_missing",
        ),
        (
            json!(3),
            json!("created_at"),
            422,
            "retention_from",
            "retention_date_missing",
        ),
    ] {
        let answer = keep_for(&recette, years, from).await;
        assert_eq!(why(&answer), refusal(status, field, reason));
    }
    let date = json!("extended.ends_on");
    let (status, object) = keep_for(&recette, json!(10), date.clone()).await;
    assert_eq!(status, 200);
    assert_eq!(
        (&object["retention_years"], &object["retention_from"]),
        (&json!(10), &date)
    );
    // A screen that only names it again changes nothing of it.
    let named = json!({ "labels": { "fr": "Lead" }, "plurals": { "fr": "Leads" } });
    let object = recette.ok("PUT", OBJECT, named).await;
    assert_eq!(
        (&object["retention_years"], &object["retention_from"]),
        (&json!(10), &date)
    );

    // The date stays for as long as something is counted from it.
    let fields = schema_of(&recette, TABLE).await;
    let schema = get(&recette, fields.trim_end_matches("/fields")).await;
    let mut all = schema["fields"].as_array().unwrap().iter();
    let ends_on = all.find(|one| one["key"] == "ends_on").unwrap();
    let path = format!("{fields}/{}", id(ends_on));
    for (method, path) in [
        ("DELETE", path.clone()),
        ("POST", format!("{path}/archive")),
    ] {
        let answer = recette.send(method, &path, Value::Null).await;
        assert_eq!(answer.0, 409, "{answer:?}");
        assert!(answer.1.to_string().contains("Leads"), "{answer:?}");
    }
    let text = json!({ "labels": ends_on["labels"], "type": "text", "multiple": false, "required": false, "position": 0 });
    assert_eq!(recette.status("PUT", &path, text).await, 409);
    let several =
        json!({ "labels": ends_on["labels"], "multiple": true, "required": false, "position": 0 });
    assert_eq!(recette.status("PUT", &path, several).await, 409);

    // Without a duration, nothing is counted from anything.
    let (_, object) = keep_for(&recette, Value::Null, date).await;
    assert_eq!(
        (&object["retention_years"], &object["retention_from"]),
        (&Value::Null, &Value::Null)
    );
    delete(&recette, &path).await;
    close(&recette).await;
    // A copy has neither dates nor a list.
    let answer = recette.send("GET", KEPT, Value::Null).await;
    assert_eq!(answer.0, 409, "{answer:?}");
    assert_eq!(
        get(&norelia.client, KEPT).await.as_array().unwrap().len(),
        1
    );
}

#[sqlx::test(migrations = false)]
async fn a_program_sets_it_as_the_screen_does(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let claude = program(&recette, &["schemas.write", "schemas.create_modules"]).await;
    let object = element(&claude, "Ventes", "object", "Lead").await;
    let key = object["key"].clone();
    let form = crate::modules_building::asked(&claude, Some(&key), "update").await;
    assert_eq!(parameter(&form, "retention_years")["value"], "none");
    let wrong = json!({ "retention_years": "12" });
    let answer = act(&claude, &key, "update", wrong).await;
    assert_eq!(wrongs(&answer)[0].0, "retention_years");
    let values = json!({ "retention_years": "2", "retention_from": "extended.ends_on" });
    let answer = act(&claude, &key, "update", values).await;
    assert_eq!(answer.0, 200, "{answer:?}");
    let objects = get(&recette, "/schemas/objects").await;
    let mut objects = objects.as_array().unwrap().iter();
    let lead = objects.find(|one| one["key"] == "lead").unwrap();
    assert_eq!(lead["retention_years"], 2);
    assert_eq!(lead["retention_from"], "extended.ends_on");

    // Who cannot change it sees the setting, with the reason. They learn nothing of the records.
    let input = json!({ "name": "Lecture", "permissions": ["m_sales:lead.read"] });
    let role = recette.ok("POST", "/roles", input).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let foreseen = format!("{OBJECT}/retention?years=3");
    let seen = get(&hugo, &foreseen).await;
    assert_eq!(
        (&seen["personal"], &seen["added"]),
        (&json!(3), &Value::Null)
    );
    assert_eq!(get(&recette, &foreseen).await["added"], 0);
    assert_eq!(keep_for(&hugo, json!(3), Value::Null).await.0, 403);
}

#[sqlx::test(migrations = false)]
async fn a_record_is_told_then_emptied_for_good(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, _) = sold(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let phone = json!({ "phone": "06 12 34 56 78", "size": 12 });
    let julie = lead(claire, "Lambert", phone).await;
    let said = note(claire, &julie, "Rappeler Lambert au bureau").await;
    change(claire, &julie, json!({ "email": "julie.l@example.com" })).await;
    // What was merged into it goes along.
    let twin = lead(claire, "Doublon", json!({})).await;
    let given = json!({ "with": twin });
    assert_eq!(merge(claire, LEAD, &julie, &given).await.0, 200);
    let old = lead(claire, "Ancien", json!({})).await;
    claire
        .ok("POST", &format!("{LEADS}/{old}/archive"), Value::Null)
        .await;
    wait(&own, "10 days").await;
    let karim = lead(claire, "Benali", json!({})).await;

    wait(&own, "2 years 330 days").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Ancien", "Lambert"]);
    let shown = get(claire, KEPT).await;
    let mut shown = shown.as_array().unwrap().iter();
    let shown = shown.find(|one| one["object"] == LEAD).unwrap();
    assert_eq!((&shown["years"], &shown["soon"]), (&json!(3), &json!(2)));
    let page = get(claire, &format!("{OF_LEADS}?limit=1&offset=1")).await;
    assert_eq!(
        (page["items"].as_array().unwrap().len(), &page["soon"]),
        (1, &json!(2))
    );
    assert!(!is_gone(claire, &julie).await);
    wait(&own, "20 days").await;
    retire(&db).await.unwrap();
    assert!(!is_gone(claire, &julie).await);

    // Stopped that day, the CRM does it later, and once.
    wait(&own, "11 days").await;
    for _ in 0..2 {
        retire(&db).await.unwrap();
    }
    assert!(is_gone(claire, &julie).await);
    assert!(is_gone(claire, &old).await);
    assert!(!is_gone(claire, &karim).await);
    let path = format!("{LEADS}/{julie}");
    let shown = get(claire, &path).await;
    // The name was not said to be about people. The rest stays.
    assert_eq!(shown["name"], "Lambert");
    assert_eq!(shown["extended"]["phone"], Value::Null);
    assert_eq!(
        (&shown["extended"]["city"], &shown["extended"]["size"]),
        (&json!("Lyon"), &json!(12))
    );
    let rows = get(claire, &format!("/linked/{NOTES}/{julie}"))
        .await
        .to_string();
    assert!(rows.contains("Salon") && !rows.contains("bureau"), "{rows}");
    let history = get(claire, &format!("{path}/history")).await;
    let done = history.as_array().unwrap().iter();
    let done = done.filter(|one| one["kind"] == "m_sales:lead.anonymised");
    assert_eq!(done.count(), 1);
    for gone in ["julie.l@", "lambert@", "doublon@", "06 12 34", "au bureau"] {
        assert_eq!(
            all_that_says(&own, gone).await,
            Vec::<String>::new(),
            "{gone}"
        );
    }

    // Nothing of it changes any more, and it is still read everywhere.
    let answer = change(claire, &julie, json!({ "email": "a@example.com" })).await;
    assert_eq!(reason(&answer), (409, "anonymised"));
    let answer = claire
        .send("POST", &format!("{path}/restore"), Value::Null)
        .await;
    assert_eq!(reason(&answer), (409, "anonymised"));
    let row = format!("/linked/{NOTES}/{julie}/{}", id(&said));
    let input = json!({ "extended": { "said": "Encore" } });
    assert_eq!(claire.status("PUT", &row, input).await, 409);
    let listed = get(claire, &format!("{LEADS}?archived=true"))
        .await
        .to_string();
    assert!(listed.contains(&julie));
    let view = format!("/views/{LEAD}?columns=email,city");
    assert_eq!(claire.status("GET", &view, Value::Null).await, 200);
}

#[sqlx::test(migrations = false)]
async fn a_name_marked_goes_too_and_a_shared_email_stays(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let say = json!({ "personal": true });
    let name = format!("/schemas/personal/{TABLE}/name");
    recette.ok("PUT", &name, say).await;
    keep_for(&recette, json!(1), Value::Null).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let first = lead(
        claire,
        "Durandal",
        json!({ "email": "famille@example.com" }),
    )
    .await;
    wait(&own, "360 days").await;
    // Someone of the same family: what speaks of them by this e-mail stays.
    let emails = json!({ "emails": [{ "kind": "work", "value": "famille@example.com" }] });
    contact(claire, "Autre", emails).await;
    wait(&own, "5 days").await;
    retire(&db).await.unwrap();
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    let shown = get(claire, &format!("{LEADS}/{first}")).await;
    assert_eq!(shown["name"], "Fiche anonymisée");
    assert_eq!(all_that_says(&own, "durandal").await, Vec::<String>::new());
    let left = all_that_says(&own, "famille@example.com").await;
    assert!(
        left.iter().all(|table| !table.starts_with("m_sales")),
        "{left:?}"
    );
    assert!(left.contains(&"contacts.emails".to_owned()), "{left:?}");
}

#[sqlx::test(migrations = false)]
async fn what_someone_does_starts_the_time_again(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, _) = sold(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let mut all = Vec::new();
    for name in ["Seen", "Changed", "Noted", "Linked", "Held", "Ruled"] {
        all.push(lead(claire, name, json!({})).await);
    }
    wait(&own, "3 years").await;
    retire(&db).await.unwrap();
    let names = ["Changed", "Held", "Linked", "Noted", "Ruled", "Seen"];
    assert_eq!(leaving(claire).await, names);
    wait(&own, "29 days").await;

    get(claire, &format!("{LEADS}/{}", all[0])).await;
    assert_eq!(
        change(claire, &all[1], json!({ "city": "Nice" })).await.0,
        200
    );
    note(claire, &all[2], "Bonjour").await;
    let merged = lead(claire, "Linking", json!({})).await;
    let given = json!({ "with": merged });
    assert_eq!(merge(claire, LEAD, &all[3], &given).await.0, 200);
    let held = format!("{OF_LEADS}/{}/keep", all[4]);
    let profiles = get(claire, "/profiles").await;
    let mut profiles = profiles.as_array().unwrap().iter();
    let profile = profiles.find(|one| one["name"] == "Vente").unwrap();
    let hugo = join(claire, "hugo", &profile["id"]).await;
    // For administrators only.
    assert_eq!(hugo.status("GET", KEPT, Value::Null).await, 403);
    assert_eq!(hugo.status("POST", &held, Value::Null).await, 403);
    claire.ok("POST", &held, Value::Null).await;
    // A rule of the company, alone.
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "INSERT INTO kernel.events (operation_id, kind, actor, version, entity_id, tracking_id)
         SELECT gen_random_uuid(), 'm_sales:lead.updated', 'system:rule', version, entity_id, tracking_id
         FROM kernel.events WHERE entity_id = '{}' LIMIT 1",
        all[5]
    )))
    .execute(&own)
    .await
    .unwrap();

    assert_eq!(leaving(claire).await, ["Ruled", "Seen"]);
    wait(&own, "2 days").await;
    retire(&db).await.unwrap();
    for (at, gone) in [true, false, false, false, false, true].iter().enumerate() {
        assert_eq!(is_gone(claire, &all[at]).await, *gone, "{at}");
    }
    let path = format!("{LEADS}/{}/history", all[4]);
    let history = get(claire, &path).await;
    let mut history = history.as_array().unwrap().iter();
    let kept = history
        .find(|one| one["kind"] == "m_sales:lead.kept")
        .unwrap();
    assert!(kept.to_string().contains("Claire"), "{kept}");

    // All of them, later.
    wait(&own, "2 years 360 days").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await.len(), 4);
    claire
        .ok("POST", &format!("{OF_LEADS}/keep"), Value::Null)
        .await;
    assert_eq!(leaving(claire).await, Vec::<String>::new());
    wait(&own, "40 days").await;
    retire(&db).await.unwrap();
    assert!(!is_gone(claire, &all[1]).await);
}

#[sqlx::test(migrations = false)]
async fn a_form_that_speaks_of_a_record_keeps_it(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    keep_for(&recette, json!(1), Value::Null).await;
    make(&recette, contact_form(json!({}))).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let form = get(claire, FORMS).await[0].clone();
    set_open(claire, &form, true).await;
    let visitor = Visitor::of(&db, claire, &form).await;
    let answers = json!({ "name": "Zoe Martin", "extended.email": "zoe@example.com",
                          "extended.message": "Bonjour" });
    visitor.sends(answers.clone()).await;
    let zoe = id(&get(claire, LEADS).await["items"][0]).to_owned();
    wait(&own, "1 year").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Zoe Martin"]);

    // The same answers again change nothing of the record: they are an activity all the same.
    visitor.sends(answers).await;
    assert_eq!(leaving(claire).await, Vec::<String>::new());
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    assert!(!is_gone(claire, &zoe).await);

    wait(&own, "1 year").await;
    retire(&db).await.unwrap();
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    assert!(is_gone(claire, &zoe).await);
    assert_eq!(
        all_that_says(&own, "zoe@example.com").await,
        Vec::<String>::new()
    );
    assert_eq!(submitted(claire, &json!({ "id": zoe })).await.len(), 2);
    assert_eq!(deposits(claire, &form).await.len(), 2);
}

#[sqlx::test(migrations = false)]
async fn it_is_counted_from_a_date_of_the_record(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    keep_for(&recette, json!(2), json!("extended.ends_on")).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let day = |ago: i64| {
        let day = chrono::Utc::now().date_naive() - chrono::Duration::days(ago);
        json!({ "ends_on": day.to_string() })
    };
    let none = lead(claire, "Never", json!({})).await;
    let past = lead(claire, "Past", day(1000)).await;
    let soon = lead(claire, "Soon", day(2 * 365 - 10)).await;
    let later = lead(claire, "Later", day(300)).await;
    // However old the record is.
    wait(&own, "9 years").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Past", "Soon"]);
    let shown = get(claire, KEPT).await;
    let mut shown = shown.as_array().unwrap().iter();
    let shown = shown.find(|one| one["object"] == LEAD).unwrap();
    assert_eq!(shown["undated"], 1);
    assert_eq!(shown["since"]["fr"], "Date de fin");
    let items = get(claire, OF_LEADS).await;
    assert!(
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|one| one["date"].is_string())
    );
    assert!(
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|one| days(&one["due_at"]) >= 29)
    );

    // Emptied, then put back, its date has it told again.
    let empty = json!({ "ends_on": null });
    assert_eq!(change(claire, &past, empty).await.0, 200);
    wait(&own, "31 days").await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "ALTER TABLE {TABLE} DISABLE TRIGGER USER;
         UPDATE {TABLE} SET x_ends_on = x_ends_on - 31;
         ALTER TABLE {TABLE} ENABLE TRIGGER USER"
    )))
    .execute(&own)
    .await
    .unwrap();
    retire(&db).await.unwrap();
    assert!(!is_gone(claire, &past).await);
    assert!(is_gone(claire, &soon).await);
    assert!(!is_gone(claire, &none).await && !is_gone(claire, &later).await);
    change(claire, &past, day(1000)).await;
    retire(&db).await.unwrap();
    assert!(!is_gone(claire, &past).await);
    assert_eq!(leaving(claire).await, ["Past"]);
}

#[sqlx::test(migrations = false)]
async fn a_shorter_duration_is_told_before_and_waits(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    keep_for(&recette, json!(5), Value::Null).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let old = lead(claire, "Vieux", json!({})).await;
    wait(&own, "4 years").await;
    lead(claire, "Neuf", json!({})).await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, Vec::<String>::new());
    let foreseen = |years: i64| format!("{OBJECT}/retention?years={years}");
    assert_eq!(get(claire, &foreseen(3)).await["added"], 1);
    assert_eq!(get(claire, &foreseen(5)).await["added"], 0);
    assert!((29..=30).contains(&days(&get(claire, &foreseen(3)).await["leaves_from"])));
    let other = format!("{OBJECT}/retention?years=3&from=extended.ends_on");
    assert_eq!(get(claire, &other).await["undated"], 2);

    // The same count where it goes to production, with the records of production.
    open(&recette).await;
    keep_for(&recette, json!(3), Value::Null).await;
    let version = ended_batch(&recette).await;
    let shown = get(claire, &update_of(&copy)).await;
    assert_eq!(shown["sooner"][0]["object"], LEAD, "{shown}");
    assert_eq!(shown["sooner"][0]["count"], 1);
    own.close().await;
    let input = json!({ "version": version, "choices": {} });
    let answer = claire.send("POST", &update_of(&copy), input).await;
    assert!(answer.0.is_success(), "{answer:?}");
    let done = ended(claire).await;
    assert_eq!(done["update"]["failure"], Value::Null, "{done}");
    let own = inside(&pool, "Norélia").await;
    for _ in 0..2 {
        retire(&db).await.unwrap();
    }
    assert!(!is_gone(claire, &old).await);
    assert_eq!(leaving(claire).await, ["Vieux"]);
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    assert!(is_gone(claire, &old).await);
}

#[sqlx::test(migrations = false)]
async fn one_that_fails_or_changes_stops_nobody(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, _) = sold(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let mut all = Vec::new();
    for name in ["Bloque", "Echoue", "Change", "Part"] {
        all.push(lead(claire, name, json!({})).await);
        wait(&own, "1 hour").await;
    }
    wait(&own, "3 years").await;
    retire(&db).await.unwrap();
    wait(&own, "31 days").await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION public.fail() RETURNS trigger LANGUAGE plpgsql AS
             $$ BEGIN RAISE EXCEPTION 'no'; END $$;
         CREATE TRIGGER fail BEFORE UPDATE ON {TABLE} FOR EACH ROW
             WHEN (OLD.id = '{}') EXECUTE FUNCTION public.fail()",
        all[1]
    )))
    .execute(&own)
    .await
    .unwrap();

    // The pass waits for the first one. Meanwhile, someone changes the third one.
    let mut held = own.begin().await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM {TABLE} WHERE id = '{}' FOR UPDATE",
        all[0]
    )))
    .execute(&mut *held)
    .await
    .unwrap();
    let pass = tokio::spawn({
        let db = db.clone();
        async move { retire(&db).await }
    });
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    assert!(!pass.is_finished());
    assert_eq!(
        change(claire, &all[2], json!({ "city": "Nice" })).await.0,
        200
    );
    held.commit().await.unwrap();
    pass.await.unwrap().unwrap();
    for (at, gone) in [true, false, false, true].iter().enumerate() {
        assert_eq!(is_gone(claire, &all[at]).await, *gone, "{at}");
    }
    // Whole or not at all.
    assert!(
        all_that_says(&own, "echoue@example.com")
            .await
            .contains(&TABLE.to_owned())
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP TRIGGER fail ON {TABLE}")))
        .execute(&own)
        .await
        .unwrap();
    retire(&db).await.unwrap();
    assert!(is_gone(claire, &all[1]).await);
}

#[sqlx::test(migrations = false)]
async fn a_backup_brings_nobody_back(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = sold(&db).await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let gone = lead(claire, "Partie", json!({})).await;
    wait(&own, "40 days").await;
    let other = lead(claire, "Autre", json!({})).await;
    wait(&own, "2 years 330 days").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Partie"]);
    own.close().await;
    // This makes a backup, where both are.
    open(&recette).await;
    keep_for(&recette, json!(3), json!("extended.ends_on")).await;
    keep_for(&recette, json!(3), Value::Null).await;
    recette
        .ok("PUT", SALES, crate::modules::change("Ventes et leads", &[]))
        .await;
    apply(&norelia, &copy, &recette, "erase").await;
    let backup = get(claire, BACKUPS).await[0].clone();
    let own = inside(&pool, "Norélia").await;
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    assert!(is_gone(claire, &gone).await && !is_gone(claire, &other).await);
    own.close().await;

    go_back(claire, &backup).await;
    assert!(is_gone(claire, &gone).await);
    let own = inside(&pool, "Norélia").await;
    assert_eq!(
        all_that_says(&own, "partie@example.com").await,
        Vec::<String>::new()
    );
    wait(&own, "40 days").await;
    sqlx::query("DELETE FROM kernel.announced")
        .execute(&own)
        .await
        .unwrap();
    retire(&db).await.unwrap();
    assert!(!is_gone(claire, &other).await);
    assert!(days(&get(claire, OF_LEADS).await["items"][0]["due_at"]) >= 29);
}

#[sqlx::test(migrations = false)]
async fn neither_a_copy_nor_what_has_no_duration_loses_anything(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = sold(&db).await;
    let claire = &norelia.client;
    let inside_copy = inside(&pool, "Recette").await;
    let tried = lead(&recette, "Essai", json!({})).await;
    wait(&inside_copy, "9 years").await;
    for _ in 0..2 {
        retire(&db).await.unwrap();
        wait(&inside_copy, "40 days").await;
    }
    assert!(!is_gone(&recette, &tried).await);
    inside_copy.close().await;

    // Once it is removed, the duration is gone with what was told.
    let own = inside(&pool, "Norélia").await;
    let old = lead(claire, "Ancien", json!({})).await;
    wait(&own, "3 years").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Ancien"]);
    own.close().await;
    for years in [Value::Null, json!(3)] {
        open(&recette).await;
        keep_for(&recette, years, Value::Null).await;
        apply(&norelia, &copy, &recette, "erase").await;
        let own = inside(&pool, "Norélia").await;
        wait(&own, "40 days").await;
        own.close().await;
        retire(&db).await.unwrap();
        assert!(!is_gone(claire, &old).await);
    }
    assert!(days(&get(claire, OF_LEADS).await["items"][0]["due_at"]) >= 29);

    // Its module archived, its records leave all the same.
    open(&recette).await;
    delete(&recette, SALES).await;
    apply(&norelia, &copy, &recette, "keep").await;
    let own = inside(&pool, "Norélia").await;
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    let email: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT x_email FROM {TABLE} l WHERE id = '{old}' AND anonymised_at IS NOT NULL"
    )))
    .fetch_one(&own)
    .await
    .unwrap();
    assert_eq!(email, None);
    assert_eq!(
        all_that_says(&own, "ancien@example.com").await,
        Vec::<String>::new()
    );
}

#[sqlx::test(migrations = false)]
async fn without_anything_about_people_it_is_only_archived(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = leads(&db).await;
    keep_for(&recette, json!(1), Value::Null).await;
    apply(&norelia, &copy, &recette, "erase").await;
    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let old = lead(claire, "Ancien", json!({})).await;
    wait(&own, "1 year").await;
    retire(&db).await.unwrap();
    wait(&own, "31 days").await;
    retire(&db).await.unwrap();
    let path = format!("{LEADS}/{old}");
    let shown = get(claire, &path).await;
    assert!(shown["archived_at"].is_string() && shown["anonymised_at"].is_null());
    assert_eq!(shown["extended"]["email"], "ancien@example.com");
    assert_eq!(leaving(claire).await, Vec::<String>::new());
    // It can be had back, which is an activity.
    claire
        .ok("POST", &format!("{path}/restore"), Value::Null)
        .await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, Vec::<String>::new());

    // What comes with the module belongs to it.
    let model = lead(claire, "Modèle", json!({})).await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "ALTER TABLE schemas.reference DISABLE TRIGGER USER;
         INSERT INTO schemas.reference (id, object_id, record_id, name)
         SELECT gen_random_uuid(), id, '{model}', 'Modèle' FROM schemas.objects WHERE key = 'lead';
         ALTER TABLE schemas.reference ENABLE TRIGGER USER"
    )))
    .execute(&own)
    .await
    .unwrap();
    wait(&own, "9 years").await;
    retire(&db).await.unwrap();
    assert_eq!(leaving(claire).await, ["Ancien"]);
}

/// A group is emptied whole, and what leads to the record or lists it still works.
#[sqlx::test(migrations = false)]
async fn an_emptied_record_is_still_read_everywhere(pool: PgPool) {
    let registry = registry();
    let db = db_of(&pool, &registry).await;
    let work = registry.dispatcher(db.clone());
    let (norelia, copy, recette) = ready(&db).await;
    let fields = schema_of(&recette, TABLE).await;
    let mut home = field("home", "Domicile", "object");
    home["personal"] = json!(true);
    let home = recette.ok("POST", &fields, home).await;
    let nested = format!(
        "/schemas/{}/fields",
        home["nested_schema_id"].as_str().unwrap()
    );
    for (key, label) in [("street", "Rue"), ("floor", "Étage")] {
        recette.ok("POST", &nested, field(key, label, "text")).await;
    }
    let mut number = field("number", "Numéro", "text");
    number["personal"] = json!(true);
    number["numbered"] = json!(true);
    number["numbering"] = Value::Null;
    recette.ok("POST", &fields, number).await;
    let mut link = field("lead", "Lead", "link");
    link["target"] = json!(TABLE);
    let deals = schema_of(&recette, "m_sales.deal").await;
    let link = recette.ok("POST", &deals, link).await;
    let places = ["name", "extended.email", "extended.city"];
    let places: Vec<_> = places
        .iter()
        .map(|key| information(key)[0].clone())
        .collect();
    let definition = json!({ "opens": true, "places": { "columns": places } });
    let table = add(&recette, widget("Leads", "table", LEAD, definition)).await;
    let mut report = placed(table["key"].as_str().unwrap(), &[]);
    report["key"] = json!("leads");
    report["from"] = json!(LEAD);
    let content = json!([section("main", json!([report]))]);
    save(&recette, "reports", content).await;
    assert_eq!(keep_for(&recette, json!(3), Value::Null).await.0, 200);
    apply(&norelia, &copy, &recette, "erase").await;

    let claire = &norelia.client;
    let own = inside(&pool, "Norélia").await;
    let home = json!({ "home": { "street": "12 rue Secrète", "floor": "3e" } });
    let julie = lead(claire, "Lambert", home).await;
    let deal =
        json!({ "name": "Toiture", "assigned_user_id": null, "extended": { "lead": julie } });
    let deal = claire.ok("POST", "/records/sales/deal", deal).await;
    for time in ["2 years 340 days", "31 days"] {
        wait(&own, time).await;
        retire(&db).await.unwrap();
    }
    assert!(is_gone(claire, &julie).await);
    assert_eq!(all_that_says(&own, "Secrète").await, Vec::<String>::new());
    let shown = get(claire, &format!("{LEADS}/{julie}")).await;
    assert!(shown["extended"]["home"].is_null(), "{shown}");
    // The CRM gives a number to those that lack one, but not to this one again.
    work.run_pending().await.unwrap();
    let shown = get(claire, &format!("{LEADS}/{julie}")).await;
    assert!(shown["extended"]["number"].is_null(), "{shown}");

    // What leads to it still has its name, and can be changed.
    let path = format!("/records/sales/deal/{}", id(&deal));
    let shown = get(claire, &path).await;
    assert_eq!(shown["extended"]["lead"], json!(julie));
    let names = format!("/schemas/links/{TABLE}?ids={julie}&field={}", id(&link));
    let names = get(claire, &names).await.to_string();
    assert!(names.contains("Lambert"), "{names}");
    let record =
        json!({ "name": "Toiture 2", "assigned_user_id": null, "extended": shown["extended"] });
    let input = json!({ "version": shown["version"], "record": record });
    claire.ok("PUT", &path, input).await;
    for path in [
        "/widgets/screens/reports/data/leads".to_owned(),
        "/widgets/screens/reports/page".to_owned(),
        format!("/views/{LEAD}?columns=email,city"),
        format!("{LEADS}?archived=true"),
        format!("{LEADS}/{julie}/history"),
    ] {
        get(claire, &path).await;
    }
}
