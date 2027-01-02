use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_guards::Narrowing;
use crm_kernel::events::Change;
use crm_kernel::records::{self, Values};
use crm_kernel::text::optional;
use crm_kernel::{
    Charged, Context, Error, Permission, Reason as Common, Result, TenantTx, acts, check_in_charge,
    events, history,
};
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crm_schemas::{Heirs, Specialization, Specializations};

use crate::anonymising::CONTACT;
use crate::model::{
    Contact, ContactAccount, ContactInput, Detail, ExtendedContact, LinkInput, LinkUpdate,
    NewContact,
};
use crate::reach::{EMAILS, PHONES};
use crate::{EMAIL_TABLE, LINKS, PHONE_TABLE, READ, Reason, TABLE, objects};

/// Columns of a [`Contact`]. Never `*`: tenants add columns to the table.
const COLUMNS: &str = "id, first_name, last_name, assigned_user_id, version, created_at,
    updated_at, archived_at, anonymised_at";

/// The linked table of the accounts of a contact, for [`acts`].
const LINKS_FIELD: &str = "accounts";

/// Type of the other object given with some events.
const ACCOUNT: &str = "account";

/// The contacts that the person sees: see `crm_kernel::seen`.
macro_rules! seen {
    ($n:literal) => {
        concat!(
            "($",
            $n,
            "::uuid[] IS NULL OR assigned_user_id = ANY ($",
            $n,
            ") OR id IN (SELECT contacts.contacts_open()))"
        )
    };
}

/// Not found too if the person does not see it.
pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Contact> {
    let owners = tx.owners_seen(READ);
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM contacts.contacts WHERE id = $1 AND {}",
        seen!(2)
    )))
    .bind(id)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)
}

/// Makes the other changes of a contact wait until the end of the transaction.
pub async fn lock(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    let owners = tx.owners_seen(READ);
    let found = sqlx::query(concat!(
        "SELECT FROM contacts.contacts WHERE id = $1 AND ",
        seen!(2),
        " FOR UPDATE"
    ))
    .bind(id)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?;
    found.map(|_| ()).ok_or(Error::NotFound)
}

pub struct Filter {
    /// Part of the name, of the e-mail, or of a number whatever its spaces.
    pub search: Option<String>,
    pub account_id: Option<Uuid>,
    pub assigned_user_id: Option<Uuid>,
    /// Only those with a value that does not respect what this property asks.
    pub off_rule: Option<Uuid>,
    /// Only those that a calculated field comes from: see `crm_schemas::narrowed`.
    pub counted_by: Option<String>,
    /// A calculated field, when they are not in their usual order: see `crm_schemas::order_by`.
    pub by: Option<String>,
    /// A guard that they meet, and where they are in their workflows.
    pub narrowing: Narrowing,
    /// Fields that name people, each with who it must name: see `crm_schemas::people_asked`.
    pub people: Vec<(String, String)>,
    pub archived: bool,
    pub limit: i64,
    pub offset: i64,
}

