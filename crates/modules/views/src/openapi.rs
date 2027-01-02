//! The contract that programs are written with, in OpenAPI 3.1. It is made from the code,
//! and has nothing of a tenant: anyone reads it.

use axum::routing::get;
use axum::{Json, Router};
use crm_imports::published::{Followed, MOST, Refusals, TriedRows};
use crm_kernel::Db;
use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, SchemaGenerator};
use serde_json::{Value, json};

use crate::contract::{Action, Doing, Done, File, Problem, Record, Records, View, Views};
use crate::listing::MAX_LINES;

/// Of the contract. The first number is the one of the address: it changes the day when
/// something has to go away, and the old address stays.
const VERSION: &str = "1.21.0";

pub fn routes() -> Router<Db> {
    Router::new().route("/openapi.json", get(async || Json(contract())))
}

const ABOUT: &str = "\
The lists and the records that a person sees in the CRM, for the programs that work for them.

A **view** is a list that is in the menu of the CRM. Ask for the views, then for what one of \
them has: its columns, its filters and its orders are those of the screen, so they follow \
what the company changes there. Nothing has to change here when it adds a field or a list. \
Then read its records, and open one with its key.

An **action** is a button of the CRM, on a view or on a record. Each of them tells its own. \
Describe one to know its parameters: nothing changes. Then send the values: it is done as if \
the person had pressed the button, and the key of the record to open comes back. Send the \
`request` of the description too: after a cut, the same one sent again never does it twice.

A masked value, such as an IBAN, only tells its last characters: `•••• 0189`. The action \
`reveal` of the record gives the whole one in `shown`, to those who may have it, and the \
history of the record says so. Sent back as it was told, a masked value stays what it is.

Some fields only change once someone else accepts it. Saving a record then succeeds, and it \
keeps the former value until that is done. The actions `accept_change`, `refuse_change` and \
`withdraw_change` of the record tell the changes that the owner of the key can answer. Nobody \
accepts their own, whether they asked for it here or on the screen.

A **file** is sent before the action that gives it to a record. The parameter tells in \
`upload` where to send it, and what is accepted. The answer has its `key`, to give as the value \
of the parameter. `/files/{key}` gives what a file holds to those who see its record.

An **import** was set up in the CRM: it says where each column of a spreadsheet goes. Send a \
file to its address, or ask for a trial first. The answer comes at once, with the `id` of the \
run: ask for it until its `state` is no longer `running`, then read the rows that were \
refused. Of a trial, read what each row would make of its record too, without waiting for \
the end.

The key of the API sees what its owner sees, within its access profile. What they do not see \
is not there, as if it did not exist.

Names (`name`, `key`) never change, and texts for people (`label`, `text`) do. These are in \
the language that `Accept-Language` asks for among `fr`, `en`, `es`, `de` and `it`, or in the \
language of the owner of the key.

Within this version, fields may be added to the answers, and values to the lists of types and \
of codes: a program must accept those that it does not know. None is ever taken out.";

