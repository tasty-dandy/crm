//! Fields that name members of the company, or its teams.

use serde_json::{Value, json};
use sqlx::PgPool;

use crate::backups::{join, join_as};
use crate::common::{Client, app, db};
use crate::modules::{refusal, why};
use crate::objects::{DEALS, close, field, id, ready, schema_of};
use crate::removal::get;
use crate::users::tenant;
use crate::views::{program, read};

fn people(key: &str, label: &str, target: &str) -> Value {
    let mut field = field(key, label, "link");
    field["target"] = json!(target);
    field["multiple"] = json!(true);
    field
}

/// It opens its records to them.
fn opening(mut field: Value) -> Value {
    field["opens_record"] = json!(true);
    field
}

/// The same without what never changes.
fn update(mut field: Value) -> Value {
    field.as_object_mut().unwrap().remove("key");
    field["required"] = json!(false);
    field["position"] = json!(0);
    field
}

async fn me(client: &Client) -> Value {
    get(client, "/auth/me").await["user"]["id"].clone()
}

/// Their names, in the order of the page.
async fn listed(client: &Client, path: &str) -> Vec<String> {
    let found = get(client, path).await;
    let all = found["items"].as_array().or(found.as_array()).unwrap();
    let all = all.iter().map(|one| one["name"].as_str().unwrap());
    all.map(str::to_owned).collect()
}

async fn add(client: &Client, name: &str, extended: Value) -> String {
    let account = json!({ "name": name, "status": "customer", "extended": extended });
    let made = client.ok("POST", "/accounts", account).await;
    format!("/accounts/{}", id(&made))
}

async fn save(client: &Client, path: &str, extended: Value) -> (axum::http::StatusCode, Value) {
    let now = get(client, path).await;
    let account = json!({ "name": now["name"], "status": now["status"],
                          "assigned_user_id": now["assigned_user_id"], "extended": extended });
    let body = json!({ "version": now["version"], "account": account });
    client.send("PUT", path, body).await
}

/// Ada is an administrator. Hugo and Lea are in the team « Ventes », Max is in « Support »:
/// each one of them only sees their own accounts.
struct Company {
    ada: Client,
    hugo: Client,
    lea: Client,
    max: Client,
    /// Of Ada, Hugo, Lea and Max.
    ids: [Value; 4],
    sales: Value,
    support: Value,
    /// Of the fields of the accounts.
    fields: String,
}

async fn company(db: &crm_kernel::Db) -> Company {
    let app = app(db);
    let (_, ada) = tenant(db, &app, "Tenant", "ada@example.com").await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write", "accounts.read"],
                       "scopes": { "accounts.read": "own" } });
    let role = ada.ok("POST", "/roles", role).await;
    let mut teams = Vec::new();
    for name in ["Ventes", "Support"] {
        let team = ada.ok("POST", "/teams", json!({ "name": name })).await;
        let profile = json!({ "name": name, "role_id": role["id"], "team_id": team["id"] });
        let profile = ada.ok("POST", "/profiles", profile).await;
        teams.push((team["id"].clone(), profile["id"].clone()));
    }
    let hugo = join(&ada, "hugo", &teams[0].1).await;
    let lea = join(&ada, "lea", &teams[0].1).await;
    let max = join(&ada, "max", &teams[1].1).await;
    Company {
        ids: [
            me(&ada).await,
            me(&hugo).await,
            me(&lea).await,
            me(&max).await,
        ],
        sales: teams[0].0.clone(),
        support: teams[1].0.clone(),
        fields: schema_of(&ada, "accounts").await,
        ada,
        hugo,
        lea,
        max,
    }
}

