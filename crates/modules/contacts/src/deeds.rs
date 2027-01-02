//! What can be done with a contact besides what can be done with any record, and with the
//! people of an account on its page: see [`crm_kernel::deeds`].
//!
//! The link of someone with an account has fields of its own: its job title, then those of
//! the company, each one under `link.` and its key, as the person has some too.

use std::collections::HashSet;

use crm_kernel::culture::Names;
use crm_kernel::deeds::{Asks, Deed, Done, Place};
use crm_kernel::fields::{Field, Kind};
use crm_kernel::records::{EXTENDED, SPECIALIZATIONS, Values};
use crm_kernel::{Error, IN_CHARGE, Result, TenantTx, views};
use crm_schemas::{
    Doing, Heirs, Line, Rows, Table, edited, line_of, property_key, row_fields, row_input,
    specialization_key,
};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::anonymising::{self, ANONYMISE};
use crate::model::{ContactAccount, ContactInput, LinkInput, LinkUpdate, NewContact};
use crate::reach::{Channel, EMAILS, PHONES, ReachInput};
use crate::{CONTACT, LINKS, READ, WRITE, store};

const CREATE: &str = "create";
/// The rows that link the people and the accounts, as seen from each side.
const OF_CONTACT: &str = "account";
const OF_ACCOUNT: &str = "contact";

const NAMES: [&str; 2] = ["first_name", "last_name"];
const ACCOUNT_ID: &str = "account_id";
const CONTACT_ID: &str = "contact_id";
const JOB_TITLE: &str = "job_title";
const LINK: &str = "link";

const ACCOUNTS: [Names; 3] = [
    Names::new(
        "Ajouter un compte",
        "Add an account",
        "Añadir una cuenta",
        "Firma hinzufügen",
        "Aggiungi un'azienda",
    ),
    CHANGES_LINK,
    REMOVES_LINK,
];
const CONTACTS: [Names; 3] = [
    Names::new(
        "Ajouter un contact",
        "Add a contact",
        "Añadir un contacto",
        "Kontakt hinzufügen",
        "Aggiungi un contatto",
    ),
    CHANGES_LINK,
    REMOVES_LINK,
];
const CHANGES_LINK: Names = Names::new(
    "Modifier le lien",
    "Edit the link",
    "Modificar el vínculo",
    "Verknüpfung bearbeiten",
    "Modifica il collegamento",
);
const REMOVES_LINK: Names = Names::new(
    "Retirer le lien",
    "Remove the link",
    "Quitar el vínculo",
    "Verknüpfung entfernen",
    "Rimuovi il collegamento",
);
const KNOWN_ALREADY: Names = Names::new(
    "Contact déjà connu",
    "Contact already known",
    "Contacto ya conocido",
    "Bereits bekannter Kontakt",
    "Contatto già noto",
);

/// Where the links are seen from. `None` for whoever does not see both sides.
enum Side {
    Contact(Uuid),
    Account(Uuid),
}

fn side(tx: &TenantTx, place: &Place) -> Option<Side> {
    let id = place.open()?;
    let side = match place.object() {
        "contact" => Side::Contact(id),
        "account" => Side::Account(id),
        _ => return None,
    };
    let ctx = tx.context();
    (ctx.allows(READ) && ctx.allows(crm_accounts::READ)).then_some(side)
}

impl Side {
    fn rows(&self) -> &'static str {
        match self {
            Self::Contact(_) => OF_CONTACT,
            Self::Account(_) => OF_ACCOUNT,
        }
    }

    /// The other one, which tells the link.
    fn other(&self) -> Field {
        let (key, names, object) = match self {
            Self::Contact(_) => (ACCOUNT_ID, crm_accounts::TABLE.one, "account"),
            Self::Account(_) => (CONTACT_ID, CONTACT, "contact"),
        };
        Field {
            object: Some(object.to_owned()),
            ..Field::new(key, names, Kind::Record).required()
        }
    }

    /// The contact and the account.
    fn link(&self, other: Uuid) -> (Uuid, Uuid) {
        match self {
            Self::Contact(id) => (*id, other),
            Self::Account(id) => (other, *id),
        }
    }
}

async fn rows(
    tx: &mut TenantTx,
    name: &str,
    [adds, edits, removes]: [Names; 3],
    table: &Table,
) -> Result<Rows> {
    Ok(Rows {
        name: name.to_owned(),
        adds: adds.into(),
        edits: edits.into(),
        removes: removes.into(),
        needs: WRITE,
        edit: crm_schemas::edit_needs(tx, table.target, WRITE).await?,
    })
}

