use std::collections::HashMap;

use chrono::{DateTime, Utc};
use crm_guards::Narrowing;
use crm_kernel::records::{self, Values};
use crm_kernel::{
    Charged, Context, Error, Permission, Reason as Common, Result, TenantTx, acts, check_in_charge,
    countries, events, history,
};
use crm_schemas::formats::{Kind, Written};
use crm_schemas::{Heirs, Specializations};
use serde_json::Map;
use uuid::Uuid;

use crate::model::{
    Account, AccountInput, Address, AddressInput, ExtendedAccount, ExtendedAddress,
};
use crate::{ADDRESS_TYPES, ADDRESSES, INDUSTRIES, READ, Reason, Status, TABLE, objects};

/// Type of record, and the linked table of its addresses, for [`acts`].
const OBJECT: &str = "account";
const ADDRESSES_FIELD: &str = "addresses";

/// Columns of an [`Account`]. Never `*`: tenants add columns to the table.
const COLUMNS: &str =
    "id, name, status, country, registration_number, vat_number, website, industry,
    parent_id, assigned_user_id, version, created_at, updated_at, archived_at";

/// The accounts that the person sees: see `crm_kernel::seen`.
macro_rules! seen {
    ($n:literal) => {
        concat!(
            "($",
            $n,
            "::uuid[] IS NULL OR assigned_user_id = ANY ($",
            $n,
            ") OR id IN (SELECT accounts.accounts_open()))"
        )
    };
}

/// Reads an account of the current tenant, archived or not. `None` too if the
/// person does not see it.
pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Option<Account>> {
    let owners = tx.owners_seen(READ);
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM accounts.accounts WHERE id = $1 AND {}",
        seen!(2)
    )))
    .bind(id)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Account> {
    find(tx, id).await?.ok_or(Error::NotFound)
}

/// Names of the accounts that the person sees among these, archived or not.
pub async fn names(tx: &mut TenantTx, ids: &[Uuid]) -> Result<HashMap<Uuid, String>> {
    let owners = tx.owners_seen(READ);
    let rows: Vec<(Uuid, String)> = sqlx::query_as(concat!(
        "SELECT id, name FROM accounts.accounts WHERE id = ANY($1) AND ",
        seen!(2)
    ))
    .bind(ids)
    .bind(owners)
    .fetch_all(tx.conn())
    .await?;
    Ok(rows.into_iter().collect())
}