/// One page of contacts sorted by name, and the total number of matches.
pub async fn list(
    tx: &mut TenantTx,
    ctx: &Context,
    filter: &Filter,
) -> Result<(Vec<Contact>, i64)> {
    let only = crm_schemas::narrowed(
        tx,
        &TABLE,
        &[&EMAIL_TABLE, &PHONE_TABLE, &LINKS],
        filter.off_rule,
        filter.counted_by.as_deref(),
        filter.archived,
    )
    .await?;
    // Who works with an account that the person does not see is not told.
    if let Some(account) = filter.account_id
        && crm_accounts::find(tx, account).await?.is_none()
    {
        return Ok((Vec::new(), 0));
    }
    let owners = tx.owners_seen(READ);
    const MATCHES: &str = concat!(
        r"FROM contacts.contacts c
         WHERE ($1::text IS NULL
                OR strpos(lower(concat_ws(' ', first_name, last_name, first_name)), lower($1)) > 0
                OR EXISTS (SELECT FROM contacts.emails e
                           WHERE e.contact_id = c.id AND strpos(e.value, lower($1)) > 0)
                OR ($1 ~ '^[0-9+(][0-9 .()/-]*[0-9]$'
                    AND EXISTS (SELECT FROM contacts.phones p WHERE p.contact_id = c.id
                        AND strpos(regexp_replace(p.value, '[ .()/-]', '', 'g'),
                                   regexp_replace($1, '[ .()/-]', '', 'g')) > 0))
                OR {masked})
           AND ($2::uuid IS NULL OR EXISTS (
                SELECT FROM contacts.links l WHERE l.contact_id = c.id AND l.account_id = $2))
           AND (archived_at IS NOT NULL) = $3
           AND ($4::uuid IS NULL OR assigned_user_id = $4)
           AND ($5::uuid[] IS NULL OR id = ANY ($5))
           AND ",
        seen!(6)
    );
    let people = crm_schemas::naming_all(tx, &TABLE, "c", &filter.people).await?;
    let (guard, first) = (filter.narrowing).sql(tx, ctx, "contact", "c", 7).await?;
    let masked = crm_schemas::found_by_value(tx, &TABLE, "c.id", filter.search.as_deref()).await?;
    let matches = format!(
        "{} AND {people} AND {}",
        MATCHES.replace("{masked}", &masked),
        guard.sql
    );
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {matches}")))
        .bind(&filter.search)
        .bind(filter.account_id)
        .bind(filter.archived)
        .bind(filter.assigned_user_id)
        .bind(&only)
        .bind(&owners)
        .bind(&guard.input)
        .fetch_one(tx.conn())
        .await?;
    let order = match &filter.by {
        Some(by) => crm_schemas::order_by(tx, &TABLE, "c", by).await?,
        None => "lower(last_name), lower(first_name)".to_owned(),
    };
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} {matches} ORDER BY {first}{order}, id LIMIT $8 OFFSET $9"
    )))
    .bind(&filter.search)
    .bind(filter.account_id)
    .bind(filter.archived)
    .bind(filter.assigned_user_id)
    .bind(&only)
    .bind(&owners)
    .bind(&guard.input)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(tx.conn())
    .await?;
    Ok((items, total))
}

#[derive(Deserialize, sqlx::FromRow)]
struct Link {
    id: Uuid,
    contact_id: Uuid,
    account_id: Uuid,
    job_title: Option<String>,
}

/// Accounts of some contacts, sorted by name. Only those that the person sees.
pub async fn accounts(
    tx: &mut TenantTx,
    contacts: &[Uuid],
) -> Result<HashMap<Uuid, Vec<ContactAccount>>> {
    let definition = LINKS.definition(tx).await?;
    let links: Vec<Link> = sqlx::query_as(
        "SELECT id, contact_id, account_id, job_title FROM contacts.links WHERE contact_id = ANY($1)",
    )
    .bind(contacts)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = links.iter().map(|link| link.id).collect();
    let mut values = LINKS.read_all(tx, &ids, definition.as_ref()).await?;
    let mut theirs = crm_schemas::specializations_of_rows(tx, &LINKS, &ids).await?;
    let links = links.into_iter().map(|link| {
        let extended = values.remove(&link.id).unwrap_or_default();
        let specializations = theirs.remove(&link.id).unwrap_or_default();
        (link, extended, specializations)
    });
    named(tx, links.collect()).await
}

/// `links` come with the values of their custom properties, and with what only some have.
async fn named(
    tx: &mut TenantTx,
    links: Vec<(Link, Map<String, Value>, Vec<Specialization>)>,
) -> Result<HashMap<Uuid, Vec<ContactAccount>>> {
    let ids: Vec<Uuid> = links.iter().map(|(link, ..)| link.account_id).collect();
    let names = crm_accounts::names(tx, &ids).await?;
    let mut result: HashMap<Uuid, Vec<ContactAccount>> = HashMap::new();
    for (link, extended, specializations) in links {
        let Some(name) = names.get(&link.account_id) else {
            continue;
        };
        result
            .entry(link.contact_id)
            .or_default()
            .push(ContactAccount {
                link_id: link.id,
                account_id: link.account_id,
                name: name.clone(),
                job_title: link.job_title,
                extended,
                specializations,
            });
    }
    for accounts in result.values_mut() {
        accounts.sort_by_key(|account| (account.name.to_lowercase(), account.account_id));
    }
    Ok(result)
}

pub async fn create(tx: &mut TenantTx, new: NewContact) -> Result<ExtendedContact> {
    create_as(tx, Uuid::now_v7(), new).await
}