#[sqlx::test(migrations = false)]
async fn a_field_names_people_of_a_team(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let [_, hugo, lea, max] = &it.ids;
    let mut of_sales = people("salespeople", "Commerciaux", "user");
    of_sales["among_team"] = it.sales.clone();
    let made = it.ada.ok("POST", &it.fields, of_sales.clone()).await;
    assert_eq!(
        (&made["among_team"], &made["opens_record"]),
        (&it.sales, &json!(false))
    );
    // The settings only make sense where people are.
    for (key, field) in [("among_team", "teams"), ("opens_record", "text")] {
        let mut wrong = match field {
            "teams" => people("wrong", "Faux", "team"),
            _ => crate::objects::field("wrong", "Faux", "text"),
        };
        wrong[key] = match key {
            "among_team" => it.sales.clone(),
            _ => json!(true),
        };
        let answer = it.ada.send("POST", &it.fields, wrong).await;
        assert_eq!(why(&answer), refusal(422, key, "rule_mismatch"));
    }

    // Whoever looks is the first one, and only the people of the team are offered.
    let search = format!("/schemas/links/user?field={}", id(&made));
    assert_eq!(listed(&it.lea, &search).await, ["lea", "hugo"]);
    assert_eq!(listed(&it.max, "/schemas/links/user").await[0], "max");
    let path = add(&it.ada, "Durand", json!({ "salespeople": [lea, hugo] })).await;
    let shown = get(&it.ada, &path).await;
    assert_eq!(shown["extended"]["salespeople"], json!([lea, hugo]));
    let answer = save(&it.ada, &path, json!({ "salespeople": [max] })).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.salespeople", "not_in_team")
    );
    let nobody = json!("00000000-0000-0000-0000-000000000001");
    let answer = save(&it.ada, &path, json!({ "salespeople": [nobody] })).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.salespeople", "unknown_member")
    );
    let answer = save(&it.ada, &path, json!({ "salespeople": [lea, lea] })).await;
    assert_eq!(answer.0.as_u16(), 422, "{}", answer.1);

    // Programs can tell someone by their e-mail.
    let answer = save(
        &it.ada,
        &path,
        json!({ "salespeople": ["Lea@example.com"] }),
    )
    .await;
    assert_eq!(answer.1["extended"]["salespeople"], json!([lea]));
    let answer = save(&it.ada, &path, json!({ "salespeople": ["no@example.com"] })).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.salespeople", "unknown_member")
    );

    // Nothing opens the record to them.
    assert_eq!(it.lea.status("GET", &path, Value::Null).await, 404);
    assert!(listed(&it.lea, "/accounts").await.is_empty());

    // The team is used by the field.
    let team = format!("/teams/{}", it.sales.as_str().unwrap());
    let answer = it.ada.send("DELETE", &team, Value::Null).await;
    assert_eq!(answer.0.as_u16(), 409, "{}", answer.1);
    assert_eq!(
        answer.1["error"]["used_by"][0]["labels"]["fr"],
        "Commerciaux"
    );
}