pub struct Filter {
    pub search: Option<String>,
    pub status: Option<Status>,
    pub assigned_user_id: Option<Uuid>,
    /// With those below it.
    pub industry: Option<String>,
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

/// One page of accounts sorted by name, and the total number of matches.
pub async fn list(
    tx: &mut TenantTx,
    ctx: &Context,
    filter: &Filter,
) -> Result<(Vec<Account>, i64)> {
    let only = crm_schemas::narrowed(
        tx,
        &TABLE,
        &[&ADDRESSES],
        filter.off_rule,
        filter.counted_by.as_deref(),
        filter.archived,
    )
    .await?;
    let owners = tx.owners_seen(READ);
    const MATCHES: &str = concat!(
        "FROM accounts.accounts
         WHERE ($1::text IS NULL OR strpos(lower(name), lower($1)) > 0
                OR strpos(translate(lower(registration_number), ' .-/', ''),
                          NULLIF(translate(lower($1), ' .-/', ''), '')) > 0
                OR {masked})
           AND ($2::text IS NULL OR status = $2)
           AND (archived_at IS NOT NULL) = $3
           AND ($4::uuid IS NULL OR assigned_user_id = $4)
           AND ($5::text IS NULL OR industry IN (
                WITH RECURSIVE below AS (
                    SELECT id, key FROM schemas.list_values
                    WHERE list = 'accounts.industries' AND key = $5
                    UNION
                    SELECT i.id, i.key
                    FROM schemas.list_values i JOIN below b ON i.parent_id = b.id
                ) SELECT key FROM below))
           AND ($6::uuid[] IS NULL OR id = ANY ($6))
           AND ",
        seen!(7)
    );
    let people = crm_schemas::naming_all(tx, &TABLE, "accounts", &filter.people).await?;
    let (guard, first) = (filter.narrowing)
        .sql(tx, ctx, "account", "accounts", 8)
        .await?;
    let masked = crm_schemas::found_by_value(tx, &TABLE, "id", filter.search.as_deref()).await?;
    let matches = format!(
        "{} AND {people} AND {}",
        MATCHES.replace("{masked}", &masked),
        guard.sql
    );
    let total = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) {matches}")))
        .bind(&filter.search)
        .bind(filter.status)
        .bind(filter.archived)
        .bind(filter.assigned_user_id)
        .bind(&filter.industry)
        .bind(&only)
        .bind(&owners)
        .bind(&guard.input)
        .fetch_one(tx.conn())
        .await?;
    let order = match &filter.by {
        Some(by) => crm_schemas::order_by(tx, &TABLE, "accounts", by).await?,
        None => "lower(name)".to_owned(),
    };
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} {matches} ORDER BY {first}{order}, id LIMIT $9 OFFSET $10"
    )))
    .bind(&filter.search)
    .bind(filter.status)
    .bind(filter.archived)
    .bind(filter.assigned_user_id)
    .bind(&filter.industry)
    .bind(&only)
    .bind(&owners)
    .bind(&guard.input)
    .bind(filter.limit)
    .bind(filter.offset)
    .fetch_all(tx.conn())
    .await?;
    Ok((items, total))
}

/// Refuses a number or a postal code that is not as its country writes it,
/// unless the record already has it. `before`: what it has now.
fn formatted(
    kind: Kind,
    value: Option<&str>,
    country: Option<&str>,
    before: Option<Written>,
) -> Result<Option<String>> {
    let written = Written { value, country };
    let checked = written.check(kind, before);
    checked.map_err(|reason| Error::invalid(reason).on(kind.column()))
}

/// Its country, and its two numbers as this country writes them.
async fn check_numbers(
    tx: &TenantTx,
    input: &mut AccountInput,
    before: Option<&Account>,
) -> Result<()> {
    let country = input.country.as_deref();
    if let Some(country) = country {
        countries::check(tx, "country", country).await?;
    }
    let mut were = before.map(Account::numbers).into_iter().flatten();
    for (kind, value) in [
        (Kind::RegistrationNumber, &mut input.registration_number),
        (Kind::VatNumber, &mut input.vat_number),
    ] {
        let was = were.next().map(|(_, number)| number);
        *value = formatted(kind, value.as_deref(), country, was)?;
    }
    Ok(())
}

pub async fn create(tx: &mut TenantTx, input: AccountInput) -> Result<ExtendedAccount> {
    create_as(tx, Uuid::now_v7(), input).await
}

