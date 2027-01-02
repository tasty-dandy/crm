//! Contacts, and the accounts they work with.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, db};

impl Client {
    async fn contact(&self, last_name: &str, account: Option<(&str, &str)>) -> String {
        let account =
            account.map(|(id, job_title)| json!({ "account_id": id, "job_title": job_title }));
        let body = json!({ "contact": { "last_name": last_name }, "account": account });
        let contact = self.ok("POST", "/contacts", body).await;
        contact["id"].as_str().unwrap().to_owned()
    }

    /// Last names of the contacts found.
    async fn found(&self, query: &str) -> Vec<String> {
        let page = self
            .ok("GET", &format!("/contacts?{query}"), Value::Null)
            .await;
        let items = page["items"].as_array().unwrap();
        assert_eq!(page["total"], items.len());
        items
            .iter()
            .map(|item| item["last_name"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[sqlx::test(migrations = false)]
async fn a_person_works_with_several_accounts(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let (first, second) = (
        client.create("Zinc", None).await,
        client.create("acier", None).await,
    );
    let id = client.contact("Diallo", Some((&first, "Gérante"))).await;
    client.contact("Autre", None).await;
    let path = format!("/contacts/{id}");
    let links = format!("{path}/accounts");
    let link = |account: &str| json!({ "account_id": account, "job_title": "  " });
    assert_eq!(client.status("POST", &links, link(&second)).await, 204);

    let detail = client.ok("GET", &path, Value::Null).await;
    let link_id = |at: usize| detail["accounts"][at]["link_id"].as_str().unwrap();
    assert_ne!(link_id(0), link_id(1));
    let expected = json!([
        { "link_id": link_id(0), "account_id": second, "name": "acier", "job_title": null, "extended": {},
          "specializations": [] },
        { "link_id": link_id(1), "account_id": first, "name": "Zinc", "job_title": "Gérante", "extended": {},
          "specializations": [] },
    ]);
    assert_eq!(detail["accounts"], expected);
    let page = client
        .ok("GET", "/contacts?search=diallo", Value::Null)
        .await;
    assert_eq!(page["items"][0]["accounts"], expected);
    assert_eq!(
        client.found(&format!("account_id={second}")).await,
        ["Diallo"]
    );

    // Only once per account, and only to those of the tenant.
    let (status, body) = client.send("POST", &links, link(&second)).await;
    assert_eq!(status, 409, "{body}");
    let unknown = uuid::Uuid::now_v7().to_string();
    assert_eq!(client.status("POST", &links, link(&unknown)).await, 422);

    let of_first = format!("{links}/{first}");
    let director = json!({ "job_title": "Directrice" });
    assert_eq!(client.status("PUT", &of_first, director.clone()).await, 204);
    assert_eq!(client.status("PUT", &of_first, director).await, 204);
    assert_eq!(client.status("DELETE", &of_first, Value::Null).await, 204);
    assert_eq!(client.status("DELETE", &of_first, Value::Null).await, 404);

    let history = client
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    let kinds: Vec<&str> = history
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "contact.account_removed",
            "contact.account_updated",
            "contact.account_added",
            "contact.created"
        ]
    );
    let created = history[3]["occurred_at"].as_str().unwrap();
    let past = client
        .ok("GET", &format!("{path}?at={created}"), Value::Null)
        .await;
    assert_eq!(past["accounts"], json!([expected[1]]));
}

#[sqlx::test(migrations = false)]
async fn contacts_are_edited_and_found(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let schema = client
        .ok("PUT", "/schemas/tables/contacts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let lang = json!({ "key": "lang", "labels": { "fr": "Langue" }, "type": "text" });
    client.ok("POST", &fields, lang).await;

    let id = client.contact("Diallo", None).await;
    let path = format!("/contacts/{id}");
    let contact = json!({
        "first_name": " Awa ", "last_name": "Diallo", "extended": { "lang": "wolof" }
    });
    let update = |version: i32| json!({ "version": version, "contact": contact });
    let saved = client.ok("PUT", &path, update(1)).await;
    assert_eq!(saved["first_name"], "Awa");
    assert_eq!(saved["version"], 2);
    assert_eq!(saved["extended"], json!({ "lang": "wolof" }));
    assert_eq!(client.status("PUT", &path, update(1)).await, 409);

    for (channel, kind, value) in [
        ("emails", "work", "Awa@Example.com"),
        ("phones", "landline", "+33 (0)1 02-03"),
        ("phones", "mobile", "06.11.22"),
    ] {
        let reach = json!({ "kind": kind, "value": value });
        client.ok("POST", &format!("{path}/{channel}"), reach).await;
    }
    client.contact("Zed", None).await;
    for query in [
        "search=awa%20diallo",
        "search=Diallo%20Awa",
        "search=AWA@",
        "search=0102",
        "search=06%2011%2022",
    ] {
        assert_eq!(client.found(query).await, ["Diallo"], "{query}");
    }
    assert_eq!(client.found("").await, ["Diallo", "Zed"]);
    assert!(client.found("search=()").await.is_empty());

    let mut nameless = contact.clone();
    nameless["last_name"] = json!(" ");
    let body = json!({ "version": 2, "contact": nameless });
    let (status, body) = client.send("PUT", &path, body).await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["field"], "last_name");

    client
        .ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    assert_eq!(client.found("").await, ["Zed"]);
    assert_eq!(client.found("archived=true").await, ["Diallo"]);
}

#[sqlx::test(migrations = false)]
async fn tenants_do_not_share_contacts(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let one = client(&db, &app, "One").await;
    let two = client(&db, &app, "Two").await;
    let account = one.create("ACME", None).await;
    let id = one.contact("Diallo", Some((&account, "Gérante"))).await;
    assert!(two.found("").await.is_empty());
    let path = format!("/contacts/{id}");
    assert_eq!(two.status("GET", &path, Value::Null).await, 404);
    let theirs = two.contact("Petit", None).await;
    let link = json!({ "account_id": account });
    let links = format!("/contacts/{theirs}/accounts");
    assert_eq!(two.status("POST", &links, link).await, 422);
}

#[sqlx::test(migrations = false)]
async fn accounts_stay_hidden_from_those_who_may_not_see_them(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let account = client.create("ACME", None).await;
    let id = client.contact("Diallo", Some((&account, "Gérante"))).await;

    let rights = ["contacts.read", "contacts.write"];
    let profile = client.profile("Contacts", &rights).await;
    let invitation = json!({ "email": "paul@example.com", "profile_id": profile["id"] });
    let invitation = client.ok("POST", "/users/invitations", invitation).await;
    let body = json!({ "token": invitation["token"], "password": "a long enough password", "name": "Paul" });
    let session = client.ok("POST", "/auth/invitation", body).await;
    let tenant: uuid::Uuid = sqlx::query_scalar("SELECT id FROM system.tenants")
        .fetch_one(&pool)
        .await
        .unwrap();
    let paul = Client {
        app,
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: Some(tenant.to_string()),
    };

    let path = format!("/contacts/{id}");
    let detail = paul.ok("GET", &path, Value::Null).await;
    assert_eq!(detail["accounts"], json!([]));
    let page = paul.ok("GET", "/contacts", Value::Null).await;
    assert_eq!(page["items"][0]["accounts"], json!([]));
    let filtered = format!("/contacts?account_id={account}");
    assert_eq!(paul.status("GET", &filtered, Value::Null).await, 403);
    let link = json!({ "account_id": account });
    let links = format!("{path}/accounts");
    assert_eq!(paul.status("POST", &links, link.clone()).await, 403);
    let new = json!({ "contact": { "last_name": "Petit" }, "account": link });
    assert_eq!(paul.status("POST", "/contacts", new).await, 403);
    // Events and their failures are for administrators.
    let event = format!("/events/{id}");
    for path in [
        "/events",
        "/events/authors",
        "/events/counts",
        "/events/catalogue",
        "/events/failures",
        &event,
    ] {
        assert_eq!(paul.status("GET", path, Value::Null).await, 403);
    }
    let retry = format!("/events/failures/{id}/retry");
    assert_eq!(paul.status("POST", &retry, Value::Null).await, 403);
    // The history does not say more.
    let history = paul
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    assert!(!history.to_string().contains(&account), "{history}");
}

#[sqlx::test(migrations = false)]
async fn an_account_has_no_phone_any_more(pool: PgPool) {
    let db = db(&pool).await;
    let client = client(&db, &app(&db), "Tenant").await;
    let body = json!({ "name": "ACME", "status": "prospect", "phone": "01" });
    let status = client.status("POST", "/accounts", body).await;
    assert!((400..500).contains(&status));
}

/// Types and values, in the order given.
fn reaches(list: &Value) -> Vec<(&str, &str)> {
    let text = |value: &Value| value.as_str().unwrap().to_owned().leak() as &str;
    let list = list.as_array().unwrap().iter();
    list.map(|r| (text(&r["kind"]), text(&r["value"])))
        .collect()
}

#[sqlx::test(migrations = false)]
async fn a_person_has_several_emails_and_phones(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let email = |kind: &str, value: &str| json!({ "kind": kind, "value": value });
    let new = |emails: Value| {
        json!({
            "contact": { "last_name": "Diallo" }, "emails": emails,
            "phones": [email("other", "03"), email("mobile", "06"), email("mobile", "07")],
        })
    };
    for (emails, status, field) in [
        (
            json!([email("work", "a@b.c"), email("work", "a")]),
            422,
            "emails[1].value",
        ),
        (
            json!([email("work", "a@b.c"), email("other", "A@b.c")]),
            409,
            "emails[1].value",
        ),
        (json!([email("mobile", "a@b.c")]), 422, "emails[0].kind"),
        (json!([email("work", " ")]), 422, "emails[0].value"),
    ] {
        let (found, body) = client.send("POST", "/contacts", new(emails)).await;
        assert_eq!(found, status, "{body}");
        assert_eq!(body["error"]["field"], field);
    }
    assert!(client.found("").await.is_empty());
    let emails = json!([email("personal", "Me@home.test"), email("work", "a@b.c")]);
    let contact = client.ok("POST", "/contacts", new(emails)).await;
    let path = format!("/contacts/{}", contact["id"].as_str().unwrap());

    // In the order of the types, then of the additions.
    let detail = client.ok("GET", &path, Value::Null).await;
    let expected = [("work", "a@b.c"), ("personal", "me@home.test")];
    assert_eq!(reaches(&detail["emails"]), expected);
    let phones = [("mobile", "06"), ("mobile", "07"), ("other", "03")];
    assert_eq!(reaches(&detail["phones"]), phones);
    let page = client.ok("GET", "/contacts", Value::Null).await;
    assert_eq!(page["items"][0]["emails"][0]["value"], "a@b.c");
    assert_eq!(reaches(&page["items"][0]["phones"]), phones);

    let one = |channel: &str| {
        let id = detail[channel][0]["id"].as_str().unwrap();
        format!("{path}/{channel}/{id}")
    };
    let work = one("emails");
    let taken = email("work", "ME@home.test");
    assert_eq!(client.status("PUT", &work, taken.clone()).await, 409);
    let emails = format!("{path}/emails");
    assert_eq!(client.status("POST", &emails, taken).await, 409);
    // The second time changes nothing.
    for _ in 0..2 {
        client.ok("PUT", &work, email("other", "x@y.z")).await;
    }
    client.ok("DELETE", &one("phones"), Value::Null).await;
    let gone = client.status("DELETE", &one("phones"), Value::Null).await;
    assert_eq!(gone, 404);
    let now = client.ok("GET", &path, Value::Null).await;
    let expected = [("personal", "me@home.test"), ("other", "x@y.z")];
    assert_eq!(reaches(&now["emails"]), expected);
    assert_eq!(reaches(&now["phones"]), phones[1..]);

    let events = client
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    let events = events.as_array().unwrap();
    let kinds: Vec<&str> = events.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    let expected = [
        "contact.phone_removed",
        "contact.email_updated",
        "contact.created",
    ];
    assert_eq!(kinds, expected);
    assert_eq!(events[1]["changes"][0]["before"]["value"], "a@b.c");
    let created = events[2]["occurred_at"].as_str().unwrap();
    let past = client
        .ok("GET", &format!("{path}?at={created}"), Value::Null)
        .await;
    assert_eq!(past, detail);

    // Nobody reaches them through another contact, or from another tenant.
    let other = client.contact("Zed", None).await;
    let crossed = work.replace(path.trim_start_matches("/contacts/"), &other);
    let body = email("work", "x@y.z");
    assert_eq!(client.status("PUT", &crossed, body.clone()).await, 404);
    let two = crate::common::client(&db, &app, "Two").await;
    assert_eq!(two.status("PUT", &work, body.clone()).await, 404);
    assert_eq!(two.status("POST", &emails, body).await, 404);
    assert_eq!(two.status("DELETE", &work, Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn emails_and_phones_have_their_own_types(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let labels = async |list: &str| -> Vec<String> {
        let types = client.ok("GET", list, Value::Null).await;
        let types = types.as_array().unwrap().iter();
        types
            .filter(|t| t["archived_at"].is_null())
            .map(|t| t["labels"]["fr"].as_str().unwrap().to_owned())
            .collect()
    };
    const EMAILS: &str = "/contacts/email-types";
    const PHONES: &str = "/contacts/phone-types";
    assert_eq!(
        labels(EMAILS).await,
        ["Professionnel", "Personnel", "Autre"]
    );
    assert_eq!(labels(PHONES).await, ["Mobile", "Fixe", "Autre"]);

    let types = client
        .ok("POST", PHONES, json!({ "labels": { "fr": "Standard" } }))
        .await;
    assert_eq!(labels(PHONES).await.last().unwrap(), "Standard");
    assert_eq!(labels(EMAILS).await.len(), 3);

    let id = client.contact("Diallo", None).await;
    let phones = format!("/contacts/{id}/phones");
    let phone = json!({ "kind": "standard", "value": "01" });
    let phone = client.ok("POST", &phones, phone).await;
    let standard = format!("{PHONES}/{}", types[3]["id"].as_str().unwrap());
    client
        .ok("POST", &format!("{standard}/archive"), Value::Null)
        .await;
    // Kept by the phone that has it, no longer given to another.
    let another = json!({ "kind": "standard", "value": "02" });
    assert_eq!(client.status("POST", &phones, another.clone()).await, 422);
    let phone = format!("{phones}/{}", phone["id"].as_str().unwrap());
    client.ok("PUT", &phone, another).await;
    client.ok("DELETE", &phone, Value::Null).await;
    // Nothing has it any more: it is still not deleted.
    assert_eq!(client.status("DELETE", &standard, Value::Null).await, 405);
}
