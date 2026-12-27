use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_kernel::{Error, Result, TenantTx, events, history};
use crm_schemas::Definition;
use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::Status;
use crate::address_types;
use crate::model::{Account, AccountInput, Address, AddressInput, ExtendedAccount};

/// Name of accounts in the `schemas` module.
pub const TARGET: &str = "accounts";

/// Reads an account of the current tenant, archived or not.
pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Account>> {
    Ok(
        sqlx::query_as("SELECT * FROM accounts.accounts WHERE id = $1")
            .bind(id)
            .fetch_optional(tx.conn())
            .await?,
    )
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Account> {
    find(tx, id).await?.ok_or(Error::NotFound)
}

pub struct Filter {
    pub search: Option<String>,
    pub status: Option<Status>,
    pub assigned_user_id: Option<Uuid>,
    pub archived: bool,
    pub limit: i64,
    pub offset: i64,
}

/// One page of accounts sorted by name, and the total number of matches.
pub async fn list(tx: &mut TenantTx, filter: &Filter) -> Result<(Vec<Account>, i64)> {
    const MATCHES: &str = "FROM accounts.accounts
         WHERE ($1::text IS NULL OR strpos(lower(name), lower($1)) > 0
                OR strpos(lower(registration_number), lower($1)) > 0)
           AND ($2::text IS NULL OR status = $2)
           AND (archived_at IS NOT NULL) = $3
           AND ($4::uuid IS NULL OR assigned_user_id = $4)";
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {MATCHES}")))
        .bind(&filter.search)
        .bind(filter.status)
        .bind(filter.archived)
        .bind(filter.assigned_user_id)
        .fetch_one(tx.conn())
        .await?;
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * {MATCHES} ORDER BY lower(name), id LIMIT $5 OFFSET $6"
    )))
    .bind(&filter.search)
    .bind(filter.status)
    .bind(filter.archived)
    .bind(filter.assigned_user_id)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(tx.conn())
    .await?;
    Ok((items, total))
}

pub async fn create(tx: &mut TenantTx, input: AccountInput) -> Result<ExtendedAccount> {
    let input = input.validated()?;
    let id = Uuid::now_v7();
    check_parent(tx, id, input.parent_id).await?;
    check_assigned_user(tx, input.assigned_user_id, None).await?;
    let definition = crm_schemas::for_target(tx, TARGET).await?;
    let extended = validate_extended(definition.as_ref(), &input.extended, &Map::new())?;
    let account: Account = sqlx::query_as(
        "INSERT INTO accounts.accounts
             (id, name, status, registration_number, vat_number, website, phone, industry, parent_id,
              assigned_user_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING *",
    )
    .bind(id)
    .bind(input.name)
    .bind(input.status)
    .bind(input.registration_number)
    .bind(input.vat_number)
    .bind(input.website)
    .bind(input.phone)
    .bind(input.industry)
    .bind(input.parent_id)
    .bind(input.assigned_user_id)
    .fetch_one(tx.conn())
    .await?;
    save_extended(tx, id, definition.as_ref(), &extended, &Map::new()).await?;
    events::record(tx, "account.created", id).await?;
    Ok(ExtendedAccount { account, extended })
}

/// Replaces all editable fields, provided nobody changed the account since
/// the client read `version`. Does nothing if they are already as requested.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    version: i32,
    input: AccountInput,
) -> Result<ExtendedAccount> {
    let conflict =
        || Error::Conflict("la fiche a été modifiée entre-temps, rechargez-la".to_owned());
    let input = input.validated()?;
    let before = get(tx, id).await?;
    if before.version != version {
        return Err(conflict());
    }
    check_parent(tx, id, input.parent_id).await?;
    check_assigned_user(tx, input.assigned_user_id, before.assigned_user_id).await?;
    let definition = crm_schemas::for_target(tx, TARGET).await?;
    let current = extended(tx, id, definition.as_ref()).await?;
    let extended = validate_extended(definition.as_ref(), &input.extended, &current)?;
    if input.matches(&before) && extended == current {
        return Ok(ExtendedAccount {
            account: before,
            extended,
        });
    }
    // The version is checked again: someone else may have saved meanwhile.
    let account: Account = sqlx::query_as(
        "UPDATE accounts.accounts
         SET name = $3, status = $4, registration_number = $5, vat_number = $6, website = $7,
             phone = $8, industry = $9, parent_id = $10, assigned_user_id = $11,
             version = version + 1, updated_at = now()
         WHERE id = $1 AND version = $2 RETURNING *",
    )
    .bind(id)
    .bind(version)
    .bind(input.name)
    .bind(input.status)
    .bind(input.registration_number)
    .bind(input.vat_number)
    .bind(input.website)
    .bind(input.phone)
    .bind(input.industry)
    .bind(input.parent_id)
    .bind(input.assigned_user_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(conflict)?;
    save_extended(tx, id, definition.as_ref(), &extended, &current).await?;
    events::record(tx, "account.updated", id).await?;
    Ok(ExtendedAccount { account, extended })
}

/// Archives or restores an account. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Account> {
    let changed: Option<Account> = sqlx::query_as(
        "UPDATE accounts.accounts
         SET archived_at = CASE WHEN $2 THEN now() END, version = version + 1, updated_at = now()
         WHERE id = $1 AND (archived_at IS NOT NULL) <> $2 RETURNING *",
    )
    .bind(id)
    .bind(archived)
    .fetch_optional(tx.conn())
    .await?;
    let Some(account) = changed else {
        return get(tx, id).await;
    };
    let kind = if archived {
        "account.archived"
    } else {
        "account.restored"
    };
    events::record(tx, kind, id).await?;
    Ok(account)
}