pub async fn at(tx: &mut TenantTx, place: &Place) -> Result<Vec<Deed>> {
    let mut all = Vec::new();
    if let Some(id) = place.open().filter(|_| place.object() == "contact") {
        for channel in [&EMAILS, &PHONES] {
            let any = !channel.of(tx, &[id]).await?.is_empty();
            let rows = rows(tx, channel.name, channel.deeds, &channel.table).await?;
            all.extend(rows.deeds(tx, place, any));
        }
    }
    if let Some(side) = side(tx, place) {
        let (names, any) = match &side {
            Side::Contact(id) => {
                let accounts = store::accounts(tx, &[*id]).await?;
                (ACCOUNTS, !accounts.is_empty())
            }
            Side::Account(id) => (CONTACTS, store::has_contacts(tx, *id).await?),
        };
        let rows = rows(tx, side.rows(), names, &LINKS).await?;
        all.extend(rows.deeds(tx, place, any));
    }
    all.extend(anonymising::deed(tx, place));
    Ok(all)
}

pub async fn asks(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    given: &Values,
) -> Result<Option<Asks>> {
    if place.object() == "contact" && place.on.is_none() && key == CREATE {
        return Ok(Some(Asks {
            fields: with_new(tx, true).await?,
            ..Asks::default()
        }));
    }
    if place.object() == "contact" && place.on.is_some() && key == ANONYMISE {
        return Ok(Some(anonymising::asks()));
    }
    let contact = place.open().filter(|_| place.object() == "contact");
    for channel in [&EMAILS, &PHONES] {
        if let (Some(id), Some(doing)) = (contact, Doing::of(key, channel.name)) {
            return reach_asks(tx, channel, doing, id, given).await.map(Some);
        }
    }
    let Some(side) = side(tx, place) else {
        return Ok(None);
    };
    let Some(doing) = Doing::of(key, side.rows()) else {
        return Ok(None);
    };
    link_asks(tx, &side, doing, given).await.map(Some)
}

async fn reach_asks(
    tx: &mut TenantTx,
    channel: &'static Channel,
    doing: Doing,
    contact: Uuid,
    given: &Values,
) -> Result<Asks> {
    let mut lines = Vec::new();
    for one in channel.of_one(tx, contact).await? {
        lines.push(Line::new(one.id(), one.value().to_owned(), &one)?);
    }
    let kind = channel.types.first(tx).await?;
    let start = kind.map(|kind| ("kind".to_owned(), json!(kind)));
    let (table, start) = (&channel.table, start.into_iter().collect());
    doing.asks(tx, table, table.one, lines, start, given).await
}

/// What is asked for with a new contact, besides its own fields. `with_account`: the
/// account is asked for too, and everything about it can be left out.
async fn with_new(tx: &mut TenantTx, with_account: bool) -> Result<Vec<Field>> {
    let mut all = Vec::new();
    for channel in [&EMAILS, &PHONES] {
        all.push(Field {
            multiple: true,
            fields: {
                let fields = row_fields(tx, &channel.table).await?;
                crm_schemas::writable(tx, &channel.table, fields).await?
            },
            ..Field::new(plural(channel), channel.table.names, Kind::Group)
        });
    }
    if !with_account {
        all.extend(link_fields(tx, true).await?);
    } else if tx.context().allows(crm_accounts::READ) {
        let account = Side::Contact(Uuid::nil()).other();
        let about = std::iter::once(account).chain(link_fields(tx, true).await?);
        all.extend(about.map(|field| Field {
            required: false,
            ..field
        }));
    }
    Ok(all)
}

fn plural(channel: &Channel) -> String {
    format!("{}s", channel.name)
}

/// `writable`: only those that whoever asks may change.
async fn link_fields(tx: &mut TenantTx, writable: bool) -> Result<Vec<Field>> {
    let mut fields = row_fields(tx, &LINKS).await?;
    if writable {
        fields = crm_schemas::writable(tx, &LINKS, fields).await?;
    }
    for field in &mut fields {
        if let Some(key) = property_key(&field.key) {
            field.key = format!("{LINK}.{key}");
        } else if specialization_key(&field.key).is_some() {
            field.key = format!("{LINK}.{}", field.key);
        }
    }
    Ok(fields)
}

