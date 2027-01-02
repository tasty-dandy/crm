//! The forms that a tenant writes in a module: what is refused, what goes in
//! production, and what they may do there.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::backups::{BACKUPS, go_back, join_as, put};
use crate::batches::{CLOSE, lines, norelia, open};
use crate::common::{Client, as_tenant, db, inside};
use crate::copies::Company;
use crate::modules::{MODULES, change, module, refusal, why};
use crate::objects::{add, object};
use crate::updates::{ended, update_of};

const FORMS: &str = "/widgets/forms";

pub const FUNNEL: &str = r#"import { bar, widget } from "crm";

widget(({ rows, theme, open }) => {
  for (const row of rows) {
    bar(row.label as string, row.value as number, theme.primary).onClick(() => open(row));
  }
});
"#;

fn funnel(code: &str) -> Value {
    json!({
        "module": "opportunities", "key": "funnel", "labels": { "fr": "Entonnoir" },
        "places": [
            { "key": "label", "labels": { "fr": "Étiquette" }, "type": "text", "required": true },
            { "key": "value", "labels": { "fr": "Valeur" }, "type": "number", "required": false },
        ],
        "rights": ["open"],
        "files": { "funnel.ts": code },
    })
}

fn at(form: &Value) -> String {
    format!("{FORMS}/{}", form["id"].as_str().unwrap())
}

fn version(form: &Value) -> String {
    format!("{}?version={}", at(form), form["version"].as_str().unwrap())
}

fn code_of(form: &Value) -> String {
    format!("{}/code", at(form))
}

fn widget(name: &str, places: Value) -> Value {
    json!({ "labels": { "fr": name }, "component": "m_opportunities:funnel", "object": "account",
            "definition": { "places": places } })
}

fn plugged() -> Value {
    json!({ "label": [{ "type": "information", "key": "name" }],
            "value": [{ "type": "information", "key": "extended.headcount" }] })
}

/// Norelia, with a copy that has a module and an open batch.
async fn ready(db: &crm_kernel::Db) -> (Company, Value, Client) {
    let norelia = norelia(db).await;
    let copy = norelia.copy(norelia.input("Recette")).await;
    let recette = norelia.within(&copy);
    open(&recette).await;
    let made = module("opportunities", "Opportunités", &["base"]);
    recette.ok("POST", MODULES, made).await;
    (norelia, copy, recette)
}

async fn close(client: &Client, name: &str) -> i64 {
    let made = client.ok("POST", CLOSE, json!({ "name": name })).await;
    made["number"].as_i64().unwrap()
}

fn with(form: &Value, changes: Value) -> Value {
    let mut form = form.clone();
    for (key, value) in changes.as_object().unwrap() {
        form[key] = value.clone();
    }
    form
}