pub async fn get_extended(tx: &mut TenantTx, id: Uuid) -> Result<ExtendedAccount> {
    let account = get(tx, id).await?;
    let definition = crm_schemas::for_target(tx, TARGET).await?;
    let extended = extended(tx, id, definition.as_ref()).await?;
    Ok(ExtendedAccount { account, extended })
}

/// The whole record as it was at a past time.
pub async fn get_at(
    tx: &mut TenantTx,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<(ExtendedAccount, Vec<Address>)> {
    #[derive(Deserialize)]
    struct PastValue {
        field_id: Uuid,
        value: Value,
    }
    let account = history::row_at(tx, "accounts.accounts", id, at)
        .await?
        .ok_or(Error::NotFound)?;
    let addresses = history::children_at(tx, "accounts.addresses", "account_id", id, at).await?;
    let mut keys = crm_schemas::active_keys_at(tx, TARGET, at).await?;
    let table = "accounts.account_extended_values";
    let values: Vec<PastValue> = history::children_at(tx, table, "account_id", id, at).await?;
    let extended = values
        .into_iter()
        .filter_map(|past| Some((keys.remove(&past.field_id)?, past.value)))
        .collect();
    Ok((ExtendedAccount { account, extended }, addresses))
}

/// Stored values of the active properties, by property key.
async fn extended(
    tx: &mut TenantTx,
    account_id: Uuid,
    definition: Option<&Definition>,
) -> Result<Map<String, Value>> {
    let Some(definition) = definition else {
        return Ok(Map::new());
    };
    let rows: Vec<(Uuid, Value)> = sqlx::query_as(
        "SELECT field_id, value FROM accounts.account_extended_values WHERE account_id = $1",
    )
    .bind(account_id)
    .fetch_all(tx.conn())
    .await?;
    let mut values: HashMap<_, _> = rows.into_iter().collect();
    Ok(definition
        .active_fields()
        .filter_map(|field| Some((field.key.clone(), values.remove(&field.id)?)))
        .collect())
}

fn validate_extended(
    definition: Option<&Definition>,
    values: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    match definition {
        Some(definition) => definition.validate(values, current),
        None if values.is_empty() => Ok(Map::new()),
        None => Err(Error::invalid(
            "extended : aucune propriété personnalisée n'est définie",
        )),
    }
}

/// Writes the values that differ from the current ones, and only those: the
/// history shows real changes. Values of archived properties are left
/// untouched, so that restoring a property brings them back.
async fn save_extended(
    tx: &mut TenantTx,
    account_id: Uuid,
    definition: Option<&Definition>,
    extended: &Map<String, Value>,
    current: &Map<String, Value>,
) -> Result<()> {
    let (mut removed, mut ids, mut values) = (Vec::new(), Vec::new(), Vec::new());
    for field in definition.iter().flat_map(|d| d.active_fields()) {
        match extended.get(&field.key) {
            value if value == current.get(&field.key) => {}
            Some(value) => {
                ids.push(field.id);
                values.push(value);
            }
            None => removed.push(field.id),
        }
    }
    if !removed.is_empty() {
        sqlx::query(
            "DELETE FROM accounts.account_extended_values
             WHERE account_id = $1 AND field_id = ANY($2)",
        )
        .bind(account_id)
        .bind(removed)
        .execute(tx.conn())
        .await?;
    }
    if !ids.is_empty() {
        sqlx::query(
            "INSERT INTO accounts.account_extended_values (account_id, field_id, value)
             SELECT $1, * FROM unnest($2::uuid[], $3::jsonb[])
             ON CONFLICT (tenant_id, account_id, field_id) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(account_id)
        .bind(ids)
        .bind(values)
        .execute(tx.conn())
        .await?;
    }
    Ok(())
}

/// Only an active member can be put in charge. Someone who left stays in
/// charge of their accounts until these are given to someone else.
async fn check_assigned_user(
    tx: &mut TenantTx,
    user_id: Option<Uuid>,
    current: Option<Uuid>,
) -> Result<()> {
    match user_id {
        Some(id) if user_id != current && !crm_kernel::is_active_member(tx, id).await? => Err(
            Error::invalid("assigned_user_id : utilisateur introuvable ou désactivé"),
        ),
        _ => Ok(()),
    }
}

/// The parent must exist and not be the account itself or one of its
/// descendants.
async fn check_parent(tx: &mut TenantTx, id: Uuid, parent_id: Option<Uuid>) -> Result<()> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };
    // Two simultaneous changes could each be valid and form a loop together,
    // so group changes run one at a time within a tenant.
    let tenant_id = tx.tenant_id();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('accounts.parent:' || $1, 0))")
        .bind(tenant_id.to_string())
        .execute(tx.conn())
        .await?;
    let ancestors: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE ancestors AS (
             SELECT id, parent_id FROM accounts.accounts WHERE id = $1
             UNION
             SELECT a.id, a.parent_id FROM accounts.accounts a JOIN ancestors c ON a.id = c.parent_id
         ) SELECT id FROM ancestors",
    )
    .bind(parent_id)
    .fetch_all(tx.conn())
    .await?;
    if ancestors.is_empty() {
        return Err(Error::invalid("parent_id : compte introuvable"));
    }
    if ancestors.contains(&id) {
        return Err(Error::invalid(
            "parent_id : un compte ne peut pas appartenir à son propre groupe",
        ));
    }
    Ok(())
}

