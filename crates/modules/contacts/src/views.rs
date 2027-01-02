//! How the contacts are listed, and what their page tells: see [`crm_kernel::views`].

use crm_guards::Narrowing;
use crm_kernel::culture::Names;
use crm_kernel::records::RecordType;
use crm_kernel::views::{
    Asked, Column, Kind, Line, Lines, Listing, Page, Part, Sheet, Sort, Table,
};
use crm_kernel::{IN_CHARGE, Result, TenantTx, views};
use crm_schemas::{columns, named_values};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::model::Contact;
use crate::reach::{Channel, EMAILS, PHONES, Reach};
use crate::{CONTACT, EMAIL_TABLE, LINKS, PHONE_TABLE, TABLE, store};

const BY_NAME: Names = Names::new(
    "Nom, de A à Z",
    "Name, A to Z",
    "Nombre, de la A a la Z",
    "Name, von A bis Z",
    "Nome, dalla A alla Z",
);
const ACCOUNT_ID: &str = "account_id";
const JOB_TITLE: &str = "job_title";
/// The fields that the program gives to an e-mail or to a phone.
const REACH: [&str; 2] = ["kind", "value"];

async fn record(tx: &mut TenantTx) -> Result<RecordType> {
    views::record(tx, "contact").await
}

/// The name of something that a contact has, as its columns tell it.
fn names_of(table: &crm_schemas::Table, key: &str) -> Names {
    let mut columns = table.columns.iter();
    let column = columns.find(|column| column.key == key);
    column.map_or(table.names, |column| column.names)
}

fn job_title() -> Column {
    Column::new(JOB_TITLE, names_of(&LINKS, JOB_TITLE), Kind::Text).about(LINKS.name, &[JOB_TITLE])
}

pub async fn listing(tx: &mut TenantTx) -> Result<Listing> {
    let in_charge = record(tx).await?.column(IN_CHARGE.key)?;
    let account = Kind::Record("account".to_owned());
    let account = Column::new(ACCOUNT_ID, names_of(&LINKS, ACCOUNT_ID), account)
        .about(LINKS.name, &[ACCOUNT_ID]);
    let with_accounts = tx.allows(crm_accounts::READ);
    let name = Column::new("name", CONTACT, Kind::Text);
    let mut all = vec![name.about(TABLE.name, &["first_name", "last_name"])];
    let mut filters = vec![in_charge.clone()];
    if with_accounts {
        let of_each = Kind::Group(vec![account.clone(), job_title()]);
        all.push(Column::new("accounts", crm_accounts::TABLE.names, of_each).many());
        filters.push(account);
    }
    for (key, table) in [("emails", &EMAIL_TABLE), ("phones", &PHONE_TABLE)] {
        let column = Column::new(key, names_of(&TABLE, key), Kind::Text).many();
        all.push(column.about(table.name, &["value"]));
    }
    all.push(in_charge);
    filters.extend(crm_schemas::people_filters(tx, &TABLE).await?);
    let mut sorts = vec![Sort::new("name", BY_NAME)];
    sorts.extend(crm_schemas::calculated_sorts(tx, &TABLE).await?);
    Ok(Listing {
        columns: all,
        filters,
        sorts,
        // Its page only tells its name there.
        head: Vec::new(),
    })
}

fn name_of(contact: &Contact) -> String {
    let first = contact.first_name.as_deref();
    let names = first.into_iter().chain([contact.last_name.as_str()]);
    names.collect::<Vec<_>>().join(" ")
}

pub async fn lines(tx: &mut TenantTx, asked: &Asked) -> Result<Lines> {
    let (contacts, total) = find(tx, asked, asked.id(ACCOUNT_ID)?).await?;
    let ids: Vec<Uuid> = contacts.iter().map(|contact| contact.id).collect();
    let mut told = reaches(tx, &ids).await?;
    let mut accounts = match tx.allows(crm_accounts::READ) {
        true => store::accounts(tx, &ids).await?,
        false => Default::default(),
    };
    let lines = contacts.iter().zip(&mut told).map(|(contact, values)| {
        let accounts = accounts.remove(&contact.id).unwrap_or_default();
        let accounts = accounts
            .iter()
            .map(|account| json!({ ACCOUNT_ID: account.account_id, JOB_TITLE: account.job_title }));
        values.insert("name".to_owned(), json!(name_of(contact)));
        values.insert("accounts".to_owned(), accounts.collect());
        values.insert(IN_CHARGE.key.to_owned(), json!(contact.assigned_user_id));
        Line {
            id: Some(contact.id),
            values: std::mem::take(values),
        }
    });
    Ok(Lines {
        lines: lines.collect(),
        total,
    })
}

async fn find(
    tx: &mut TenantTx,
    asked: &Asked,
    account_id: Option<Uuid>,
) -> Result<(Vec<Contact>, i64)> {
    let filter = store::Filter {
        search: asked.search.clone(),
        account_id,
        assigned_user_id: asked.id(IN_CHARGE.key)?,
        off_rule: asked.off_rule,
        counted_by: asked.counted_by.clone(),
        by: crm_schemas::by_field(asked.sort.as_deref(), false),
        narrowing: Narrowing::of(asked),
        people: crm_schemas::people_asked(&asked.filters),
        archived: asked.archived,
        limit: asked.page.limit,
        offset: asked.page.offset,
    };
    let ctx = tx.context().clone();
    store::list(tx, &ctx, &filter).await
}