fn contract() -> Value {
    let settings = SchemaSettings::draft2020_12()
        .for_serialize()
        .with(|settings| {
            settings.definitions_path = "/components/schemas".into();
            settings.meta_schema = None;
        });
    let mut schemas = settings.into_generator();
    let text = |name: &str, of: &str| {
        json!({
            "name": name, "in": "path", "required": true, "description": of,
            "schema": { "type": "string" },
        })
    };
    let option = |name: &str, of: &str, schema: Value| json!({ "name": name, "in": "query", "description": of, "schema": schema });
    let limit = option(
        "limit",
        "How many lines to read at most.",
        json!({ "type": "integer", "minimum": 1, "maximum": MAX_LINES, "default": 50 }),
    );
    let offset = option(
        "offset",
        "How many lines to leave out first: those that were already read.",
        json!({ "type": "integer", "minimum": 0, "default": 0 }),
    );
    let view = text("view", "The `name` of a view.");
    let key = text("key", "The `key` of a record.");
    let filters = json!({
        "name": "filters", "in": "query", "style": "form", "explode": true,
        "description": "Each filter that the view tells is a parameter of its own, such as \
            `status=customer`. With several ones, records meet all of them.",
        "schema": { "type": "object", "additionalProperties": { "type": "string" } },
    });
    let action = text("action", "The `name` of an action.");
    let doing = schemas.subschema_for::<Doing>();
    let mut paths = json!({
        "/views": { "get": call::<Views>(
            &mut schemas, "listViews", "List the views",
            "In the order of the menu of the CRM.", &[],
        ) },
        "/views/{view}": { "get": call::<View>(
            &mut schemas, "describeView", "Describe a view",
            "Its columns, its filters with what can be given to them, and its orders.",
            &[&view],
        ) },
        "/views/{view}/records": { "get": call::<Records>(
            &mut schemas, "listRecords", "Read the records of a view",
            "Without any parameter, those that the screen shows when it opens: the archived \
                ones are not there.",
            &[
                &view,
                &option("search", "Part of a name.", json!({ "type": "string" })),
                &option(
                    "archived", "Only the archived ones.",
                    json!({ "type": "boolean", "default": false }),
                ),
                &filters,
                &option(
                    "sort", "The `name` of one of the `sorts` of the view.",
                    json!({ "type": "string" }),
                ),
                &limit,
                &offset,
            ],
        ) },
        "/views/{view}/records/{key}": { "get": call::<Record>(
            &mut schemas, "openRecord", "Open a record",
            "With the fields and the sections of its page. Each section only has its first \
                lines: ask for the next ones with its name as `section`, and the number of \
                those already read as `offset`. An archived record opens too.",
            &[
                &view,
                &key,
                &option(
                    "section", "Only this section, by its `name`.",
                    json!({ "type": "string" }),
                ),
                &limit,
                &offset,
                &option(
                    "sources",
                    "With the history of the records that this one comes from. The `record` of a \
                        line tells which one it is about.",
                    json!({ "type": "boolean", "default": false }),
                ),
            ],
        ) },
    });
    let bytes = json!({ "application/octet-stream": {
        "schema": { "type": "string", "format": "binary" },
    } });
    let mut read = call::<File>(
        &mut schemas,
        "readFile",
        "Read a file",
        "What it holds, with its type and its name in the headers.",
        &[&text("key", "The `key` of a file.")],
    );
    read["responses"]["200"]["content"] = json!({ "*/*": bytes["application/octet-stream"] });
    let mut sent = call::<File>(
        &mut schemas,
        "sendFile",
        "Send a file",
        "For a field that a parameter of an action tells in `upload`. Then give its `key` to this \
            action: a file that no record has is soon erased.",
        &[
            &text("key", "The one that is in the `address` of `upload`."),
            &json!({
                "name": "name", "in": "query", "required": true,
                "description": "What people will read, such as `quote.pdf`.",
                "schema": { "type": "string" },
            }),
        ],
    );
    sent["requestBody"] = json!({ "required": true, "content": bytes });
    let done = sent["responses"]["200"].take();
    sent["responses"]["201"] = done;
    if let Some(responses) = sent["responses"].as_object_mut() {
        responses.remove("200");
    }
    paths["/files/{key}"] = json!({ "get": read, "post": sent });
    let given = json!({
        "name": "given", "in": "query",
        "description": "Values by the `name` of each parameter, to be told the parameters that \
            follow from them, such as `{\"type\": \"link\"}` for a field.",
        "content": { "application/json": { "schema": { "type": "object" } } },
    });
    for (path, place, parameters) in [
        (
            "/views/{view}/actions/{action}",
            "View",
            vec![&view, &action],
        ),
        (
            "/views/{view}/records/{key}/actions/{action}",
            "Record",
            vec![&view, &key, &action],
        ),
    ] {
        let asked = [parameters.clone(), vec![&given]].concat();
        let described = call::<Action>(
            &mut schemas,
            &format!("describe{place}Action"),
            "Describe an action",
            "Its parameters, with what each of them is when it is not given, and the \
                `request` to send back. Nothing changes.",
            &asked,
        );
        let mut done = call::<Done>(
            &mut schemas,
            &format!("do{place}Action"),
            "Do an action",
            "As if the person pressed the button. When values are refused, nothing is done: \
                `errors` tells all of them, and `action` describes it again.",
            &parameters,
        );
        done["requestBody"] = json!({
            "required": true, "content": { "application/json": { "schema": doing } },
        });
        done["responses"]["409"] = json!({ "$ref": "#/components/responses/Conflict" });
        paths[path] = json!({ "get": described, "post": done });
    }
    imports(&mut schemas, &mut paths);
    let problem = schemas.subschema_for::<Problem>();
    let refused = |description: &str| {
        json!({
            "description": description,
            "content": { "application/json": { "schema": problem } },
        })
    };
    let responses = json!({
        "BadRequest": refused("The address cannot be read."),
        "Unauthorized": refused("The key is missing, or does not work any more."),
        "Forbidden": refused("The key is not allowed to do this."),
        "NotFound": refused("There is no such view, record, section, import or run for this key."),
        "Invalid": refused("A parameter is refused: `field` says which one, `known` what it can be."),
        "Conflict": refused(
            "Not possible for now: `reason` says why, such as `changed_since` when someone \
                changed the record since it was described.",
        ),
        "TooManyCalls": {
            "description": "Too many calls in a minute: wait for `retry_after` seconds.",
            "headers": { "Retry-After": { "schema": { "type": "integer" } } },
            "content": { "application/json": { "schema": problem } },
        },
        "Unavailable": refused(
            "The answer took too long (`too_slow`: ask for less), or the CRM is not available \
                for the moment (`unavailable`: try again later).",
        ),
    });
    json!({
        "openapi": "3.1.0",
        "info": { "title": "CRM", "version": VERSION, "description": ABOUT },
        "servers": [{ "url": "/api/v1", "description": "At the address of the CRM" }],
        "security": [{ "key": [] }],
        "tags": [{ "name": "views", "description": "What is in the menu of the CRM" },
                 { "name": "imports", "description": "Files that fill the CRM" }],
        "paths": paths,
        "components": {
            "securitySchemes": { "key": {
                "type": "http", "scheme": "bearer",
                "description": "An API key. It is made in the CRM, in « My space › API access ».",
            } },
            "responses": responses,
            "schemas": schemas.take_definitions(true),
        },
    })
}

