//! Contacts, and the accounts they work with.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client};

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
    let client = client(&pool, &app(&pool).await, "Tenant").await;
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
    let expected = json!([
        { "account_id": second, "name": "acier", "job_title": null },
        { "account_id": first, "name": "Zinc", "job_title": "Gérante" },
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
    let client = client(&pool, &app(&pool).await, "Tenant").await;
    let schema = client
        .ok("PUT", "/schemas/tables/contacts", Value::Null)
        .await;
    let fields = format!("/schemas/{}/fields", schema["id"].as_str().unwrap());
    let lang = json!({ "key": "lang", "label": "Langue", "type": "text" });
    client.ok("POST", &fields, lang).await;

    let id = client.contact("Diallo", None).await;
    let path = format!("/contacts/{id}");
    let contact = json!({
        "first_name": " Awa ", "last_name": "Diallo", "email": "Awa@Example.com",
        "phone": "+33 (0)1 02-03", "mobile": "06.11.22", "extended": { "lang": "wolof" }
    });
    let update = |version: i32| json!({ "version": version, "contact": contact });
    let saved = client.ok("PUT", &path, update(1)).await;
    assert_eq!(saved["first_name"], "Awa");
    assert_eq!(saved["email"], "awa@example.com");
    assert_eq!(saved["version"], 2);
    assert_eq!(saved["extended"], json!({ "lang": "wolof" }));
    assert_eq!(client.status("PUT", &path, update(1)).await, 409);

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

    for (field, value) in [("last_name", " "), ("email", "awa")] {
        let mut contact = contact.clone();
        contact[field] = json!(value);
        let body = json!({ "version": 2, "contact": contact });
        let (status, body) = client.send("PUT", &path, body).await;
        assert_eq!(status, 422);
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.starts_with(&format!("{field} : ")), "{message}");
    }

    client
        .ok("POST", &format!("{path}/archive"), Value::Null)
        .await;
    assert_eq!(client.found("").await, ["Zed"]);
    assert_eq!(client.found("archived=true").await, ["Diallo"]);
}

#[sqlx::test(migrations = false)]
async fn tenants_do_not_share_contacts(pool: PgPool) {
    let app = app(&pool).await;
    let one = client(&pool, &app, "One").await;
    let two = client(&pool, &app, "Two").await;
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
    let app = app(&pool).await;
    let client = client(&pool, &app, "Tenant").await;
    let account = client.create("ACME", None).await;
    let id = client.contact("Diallo", Some((&account, "Gérante"))).await;

    let role = json!({ "name": "Contacts", "permissions": ["contacts.read", "contacts.write"] });
    let role = client.ok("POST", "/roles", role).await;
    let invitation = json!({ "email": "paul@example.com", "role_id": role["id"] });
    let invitation = client.ok("POST", "/users/invitations", invitation).await;
    let body = json!({ "token": invitation["token"], "password": "a long enough password", "name": "Paul" });
    let session = client.ok("POST", "/auth/invitation", body).await;
    let tenant: uuid::Uuid = sqlx::query_scalar("SELECT id FROM kernel.tenants")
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
    // The history does not say more.
    let history = paul
        .ok("GET", &format!("{path}/history"), Value::Null)
        .await;
    assert!(!history.to_string().contains(&account), "{history}");
}

#[sqlx::test(migrations = false)]
async fn an_account_has_no_phone_any_more(pool: PgPool) {
    let client = client(&pool, &app(&pool).await, "Tenant").await;
    let body = json!({ "name": "ACME", "status": "prospect", "phone": "01" });
    let status = client.status("POST", "/accounts", body).await;
    assert!((400..500).contains(&status));
}
