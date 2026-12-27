use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::text::optional;
use crm_kernel::{Error, Result, TenantTx, events, history};
use serde::Deserialize;
use serde_json::Map;
use uuid::Uuid;

use crate::TABLE;
use crate::model::{Contact, ContactAccount, ContactInput, ExtendedContact, LinkInput};

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Contact> {
    sqlx::query_as("SELECT * FROM contacts.contacts WHERE id = $1")
        .bind(id)
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

pub struct Filter {
    /// Part of the name, of the e-mail, or of a number whatever its spaces.
    pub search: Option<String>,
    pub account_id: Option<Uuid>,
    pub archived: bool,
    pub limit: i64,
    pub offset: i64,
}

/// One page of contacts sorted by name, and the total number of matches.
pub async fn list(tx: &mut TenantTx, filter: &Filter) -> Result<(Vec<Contact>, i64)> {
    const MATCHES: &str = r"FROM contacts.contacts c
         WHERE ($1::text IS NULL
                OR strpos(lower(concat_ws(' ', first_name, last_name, first_name)), lower($1)) > 0
                OR strpos(email, lower($1)) > 0
                OR ($1 ~ '^[0-9+(][0-9 .()/-]*[0-9]$'
                    AND strpos(regexp_replace(concat_ws(' / ', phone, mobile), '[ .()-]', '', 'g'),
                               regexp_replace($1, '[ .()/-]', '', 'g')) > 0))
           AND ($2::uuid IS NULL OR EXISTS (
                SELECT FROM contacts.links l WHERE l.contact_id = c.id AND l.account_id = $2))
           AND (archived_at IS NOT NULL) = $3";
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {MATCHES}")))
        .bind(&filter.search)
        .bind(filter.account_id)
        .bind(filter.archived)
        .fetch_one(tx.conn())
        .await?;
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * {MATCHES} ORDER BY lower(last_name), lower(first_name), id LIMIT $4 OFFSET $5"
    )))
    .bind(&filter.search)
    .bind(filter.account_id)
    .bind(filter.archived)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(tx.conn())
    .await?;
    Ok((items, total))
}

#[derive(Deserialize, sqlx::FromRow)]
struct Link {
    contact_id: Uuid,
    account_id: Uuid,
    job_title: Option<String>,
}

/// Accounts of some contacts, sorted by name.
pub async fn accounts(
    tx: &mut TenantTx,
    contacts: &[Uuid],
) -> Result<HashMap<Uuid, Vec<ContactAccount>>> {
    let links = sqlx::query_as(
        "SELECT contact_id, account_id, job_title FROM contacts.links WHERE contact_id = ANY($1)",
    )
    .bind(contacts)
    .fetch_all(tx.conn())
    .await?;
    named(tx, links).await
}

async fn named(tx: &mut TenantTx, links: Vec<Link>) -> Result<HashMap<Uuid, Vec<ContactAccount>>> {
    let ids: Vec<Uuid> = links.iter().map(|link| link.account_id).collect();
    let names = crm_accounts::names(tx, &ids).await?;
    let mut result: HashMap<Uuid, Vec<ContactAccount>> = HashMap::new();
    for link in links {
        let Some(name) = names.get(&link.account_id) else {
            continue;
        };
        result
            .entry(link.contact_id)
            .or_default()
            .push(ContactAccount {
                account_id: link.account_id,
                name: name.clone(),
                job_title: link.job_title,
            });
    }
    for accounts in result.values_mut() {
        accounts.sort_by_key(|account| (account.name.to_lowercase(), account.account_id));
    }
    Ok(result)
}

/// `link` is the first account of the contact, if any.
pub async fn create(
    tx: &mut TenantTx,
    input: ContactInput,
    link: Option<LinkInput>,
) -> Result<ExtendedContact> {
    let input = input.validated()?;
    let id = Uuid::now_v7();
    let definition = TABLE.definition(tx).await?;
    let extended = crm_schemas::validate(definition.as_ref(), &input.extended, &Map::new())?;
    let contact: Contact = sqlx::query_as(
        "INSERT INTO contacts.contacts (id, first_name, last_name, email, phone, mobile)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(id)
    .bind(input.first_name)
    .bind(input.last_name)
    .bind(input.email)
    .bind(input.phone)
    .bind(input.mobile)
    .fetch_one(tx.conn())
    .await?;
    TABLE
        .save(tx, id, definition.as_ref(), &extended, &Map::new())
        .await?;
    if let Some(link) = link {
        insert_link(tx, id, link).await?;
    }
    events::record(tx, "contact.created", id).await?;
    Ok(ExtendedContact { contact, extended })
}

/// Replaces all editable fields, provided nobody changed the contact since
/// the client read `version`. Does nothing if they are already as requested.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    version: i32,
    input: ContactInput,
) -> Result<ExtendedContact> {
    let conflict =
        || Error::Conflict("la fiche a été modifiée entre-temps, rechargez-la".to_owned());
    let input = input.validated()?;
    let before = get(tx, id).await?;
    if before.version != version {
        return Err(conflict());
    }
    let definition = TABLE.definition(tx).await?;
    let current = TABLE.read(tx, id, definition.as_ref()).await?;
    let extended = crm_schemas::validate(definition.as_ref(), &input.extended, &current)?;
    if input.matches(&before) && extended == current {
        return Ok(ExtendedContact {
            contact: before,
            extended,
        });
    }
    // The version is checked again: someone else may have saved meanwhile.
    let contact: Contact = sqlx::query_as(
        "UPDATE contacts.contacts
         SET first_name = $3, last_name = $4, email = $5, phone = $6, mobile = $7,
             version = version + 1, updated_at = now()
         WHERE id = $1 AND version = $2 RETURNING *",
    )
    .bind(id)
    .bind(version)
    .bind(input.first_name)
    .bind(input.last_name)
    .bind(input.email)
    .bind(input.phone)
    .bind(input.mobile)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(conflict)?;
    TABLE
        .save(tx, id, definition.as_ref(), &extended, &current)
        .await?;
    events::record(tx, "contact.updated", id).await?;
    Ok(ExtendedContact { contact, extended })
}