/// The same with an id that was chosen before.
pub async fn create_as(
    tx: &mut TenantTx,
    id: Uuid,
    input: AccountInput,
) -> Result<ExtendedAccount> {
    let mut input = input.validated()?;
    check_parent(tx, id, input.parent_id, None).await?;
    check_in_charge(tx, READ, input.assigned_user_id, None).await?;
    check_numbers(tx, &mut input, None).await?;
    if let Some(industry) = &input.industry {
        INDUSTRIES.check(tx, industry, None).await?;
    }
    let definition = TABLE.definition(tx).await?;
    let given = TABLE
        .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
        .await?;
    let specializations = Specializations::of(tx, &TABLE, None, &input.specializations).await?;
    let account: Account = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO accounts.accounts
             (id, name, status, country, registration_number, vat_number, website, industry,
              parent_id, assigned_user_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(input.name)
    .bind(input.status)
    .bind(input.country)
    .bind(input.registration_number)
    .bind(input.vat_number)
    .bind(input.website)
    .bind(input.industry)
    .bind(input.parent_id)
    .bind(input.assigned_user_id)
    .fetch_one(tx.conn())
    .await?;
    TABLE
        .save(tx, id, definition.as_ref(), &given, &Map::new())
        .await?;
    specializations.save(tx, id).await?;
    acts::check_new(tx, OBJECT, id).await?;
    events::record(tx, objects::ACCOUNT_CREATED, id).await?;
    let extended = crm_schemas::told(definition.as_ref(), given.into_now());
    Ok(ExtendedAccount::new(account, extended))
}

/// Replaces all editable fields, provided nobody changed the account since
/// the client read `version`. Does nothing if they are already as requested. `needs`: to change
/// more than the specializations that have rights of their own, unless it was checked.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    version: i32,
    input: AccountInput,
    needs: Option<Permission>,
) -> Result<ExtendedAccount> {
    let conflict = || Error::conflict(Common::RecordChanged);
    let mut input = input.validated()?;
    let before = get(tx, id).await?;
    if before.version != version {
        return Err(conflict());
    }
    check_parent(tx, id, input.parent_id, before.parent_id).await?;
    let charged = Charged {
        table: TABLE.name,
        id,
        in_charge: before.assigned_user_id,
    };
    check_in_charge(tx, READ, input.assigned_user_id, Some(charged)).await?;
    check_numbers(tx, &mut input, Some(&before)).await?;
    if let Some(industry) = &input.industry {
        INDUSTRIES
            .check(tx, industry, before.industry.as_deref())
            .await?;
    }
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
        return Ok(ExtendedAccount::new(before, current));
    }
    let wanted = given.all();
    let (had, has) = ((&before, &current), (&input, &wanted));
    let parts = specializations.changed();
    acts::check_fields(tx, OBJECT, id, had, has, &parts).await?;
    if same {
        // All that changes waits: the record stays as it is.
        TABLE
            .save(tx, id, definition.as_ref(), &given, &current)
            .await?;
        specializations.save(tx, id).await?;
        return Ok(ExtendedAccount::new(before, current));
    }
    // The version is checked again: someone else may have saved meanwhile.
    let account: Account = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE accounts.accounts
         SET name = $3, status = $4, country = $5, registration_number = $6, vat_number = $7,
             website = $8, industry = $9, parent_id = $10, assigned_user_id = $11,
             version = version + 1, updated_at = now()
         WHERE id = $1 AND version = $2 RETURNING {COLUMNS}"
    )))
    .bind(id)
    .bind(version)
    .bind(input.name)
    .bind(input.status)
    .bind(input.country)
    .bind(input.registration_number)
    .bind(input.vat_number)
    .bind(input.website)
    .bind(input.industry)
    .bind(input.parent_id)
    .bind(input.assigned_user_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or_else(conflict)?;
    TABLE
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    specializations.save(tx, id).await?;
    events::record(tx, objects::ACCOUNT_UPDATED, id).await?;
    let extended = crm_schemas::told(definition.as_ref(), given.into_now());
    Ok(ExtendedAccount::new(account, extended))
}

/// Adds an account, or changes some fields of one: see [`crm_kernel::records`].
pub async fn write(tx: &mut TenantTx, id: Option<Uuid>, values: &Values) -> Result<Uuid> {
    let Some(id) = id else {
        let made = create(tx, records::input(values)?).await?;
        return Ok(made.account.id);
    };
    let ExtendedAccount {
        account, extended, ..
    } = get_extended(tx, id).await?;
    let version = account.version;
    let current = AccountInput {
        name: account.name,
        status: account.status,
        country: account.country,
        registration_number: account.registration_number,
        vat_number: account.vat_number,
        website: account.website,
        industry: account.industry,
        parent_id: account.parent_id,
        assigned_user_id: account.assigned_user_id,
        extended,
        specializations: crm_schemas::specializations_given(tx, &TABLE, id, values).await?,
    };
    let input = records::input_over(&current, values)?;
    update(tx, id, version, input, None).await?;
    Ok(id)
}