/// What [`crm_imports`] answers to programs.
fn imports(schemas: &mut SchemaGenerator, paths: &mut Value) {
    let text = |name: &str, of: &str| {
        json!({
            "name": name, "in": "path", "required": true, "description": of,
            "schema": { "type": "string" },
        })
    };
    let option = |name: &str, of: &str, schema: Value| json!({ "name": name, "in": "query", "description": of, "schema": schema });
    let import = text(
        "import",
        "The `name` of an import: the end of the address that its page shows.",
    );
    let run = text("run", "The `id` of a run.");
    let binary = json!({ "schema": { "type": "string", "format": "binary" } });
    let mut sent = call::<Followed>(
        schemas,
        "sendFile",
        "Send a file to import",
        "An `.xlsx` or a `.csv` file, of 50 MB and 100,000 rows at most. The good rows enter, and \
            the others are refused. One file at a time for an import: `import_running` says \
            that it is not done with the one before.",
        &[
            &import,
            &option(
                "trial",
                "Nothing is saved: the run says what would happen.",
                json!({ "type": "boolean", "default": false }),
            ),
            &option(
                "file",
                "The name of the file, for people.",
                json!({ "type": "string" }),
            ),
        ],
    );
    sent["requestBody"] = json!({
        "required": true, "content": { "application/octet-stream": binary },
    });
    let mut accepted = sent["responses"]["200"].take();
    accepted["description"] = json!("Received: it goes on by itself.");
    if let Some(responses) = sent["responses"].as_object_mut() {
        responses.remove("200");
        responses.insert("202".to_owned(), accepted);
    }
    sent["responses"]["409"] = json!({ "$ref": "#/components/responses/Conflict" });
    let followed = call::<Followed>(
        schemas,
        "followRun",
        "Follow a run",
        "How far it is, then what it did.",
        &[&import, &run],
    );
    let limit = option(
        "limit",
        "How many rows to read at most.",
        json!({ "type": "integer", "minimum": 1, "maximum": MOST, "default": 50 }),
    );
    let offset = option(
        "offset",
        "How many rows to leave out first: those that were already read.",
        json!({ "type": "integer", "minimum": 0, "default": 0 }),
    );
    let mut tried = call::<TriedRows>(
        schemas,
        "listTriedRows",
        "Read what a trial would do",
        "In the order of the file, the record that each row would make: every field, now and \
            after. Only of a trial, until it is imported. While it is `running`, the rows that \
            it went through are already there, and `total` grows.",
        &[&import, &run, &limit, &offset],
    );
    tried["responses"]["409"] = json!({ "$ref": "#/components/responses/Conflict" });
    let refused = call::<Refusals>(
        schemas,
        "listRefusedRows",
        "Read the refused rows",
        "In the order of the file, with all that is wrong with each of them.",
        &[&import, &run, &limit, &offset],
    );
    let mut file = call::<Refusals>(
        schemas,
        "downloadRefusedRows",
        "Download the refused rows",
        "An `.xlsx` file with the same columns, and what is wrong in one more. Once it is \
            corrected, it can be sent as it is.",
        &[&import, &run],
    );
    let xlsx = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    let mut content = json!({});
    content[xlsx] = binary;
    file["responses"]["200"]["content"] = content;
    file["responses"]["409"] = json!({ "$ref": "#/components/responses/Conflict" });
    for (path, method, mut call) in [
        ("/imports/{import}", "post", sent),
        ("/imports/{import}/runs/{run}", "get", followed),
        ("/imports/{import}/runs/{run}/rows", "get", tried),
        ("/imports/{import}/runs/{run}/refusals", "get", refused),
        ("/imports/{import}/runs/{run}/refusals/file", "get", file),
    ] {
        call["tags"] = json!(["imports"]);
        let mut one = json!({});
        one[method] = call;
        paths[path] = one;
    }
}

