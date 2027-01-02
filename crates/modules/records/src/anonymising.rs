//! The time of a record has come: the fields that the tenant marked « RGPD » are emptied, its
//! past included, with what the other modules keep of the person, and it is archived for good.
//! Nothing else of it changes, and nothing is erased. See [`crm_kernel::retention`].

use crm_kernel::culture::{self, Names};
use crm_kernel::people::{self, Anonymised, Person, emails_in, phone_mark};
use crm_kernel::retention::leaving::{self, Kept};
use crm_kernel::{Error, IN_CHARGE, Result, TenantTx, events, merging};
use crm_schemas::{Own, Said, Table};
use serde_json::{Map, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

const NAME: &str = "name";
/// Its name from then on, if the tenant says that it is about people.
const NOBODY: Names = Names::new(
    "Fiche anonymisée",
    "Anonymised record",
    "Ficha anonimizada",
    "Anonymisierter Eintrag",
    "Scheda anonimizzata",
);

/// What a record has that says nothing of anyone.
const ITS_OWN: [&str; 7] = [
    "id",
    "version",
    "created_at",
    "updated_at",
    "archived_at",
    "anonymised_at",
    "anonymised_by",
];
/// The same for the rows of the tables linked to it.
const OF_ROWS: [&str; 3] = ["id", crm_schemas::LINKED_OWNER, crm_schemas::LINKED_ROW];

async fn named(tx: &mut TenantTx, object: &str) -> Result<Option<&'static Own>> {
    // Those of an archived module leave too.
    crm_schemas::own_ever(tx, object).await
}

/// With those that were merged into it. Whoever asks locked it. An object without anything that
/// says who someone is only has its records archived.
pub async fn leave(tx: &mut TenantTx, kept: &Kept, id: Uuid) -> Result<()> {
    let own = named(tx, kept.object.name).await?.ok_or(Error::NotFound)?;
    if !kept.empties {
        return archive(tx, own, id).await;
    }
    let mut all = merging::merged_into(tx, id).await?;
    all.push(id);
    for id in all {
        if waits(tx, own, id).await? {
            let done = Anonymised::now(tx, own.object.object.name, id);
            empty(tx, own, &done).await?;
            tx.note_anonymised(done);
        }
    }
    Ok(())
}

/// The same after a backup from before was put back.
pub async fn again(tx: &mut TenantTx, done: &Anonymised) -> Result<()> {
    let Some(own) = named(tx, &done.object).await? else {
        return Ok(());
    };
    // That day, nothing may have said yet that it is about people: it leaves again later.
    let all = crm_schemas::kept_objects(tx).await?;
    let mut all = all.iter();
    let empties = all.any(|kept| kept.object.name == done.object && kept.empties);
    if empties && waits(tx, own, done.record_id).await? {
        empty(tx, own, done).await?;
    }
    Ok(())
}

/// Locks it, and tells whether it is there and was not anonymised.
async fn waits(tx: &mut TenantTx, own: &'static Own, id: Uuid) -> Result<bool> {
    let waits: Option<Uuid> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT id FROM {} WHERE id = $1 AND anonymised_at IS NULL FOR UPDATE",
        own.table.name
    )))
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    Ok(waits.is_some())
}

/// Nobody asked for it: nothing that a person would be asked first refuses it.
async fn archive(tx: &mut TenantTx, own: &'static Own, id: Uuid) -> Result<()> {
    let archived = sqlx::query(AssertSqlSafe(format!(
        "UPDATE {} SET archived_at = now(), version = version + 1, updated_at = now()
         WHERE id = $1 AND archived_at IS NULL",
        own.table.name
    )))
    .bind(id)
    .execute(tx.conn())
    .await?
    .rows_affected();
    if archived > 0 {
        crm_schemas::cancel_changes(tx, own.object.object.name, id).await?;
        tell(tx, own, "archived", id).await?;
    }
    leaving::forget(tx, id).await
}

async fn tell(tx: &mut TenantTx, own: &'static Own, what: &str, id: Uuid) -> Result<()> {
    let object = own.object.object;
    let name = format!("{}.{what}", object.name);
    let mut events = object.events.iter();
    let event = events.find(|event| event.name() == name);
    let event = event.ok_or_else(|| Error::Internal("an object without its events".to_owned()))?;
    events::record(tx, *event, id).await
}