/// Archives or restores an account. Does nothing if already in that state.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Account> {
    let before = get(tx, id).await?;
    if before.archived_at.is_some() == archived {
        return Ok(before);
    }
    acts::check_archiving(tx, OBJECT, id, archived).await?;
    let owners = tx.owners_seen(READ);
    let changed: Option<Account> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE accounts.accounts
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
    let Some(account) = changed else {
        return get(tx, id).await;
    };
    let kind = if archived {
        objects::ACCOUNT_ARCHIVED
    } else {
        objects::ACCOUNT_RESTORED
    };
    events::record(tx, kind, id).await?;
    crm_schemas::refuse_duplicates(tx, TABLE.name, None, id).await?;
    Ok(account)
}

pub async fn get_extended(tx: &mut TenantTx, id: Uuid) -> Result<ExtendedAccount> {
    let account = get(tx, id).await?;
    let definition = TABLE.definition(tx).await?;
    let extended = TABLE.read(tx, id, definition.as_ref()).await?;
    Ok(ExtendedAccount::new(account, extended))
}

/// The whole record as it was at a past time, for those who see it now.
pub async fn get_at(
    tx: &mut TenantTx,
    id: Uuid,
    at: DateTime<Utc>,
) -> Result<(ExtendedAccount, Vec<ExtendedAddress>)> {
    get(tx, id).await?;
    let account = history::row_at(tx, TABLE.name, id, at)
        .await?
        .ok_or(Error::NotFound)?;
    let addresses: Vec<(Address, _)> = ADDRESSES.rows_at(tx, id, at).await?;
    let mut theirs = crm_schemas::specializations_of_rows_at(tx, &ADDRESSES, id, at).await?;
    let addresses = addresses
        .into_iter()
        .map(|(address, extended)| {
            let specializations = theirs.remove(&address.id).unwrap_or_default();
            ExtendedAddress::new(address, extended, specializations)
        })
        .collect();
    let extended = TABLE.read_at(tx, id, at).await?;
    Ok((ExtendedAccount::new(account, extended), addresses))
}

/// The parent must exist and not be the account itself or one of its
/// descendants. It can stay one that the person does not see, but not become so.
async fn check_parent(
    tx: &mut TenantTx,
    id: Uuid,
    parent_id: Option<Uuid>,
    current: Option<Uuid>,
) -> Result<()> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };
    if current != Some(parent_id) && find(tx, parent_id).await?.is_none() {
        return Err(Error::invalid(Reason::UnknownAccount).on("parent_id"));
    }
    if with_those_above(tx, parent_id).await?.contains(&id) {
        return Err(Error::invalid(Reason::GroupInItself).on("parent_id"));
    }
    Ok(())
}

/// This account and all those that it is under.
pub async fn with_those_above(tx: &mut TenantTx, id: Uuid) -> Result<Vec<Uuid>> {
    // Two simultaneous changes could each be valid and form a loop together,
    // so group changes run one at a time within a tenant.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('accounts.parent', 0))")
        .execute(tx.conn())
        .await?;
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE ancestors AS (
             SELECT id, parent_id FROM accounts.accounts WHERE id = $1
             UNION
             SELECT a.id, a.parent_id FROM accounts.accounts a JOIN ancestors c ON a.id = c.parent_id
         ) SELECT id FROM ancestors",
    )
    .bind(id)
    .fetch_all(tx.conn())
    .await?)
}

const ADDRESS_COLUMNS: &str = "id, kind, line1, line2, postal_code, city, country, is_primary,
    is_verified, latitude, longitude, is_position_outdated";