#[sqlx::test(migrations = false)]
async fn a_form_is_checked_and_used_like_the_others(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let refused = async |input: Value| why(&recette.send("POST", FORMS, input).await);

    // The code is read: what is wrong is told with its line, and nothing is saved.
    let wrong = FUNNEL.replace("row.value", "row.valeur");
    let answer = recette.send("POST", FORMS, funnel(&wrong)).await;
    assert_eq!(
        why(&answer),
        refusal(422, "files.funnel.ts", "code_unknown_place")
    );
    assert_eq!(answer.1["error"]["line"], 5);
    assert_eq!(answer.1["error"]["place"], "valeur");
    assert_eq!(answer.1["error"]["places"], json!(["label", "value"]));
    let answer = recette
        .send("POST", FORMS, funnel("import {\n widget( from"))
        .await;
    assert_eq!(why(&answer), refusal(422, "files.funnel.ts", "code_syntax"));
    assert_eq!(answer.1["error"]["line"], 2);
    let far = format!("import \"https://example.com/d3.js\";\n{FUNNEL}");
    assert_eq!(
        refused(funnel(&far)).await,
        refusal(422, "files.funnel.ts", "code_import_unknown")
    );
    // Code that goes as deep as it can stops nothing.
    let deep = format!("{FUNNEL}{}1{}", "[".repeat(50_000), "]".repeat(50_000));
    let answer = recette
        .status("POST", &format!("{FORMS}/preview"), Value::Null)
        .await;
    assert_eq!(answer, 422);
    recette
        .ok(
            "POST",
            FORMS,
            with(
                &funnel(&deep),
                json!({ "key": "deep", "files": { "deep.ts": deep } }),
            ),
        )
        .await;

    let base = funnel(FUNNEL);
    for (changes, field, reason) in [
        (json!({ "key": "Entonnoir" }), "key", "key_format"),
        (json!({ "key": "" }), "key", "required"),
        (json!({ "labels": {} }), "labels.fr", "required"),
        (json!({ "places": [] }), "places", "required"),
        (
            json!({ "places": [base["places"][0], base["places"][0]] }),
            "places[1].key",
            "element_twice",
        ),
        (json!({ "files": {} }), "files.funnel.ts", "required"),
        (
            json!({ "files": { "funnel.ts": FUNNEL, "../a.ts": "" } }),
            "files",
            "file_name",
        ),
        (
            json!({ "files": { "funnel.ts": FUNNEL, "a.json": "" } }),
            "files",
            "file_name",
        ),
        (
            json!({ "files": { "funnel.ts": FUNNEL, "a.js": "\0" } }),
            "files.a.js",
            "forbidden_character",
        ),
        (
            json!({ "files": { "funnel.ts": FUNNEL, "a.js": "a".repeat(1 << 20) } }),
            "files",
            "code_too_long",
        ),
    ] {
        let expected = refusal(422, field, reason);
        assert_eq!(refused(with(&base, changes)).await, expected, "{field}");
    }
    assert_eq!(
        recette
            .status("POST", FORMS, with(&base, json!({ "module": "elsewhere" })))
            .await,
        404
    );
    assert_eq!(
        recette
            .status("POST", FORMS, with(&base, json!({ "rights": ["fetch"] })))
            .await,
        422
    );

    let form = recette.ok("POST", FORMS, base.clone()).await;
    assert_eq!(form["files"], base["files"]);
    assert_eq!(form["used_by"], json!([]));
    assert_eq!(
        refused(base.clone()).await,
        refusal(409, "key", "form_key_taken")
    );

    // It is there with those of the program, and says the same things.
    let all = recette.ok("GET", "/widgets/components", Value::Null).await;
    let last = all
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["key"] == "m_opportunities:funnel");
    let last = last.unwrap();
    assert_eq!(last["names"], json!({ "fr": "Entonnoir" }));
    assert_eq!(
        last["form"],
        json!({ "id": form["id"], "module": "opportunities" })
    );
    assert_eq!(last["places"][0]["least"], 1);
    let missing = widget("Clients", json!({ "value": plugged()["value"] }));
    let answer = recette.send("POST", "/widgets", missing).await;
    assert_eq!(
        why(&answer),
        refusal(422, "definition.places.label", "place_empty")
    );
    let swapped = widget(
        "Clients",
        json!({ "label": plugged()["label"], "value": plugged()["label"] }),
    );
    let answer = recette.send("POST", "/widgets", swapped).await;
    assert_eq!(why(&answer).2, "unsuited_information");
    let clients = recette
        .ok("POST", "/widgets", widget("Clients", plugged()))
        .await;

    // What goes with it is known before it changes.
    let answer = recette.send("DELETE", &at(&form), Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "setting_used"));
    assert_eq!(answer.1["error"]["used_by"][0]["labels"]["fr"], "Clients");
    let renamed = json!([base["places"][0],
        { "key": "amount", "labels": { "fr": "Montant" }, "type": "number", "required": true }]);
    let code = FUNNEL.replace("row.value", "row.amount");
    let change = with(
        &base,
        json!({ "places": renamed, "files": { "funnel.ts": code } }),
    );
    let answer = recette.send("PUT", &version(&form), change.clone()).await;
    assert_eq!(why(&answer), refusal(409, "places", "places_used"));
    assert_eq!(answer.1["error"]["widgets"][0]["id"], clients["id"]);
    let confirmed = with(&change, json!({ "confirmed": true }));
    let changed = recette.ok("PUT", &version(&form), confirmed.clone()).await;
    let shown = format!("/widgets/{}", clients["id"].as_str().unwrap());
    let shown = recette.ok("GET", &shown, Value::Null).await;
    assert_eq!(
        shown["definition"]["places"],
        json!({ "label": plugged()["label"] })
    );
    // Someone else saved it since.
    let answer = recette.send("PUT", &version(&form), confirmed).await;
    assert_eq!(why(&answer), refusal(409, "-", "form_changed"));
    // Its key and its module stay.
    let other = with(
        &change,
        json!({ "key": "other", "files": { "other.ts": code } }),
    );
    assert_eq!(recette.status("PUT", &version(&changed), other).await, 404);

    let path = format!("/widgets/{}", clients["id"].as_str().unwrap());
    recette.ok("DELETE", &path, Value::Null).await;
    recette.ok("DELETE", &at(&form), Value::Null).await;
    assert_eq!(recette.status("GET", &at(&form), Value::Null).await, 404);
}