fn call<T: JsonSchema>(
    schemas: &mut SchemaGenerator,
    id: &str,
    summary: &str,
    description: &str,
    parameters: &[&Value],
) -> Value {
    let schema = schemas.subschema_for::<T>();
    let mut responses = json!({ "200": {
        "description": "Done.",
        "content": { "application/json": { "schema": schema } },
    } });
    for (status, name) in [
        ("400", "BadRequest"),
        ("401", "Unauthorized"),
        ("403", "Forbidden"),
        ("404", "NotFound"),
        ("422", "Invalid"),
        ("429", "TooManyCalls"),
        ("503", "Unavailable"),
    ] {
        responses[status] = json!({ "$ref": format!("#/components/responses/{name}") });
    }
    json!({
        "operationId": id, "tags": ["views"], "summary": summary, "description": description,
        "parameters": parameters, "responses": responses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUBLISHED: &str = include_str!("../contract/v1.json");
    const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/contract/v1.json");

    /// What a program may rely on: everything but the texts. The path of each is told.
    fn missing(published: &Value, now: Option<&Value>, path: &str, gone: &mut Vec<String>) {
        let Some(now) = now else {
            gone.push(path.to_owned());
            return;
        };
        match (published, now) {
            (Value::Object(published), Value::Object(_)) => {
                for (key, value) in published {
                    let is_text = ["description", "summary"].contains(&key.as_str());
                    if !is_text || !value.is_string() {
                        missing(value, now.get(key), &format!("{path}/{key}"), gone);
                    }
                }
            }
            // Their order says nothing.
            (Value::Array(published), Value::Array(now)) => {
                for (i, one) in published.iter().enumerate() {
                    let is_there = now.iter().any(|other| {
                        let mut gone = Vec::new();
                        missing(one, Some(other), "", &mut gone);
                        gone.is_empty()
                    });
                    if !is_there {
                        gone.push(format!("{path}/{i}"));
                    }
                }
            }
            (published, now) if published == now => {}
            _ => gone.push(path.to_owned()),
        }
    }

    /// With `PUBLISH_CONTRACT=1`, what was added is published.
    #[test]
    fn nothing_published_goes_away() {
        let now = contract();
        let published: Value = serde_json::from_str(PUBLISHED).unwrap();
        let mut gone = Vec::new();
        missing(&published["paths"], now.get("paths"), "paths", &mut gone);
        let components = now.get("components");
        missing(
            &published["components"],
            components,
            "components",
            &mut gone,
        );
        assert!(
            gone.is_empty(),
            "programs rely on this, which needs an address of its own (/api/v2): {gone:#?}"
        );
        if std::env::var_os("PUBLISH_CONTRACT").is_some() {
            // The order of the keys depends on how the program is built: always the same here.
            let mut now = now;
            now.sort_all_objects();
            let text = serde_json::to_string_pretty(&now).unwrap();
            std::fs::write(FILE, text + "\n").unwrap();
            return;
        }
        assert!(
            published == now,
            "the contract has more than what is published: run this test again with \
             PUBLISH_CONTRACT=1, and raise VERSION"
        );
    }

    #[test]
    fn what_goes_away_is_found() {
        let published = json!({
            "required": ["name", "key"],
            "properties": { "name": { "type": "string", "description": "A" } },
        });
        let gone = |now: Value| {
            let mut gone = Vec::new();
            missing(&published, Some(&now), "", &mut gone);
            // The order of the keys depends on how the program is built.
            gone.sort();
            gone
        };
        let more = json!({
            "required": ["key", "more", "name"],
            "properties": {
                "name": { "type": "string", "description": "B" },
                "more": { "type": "string" },
            },
        });
        assert!(gone(more).is_empty());
        let less = json!({ "required": ["name"], "properties": {} });
        assert_eq!(gone(less), ["/properties/name", "/required/1"]);
    }
}