/// The same with an id that was chosen before.
pub async fn create_as(tx: &mut TenantTx, id: Uuid, new: NewContact) -> Result<ExtendedContact> {
    let input = new.contact.validated()?;
    check_in_charge(tx, READ, input.assigned_user_id, None).await?;
    let definition = TABLE.definition(tx).await?;
    let given = TABLE
        .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
        .await?;
    let specializations = Specializations::of(tx, &TABLE, None, &input.specializations).await?;
    let contact: Contact = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO contacts.contacts (id, first_name, last_name, assigned_user_id)
         VALUES ($1, $2, $3, $4) RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(input.first_name)
    .bind(input.last_name)
    .bind(input.assigned_user_id)
    .fetch_one(tx.conn())
    .await?;
    TABLE
        .save(tx, id, definition.as_ref(), &given, &Map::new())
        .await?;
    specializations.save(tx, id).await?;
    EMAILS.add_all(tx, id, new.emails).await?;
    PHONES.add_all(tx, id, new.phones).await?;
    let related: Vec<_> = new
        .account
        .iter()
        .map(|link| (ACCOUNT, link.account_id))
        .collect();
    if let Some(link) = new.account {
        insert_link(tx, (id, Uuid::now_v7()), link)
            .await
            .map_err(|error| error.within("account"))?;
    }
    acts::check_new(tx, CONTACT, id).await?;
    events::record_about(tx, objects::CONTACT_CREATED, id, &related).await?;
    let extended = crm_schemas::told(definition.as_ref(), given.into_now());
    Ok(ExtendedContact { contact, extended })
}

/// Replaces all editable fields, provided nobody changed the contact since
/// the client read `version`. Does nothing if they are already as requested.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    version: i32,
    input: ContactInput,
    needs: Option<Permission>,
) -> Result<ExtendedContact> {
    let conflict = || Error::conflict(Common::RecordChanged);
    let input = input.validated()?;
    let before = get(tx, id).await?;
    if before.version != version {
        return Err(conflict());
    }
    let charged = Charged {
        table: TABLE.name,
        id,
        in_charge: before.assigned_user_id,
    };
    check_in_charge(tx, READ, input.assigned_user_id, Some(charged)).await?;
    let definition = TABLE.definition(tx).await?;
    let current = TABLE.read(tx, id, definition.as_ref()).await?;
    let given = TABLE
        .given(tx, Some(id), definition.as_ref(), &input.extended, &current)
        .await?;
    let specializations = Specializations::of(tx, &TABLE, Some(id), &input.specializations).await?;
    let kept = input.matches(&before) && *given.now() == current;
    specializations.check(tx, needs, !kept || given.waits())?;
    let same = kept && !specializations.change();
    if same && !given.waits() && !specializations.waits() {
        return Ok(ExtendedContact {
            contact: before,
            extended: current,
        });
    }
    let wanted = given.all();
    let (had, has) = ((&before, &current), (&input, &wanted));
    let parts = specializations.changed();
    acts::check_fields(tx, CONTACT, id, had, has, &parts).await?;
    if same {
        // All that changes waits: the record stays as it is.
        TABLE
            .save(tx, id, definition.as_ref(), &given, &current)
            .await?;
        specializations.save(tx, id).await?;
        return Ok(ExtendedContact {
            contact: before,
            extended: current,
        });
    }
    // The version is checked again: someone else may have saved meanwhile.
    let contact: Contact = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE contacts.contacts
         SET first_name = $3, last_name = $4, assigned_user_id = $5,
             version = version + 1, updated_at = now()
         WHERE id = $1 AND version = $2 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(version)
    .bind(input.first_name)
    .bind(input.last_name)
    .bind(input.assigned_user_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(conflict)?;
    TABLE
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    specializations.save(tx, id).await?;
    events::record(tx, objects::CONTACT_UPDATED, id).await?;
    let extended = crm_schemas::told(definition.as_ref(), given.into_now());
    Ok(ExtendedContact { contact, extended })
}

/// Adds a contact, or changes some fields of one: see [`crm_kernel::records`].
pub async fn write(tx: &mut TenantTx, id: Option<Uuid>, values: &Values) -> Result<Uuid> {
    let Some(id) = id else {
        let new = NewContact {
            contact: records::input(values)?,
            emails: Vec::new(),
            phones: Vec::new(),
            account: None,
        };
        return Ok(create(tx, new).await?.contact.id);
    };
    let ExtendedContact { contact, extended } = get_extended(tx, id).await?;
    let current = ContactInput {
        first_name: contact.first_name,
        last_name: contact.last_name,
        assigned_user_id: contact.assigned_user_id,
        extended,
        specializations: crm_schemas::specializations_given(tx, &TABLE, id, values).await?,
    };
    let input = records::input_over(&current, values)?;
    update(tx, id, contact.version, input, None).await?;
    Ok(id)
}

/// Archives or restores a contact. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Contact> {
    let before = get(tx, id).await?;
    if before.archived_at.is_some() == archived {
        return Ok(before);
    }
    acts::check_archiving(tx, CONTACT, id, archived).await?;
    let owners = tx.owners_seen(READ);
    let changed: Option<Contact> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE contacts.contacts
         SET archived_at = CASE WHEN $2 THEN now() END, version = version + 1, updated_at = now()
         WHERE id = $1 AND (archived_at IS NOT NULL) <> $2 AND {}
         RETURNING {COLUMNS}",
        seen!(3)
    )))
    .bind(id)
    .bind(archived)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?;
    let Some(contact) = changed else {
        return get(tx, id).await;
    };
    let kind = if archived {
        objects::CONTACT_ARCHIVED
    } else {
        objects::CONTACT_RESTORED
    };
    events::record(tx, kind, id).await?;
    crm_schemas::refuse_duplicates(tx, TABLE.name, None, id).await?;
    Ok(contact)
}