#[sqlx::test(migrations = false)]
async fn a_form_only_does_what_is_ticked_and_what_the_person_may(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    let form = recette.ok("POST", FORMS, funnel(FUNNEL)).await;
    let act = format!("{}/action", at(&form));
    let asked = |action: &str, record: &Value| match record {
        Value::Null => json!({ "action": action, "object": "account" }),
        record => json!({ "action": action, "object": "account", "record": record }),
    };
    let role = |name: &str, permissions: Value| json!({ "name": name, "permissions": permissions });
    let role = async |name, permissions| {
        recette.ok("POST", "/roles", role(name, permissions)).await["id"].clone()
    };
    let reader = role("Lecture", json!(["accounts.read"])).await;
    let nothing = role("Rien", json!(["contacts.read"])).await;
    let maker = role("Formes", json!(["schemas.write"])).await;
    let reader = join_as(&recette, "reader", &reader).await;
    let nothing = join_as(&recette, "nothing", &nothing).await;
    let maker = join_as(&recette, "maker", &maker).await;
    close(&recette, "Entonnoir").await;
    let account = recette
        .ok(
            "POST",
            "/accounts",
            json!({ "name": "Durand", "status": "customer" }),
        )
        .await["id"]
        .clone();

    recette.ok("POST", &act, asked("open", &account)).await;
    let ghost = json!("0190d5d0-0000-7000-8000-000000000000");
    assert_eq!(
        recette.status("POST", &act, asked("open", &ghost)).await,
        404
    );
    // Nobody ticked these, even for an administrator.
    for action in ["create", "position"] {
        let answer = recette
            .send("POST", &act, asked(action, &Value::Null))
            .await;
        assert_eq!(
            why(&answer),
            refusal(403, "-", "action_refused"),
            "{action}"
        );
    }
    assert_eq!(
        recette
            .status("POST", &act, asked("fetch", &Value::Null))
            .await,
        422
    );

    // Then, the rights of the person.
    reader.ok("POST", &act, asked("open", &account)).await;
    let answer = nothing.send("POST", &act, asked("open", &account)).await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));
    open(&recette).await;
    let ticked = with(
        &funnel(FUNNEL),
        json!({ "rights": ["position", "create", "open"] }),
    );
    let form = recette.ok("PUT", &version(&form), ticked.clone()).await;
    assert_eq!(form["rights"], json!(["open", "create", "position"]));
    recette
        .ok("POST", &act, asked("create", &Value::Null))
        .await;
    reader
        .ok("POST", &act, asked("position", &Value::Null))
        .await;
    let answer = reader
        .send("POST", &act, asked("create", &Value::Null))
        .await;
    assert_eq!(why(&answer), refusal(403, "-", "missing_permission"));

    // Its code can be read by whoever sees its widgets, but only written by some.
    reader.ok("GET", &code_of(&form), Value::Null).await;
    for (method, path, body) in [
        ("GET", FORMS.to_owned(), Value::Null),
        ("GET", at(&form), Value::Null),
        ("POST", FORMS.to_owned(), ticked.clone()),
        ("PUT", version(&form), ticked.clone()),
        ("DELETE", at(&form), Value::Null),
        ("POST", format!("{FORMS}/preview"), draft(FUNNEL)),
    ] {
        let answer = reader.send(method, &path, body.clone()).await;
        assert_eq!(
            why(&answer),
            refusal(403, "-", "missing_permission"),
            "{method} {path}"
        );
        // Changing the settings is not enough to write code.
        if method != "GET" {
            let answer = maker.send(method, &path, body).await;
            assert_eq!(
                why(&answer),
                refusal(403, "-", "missing_permission"),
                "{method} {path}"
            );
        }
    }
}

