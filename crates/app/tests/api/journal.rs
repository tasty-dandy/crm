//! The journal: all that happened in a tenant, for its administrators.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Client, app, client, client as client_of, db, inside};

const PASSWORD: &str = "a long enough password";

async fn read(client: &Client, query: &str) -> Vec<Value> {
    let events = client
        .ok("GET", &format!("/events{query}"), Value::Null)
        .await;
    events.as_array().unwrap().clone()
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .map(|event| event["event"].as_str().unwrap())
        .collect()
}

/// The latest event of a kind, opened.
async fn detail(client: &Client, event: &str) -> Value {
    let found = read(client, &format!("?event={event}&limit=1")).await;
    let id = found[0]["id"].as_str().unwrap();
    client
        .ok("GET", &format!("/events/{id}"), Value::Null)
        .await
}

#[sqlx::test(migrations = false)]
async fn the_journal_tells_all_that_happened(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let other = client_of(&db, &app, "Other").await;
    let elsewhere = other.create("Elsewhere", None).await;

    let account = client.create("Kerven", None).await;
    let new = json!({ "contact": { "first_name": "Anne", "last_name": "Riou" } });
    let contact = client.ok("POST", "/contacts", new).await;
    let contact = contact["id"].as_str().unwrap();
    let link = json!({ "account_id": account, "job_title": "Directrice" });
    client
        .ok("POST", &format!("/contacts/{contact}/accounts"), link)
        .await;
    client
        .ok("POST", &format!("/accounts/{account}/archive"), Value::Null)
        .await;
    let roles = client.ok("GET", "/roles", Value::Null).await;
    let new = json!({ "email": "a@b.test", "role_id": roles[0]["id"] });
    client.ok("POST", "/users/invitations", new).await;

    // What the system database holds is there too, in order.
    let all = read(&client, "").await;
    assert_eq!(
        kinds(&all)[..5],
        [
            "invitation.created",
            "account.archived",
            "contact.account_added",
            "contact.created",
            "account.created",
        ]
    );
    assert_eq!(kinds(&all).last(), Some(&"tenant.created"));
    assert!(!format!("{all:?}").contains(&elsewhere));
    assert_eq!(all[0]["title"], "a@b.test");
    assert_eq!(all[1]["title"], "Kerven");
    assert_eq!(all[2]["title"], "Anne Riou");
    assert_eq!(all[2]["event_names"]["fr"], "Ajout d'un compte");
    assert_eq!(all[2]["actor"], "token:test");
    assert_eq!(all[2]["handling"], Value::Null);

    // One page after the other, whichever database each event comes from.
    let mut pages = read(&client, "?limit=2").await;
    while pages.len() < all.len() {
        let last = pages.last().unwrap()["id"].as_str().unwrap().to_owned();
        let page = read(&client, &format!("?limit=2&before={last}")).await;
        assert!(!page.is_empty());
        pages.extend(page);
    }
    assert_eq!(pages, all);

    // Filters, with pages.
    assert_eq!(
        kinds(&read(&client, "?object=account&actor=token:test&days=7").await),
        ["account.archived", "account.created"]
    );
    let last = all[1]["id"].as_str().unwrap();
    let next = read(&client, &format!("?object=account&before={last}")).await;
    assert_eq!(kinds(&next), ["account.created"]);
    assert_eq!(
        read(&client, "?event=account.updated").await,
        [] as [Value; 0]
    );
    assert_eq!(
        client.status("GET", "/events?limit=0", Value::Null).await,
        422
    );
    assert_eq!(
        client.status("GET", "/events?days=0", Value::Null).await,
        422
    );

    let added = detail(&client, "contact.account_added").await;
    let changes = added["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0]["part"]["fr"], "Comptes");
    assert_eq!(changes[0]["names"]["fr"], "Compte");
    assert_eq!(changes[0]["before"], Value::Null);
    assert_eq!(changes[0]["after_title"], "Kerven");
    assert_eq!(changes[1]["after"], "Directrice");
    assert_eq!(
        added["tables"],
        json!([{ "table": "contacts.links", "action": "insert", "count": 1 }])
    );

    // Nothing else than what is declared.
    let invited = detail(&client, "invitation.created").await;
    let told = invited.to_string();
    assert!(!told.contains("hash"), "{told}");
    let role = &invited["changes"][1];
    assert_eq!(
        (&role["key"], &role["names"]["fr"]),
        (&json!("role_id"), &json!("Rôle"))
    );
    assert_eq!(role["after_title"], roles[0]["name"]);

    // An event of someone else does not exist.
    let id = all[1]["id"].as_str().unwrap();
    assert_eq!(
        other
            .status("GET", &format!("/events/{id}"), Value::Null)
            .await,
        404
    );
    assert_eq!(
        other
            .status("GET", &format!("/events?before={id}"), Value::Null)
            .await,
        404
    );
    let id = all[0]["id"].as_str().unwrap();
    assert_eq!(
        other
            .status("GET", &format!("/events/{id}"), Value::Null)
            .await,
        404
    );

    let counts = client.ok("GET", "/events/counts", Value::Null).await;
    assert_eq!(counts["account.created"], 1);
    assert_eq!(counts["account.updated"], Value::Null);

    // What the last one held, as given to what reacts to it.
    let example = "/events/catalogue/contact.account_added";
    let example = client.ok("GET", example, Value::Null).await;
    let content = &example["content"];
    assert_eq!(content["id"], example["id"]);
    assert_eq!(content["name"], "contact.account_added");
    assert_eq!(content["state"]["last_name"], "Riou");
    let about = json!([{ "type": "account", "id": account }]);
    assert_eq!(content["related"], about);
    let never = "/events/catalogue/account.updated";
    assert_eq!(client.ok("GET", never, Value::Null).await, Value::Null);
    // Nothing reacts to the second one.
    for unknown in ["account.vanished", "invitation.created"] {
        let path = format!("/events/catalogue/{unknown}");
        assert_eq!(client.status("GET", &path, Value::Null).await, 404);
    }
}

#[sqlx::test(migrations = false)]
async fn the_journal_names_people_and_what_is_gone(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let client = client(&db, &app, "Tenant").await;
    let roles = client.ok("GET", "/roles", Value::Null).await;
    let admin = roles.as_array().unwrap().iter();
    let admin = admin.clone().find(|role| role["is_admin"] == true).unwrap();
    let new = json!({ "email": "ada@b.test", "role_id": admin["id"] });
    let invitation = client.ok("POST", "/users/invitations", new).await;
    let accept = json!({ "token": invitation["token"], "name": "Ada", "password": PASSWORD });
    let session = client.ok("POST", "/auth/invitation", accept).await;
    let ada = Client {
        app: client.app.clone(),
        token: session["token"].as_str().unwrap().to_owned(),
        tenant: session["tenants"][0]["id"].as_str().map(str::to_owned),
    };
    let new = json!({ "labels": { "fr": "Bois" }, "parent_id": null });
    let industries = ada.ok("POST", "/accounts/industries", new).await;
    let industry = industries[0]["id"].as_str().unwrap();
    ada.ok(
        "DELETE",
        &format!("/accounts/industries/{industry}"),
        Value::Null,
    )
    .await;

    let events = read(&ada, "?object=industry").await;
    assert_eq!(kinds(&events), ["industry.deleted", "industry.added"]);
    assert_eq!(events[0]["title"], json!({ "fr": "Bois" }));
    assert_eq!(events[0]["actor_name"], "Ada");
    // Named after the person.
    let access = read(&ada, "?object=access").await;
    assert_eq!(access[0]["title"], "Ada");

    let authors = ada.ok("GET", "/events/authors", Value::Null).await;
    let user = format!("user:{}", session["user"]["id"].as_str().unwrap());
    assert!(
        authors
            .as_array()
            .unwrap()
            .contains(&json!({ "actor": user, "name": "Ada" })),
        "{authors}"
    );

    // Older than the catalogue: told with what is known.
    let tenant = inside(&pool, "Tenant").await;
    sqlx::query(
        "INSERT INTO kernel.events (actor, kind, version, entity_id, operation_id, tracking_id)
         VALUES ('system:old', 'invoice.paid', 1, gen_random_uuid(), gen_random_uuid(), 0)",
    )
    .execute(&tenant)
    .await
    .unwrap();
    let old = read(&ada, "?actor=system&limit=1").await;
    assert_eq!(old[0]["event"], "invoice.paid");
    assert_eq!(old[0]["event_names"], Value::Null);
    assert_eq!(old[0]["title"], Value::Null);
    let old = detail(&ada, "invoice.paid").await;
    assert_eq!((&old["changes"], &old["tables"]), (&json!([]), &json!([])));
}