pub async fn get_extended(tx: &mut TenantTx, id: Uuid) -> Result<ExtendedContact> {
    let contact = get(tx, id).await?;
    let definition = TABLE.definition(tx).await?;
    let extended = TABLE.read(tx, id, definition.as_ref()).await?;
    Ok(ExtendedContact { contact, extended })
}

/// The whole record as it was at a past time, for those who see it now. Accounts
/// bear their current name.
pub async fn get_at(tx: &mut TenantTx, id: Uuid, at: DateTime<Utc>) -> Result<Detail> {
    get(tx, id).await?;
    let contact = history::row_at(tx, "contacts.contacts", id, at)
        .await?
        .ok_or(Error::NotFound)?;
    let extended = TABLE.read_at(tx, id, at).await?;
    let links: Vec<(Link, _)> = LINKS.rows_at(tx, id, at).await?;
    let mut theirs = crm_schemas::specializations_of_rows_at(tx, &LINKS, id, at).await?;
    let links = links.into_iter().map(|(link, extended)| {
        let specializations = theirs.remove(&link.id).unwrap_or_default();
        (link, extended, specializations)
    });
    let accounts = named(tx, links.collect())
        .await?
        .remove(&id)
        .unwrap_or_default();
    Ok(Detail {
        contact: ExtendedContact { contact, extended },
        emails: EMAILS.at(tx, id, at).await?,
        phones: PHONES.at(tx, id, at).await?,
        accounts,
        anonymised: None,
        specializations: crm_schemas::specializations_at(tx, &TABLE, id, at).await?,
    })
}

/// Whether the person sees someone who works with this account.
pub async fn has_contacts(tx: &mut TenantTx, account_id: Uuid) -> Result<bool> {
    let owners = tx.owners_seen(READ);
    Ok(sqlx::query_scalar(concat!(
        "SELECT EXISTS (SELECT FROM contacts.contacts c
             WHERE EXISTS (SELECT FROM contacts.links l
                           WHERE l.contact_id = c.id AND l.account_id = $1) AND ",
        seen!(2),
        ")"
    ))
    .bind(account_id)
    .bind(owners)
    .fetch_one(tx.conn())
    .await?)
}

/// Links a contact to one more account.
pub async fn link(tx: &mut TenantTx, id: Uuid, input: LinkInput) -> Result<()> {
    link_as(tx, (id, Uuid::now_v7()), input).await
}

/// The same with an id that was chosen before, for the link.
pub async fn link_as(
    tx: &mut TenantTx,
    (id, link_id): (Uuid, Uuid),
    input: LinkInput,
) -> Result<()> {
    get(tx, id).await?;
    acts::check_rows(tx, CONTACT, id, LINKS_FIELD).await?;
    let account = (ACCOUNT, input.account_id);
    insert_link(tx, (id, link_id), input).await?;
    events::record_about(tx, objects::ACCOUNT_ADDED, id, &[account]).await
}

async fn insert_link(
    tx: &mut TenantTx,
    (id, link_id): (Uuid, Uuid),
    input: LinkInput,
) -> Result<()> {
    let job_title = optional("job_title", input.job_title)?;
    let definition = LINKS.definition(tx).await?;
    let given = LINKS
        .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
        .await?;
    let specializations = Specializations::of(tx, &LINKS, None, &input.specializations).await?;
    if crm_accounts::find(tx, input.account_id).await?.is_none() {
        return Err(Error::invalid(crm_accounts::Reason::UnknownAccount).on("account_id"));
    }
    let added = sqlx::query(
        "INSERT INTO contacts.links (id, contact_id, account_id, job_title)
         VALUES ($1, $2, $3, $4) ON CONFLICT (contact_id, account_id) DO NOTHING",
    )
    .bind(link_id)
    .bind(id)
    .bind(input.account_id)
    .bind(job_title)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if added == 0 {
        return Err(Error::conflict(Reason::AlreadyLinked).on("account_id"));
    }
    LINKS
        .save(tx, link_id, definition.as_ref(), &given, &Map::new())
        .await?;
    specializations.save(tx, link_id).await
}