#[sqlx::test(migrations = false)]
async fn a_field_opens_its_records(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let [_, hugo, lea, max] = &it.ids;
    let made = it
        .ada
        .ok(
            "POST",
            &it.fields,
            people("salespeople", "Commerciaux", "user"),
        )
        .await;
    let durand = add(&it.ada, "Durand", json!({ "salespeople": [hugo] })).await;
    add(&it.ada, "Martin", json!({ "salespeople": [hugo, lea] })).await;
    add(&it.ada, "Secret", json!({})).await;
    assert!(listed(&it.hugo, "/accounts").await.is_empty());

    // Whoever turns it on is told how many records it opens.
    let at = format!("{}/{}", it.fields, id(&made));
    let mut on = update(opening(people("salespeople", "Commerciaux", "user")));
    let answer = it.ada.send("PUT", &at, on.clone()).await;
    assert_eq!(why(&answer), refusal(409, "opens_record", "opens_records"));
    assert_eq!(answer.1["error"]["count"], 2);
    on["confirmed"] = json!(true);
    it.ada.ok("PUT", &at, on.clone()).await;

    // In the lists and their totals, by its address, and in its history.
    assert_eq!(listed(&it.hugo, "/accounts").await, ["Durand", "Martin"]);
    assert_eq!(get(&it.hugo, "/accounts").await["total"], 2);
    assert_eq!(listed(&it.lea, "/accounts").await, ["Martin"]);
    assert!(listed(&it.max, "/accounts").await.is_empty());
    assert_eq!(get(&it.hugo, &durand).await["name"], "Durand");
    let history = format!("{durand}/history");
    assert_eq!(get(&it.hugo, &history).await.as_array().unwrap().len(), 1);
    assert_eq!(it.lea.status("GET", &durand, Value::Null).await, 404);
    let found = listed(&it.hugo, "/schemas/links/accounts").await;
    assert_eq!(found, ["Durand", "Martin"]);

    // They save it as their role lets them, without being in charge of it.
    let (status, saved) = save(&it.hugo, &durand, json!({ "salespeople": [hugo, max] })).await;
    assert_eq!(status.as_u16(), 200, "{saved}");
    assert_eq!(listed(&it.max, "/accounts").await, ["Durand"]);
    // Nobody can open what they do not see.
    let answer = it.lea.send(
        "PUT",
        &durand,
        json!({ "version": 2,
        "account": { "name": "Durand", "status": "customer",
                     "extended": { "salespeople": [lea] } } }),
    );
    assert_eq!(answer.await.0.as_u16(), 404);

    // Once they are no longer there, it is gone for them.
    save(&it.ada, &durand, json!({ "salespeople": [max] })).await;
    assert_eq!(it.hugo.status("GET", &durand, Value::Null).await, 404);
    assert_eq!(listed(&it.hugo, "/accounts").await, ["Martin"]);

    // And so are all of them once it no longer opens anything, or once it is archived.
    on["opens_record"] = json!(false);
    it.ada.ok("PUT", &at, on.clone()).await;
    assert!(listed(&it.hugo, "/accounts").await.is_empty());
    on["opens_record"] = json!(true);
    it.ada.ok("PUT", &at, on).await;
    assert_eq!(listed(&it.hugo, "/accounts").await, ["Martin"]);
    it.ada
        .ok("POST", &format!("{at}/archive"), Value::Null)
        .await;
    assert!(listed(&it.hugo, "/accounts").await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn a_team_sees_its_records(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let mut teams = opening(people("teams", "Équipes", "team"));
    teams["multiple"] = json!(false);
    it.ada.ok("POST", &it.fields, teams).await;
    let path = add(&it.ada, "Durand", json!({ "teams": it.sales })).await;
    assert_eq!(listed(&it.hugo, "/accounts").await, ["Durand"]);
    assert_eq!(listed(&it.lea, "/accounts").await, ["Durand"]);
    assert!(listed(&it.max, "/accounts").await.is_empty());
    assert_eq!(
        listed(&it.ada, "/accounts?extended.teams=me").await,
        Vec::<String>::new()
    );
    assert_eq!(
        listed(&it.lea, "/accounts?extended.teams=me").await,
        ["Durand"]
    );

    // It goes once another one takes its place, or none.
    let team = format!("/teams/{}", it.sales.as_str().unwrap());
    let used = get(&it.ada, &format!("{team}/assigned")).await;
    assert_eq!(used[0]["count"], 1);
    assert_eq!(used[0]["field"]["labels"]["fr"], "Équipes");
    let answer = it.ada.send("DELETE", &team, Value::Null).await;
    assert_eq!(answer.0.as_u16(), 409, "{}", answer.1);
    // The profile of its people first.
    let profiles = get(&it.ada, "/profiles").await;
    let of_sales = |one: &&Value| one["team_id"] == it.sales;
    let profile = profiles.as_array().unwrap().iter().find(of_sales).unwrap();
    let input = json!({ "name": profile["name"], "role_id": profile["role_id"] });
    let at = format!("/profiles/{}", id(profile));
    it.ada.ok("PUT", &at, input).await;
    let answer = it.ada.send("DELETE", &team, Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "successor", "team_named"));
    let replaced = format!("{team}?successor={}", it.support.as_str().unwrap());
    assert_eq!(it.ada.status("DELETE", &replaced, Value::Null).await, 204);
    assert_eq!(get(&it.ada, &path).await["extended"]["teams"], it.support);
    assert_eq!(listed(&it.max, "/accounts").await, ["Durand"]);
}

#[sqlx::test(migrations = false)]
async fn lists_guards_and_programs_know_them(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let [_, hugo, lea, max] = &it.ids;
    it.ada
        .ok(
            "POST",
            &it.fields,
            people("salespeople", "Commerciaux", "user"),
        )
        .await;
    it.ada
        .ok("POST", &it.fields, people("teams", "Équipes", "team"))
        .await;
    add(
        &it.ada,
        "Durand",
        json!({ "salespeople": [hugo, lea], "teams": [it.sales] }),
    )
    .await;
    add(&it.ada, "Martin", json!({ "salespeople": [max] })).await;
    add(&it.ada, "Zénith", json!({})).await;

    let of = |who: &Value| format!("/accounts?extended.salespeople={}", who.as_str().unwrap());
    assert_eq!(listed(&it.ada, &of(lea)).await, ["Durand"]);
    assert_eq!(listed(&it.ada, &of(max)).await, ["Martin"]);
    assert!(listed(&it.ada, &of(&json!("me"))).await.is_empty());
    for path in [
        "/accounts?extended.salespeople=x'",
        "/accounts?extended.gone=me",
    ] {
        assert_eq!(it.ada.status("GET", path, Value::Null).await, 422, "{path}");
    }

    // A guard tells whether whoever asks is there.
    let mine = json!({ "matching": "all", "conditions": [
        { "type": "field", "field": "extended.salespeople", "is": "me" }] });
    let guard = json!({ "labels": { "fr": "Je suis commercial" }, "object": "account",
                        "definition": mine });
    let guard = it.ada.ok("POST", "/guards", guard).await;
    let by_guard = format!("/accounts?guard={}", guard["key"].as_str().unwrap());
    assert!(listed(&it.ada, &by_guard).await.is_empty());
    let everyone = json!({ "name": "Tout", "permissions": ["accounts.read"] });
    let everyone = it.ada.ok("POST", "/roles", everyone).await;
    let zoe = join_as(&it.ada, "zoe", &everyone["id"]).await;
    add(&it.ada, "Zoé", json!({ "salespeople": [me(&zoe).await] })).await;
    assert_eq!(listed(&zoe, &by_guard).await, ["Zoé"]);

    // Programs.
    let site = program(&it.ada, &["accounts.read"]).await;
    let view = read(&site, "/accounts").await;
    let filters = view["filters"].as_array().unwrap();
    let filter = filters
        .iter()
        .find(|one| one["name"] == "extended.salespeople");
    assert!(filter.is_some(), "{view}");
    let found = read(
        &site,
        &format!(
            "/accounts/records?extended.salespeople={}",
            hugo.as_str().unwrap()
        ),
    )
    .await;
    assert_eq!(found["total"], 1, "{found}");
}

#[sqlx::test(migrations = false)]
async fn someone_takes_over_in_each_field(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    let [ada, hugo, lea, _] = &it.ids;
    let sales = it
        .ada
        .ok(
            "POST",
            &it.fields,
            people("salespeople", "Commerciaux", "user"),
        )
        .await;
    let mut back = people("backup", "Suppléant", "user");
    back["multiple"] = json!(false);
    it.ada.ok("POST", &it.fields, back).await;
    let both = add(
        &it.ada,
        "Durand",
        json!({ "salespeople": [hugo, lea], "backup": hugo }),
    )
    .await;
    let alone = add(&it.ada, "Martin", json!({ "salespeople": [hugo] })).await;

    let user = format!("/users/{}", hugo.as_str().unwrap());
    let used = get(&it.ada, &format!("{user}/assigned")).await;
    let used: Vec<_> = used.as_array().unwrap().iter().collect();
    assert_eq!(used.len(), 2, "{used:?}");
    assert_eq!(used[1]["field"]["labels"]["fr"], "Commerciaux");
    assert_eq!(
        (&used[0]["count"], &used[1]["count"]),
        (&json!(1), &json!(2))
    );

    let gone = format!("{user}?fields={}:{}", id(&sales), lea.as_str().unwrap());
    assert_eq!(it.ada.status("DELETE", &gone, Value::Null).await, 204);
    let after = get(&it.ada, &both).await;
    // Not twice the same, and nobody where nobody takes over.
    assert_eq!(after["extended"], json!({ "salespeople": [lea] }));
    assert_eq!(after["version"], 3);
    assert_eq!(
        get(&it.ada, &alone).await["extended"],
        json!({ "salespeople": [lea] })
    );
    let history = get(&it.ada, &format!("{alone}/history")).await;
    assert_eq!(history.as_array().unwrap().len(), 2);

    // Their name can still be read, but nobody gives them anything.
    let path = format!("/schemas/links/user?ids={}", hugo.as_str().unwrap());
    let told = get(&it.ada, &path).await;
    assert_eq!(told[0]["name"], "hugo");
    assert_eq!(told[0]["archived"], true);
    let answer = save(&it.ada, &alone, json!({ "salespeople": [ada, hugo] })).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.salespeople", "unknown_member")
    );
}