pub async fn addresses(tx: &mut TenantTx, account_id: Uuid) -> Result<Vec<ExtendedAddress>> {
    let definition = ADDRESSES.definition(tx).await?;
    let addresses: Vec<Address> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ADDRESS_COLUMNS} FROM accounts.addresses WHERE account_id = $1 ORDER BY id"
    )))
    .bind(account_id)
    .fetch_all(tx.conn())
    .await?;
    let ids: Vec<Uuid> = addresses.iter().map(|address| address.id).collect();
    let mut values = ADDRESSES.read_all(tx, &ids, definition.as_ref()).await?;
    let mut theirs = crm_schemas::specializations_of_rows(tx, &ADDRESSES, &ids).await?;
    let addresses = addresses.into_iter().map(|address| {
        let extended = values.remove(&address.id).unwrap_or_default();
        let specializations = theirs.remove(&address.id).unwrap_or_default();
        ExtendedAddress::new(address, extended, specializations)
    });
    Ok(addresses.collect())
}

/// Two people who choose a main address at the same time do it one after the
/// other. Before the addresses are held, so that neither waits for the other.
async fn hold(tx: &mut TenantTx, account_id: Uuid) -> Result<()> {
    sqlx::query("SELECT 1 FROM accounts.accounts WHERE id = $1 FOR NO KEY UPDATE")
        .bind(account_id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// The main address of the account no longer is: `id` will be.
async fn make_way(tx: &mut TenantTx, account_id: Uuid, id: Uuid) -> Result<()> {
    hold(tx, account_id).await?;
    sqlx::query(
        "UPDATE accounts.addresses SET is_primary = false
         WHERE account_id = $1 AND id <> $2 AND is_primary",
    )
    .bind(account_id)
    .bind(id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

pub async fn add_address(
    tx: &mut TenantTx,
    account_id: Uuid,
    input: AddressInput,
) -> Result<ExtendedAddress> {
    add_address_as(tx, (account_id, Uuid::now_v7()), input).await
}

/// The same with an id that was chosen before.
pub async fn add_address_as(
    tx: &mut TenantTx,
    (account_id, id): (Uuid, Uuid),
    input: AddressInput,
) -> Result<ExtendedAddress> {
    let input = input.validated()?;
    get(tx, account_id).await?;
    ADDRESS_TYPES.check(tx, &input.kind, None).await?;
    countries::check(tx, "country", &input.country).await?;
    let code = input.postal_code.as_deref();
    let postal_code = formatted(Kind::PostalCode, code, Some(&input.country), None)?;
    let definition = ADDRESSES.definition(tx).await?;
    let given = ADDRESSES
        .given(tx, None, definition.as_ref(), &input.extended, &Map::new())
        .await?;
    let specializations = &input.specializations;
    let specializations = Specializations::of(tx, &ADDRESSES, None, specializations).await?;
    acts::check_rows(tx, OBJECT, account_id, ADDRESSES_FIELD).await?;
    if input.is_primary {
        make_way(tx, account_id, id).await?;
    }
    let checked = input.checked(postal_code.as_deref(), None);
    let address: Address = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO accounts.addresses
             (id, account_id, kind, line1, line2, postal_code, city, country, is_primary,
              is_verified, latitude, longitude, is_position_outdated)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) RETURNING {ADDRESS_COLUMNS}"
    )))
    .bind(id)
    .bind(account_id)
    .bind(input.kind)
    .bind(input.line1)
    .bind(input.line2)
    .bind(postal_code)
    .bind(input.city)
    .bind(input.country)
    .bind(input.is_primary)
    .bind(checked.is_verified)
    .bind(checked.place.map(|(latitude, _)| latitude))
    .bind(checked.place.map(|(_, longitude)| longitude))
    .bind(checked.is_outdated)
    .fetch_one(tx.conn())
    .await?;
    ADDRESSES
        .save(tx, address.id, definition.as_ref(), &given, &Map::new())
        .await?;
    specializations.save(tx, id).await?;
    events::record(tx, objects::ADDRESS_ADDED, account_id).await?;
    let extended = ADDRESSES.read(tx, id, definition.as_ref()).await?;
    let specializations = crm_schemas::specializations(tx, &ADDRESSES, id).await?;
    Ok(ExtendedAddress::new(address, extended, specializations))
}