fn draft(code: &str) -> Value {
    json!({ "key": "funnel", "places": funnel(code)["places"], "files": { "funnel.ts": code },
            "object": "account", "plugs": plugged() })
}

#[sqlx::test(migrations = false)]
async fn a_form_is_tried_with_what_the_person_sees(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, _, recette) = ready(&db).await;
    let preview = format!("{FORMS}/preview");
    close(&recette, "Module").await;
    for (name, headcount) in [("Aciéries Durand", 312), ("Forges", 40)] {
        let account =
            json!({ "name": name, "status": "customer", "extended": { "headcount": headcount } });
        recette.ok("POST", "/accounts", account).await;
    }
    open(&recette).await;
    let shown = recette.ok("POST", &preview, draft(FUNNEL)).await;
    assert_eq!(shown["code"]["places"], json!(["label", "value"]));
    let scripts = shown["code"]["scripts"].as_array().unwrap();
    assert_eq!(scripts.len(), 1);
    assert!(!scripts[0]["code"].as_str().unwrap().contains(" as "));
    let rows = shown["data"]["rows"].as_array().unwrap();
    let values: Vec<_> = rows.iter().map(|row| &row["values"]).collect();
    assert!(
        values.contains(&&json!(["Aciéries Durand", 312])),
        "{shown}"
    );

    // Without the right to see accounts, no account.
    let role = json!({ "name": "Modules", "permissions": ["schemas.create_modules"] });
    let role = recette.ok("POST", "/roles", role).await;
    let hugo = join_as(&recette, "hugo", &role["id"]).await;
    let answer = hugo.send("POST", &preview, draft(FUNNEL)).await;
    assert_eq!(answer.0, 403, "{}", answer.1);
    // Nothing is tried in a production.
    let answer = norelia.client.send("POST", &preview, draft(FUNNEL)).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));
}

fn sha256(files: &[(&str, &str)]) -> String {
    let mut hash = Sha256::new();
    for text in files.iter().flat_map(|(name, content)| [name, content]) {
        hash.update((text.len() as u64).to_be_bytes());
        hash.update(text);
    }
    hex::encode(hash.finalize())
}