#[sqlx::test(migrations = false)]
async fn a_preset_puts_whoever_asks(pool: PgPool) {
    let db = db(&pool).await;
    let it = company(&db).await;
    it.ada
        .ok(
            "POST",
            &it.fields,
            people("salespeople", "Commerciaux", "user"),
        )
        .await;
    it.ada
        .ok("POST", &it.fields, people("teams", "Équipes", "team"))
        .await;
    let copy = |source: &str| json!({ "mode": "copy", "source": source });
    let preset = json!({ "target": "accounts", "labels": { "fr": "À moi" }, "fields": {},
        "extended": { "salespeople": copy("user.id"), "teams": copy("user.team_id") } });
    let made = it.ada.ok("POST", "/presets", preset.clone()).await;
    assert_eq!(made["extended"]["salespeople"], copy("user.id"));
    let mut wrong = preset;
    wrong["labels"]["fr"] = json!("Faux");
    wrong["extended"] = json!({ "salespeople": copy("user.team_id") });
    let answer = it.ada.send("POST", "/presets", wrong).await;
    assert_eq!(
        why(&answer),
        refusal(422, "extended.salespeople", "unsuited_preset_source")
    );
    let profile = get(&it.ada, "/profiles").await;
    let of_sales = |one: &&Value| one["team_id"] == it.sales;
    let profile = profile.as_array().unwrap().iter().find(of_sales).unwrap();
    crate::presets::give(&it.ada, profile, &[(&made, true)]).await;
    let given = get(&it.hugo, "/presets/available").await;
    assert_eq!(
        given[0]["extended"]["salespeople"],
        json!([it.ids[1]]),
        "{given}"
    );
    assert_eq!(given[0]["extended"]["teams"], json!([it.sales]), "{given}");
    let account = json!({ "name": "Durand", "status": "customer", "assigned_user_id": it.ids[1],
                          "extended": given[0]["extended"] });
    let made = it.hugo.ok("POST", "/accounts", account).await;
    assert_eq!(made["extended"]["salespeople"], json!([it.ids[1]]));
}