/// What a link has, by field: see [`link_fields`].
fn link_start(link: ContactAccount) -> Values {
    let own = [(JOB_TITLE.to_owned(), json!(link.job_title))].into_iter();
    let extended = link.extended.into_iter();
    let theirs = link.specializations.into_iter().flat_map(|one| {
        let values = one.extended.into_iter();
        values.map(move |(key, value)| (format!("{SPECIALIZATIONS}.{}.{key}", one.key), value))
    });
    let added = extended.chain(theirs);
    own.chain(added.map(|(key, value)| (format!("{LINK}.{key}"), value)))
        .collect()
}

/// What is asked to remove the link of this contact with this account.
async fn taking_over(tx: &mut TenantTx, (contact, account): (Uuid, Uuid)) -> Result<Vec<Field>> {
    let mut all = store::accounts(tx, &[contact]).await?;
    let (mut lines, mut chosen) = (Vec::new(), None);
    for link in all.remove(&contact).unwrap_or_default() {
        if link.account_id == account {
            chosen = Some(lines.len());
        }
        lines.push(Line::new(link.link_id, link.name.clone(), &link)?);
    }
    match chosen {
        Some(rank) => crm_schemas::taking_over(tx, &LINKS, &lines[rank], &lines).await,
        None => Ok(Vec::new()),
    }
}

async fn link_asks(tx: &mut TenantTx, side: &Side, doing: Doing, given: &Values) -> Result<Asks> {
    let other = side.other();
    let chosen = given.get(&other.key).and_then(Value::as_str);
    let chosen: Option<Uuid> = chosen.and_then(|id| id.parse().ok());
    match (doing, side) {
        (Doing::Remove, _) => {
            let fields = match chosen {
                Some(chosen) => taking_over(tx, side.link(chosen)).await?,
                None => Vec::new(),
            };
            Ok(edited(other, fields, Some(Values::new())))
        }
        (Doing::Edit, _) => {
            let fields = link_fields(tx, false).await?;
            let now = match chosen {
                Some(chosen) => {
                    let (contact, account) = side.link(chosen);
                    let mut all = store::accounts(tx, &[contact]).await?;
                    let mut links = all.remove(&contact).unwrap_or_default().into_iter();
                    links.find(|link| link.account_id == account)
                }
                None => None,
            };
            let mut asks = edited(other, fields, now.map(link_start));
            // The others keep what they start with.
            let writable = link_fields(tx, true).await?;
            let keys: HashSet<&str> = writable.iter().map(|field| field.key.as_str()).collect();
            let all = std::mem::take(&mut asks.fields).into_iter().enumerate();
            let kept = all.filter(|(i, field)| *i == 0 || keys.contains(field.key.as_str()));
            asks.fields = kept.map(|(_, field)| field).collect();
            Ok(asks)
        }
        (Doing::Add, Side::Contact(_)) => {
            let mut fields = vec![other];
            fields.extend(link_fields(tx, true).await?);
            Ok(Asks {
                fields,
                ..Asks::default()
            })
        }
        // Someone who is known already, or someone new.
        (Doing::Add, Side::Account(_)) => {
            let known = Field {
                required: false,
                labels: KNOWN_ALREADY.into(),
                ..other
            };
            if given.get(CONTACT_ID).is_some_and(|id| !id.is_null()) {
                let mut fields = vec![known];
                fields.extend(link_fields(tx, true).await?);
                return Ok(Asks {
                    fields,
                    ..Asks::default()
                });
            }
            let record = views::record(tx, "contact").await?;
            let mut asks = crm_schemas::new_record(tx, &record).await?;
            asks.fields.insert(0, known);
            asks.fields.extend(with_new(tx, false).await?);
            Ok(asks)
        }
    }
}