#[sqlx::test(migrations = false)]
async fn only_code_that_someone_accepted_runs_in_production(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let claire = &norelia.client;
    let update = update_of(&copy);
    let form = recette.ok("POST", FORMS, funnel(FUNNEL)).await;
    let number = close(&recette, "Entonnoir").await;
    // Tried freely in the copy.
    recette.ok("GET", &code_of(&form), Value::Null).await;

    // The administrator sees the code, and nothing goes without their agreement.
    let shown = claire.ok("GET", &update, Value::Null).await;
    let code = &shown["code"][0];
    let print = sha256(&[("funnel.ts", FUNNEL)]);
    assert_eq!(code["id"], form["id"]);
    assert_eq!(code["module"]["fr"], "Opportunités");
    assert_eq!(code["files"], json!({ "funnel.ts": FUNNEL }));
    assert_eq!(code["before"], Value::Null);
    assert_eq!(code["fingerprint"], print);
    assert_eq!(code["rights"][0]["key"], "open");
    assert_eq!(code["rights"][0]["new"], false);
    let id = form["id"].as_str().unwrap();
    let asked = |version: i64, accepted: Value| json!({ "version": version, "choices": {}, "accepted": accepted });
    for accepted in [json!({}), json!({ id: "0".repeat(64) })] {
        let answer = claire.send("POST", &update, asked(number, accepted)).await;
        assert_eq!(why(&answer), refusal(409, "-", "code_not_accepted"));
        assert_eq!(answer.1["error"]["name"]["fr"], "Entonnoir");
    }
    let without = json!({ "version": number, "choices": {} });
    let answer = claire.send("POST", &update, without).await;
    assert_eq!(why(&answer).2, "code_not_accepted");
    claire
        .ok("POST", &update, asked(number, json!({ id: print })))
        .await;
    assert_eq!(ended(claire).await["update"]["failure"], Value::Null);
    claire.ok("GET", &code_of(&form), Value::Null).await;
    // It is not written there, even by an administrator.
    let answer = claire.send("PUT", &version(&form), funnel(FUNNEL)).await;
    assert_eq!(why(&answer), refusal(409, "-", "settings_locked"));

    // The agreement stays in the history: who, when, which version.
    let mut tx = as_tenant(&pool, norelia.id).await;
    let kept: (String, Vec<String>, i32) = sqlx::query_as(
        "SELECT a.fingerprint, a.rights, v.number FROM system.accepted_code a
         JOIN system.settings_versions v ON v.id = a.version_id
         JOIN system.users u ON a.accepted_by = 'user:' || u.id",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        kept,
        (
            print.clone(),
            vec!["open".to_owned()],
            i32::try_from(number).unwrap()
        )
    );
    drop(tx);

    // Another name asks for nothing.
    open(&recette).await;
    let named = with(&funnel(FUNNEL), json!({ "labels": { "fr": "Étapes" } }));
    let form = recette.ok("PUT", &version(&form), named.clone()).await;
    let number = close(&recette, "Nom").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(shown["code"], json!([]));
    assert_eq!(
        lines(&shown),
        ["changed Forme de widget Étapes (Entonnoir)"]
    );
    put(claire, &copy, number).await;

    // One more right does, even for the same code.
    open(&recette).await;
    let more = with(&named, json!({ "rights": ["open", "create"] }));
    let form = recette.ok("PUT", &version(&form), more.clone()).await;
    let number = close(&recette, "Création").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    let code = &shown["code"][0];
    assert_eq!(code["before"], code["files"]);
    let new: Vec<_> = code["rights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["new"])
        .collect();
    assert_eq!(new, [&json!(false), &json!(true)]);
    let answer = claire.send("POST", &update, asked(number, json!({}))).await;
    assert_eq!(why(&answer).2, "code_not_accepted");

    // So does another code.
    open(&recette).await;
    let line = format!("{FUNNEL}// 2\n");
    let changed = with(&more, json!({ "files": { "funnel.ts": line } }));
    recette.ok("PUT", &version(&form), changed).await;
    let number = close(&recette, "Code").await;
    let shown = claire.ok("GET", &update, Value::Null).await;
    assert_eq!(shown["code"][0]["before"], json!({ "funnel.ts": FUNNEL }));
    let second = sha256(&[("funnel.ts", &line)]);
    // The former fingerprint is worth nothing.
    let answer = claire
        .send("POST", &update, asked(number, json!({ id: print })))
        .await;
    assert_eq!(why(&answer).2, "code_not_accepted");
    claire
        .ok("POST", &update, asked(number, json!({ id: second })))
        .await;
    assert_eq!(ended(claire).await["update"]["failure"], Value::Null);
    claire.ok("GET", &code_of(&form), Value::Null).await;

    // Going back to a backup brings a code that someone accepted then.
    let backups = claire.ok("GET", BACKUPS, Value::Null).await;
    go_back(claire, &backups[0]).await;
    let shown = claire.ok("GET", &at(&form), Value::Null).await;
    assert_eq!(shown["files"], json!({ "funnel.ts": FUNNEL }));
    claire.ok("GET", &code_of(&form), Value::Null).await;

    // Whatever writes in the database of the tenant does not make its code run.
    let own = inside(&pool, "Norélia").await;
    let mut tx = own.begin().await.unwrap();
    sqlx::raw_sql(
        "ALTER TABLE widgets.forms DISABLE TRIGGER USER;
         UPDATE widgets.forms SET files = jsonb_build_object('funnel.ts', files ->> 'funnel.ts' || '// 3')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let answer = claire.send("GET", &code_of(&form), Value::Null).await;
    assert_eq!(why(&answer), refusal(409, "-", "code_stopped"));
    let act = json!({ "action": "position", "object": "account" });
    let answer = claire
        .send("POST", &format!("{}/action", at(&form)), act)
        .await;
    assert_eq!(why(&answer), refusal(409, "-", "code_stopped"));
}

/// The code is in files of its own in the git repository, and a new copy has it.
#[sqlx::test(migrations = false)]
async fn copies_and_the_repository_have_the_code(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    let scale = "export const far = (value: number): number => value * 2;\n";
    let code = format!("import {{ far }} from \"./scale\";\n{FUNNEL}far(1);\n");
    let both = with(
        &funnel(&code),
        json!({ "files": { "funnel.ts": code, "scale.ts": scale } }),
    );
    let form = recette.ok("POST", FORMS, both.clone()).await;
    recette
        .ok("POST", "/widgets", widget("Clients", plugged()))
        .await;
    let number = close(&recette, "Entonnoir").await;
    let mut tx = as_tenant(&pool, norelia.id).await;
    let files: Value = sqlx::query_scalar(
        "SELECT f.files FROM system.settings_version_files f
         JOIN system.settings_versions v ON v.id = f.version_id ORDER BY v.number DESC LIMIT 1",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    drop(tx);
    assert_eq!(
        files["modules/opportunities/forms/funnel/funnel.ts"],
        json!(code)
    );
    assert_eq!(
        files["modules/opportunities/forms/funnel/scale.ts"],
        json!(scale)
    );
    let rows = files["modules/opportunities/widgets.forms.json"]
        .as_str()
        .unwrap();
    let rows: Value = serde_json::from_str(rows).unwrap();
    assert_eq!(rows[0]["files"], json!(["funnel.ts", "scale.ts"]));

    let claire = &norelia.client;
    let print = sha256(&[("funnel.ts", &code), ("scale.ts", scale)]);
    let accepted = json!({ form["id"].as_str().unwrap(): print });
    let input = json!({ "version": number, "choices": {}, "accepted": accepted });
    claire.ok("POST", &update_of(&copy), input).await;
    assert_eq!(ended(claire).await["update"]["failure"], Value::Null);
    let shown = claire.ok("GET", &code_of(&form), Value::Null).await;
    let names: Vec<_> = shown["scripts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["name"])
        .collect();
    assert_eq!(names, [&json!("scale.ts"), &json!("funnel.ts")]);

    // Nothing to accept in a copy, nor when nothing changed since.
    norelia.give(json!([norelia.main]), 4).await;
    let other = norelia.copy(norelia.input("Essais")).await;
    let essais = norelia.within(&other);
    assert_eq!(
        essais.ok("GET", &at(&form), Value::Null).await["files"],
        both["files"]
    );
    essais.ok("GET", &code_of(&form), Value::Null).await;
}

/// One of the records of the claims, with the form of another module.
fn of_claims() -> Value {
    let definition = json!({ "places":
        { "label": [{ "type": "information", "key": "name" }] } });
    json!({ "key": "claims", "labels": { "fr": "Réclamations" }, "object": "m_claims:claim",
            "component": "m_opportunities:funnel", "definition": definition })
}

/// Two modules that need nothing yet, next to the one of the form.
async fn with_others(recette: &Client) {
    recette.ok("POST", FORMS, funnel(FUNNEL)).await;
    let claims = module("claims", "Réclamations", &[]);
    recette.ok("POST", MODULES, claims).await;
    let claim = object("claim", "Réclamation", "Réclamations");
    add(recette, "claims", claim).await;
    let desk = module("desk", "Accueil", &[]);
    recette.ok("POST", MODULES, desk).await;
}

async fn needs(client: &Client, key: &str, name: &str, needs: &[&str]) -> (u16, String, String) {
    let path = format!("{MODULES}/{key}");
    let answer = client.send("PUT", &path, change(name, needs)).await;
    if answer.0 == 200 {
        return (200, String::new(), String::new());
    }
    assert_eq!(answer.1["error"]["uses"].as_array().unwrap().len(), 1);
    why(&answer)
}

#[sqlx::test(migrations = false)]
async fn a_widget_only_has_a_form_that_its_module_reaches(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    with_others(&recette).await;
    let done = (200, String::new(), String::new());

    // The module of the records does not say that it needs the one of the form.
    let mut tried = of_claims();
    for key in ["key", "labels"] {
        tried.as_object_mut().unwrap().remove(key);
    }
    tried["path"] = json!([]);
    let query = format!(
        "/widgets/preview?from=m_claims:claim&record={}&draft={}",
        uuid::Uuid::nil(),
        urlencoded(&tried)
    );
    for answer in [
        recette.send("POST", "/widgets", of_claims()).await,
        recette.send("GET", &query, Value::Null).await,
    ] {
        assert_eq!(
            why(&answer),
            refusal(422, "component", "form_out_of_reach"),
            "{}",
            answer.1
        );
        assert_eq!(answer.1["error"]["by"], "claims");
        assert_eq!(answer.1["error"]["module"], "opportunities");
    }
    let ticked = ["base", "opportunities"];
    assert_eq!(
        needs(&recette, "claims", "Réclamations", &ticked).await,
        done
    );
    let saved = recette.ok("POST", "/widgets", of_claims()).await;
    // It is not taken back while a form serves.
    let refused = needs(&recette, "claims", "Réclamations", &["base"]).await;
    assert_eq!(
        refused,
        refusal(409, "needs.opportunities", "module_in_use")
    );
    let path = format!("{MODULES}/claims");
    let answer = recette
        .send("PUT", &path, change("Réclamations", &["base"]))
        .await;
    assert_eq!(
        answer.1["error"]["uses"],
        json!([{ "widget": { "fr": "Réclamations" } }])
    );
    let path = format!("/widgets/{}", saved["id"].as_str().unwrap());
    recette.ok("DELETE", &path, Value::Null).await;
    assert_eq!(
        needs(&recette, "claims", "Réclamations", &["base"]).await,
        done
    );

    // The base module needs nothing: on its records, that of the form is the one
    // that has to need it.
    recette
        .ok("POST", "/widgets", widget("Clients", plugged()))
        .await;
    let refused = needs(&recette, "opportunities", "Opportunités", &[]).await;
    assert_eq!(refused, refusal(409, "needs.base", "module_in_use"));
    let alone = with(&funnel(FUNNEL), json!({ "module": "desk" }));
    recette.ok("POST", FORMS, alone).await;
    let alone = with(
        &widget("Seuls", plugged()),
        json!({ "component": "m_desk:funnel" }),
    );
    let answer = recette.send("POST", "/widgets", alone.clone()).await;
    assert_eq!(why(&answer), refusal(422, "component", "form_out_of_reach"));
    assert_eq!(answer.1["error"]["by"], "desk");
    assert_eq!(answer.1["error"]["module"], "base");
    assert_eq!(needs(&recette, "desk", "Accueil", &["base"]).await, done);
    recette.ok("POST", "/widgets", alone).await;
}

fn urlencoded(value: &Value) -> String {
    let bytes = value.to_string().into_bytes().into_iter();
    bytes.map(|byte| format!("%{byte:02X}")).collect()
}

/// A page starts from no record: a form shows there all that the person sees.
#[sqlx::test(migrations = false)]
async fn a_page_of_a_module_shows_a_form(pool: PgPool) {
    let db = db(&pool).await;
    let (_, _, recette) = ready(&db).await;
    with_others(&recette).await;
    let clients = with(&widget("Clients", plugged()), json!({ "key": "clients" }));
    recette.ok("POST", "/widgets", clients).await;
    let page = json!({ "key": "home", "labels": { "fr": "Jour" } });
    let page = recette.ok("POST", "/widgets/pages/desk", page).await;
    let placed = json!([{ "key": "top", "width": "full", "arrangement": "left", "content": [
        { "type": "widget", "key": "clients", "widget": "clients", "path": [], "from": "account" }
    ] }]);
    let input = json!({ "version": page["version"], "labels": page["labels"], "in_menu": true,
        "follows": null, "roles": [], "layout": { "version": null, "sections": placed } });
    let save = async || {
        recette
            .send("PUT", "/widgets/pages/desk/home", input.clone())
            .await
    };

    // Both the module of the records and that of the form are needed.
    for (ticked, missing) in [(&[][..], "base"), (&["base"][..], "opportunities")] {
        needs(&recette, "desk", "Accueil", ticked).await;
        let answer = save().await;
        assert_eq!(
            why(&answer),
            refusal(422, "layout.sections", "widget_out_of_reach")
        );
        assert_eq!(answer.1["error"]["module"], missing);
    }
    needs(&recette, "desk", "Accueil", &["base", "opportunities"]).await;
    let answer = save().await;
    assert_eq!(answer.0, 200, "{}", answer.1);
    let refused = needs(&recette, "desk", "Accueil", &["base"]).await;
    assert_eq!(
        refused,
        refusal(409, "needs.opportunities", "module_in_use")
    );

    close(&recette, "Page").await;
    let account = json!({ "name": "Aciéries Durand", "status": "customer" });
    let account = recette.ok("POST", "/accounts", account).await;
    let screen = "/widgets/screens/m_desk:page:home";
    let shown = recette
        .ok("GET", &format!("{screen}/page"), Value::Null)
        .await;
    let form = &shown["sections"][0]["content"][0]["form"];
    let code = format!("{FORMS}/{}", form.as_str().unwrap());
    recette
        .ok("GET", &format!("{code}/code"), Value::Null)
        .await;
    let data = format!("{screen}/data/clients");
    let data = recette.ok("GET", &data, Value::Null).await;
    assert_eq!(data["rows"][0]["values"], json!(["Aciéries Durand", null]));
    assert_eq!(data["rows"][0]["id"], account["id"]);
    let asked = json!({ "action": "open", "object": "account", "record": account["id"] });
    recette.ok("POST", &format!("{code}/action"), asked).await;
}

/// Whatever wrote the settings, those of a version hold together.
#[sqlx::test(migrations = false)]
async fn settings_with_a_form_out_of_reach_are_refused(pool: PgPool) {
    let db = db(&pool).await;
    let (norelia, copy, recette) = ready(&db).await;
    with_others(&recette).await;
    needs(&recette, "claims", "Réclamations", &["opportunities"]).await;
    recette.ok("POST", "/widgets", of_claims()).await;
    let own = inside(&pool, "Recette").await;
    let mut tx = own.begin().await.unwrap();
    sqlx::raw_sql(
        "ALTER TABLE schemas.modules DISABLE TRIGGER USER;
         UPDATE schemas.modules SET needs = '{}' WHERE key = 'claims';
         ALTER TABLE schemas.modules ENABLE TRIGGER USER",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let number = close(&recette, "Formes").await;
    let shown = norelia
        .client
        .ok("GET", &update_of(&copy), Value::Null)
        .await;
    let code = &shown["code"][0];
    let accepted = json!({ code["id"].as_str().unwrap(): code["fingerprint"] });
    let input = json!({ "version": number, "choices": {}, "accepted": accepted });
    let answer = norelia.client.send("POST", &update_of(&copy), input).await;
    assert_eq!(why(&answer).2, "form_out_of_reach", "{}", answer.1);
}