#[sqlx::test(migrations = false)]
async fn a_module_object_has_them(pool: PgPool) {
    let db = db(&pool).await;
    let (_norelia, _, recette) = ready(&db).await;
    let fields = schema_of(&recette, "m_sales.deal").await;
    let sellers = opening(people("sellers", "Vendeurs", "user"));
    recette.ok("POST", &fields, sellers).await;
    let role = json!({ "name": "Lecture", "permissions": ["m_sales:deal.read"],
                       "scopes": { "m_sales:deal.read": "own" } });
    let role = recette.ok("POST", "/roles", role).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    close(&recette).await;
    let deal = json!({ "name": "Site de Lyon", "extended": { "sellers": [me(&lea).await] } });
    recette.ok("POST", DEALS, deal).await;
    assert_eq!(listed(&lea, DEALS).await, ["Site de Lyon"]);
    assert_eq!(
        listed(&lea, &format!("{DEALS}?extended.sellers=me"))
            .await
            .len(),
        1
    );
}

#[sqlx::test(migrations = false)]
async fn a_workflow_fills_them_and_keeps_its_buttons_for_them(pool: PgPool) {
    use crate::workflow_actions as actions;
    let db = db(&pool).await;
    let (_norelia, recette) = actions::ready(&db).await;
    let accounts = schema_of(&recette, "accounts").await;
    let tickets = schema_of(&recette, actions::TICKET.replace(':', ".").as_str()).await;
    let helpers = people("helpers", "Aidants", "user");
    recette.ok("POST", &accounts, helpers.clone()).await;
    recette.ok("POST", &tickets, helpers).await;
    let mine = json!({ "matching": "all", "conditions": [
        { "type": "field", "field": "extended.helpers", "is": "me" }] });
    let guard = json!({ "labels": { "fr": "Aidant" }, "object": "account", "definition": mine });
    recette.ok("POST", "/guards", guard).await;
    let ticket = |source: &str| {
        let values = json!({ "extended.folder": actions::copy("record.extended.folder"),
                             "extended.helpers": actions::copy(source) });
        actions::create("help", actions::TICKET, "Aider", values)
    };
    let mut button = actions::button("Lancer", "running");
    button["guard"] = json!("aidant");
    button["otherwise"] = actions::labels("Réservé aux aidants.");
    let mut running = actions::step("running", "En cours", json!([]));
    running["actions"] = json!([ticket("record.fields.assigned_user_id"),
        { "key": "fill", "service": "crm:fill_field",
          "context": { "object": "account", "field": "extended.helpers" },
          "values": { "record": actions::link("record"),
                      "value": actions::copy("record.fields.assigned_user_id") } }]);
    let workflow = json!({ "key": "help", "labels": actions::labels("Aide"),
        "object": "account", "definition": {
            "starts": [{ "event": "account.created" }],
            "steps": [actions::step("ready", "À préparer", json!([button])), running],
        } });
    recette.ok("POST", actions::SUPPORT, workflow).await;
    let role = json!({ "name": "Ventes", "permissions": ["accounts.write"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let lea = join_as(&recette, "lea", &role["id"]).await;
    close(&recette).await;

    let account = json!({ "name": "ACME", "status": "customer", "assigned_user_id": me(&lea).await,
        "extended": { "folder": "D-7", "helpers": [me(&hugo).await] } });
    let account = recette.ok("POST", "/accounts", account).await;
    actions::settle(&db).await;
    let (status, _) = actions::press(&lea, id(&account), 0).await;
    assert_ne!(status.as_u16(), 204);
    assert_eq!(actions::at(&recette, id(&account)).await, "ready");
    let answer = actions::press(&hugo, id(&account), 0).await;
    assert_eq!(answer.0.as_u16(), 204, "{}", answer.1);
    let made = actions::made(&recette, actions::TICKETS).await;
    let made = actions::detail(&recette, actions::TICKETS, &made[0]).await;
    assert_eq!(made["extended"]["helpers"], json!([me(&lea).await]));
    let account = get(&recette, &format!("/accounts/{}", id(&account))).await;
    assert_eq!(account["extended"]["helpers"], json!([me(&lea).await]));
}