/// Archives or restores a contact. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Contact> {
    let changed: Option<Contact> = sqlx::query_as(
        "UPDATE contacts.contacts
         SET archived_at = CASE WHEN $2 THEN now() END, version = version + 1, updated_at = now()
         WHERE id = $1 AND (archived_at IS NOT NULL) <> $2 RETURNING *",
    )
    .bind(id)
    .bind(archived)
    .fetch_optional(tx.conn())
    .await?;
    let Some(contact) = changed else {
        return get(tx, id).await;
    };
    let kind = if archived {
        "contact.archived"
    } else {
        "contact.restored"
    };
    events::record(tx, kind, id).await?;
    Ok(contact)
}

pub async fn get_extended(tx: &mut TenantTx, id: Uuid) -> Result<ExtendedContact> {
    let contact = get(tx, id).await?;
    let definition = TABLE.definition(tx).await?;
    let extended = TABLE.read(tx, id, definition.as_ref()).await?;
    Ok(ExtendedContact { contact, extended })
}

/// The whole record as it was at a past time. Accounts bear their current name.
pub async fn get_at(
    tx: &mut TenantTx,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<(ExtendedContact, Vec<ContactAccount>)> {
    let contact = history::row_at(tx, "contacts.contacts", id, at)
        .await?
        .ok_or(Error::NotFound)?;
    let extended = TABLE.read_at(tx, id, at).await?;
    let links = history::children_at(tx, "contacts.links", "contact_id", id, at).await?;
    let accounts = named(tx, links).await?.remove(&id).unwrap_or_default();
    Ok((ExtendedContact { contact, extended }, accounts))
}

/// Links a contact to one more account.
pub async fn link(tx: &mut TenantTx, id: Uuid, input: LinkInput) -> Result<()> {
    get(tx, id).await?;
    insert_link(tx, id, input).await?;
    events::record(tx, "contact.account_added", id).await
}

async fn insert_link(tx: &mut TenantTx, id: Uuid, input: LinkInput) -> Result<()> {
    let job_title = optional("job_title", input.job_title)?;
    if crm_accounts::find(tx, input.account_id).await?.is_none() {
        return Err(Error::invalid("account_id : compte introuvable"));
    }
    let added = sqlx::query(
        "INSERT INTO contacts.links (id, contact_id, account_id, job_title)
         VALUES ($1, $2, $3, $4) ON CONFLICT (tenant_id, contact_id, account_id) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(input.account_id)
    .bind(job_title)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if added == 0 {
        return Err(Error::Conflict(
            "account_id : ce contact est déjà lié à ce compte".to_owned(),
        ));
    }
    Ok(())
}

/// Changes what someone does in an account. Does nothing if already so.
pub async fn update_link(
    tx: &mut TenantTx,
    id: Uuid,
    account_id: Uuid,
    job_title: Option<String>,
) -> Result<()> {
    let job_title = optional("job_title", job_title)?;
    let current: Option<String> = sqlx::query_scalar(
        "SELECT job_title FROM contacts.links WHERE contact_id = $1 AND account_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(account_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    if current == job_title {
        return Ok(());
    }
    sqlx::query(
        "UPDATE contacts.links SET job_title = $3 WHERE contact_id = $1 AND account_id = $2",
    )
    .bind(id)
    .bind(account_id)
    .bind(job_title)
    .execute(tx.conn())
    .await?;
    events::record(tx, "contact.account_updated", id).await
}

pub async fn unlink(tx: &mut TenantTx, id: Uuid, account_id: Uuid) -> Result<()> {
    let removed =
        sqlx::query("DELETE FROM contacts.links WHERE contact_id = $1 AND account_id = $2")
            .bind(id)
            .bind(account_id)
            .execute(tx.conn())
            .await?
            .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    events::record(tx, "contact.account_removed", id).await
}