/// `needs`: as for [`update`].
pub async fn update_address(
    tx: &mut TenantTx,
    (account_id, id): (Uuid, Uuid),
    input: AddressInput,
    needs: Option<Permission>,
) -> Result<ExtendedAddress> {
    let input = input.validated()?;
    get(tx, account_id).await?;
    if input.is_primary {
        hold(tx, account_id).await?;
    }
    crm_schemas::hold_rows(tx, account_id).await?;
    let before: Address = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ADDRESS_COLUMNS} FROM accounts.addresses
         WHERE id = $1 AND account_id = $2 FOR UPDATE"
    )))
    .bind(id)
    .bind(account_id)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    ADDRESS_TYPES
        .check(tx, &input.kind, Some(&before.kind))
        .await?;
    countries::check(tx, "country", &input.country).await?;
    let code = input.postal_code.as_deref();
    let postal_code = formatted(
        Kind::PostalCode,
        code,
        Some(&input.country),
        Some(before.postal()),
    )?;
    let definition = ADDRESSES.definition(tx).await?;
    let current = ADDRESSES.read(tx, id, definition.as_ref()).await?;
    let given = ADDRESSES
        .given(tx, Some(id), definition.as_ref(), &input.extended, &current)
        .await?;
    let specializations = &input.specializations;
    let specializations = Specializations::of(tx, &ADDRESSES, Some(id), specializations).await?;
    acts::check_rows(tx, OBJECT, account_id, ADDRESSES_FIELD).await?;
    if input.is_primary {
        make_way(tx, account_id, id).await?;
    }
    let checked = input.checked(postal_code.as_deref(), Some(&before));
    let address: Address = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE accounts.addresses
         SET kind = $3, line1 = $4, line2 = $5, postal_code = $6, city = $7, country = $8,
             is_primary = $9, is_verified = $10, latitude = $11, longitude = $12,
             is_position_outdated = $13
         WHERE id = $1 AND account_id = $2 RETURNING {ADDRESS_COLUMNS}"
    )))
    .bind(id)
    .bind(account_id)
    .bind(input.kind)
    .bind(input.line1)
    .bind(input.line2)
    .bind(postal_code)
    .bind(input.city)
    .bind(input.country)
    .bind(input.is_primary)
    .bind(checked.is_verified)
    .bind(checked.place.map(|(latitude, _)| latitude))
    .bind(checked.place.map(|(_, longitude)| longitude))
    .bind(checked.is_outdated)
    .fetch_optional(tx.conn())
    .await?
    .ok_or(Error::NotFound)?;
    ADDRESSES
        .save(tx, id, definition.as_ref(), &given, &current)
        .await?;
    // When all that changes waits, it stays as it is.
    let kept = *given.now() == current
        && serde_json::to_value(&before)? == serde_json::to_value(&address)?;
    specializations.check(tx, needs, !kept || given.waits())?;
    let same = kept && !specializations.change();
    let waits = given.waits() || specializations.waits();
    specializations.save(tx, id).await?;
    if !(same && waits) {
        events::record(tx, objects::ADDRESS_UPDATED, account_id).await?;
    }
    let extended = crm_schemas::told(definition.as_ref(), given.into_now());
    let specializations = crm_schemas::specializations(tx, &ADDRESSES, id).await?;
    Ok(ExtendedAddress::new(address, extended, specializations))
}

pub async fn remove_address(
    tx: &mut TenantTx,
    account_id: Uuid,
    id: Uuid,
    heirs: &Heirs,
) -> Result<()> {
    get(tx, account_id).await?;
    acts::check_rows(tx, OBJECT, account_id, ADDRESSES_FIELD).await?;
    let leaving = crm_schemas::leaving(tx, &ADDRESSES, (account_id, &[id]), heirs).await?;
    let removed = sqlx::query("DELETE FROM accounts.addresses WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account_id)
        .execute(tx.conn())
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(Error::NotFound);
    }
    leaving.gone(tx).await?;
    events::record(tx, objects::ADDRESS_REMOVED, account_id).await
}