/// A link is seen by those who see both ends.
async fn check_link(tx: &mut TenantTx, id: Uuid, account_id: Uuid) -> Result<()> {
    get(tx, id).await?;
    let seen = crm_accounts::find(tx, account_id).await?;
    seen.map(|_| ()).ok_or(Error::NotFound)
}

/// Changes the link of someone with an account. Does nothing if already so.
/// `needs`: as for [`update`].
pub async fn update_link(
    tx: &mut TenantTx,
    (id, account_id): (Uuid, Uuid),
    input: LinkUpdate,
    needs: Option<Permission>,
) -> Result<()> {
    let job_title = optional("job_title", input.job_title)?;
    check_link(tx, id, account_id).await?;
    crm_schemas::hold_rows(tx, id).await?;
    let (link_id, before): (Uuid, Option<String>) = sqlx::query_as(
        "SELECT id, job_title FROM contacts.links WHERE contact_id = $1 AND account_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(account_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    let definition = LINKS.definition(tx).await?;
    let current = LINKS.read(tx, link_id, definition.as_ref()).await?;
    let given = LINKS
        .given(
            tx,
            Some(link_id),
            definition.as_ref(),
            &input.extended,
            &current,
        )
        .await?;
    let specializations = &input.specializations;
    let specializations = Specializations::of(tx, &LINKS, Some(link_id), specializations).await?;
    let kept = before == job_title && *given.now() == current;
    specializations.check(tx, needs, !kept || given.waits())?;
    let same = kept && !specializations.change();
    if same && !given.waits() && !specializations.waits() {
        return Ok(());
    }
    acts::check_rows(tx, CONTACT, id, LINKS_FIELD).await?;
    sqlx::query("UPDATE contacts.links SET job_title = $2 WHERE id = $1")
        .bind(link_id)
        .bind(job_title)
        .execute(tx.conn())
        .await?;
    LINKS
        .save(tx, link_id, definition.as_ref(), &given, &current)
        .await?;
    specializations.save(tx, link_id).await?;
    if same {
        // All that changes waits.
        return Ok(());
    }
    events::record_about(tx, objects::ACCOUNT_UPDATED, id, &[(ACCOUNT, account_id)]).await
}

pub async fn unlink(tx: &mut TenantTx, id: Uuid, account_id: Uuid, heirs: &Heirs) -> Result<()> {
    check_link(tx, id, account_id).await?;
    acts::check_rows(tx, CONTACT, id, LINKS_FIELD).await?;
    crm_schemas::hold_rows(tx, id).await?;
    let links: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM contacts.links WHERE contact_id = $1 AND account_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(account_id)
    .fetch_all(tx.conn())
    .await?;
    if links.is_empty() {
        return Err(Error::NotFound);
    }
    let leaving = crm_schemas::leaving(tx, &LINKS, (id, &links), heirs).await?;
    sqlx::query("DELETE FROM contacts.links WHERE id = ANY ($1)")
        .bind(&links)
        .execute(tx.conn())
        .await?;
    leaving.gone(tx).await?;
    events::record_about(tx, objects::ACCOUNT_REMOVED, id, &[(ACCOUNT, account_id)]).await
}

/// Takes away the links to the accounts that whoever asks does not see.
pub async fn hide_links(tx: &mut TenantTx, changes: &mut Vec<Change>) -> Result<()> {
    let linked = |change: &Change| {
        let row = change.after.as_ref().or(change.before.as_ref())?;
        row["account_id"].as_str()?.parse::<Uuid>().ok()
    };
    let is_link = |change: &Change| change.table_name == LINKS.name;
    let links = changes.iter().filter(|change| is_link(change));
    let accounts: Vec<Uuid> = links.filter_map(linked).collect();
    if accounts.is_empty() {
        return Ok(());
    }
    let seen = match tx.allows(crm_accounts::READ) {
        true => crm_accounts::names(tx, &accounts).await?,
        false => HashMap::new(),
    };
    changes.retain(|change| {
        !is_link(change) || linked(change).is_some_and(|id| seen.contains_key(&id))
    });
    Ok(())
}
