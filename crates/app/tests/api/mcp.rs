//! What an agent does by MCP: the same calls as the programs, with the same rights.

use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::access_profiles::bob;
use crate::api_keys::{key, profile};
use crate::common::{Client, app, db};
use crate::objects::id;
use crate::users::tenant;

/// The status, and the answer to a message of the protocol.
async fn send(client: &Client, message: Value) -> (u16, Value) {
    let request = Request::post("/api/v1/mcp")
        // That of the CRM, as in production: not only the machine that it runs on.
        .header("host", "crm.example.com")
        .header("authorization", format!("Bearer {}", client.token))
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json")
        .header("mcp-protocol-version", "2025-06-18")
        .body(Body::from(message.to_string()))
        .unwrap();
    let response = client.app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn ask(client: &Client, method: &str, params: Value) -> Value {
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let (status, answer) = send(client, message).await;
    assert_eq!(status, 200, "{method}: {answer}");
    answer
}

/// What a tool answers, and whether it is refused.
async fn call(client: &Client, tool: &str, arguments: Value) -> (bool, Value) {
    let params = json!({ "name": tool, "arguments": arguments });
    let answer = ask(client, "tools/call", params).await;
    let result = &answer["result"];
    // Those that only read the text have the same.
    let text = result["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    assert_eq!(text, result["structuredContent"]);
    (result["isError"] == true, text)
}

pub async fn done(client: &Client, tool: &str, arguments: Value) -> Value {
    let (refused, answer) = call(client, tool, arguments).await;
    assert!(!refused, "{tool}: {answer}");
    answer
}

pub async fn refused(client: &Client, tool: &str, arguments: Value) -> Value {
    let (refused, answer) = call(client, tool, arguments).await;
    assert!(refused, "{tool}: {answer}");
    answer["error"].clone()
}

#[sqlx::test(migrations = false)]
async fn an_agent_finds_a_view_and_opens_a_record(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let me = ada.ok("GET", "/auth/me", Value::Null).await["user"]["id"].clone();
    let all = profile(&ada, "All", &["accounts.read"]).await;
    let (agent, _) = key(&ada, "Claude", &all).await;
    for (name, status, owner) in [
        ("Durand", "customer", &me),
        ("Atelier", "customer", &Value::Null),
        ("Zinc", "prospect", &Value::Null),
    ] {
        let input = json!({ "name": name, "status": status, "assigned_user_id": owner });
        let account = ada.ok("POST", "/accounts", input).await;
        let address = json!({ "kind": "billing", "line1": "1 quai", "country": "FR",
            "city": format!("{name}-sur-Mer") });
        let path = format!("/accounts/{}/addresses", id(&account));
        ada.ok("POST", &path, address).await;
    }

    let client = json!({ "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": { "name": "test", "version": "1" } });
    let hello = ask(&agent, "initialize", client).await;
    let about = hello["result"]["instructions"].as_str().unwrap();
    assert!(about.contains("Start with `list_views`"), "{about}");
    let listed = ask(&agent, "tools/list", json!({})).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|tool| &tool["name"]).collect();
    let expected = [
        "list_views",
        "describe_view",
        "read_view",
        "open_record",
        "call_action",
    ];
    assert_eq!(names, expected);
    // Nothing of the company is where the agent reads what to do.
    assert!(!listed.to_string().contains("Durand"));

    // « Which of my customers have nobody in charge? »
    let views = done(&agent, "list_views", json!({})).await;
    assert_eq!(views["views"][0]["label"], "Comptes");
    let view = &views["views"][0]["name"];
    let described = done(&agent, "describe_view", json!({ "view": view })).await;
    assert_eq!(described["filters"][1]["name"], "status");
    let asked = json!({ "view": view, "filters": { "status": "customer" } });
    let read = done(&agent, "read_view", asked).await;
    assert_eq!(read["total"], 2);
    // The same as the other programs.
    let path = "/v1/views/accounts/records?status=customer";
    assert_eq!(read, agent.ok("GET", path, Value::Null).await);
    let records = read["records"].as_array().unwrap();
    let mut alone = records
        .iter()
        .filter(|one| one["values"]["assigned_user_id"].is_null());
    let first = alone.next().unwrap();
    assert_eq!(first["values"]["name"], "Atelier");
    assert!(alone.next().is_none());

    // « What is its address? »
    let asked = json!({ "view": view, "key": first["key"] });
    let opened = done(&agent, "open_record", asked).await;
    assert_eq!(opened["name"], "Atelier");
    assert!(opened.to_string().contains("Atelier-sur-Mer"));
    let sections = opened["sections"].as_array().unwrap();
    let section = sections
        .iter()
        .find(|one| one.to_string().contains("sur-Mer"));
    let asked = json!({ "view": view, "key": first["key"],
        "section": section.unwrap()["name"], "offset": 1 });
    let rest = done(&agent, "open_record", asked).await;
    assert_eq!(rest["sections"].as_array().unwrap().len(), 1);
    assert_eq!(rest["sections"][0]["lines"], json!([]));
    assert_eq!(rest["sections"][0]["total"], 1);
}

#[sqlx::test(migrations = false)]
async fn what_is_refused_tells_an_agent_what_exists(pool: PgPool) {
    let db = db(&pool).await;
    let app = app(&db);
    let (_, ada) = tenant(&db, &app, "Tenant", "ada@example.com").await;
    let permissions = ["accounts.read", "contacts.read", "api.create_key"];
    let (bob, role) = bob(&ada, &permissions).await;
    let both = profile(&bob, "Both", &["accounts.read", "contacts.read"]).await;
    let (agent, shown) = key(&bob, "Claude", &both).await;

    let asked = |filters: Value| json!({ "view": "accounts", "filters": filters });
    let error = refused(&agent, "read_view", asked(json!({ "statut": "x" }))).await;
    assert_eq!(error["reason"], "unknown_filter");
    assert_eq!(error["field"], "statut");
    assert!(
        error["known"]
            .as_array()
            .unwrap()
            .contains(&json!("status"))
    );
    let error = refused(&agent, "read_view", asked(json!({ "status": "client" }))).await;
    assert_eq!(error["known"], json!(["prospect", "customer", "inactive"]));
    let error = refused(
        &agent,
        "read_view",
        json!({ "view": "accounts", "page": 2 }),
    )
    .await;
    let detail = error["detail"].as_str().unwrap();
    assert!(detail.contains("`page`") && detail.contains("`offset`"));
    let error = refused(&agent, "describe_view", json!({ "view": "deals" })).await;
    assert_eq!(error["reason"], "unknown_view");
    let unknown = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "delete_all", "arguments": {} } });
    let (_, answer) = send(&agent, unknown).await;
    let message = answer["error"]["message"].as_str().unwrap();
    assert!(message.contains("list_views"), "{message}");

    // What its owner no longer sees is not there any more.
    let views = async || {
        let all = done(&agent, "list_views", json!({})).await;
        all["views"].as_array().unwrap().len()
    };
    assert_eq!(views().await, 2);
    let less = json!({ "name": "Bob", "permissions": ["accounts.read", "api.create_key"] });
    ada.ok("PUT", &role, less).await;
    assert_eq!(views().await, 1);
    let error = refused(&agent, "read_view", json!({ "view": "contacts" })).await;
    assert_eq!(error["reason"], "unknown_view");

    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    bob.ok(
        "DELETE",
        &format!("/connections/{}", id(&shown)),
        Value::Null,
    )
    .await;
    assert_eq!(send(&agent, list.clone()).await.0, 401);
    let nobody = Client {
        app: agent.app.clone(),
        token: String::new(),
        tenant: None,
    };
    assert_eq!(send(&nobody, list).await.0, 401);
}