const ADDRESS_COLUMNS: &str = "id, kind, line1, line2, postal_code, city, country";

pub async fn addresses(tx: &mut TenantTx, account_id: Uuid) -> Result<Vec<Address>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ADDRESS_COLUMNS} FROM accounts.addresses WHERE account_id = $1 ORDER BY id"
    )))
    .bind(account_id)
    .fetch_all(tx.conn())
    .await?)
}

pub async fn add_address(
    tx: &mut TenantTx,
    account_id: Uuid,
    input: AddressInput,
) -> Result<Address> {
    let input = input.validated()?;
    get(tx, account_id).await?;
    address_types::check(tx, &input.kind, None).await?;
    let address: Address = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO accounts.addresses
             (id, account_id, kind, line1, line2, postal_code, city, country)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {ADDRESS_COLUMNS}"
    )))
    .bind(Uuid::now_v7())
    .bind(account_id)
    .bind(input.kind)
    .bind(input.line1)
    .bind(input.line2)
    .bind(input.postal_code)
    .bind(input.city)
    .bind(input.country)
    .fetch_one(tx.conn())
    .await?;
    events::record(tx, "account.address_added", account_id).await?;
    Ok(address)
}

pub async fn update_address(
    tx: &mut TenantTx,
    account_id: Uuid,
    id: Uuid,
    input: AddressInput,
) -> Result<Address> {
    let input = input.validated()?;
    let current: String = sqlx::query_scalar(
        "SELECT kind FROM accounts.addresses WHERE id = $1 AND account_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(account_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    address_types::check(tx, &input.kind, Some(&current)).await?;
    let address: Address = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE accounts.addresses
         SET kind = $3, line1 = $4, line2 = $5, postal_code = $6, city = $7, country = $8
         WHERE id = $1 AND account_id = $2 RETURNING {ADDRESS_COLUMNS}"
    )))
    .bind(id)
    .bind(account_id)
    .bind(input.kind)
    .bind(input.line1)
    .bind(input.line2)
    .bind(input.postal_code)
    .bind(input.city)
    .bind(input.country)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    events::record(tx, "account.address_updated", account_id).await?;
    Ok(address)
}

pub async fn remove_address(tx: &mut TenantTx, account_id: Uuid, id: Uuid) -> Result<()> {
    let removed = sqlx::query("DELETE FROM accounts.addresses WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account_id)
        .execute(tx.conn())
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    events::record(tx, "account.address_removed", account_id).await
}