/// Empties a record for good. Whoever asks locked it. This is the only place where the record of
/// an object is emptied, and what it had that says who it was is all known here ([`person`])
/// until it is: whatever has to be kept to know this person again is to be made from there.
async fn empty(tx: &mut TenantTx, own: &'static Own, done: &Anonymised) -> Result<()> {
    let (id, table) = (done.record_id, &own.table);
    let marked = crm_schemas::supplied_personal(tx, own).await?;
    let linked = crm_schemas::ever_linked_to(tx, table).await?;
    let person = person(tx, own, (id, &marked), &linked).await?;
    leaving::forget(tx, id).await?;
    for linked in &linked {
        linked.empty(tx, id, &[]).await?;
    }
    table.empty(tx, id, &[]).await?;
    let nobody = NOBODY.get(culture::reference(tx).await?.language());
    // The last one: nothing of it changes after that.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE {} SET name = CASE WHEN $2 THEN $3 ELSE name END,
             assigned_user_id = CASE WHEN $4 THEN NULL ELSE assigned_user_id END,
             archived_at = COALESCE(archived_at, $5), anonymised_at = $5, anonymised_by = $6,
             version = version + 1, updated_at = now()
         WHERE id = $1",
        table.name
    )))
    .bind(id)
    .bind(marked.contains(&NAME))
    .bind(nobody)
    .bind(marked.contains(&IN_CHARGE.key))
    .bind(done.anonymised_at)
    .bind(&done.anonymised_by)
    .execute(tx.conn())
    .await?;
    tell(tx, own, "anonymised", id).await?;

    let supplied = [NAME, IN_CHARGE.key].into_iter();
    let supplied = supplied.filter(|key| !marked.contains(key));
    let kept: Vec<&str> = ITS_OWN.into_iter().chain(supplied).collect();
    // A name is never empty.
    let name = Map::from_iter([(NAME.to_owned(), json!(nobody))]);
    table.empty_past(tx, id, &kept, &name).await?;
    for linked in &linked {
        linked.empty_past(tx, id, &OF_ROWS, &Map::new()).await?;
    }
    people::forget(tx, &person).await
}

/// Whom the record is about, as all that speaks of them is found: with the e-mails and the
/// phones that it ever had. Those that another record still has may be about someone else, who
/// stays: nothing is found by them.
async fn person(
    tx: &mut TenantTx,
    own: &'static Own,
    (id, marked): (Uuid, &[&str]),
    linked: &[&'static Table],
) -> Result<Person> {
    let mut said = Said::default();
    // Who is in charge works here: it is not about them.
    let marked: Vec<&str> = marked.iter().copied().filter(|key| *key == NAME).collect();
    let never: Vec<&str> = [&ITS_OWN[..], &[NAME, IN_CHARGE.key]].concat();
    (own.table)
        .said(tx, id, (&marked, &never), &mut said)
        .await?;
    for linked in linked {
        linked.said(tx, id, (&[], &OF_ROWS), &mut said).await?;
    }
    let (emails, phones) = known_by(&said.texts);
    let (emails_used, phones_used) = leaving::still_used(tx, id, &emails, &phones).await?;
    let object = own.object.object.name;
    let mut person = Person::new(object, id, &emails, &phones, &said.names);
    person.emails.retain(|one| !emails_used.contains(one));
    person.phones.retain(|one| !phones_used.contains(one));
    Ok(person)
}

/// The e-mails and the phones of these texts. A number has to look like one: dates, amounts and
/// short codes are everywhere.
fn known_by(texts: &[String]) -> (Vec<String>, Vec<String>) {
    let emails = texts.iter().flat_map(|text| emails_in(text)).collect();
    let phones = texts.iter().filter(|text| {
        let digits = text.chars().filter(char::is_ascii_digit).count();
        (9..=15).contains(&digits)
            && text.chars().count() <= 30
            && !text.chars().any(char::is_alphabetic)
    });
    (emails, phones.filter_map(|text| phone_mark(text)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_looks_like_it_tells_someone() {
        let texts = [
            "Julie@Example.com",
            "06 12 34 56 78",
            "2024-01-31",
            "75011",
            "Commande 612345678",
            "1234.5",
        ];
        let texts = texts.map(str::to_owned);
        let (emails, phones) = known_by(&texts);
        assert_eq!(emails, ["julie@example.com"]);
        assert_eq!(phones, ["612345678"]);
    }
}