pub async fn act(
    tx: &mut TenantTx,
    place: &Place,
    key: &str,
    values: &Values,
) -> Result<Option<Done>> {
    let contact = |id| Ok(Some(Done::new("contact", id)));
    if place.object() == "contact" && place.on.is_none() && key == CREATE {
        let account = id_of(values, ACCOUNT_ID);
        return contact(create(tx, values, account).await?);
    }
    if let Some(one) = place
        .on
        .filter(|_| place.object() == "contact" && key == ANONYMISE)
    {
        anonymising::for_good(tx, one.id).await?;
        return contact(one.id);
    }
    if let Some(id) = place.open().filter(|_| place.object() == "contact") {
        for channel in [&EMAILS, &PHONES] {
            match Doing::of(key, channel.name) {
                Some(Doing::Add) => {
                    channel.add(tx, id, row_input(values)?).await?;
                }
                Some(Doing::Edit) => {
                    let one = (id, line_of(values)?);
                    channel.change(tx, one, row_input(values)?, None).await?;
                }
                Some(Doing::Remove) => {
                    let (one, heirs) = ((id, line_of(values)?), Heirs::given(values)?);
                    channel.remove(tx, one, &heirs).await?;
                }
                None => continue,
            }
            return contact(id);
        }
    }
    let Some(side) = side(tx, place) else {
        return Ok(None);
    };
    let Some(doing) = Doing::of(key, side.rows()) else {
        return Ok(None);
    };
    let here = Done::new(
        place.object(),
        match side {
            Side::Contact(id) | Side::Account(id) => id,
        },
    );
    let field = side.other().key;
    let other = id_of(values, &field);
    if let (Doing::Add, Side::Account(account), None) = (doing, &side, other) {
        return contact(create(tx, values, Some(*account)).await?);
    }
    let other = other.ok_or_else(|| Error::Internal("a link without its end".to_owned()))?;
    let (person, account) = side.link(other);
    let LinkInput {
        job_title,
        extended,
        specializations,
        ..
    } = link_input(values, account);
    let done = match doing {
        Doing::Add => {
            let input = link_input(values, account);
            store::link(tx, person, input).await
        }
        Doing::Edit => {
            let input = LinkUpdate {
                job_title,
                extended,
                specializations,
            };
            store::update_link(tx, (person, account), input, None).await
        }
        Doing::Remove => store::unlink(tx, person, account, &Heirs::given(values)?).await,
    };
    done.map_err(|error| match error {
        Error::NotFound => Error::invalid(crm_schemas::Reason::UnknownRecord).on(field),
        // The one at the other end: this one is there.
        error if error.field() == Some(ACCOUNT_ID) => error.on(field),
        error => about_link(error, ""),
    })?;
    match doing {
        // Whoever adds someone goes on with them.
        Doing::Add => contact(person),
        Doing::Edit | Doing::Remove => Ok(Some(here)),
    }
}

fn id_of(values: &Values, key: &str) -> Option<Uuid> {
    values.get(key)?.as_str()?.parse().ok()
}

/// Someone new, with what was given about them.
async fn create(tx: &mut TenantTx, values: &Values, account: Option<Uuid>) -> Result<Uuid> {
    let reaches = |channel| -> Result<Vec<ReachInput>> {
        let all = values.get(&plural(channel)).and_then(Value::as_array);
        let all = all.into_iter().flatten().filter_map(Value::as_object);
        all.map(row_input).collect()
    };
    let (emails, phones) = (reaches(&EMAILS)?, reaches(&PHONES)?);
    let own = |key: &str| {
        NAMES.contains(&key)
            || key == IN_CHARGE.key
            || property_key(key).is_some()
            || specialization_key(key).is_some()
    };
    let person: Values = values
        .iter()
        .filter(|(key, _)| own(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let contact: ContactInput = row_input(&person)?;
    let new = NewContact {
        contact,
        emails,
        phones,
        account: account.map(|account| link_input(values, account)),
    };
    let made = store::create(tx, new).await;
    let made = made.map_err(|error| about_link(error, "account."))?;
    Ok(made.contact.id)
}

fn link_input(values: &Values, account_id: Uuid) -> LinkInput {
    let job_title = values.get(JOB_TITLE).and_then(Value::as_str);
    let (mut extended, mut specializations) = (Map::new(), Map::new());
    for (key, value) in values {
        let key = key.strip_prefix(LINK).and_then(|key| key.strip_prefix('.'));
        let Some(key) = key else { continue };
        if let Some((one, field)) = specialization_key(key) {
            let all = specializations.entry(one).or_insert_with(|| json!({}));
            all[field] = value.clone();
        } else if !value.is_null() {
            extended.insert(key.to_owned(), value.clone());
        }
    }
    LinkInput {
        account_id,
        job_title: job_title.map(ToOwned::to_owned),
        extended,
        specializations,
    }
}

/// An error about a link, told where its value was given: see [`link_fields`].
fn about_link(error: Error, within: &str) -> Error {
    let at = error.field().and_then(|at| at.strip_prefix(within));
    let at = at.map(|at| {
        let property = at.strip_prefix(EXTENDED);
        match property {
            Some(rest) => format!("{LINK}{rest}"),
            None if specialization_key(at).is_some() => format!("{LINK}.{at}"),
            None => at.to_owned(),
        }
    });
    match at {
        Some(at) => error.on(at),
        None => error,
    }
}