/// The e-mails and the phones of each of these contacts, in the same order.
async fn reaches(tx: &mut TenantTx, contacts: &[Uuid]) -> Result<Vec<Map<String, Value>>> {
    let mut all = vec![Map::new(); contacts.len()];
    for (key, channel) in [("emails", &EMAILS), ("phones", &PHONES)] {
        let mut found = channel.of(tx, contacts).await?;
        for (id, values) in contacts.iter().zip(&mut all) {
            let reaches: Vec<Reach> = found.remove(id).unwrap_or_default();
            let reaches = reaches.into_iter().map(|reach| Value::String(reach.value));
            values.insert(key.to_owned(), reaches.collect());
        }
    }
    Ok(all)
}

pub async fn sheet(tx: &mut TenantTx, id: Uuid) -> Result<Sheet> {
    let contact = store::get(tx, id).await?;
    Ok(Sheet {
        name: name_of(&contact),
        version: contact.version,
        in_charge: contact.assigned_user_id,
        created_at: contact.created_at,
        updated_at: contact.updated_at,
        archived_at: contact.archived_at,
        values: Map::new(),
    })
}

pub async fn part(tx: &mut TenantTx, key: &str, id: Uuid, page: Page) -> Result<Option<Part>> {
    Ok(Some(match key {
        "contacts.contacts" => of_account(tx, id, page).await?,
        "contacts.accounts" => accounts(tx, id, page).await?,
        "contacts.reaches" => how_to_reach(tx, id).await?,
        _ => return Ok(None),
    }))
}

/// The contacts of an account.
async fn of_account(tx: &mut TenantTx, account: Uuid, page: Page) -> Result<Part> {
    const OWN: [&str; 4] = ["name", JOB_TITLE, "emails", "phones"];
    let definition = LINKS.definition(tx).await?;
    let mut shown = vec![Column::new("name", CONTACT, Kind::Text), job_title()];
    shown.extend(columns(tx, definition.as_ref(), &OWN).await?);
    shown.extend(crm_schemas::specialized_columns(tx, &LINKS).await?);
    for key in ["emails", "phones"] {
        shown.push(Column::new(key, names_of(&TABLE, key), Kind::Text).many());
    }
    let asked = Asked {
        page,
        ..Asked::default()
    };
    let (contacts, total) = find(tx, &asked, Some(account)).await?;
    let ids: Vec<Uuid> = contacts.iter().map(|contact| contact.id).collect();
    let mut told = reaches(tx, &ids).await?;
    let mut links = store::accounts(tx, &ids).await?;
    let lines = contacts.iter().zip(&mut told).map(|(contact, values)| {
        let links = links.remove(&contact.id).unwrap_or_default();
        let link = links.into_iter().find(|link| link.account_id == account);
        if let Some(link) = link {
            values.insert(JOB_TITLE.to_owned(), json!(link.job_title));
            values.extend(named_values(&OWN, link.extended));
            values.extend(crm_schemas::specialized_values(link.specializations));
        }
        values.insert("name".to_owned(), json!(name_of(contact)));
        Line {
            id: Some(contact.id),
            values: std::mem::take(values),
        }
    });
    Ok(Part::Lines(Table {
        object: Some("contact"),
        columns: shown,
        lines: Lines {
            lines: lines.collect(),
            total,
        },
    }))
}

/// The accounts of a contact.
async fn accounts(tx: &mut TenantTx, contact: Uuid, page: Page) -> Result<Part> {
    const OWN: [&str; 2] = ["name", JOB_TITLE];
    let definition = LINKS.definition(tx).await?;
    let name = names_of(&LINKS, ACCOUNT_ID);
    let mut shown = vec![Column::new("name", name, Kind::Text), job_title()];
    shown.extend(columns(tx, definition.as_ref(), &OWN).await?);
    shown.extend(crm_schemas::specialized_columns(tx, &LINKS).await?);
    let mut links = store::accounts(tx, &[contact]).await?;
    let links = links.remove(&contact).unwrap_or_default();
    let total = i64::try_from(links.len()).unwrap_or(i64::MAX);
    let lines = page.of(links).into_iter().map(|link| {
        let mut values = named_values(&OWN, link.extended);
        values.extend(crm_schemas::specialized_values(link.specializations));
        values.insert("name".to_owned(), json!(link.name));
        values.insert(JOB_TITLE.to_owned(), json!(link.job_title));
        Line {
            id: Some(link.account_id),
            values,
        }
    });
    Ok(Part::Lines(Table {
        object: Some("account"),
        columns: shown,
        lines: Lines {
            lines: lines.collect(),
            total,
        },
    }))
}

/// All the e-mails and the phones of a contact, with their types.
async fn how_to_reach(tx: &mut TenantTx, contact: Uuid) -> Result<Part> {
    let record = record(tx).await?;
    let mut shown = Vec::new();
    let mut values = Map::new();
    let channels: [(&str, &Channel, &crm_schemas::Table); 2] = [
        ("emails", &EMAILS, &EMAIL_TABLE),
        ("phones", &PHONES, &PHONE_TABLE),
    ];
    for (key, channel, table) in channels {
        let mut of_each = record.part_columns(table.name);
        let definition = table.definition(tx).await?;
        of_each.extend(columns(tx, definition.as_ref(), &REACH).await?);
        of_each.extend(crm_schemas::specialized_columns(tx, table).await?);
        shown.push(Column::new(key, names_of(&TABLE, key), Kind::Group(of_each)).many());
        let reaches = channel.of_one(tx, contact).await?.into_iter();
        let reaches = reaches.map(|one| {
            let mut values = named_values(&REACH, one.extended);
            values.extend(crm_schemas::specialized_values(one.specializations));
            values.insert("kind".to_owned(), json!(one.reach.kind));
            values.insert("value".to_owned(), json!(one.reach.value));
            Value::Object(values)
        });
        values.insert(key.to_owned(), reaches.collect());
    }
    Ok(Part::Fields(shown, values))
}
