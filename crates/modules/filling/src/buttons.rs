//! What every button has in common, on a widget or at a step of a workflow: who can press
//! it, and what it asks first.
//!
//! Without any role, a button is for those who can change the record. With some, it is for
//! these roles instead, even if they change nothing themselves, and the administrators have
//! them all. Whatever the roles, nobody presses a button about a record that they do not
//! see: whoever calls checks the record itself.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crm_guards::Catalogue;
use crm_kernel::records::RecordType;
use crm_kernel::{Context, Error, Reason as Common, Result, TenantTx};
use crm_presets::{Composed, Part, Row};
use uuid::Uuid;

use crate::copies::{place_of, source};
use crate::texts::{self, Piece, Writer};
use crate::{Reason, changing};

/// Longest question, without what its holes give.
const MAX_QUESTION: usize = 500;

/// Whether this person has the right to press a button about records of this type.
pub fn may_press(ctx: &Context, record: &RecordType, roles: &[Uuid]) -> bool {
    check_press(ctx, record, roles).is_ok()
}

/// The same, to refuse whoever has not.
pub fn check_press(ctx: &Context, record: &RecordType, roles: &[Uuid]) -> Result<()> {
    ctx.require(record.table.read)?;
    if !roles.is_empty() {
        return match ctx.has_role(roles) {
            true => Ok(()),
            false => Err(Error::forbidden(Reason::RoleNotAllowed)),
        };
    }
    ctx.require(record.write.ok_or(Error::NotFound)?)
}

/// Checks what a button asks, about records of this type. The error tells the part.
pub fn check_question(catalogue: &Catalogue, object: &str, question: &Composed) -> Result<()> {
    let typed = question.iter().map(|part| match part {
        Part::Text(typed) => typed.chars().count(),
        Part::Hole(_) => 0,
    });
    if typed.sum::<usize>() > MAX_QUESTION {
        let max = MAX_QUESTION;
        return Err(Error::invalid(Common::TooLong { max }).on("question"));
    }
    check_holes(catalogue, object, question).map_err(|error| error.within("question"))
}

/// Refuses a hole that reads something else than the record, or what it leads to.
pub fn check_holes(catalogue: &Catalogue, object: &str, text: &Composed) -> Result<()> {
    for (rank, hole) in texts::holes_of(text) {
        let kind = source(&hole.source).and_then(|source| {
            let (there, _) = place_of(catalogue, object, &source)?;
            let field = changing(catalogue, &there, source.key)?;
            (!field.archived).then_some(field.kind)
        });
        let refused = match kind {
            None => Reason::UnknownSource,
            Some(kind) if !texts::suits(kind, hole.look) => Reason::UnsuitedLook,
            Some(_) => continue,
        };
        return Err(Error::invalid(refused).on(format!("[{rank}]")));
    }
    Ok(())
}

/// A text about a record, for whoever asks: a hole about something that they do not see is
/// as empty as one without any value. `None` if nothing is left.
pub async fn written(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    object: &str,
    id: Uuid,
    text: &Composed,
) -> Result<Option<String>> {
    let ctx = tx.context().clone();
    let mut writer = Writer::new(tx).await?;
    // By the column that leads there: the record itself without any.
    let mut rows: HashMap<Option<&'static str>, Option<Row>> = HashMap::new();
    let mut pieces = Vec::with_capacity(text.len());
    for part in text {
        let hole = match part {
            Part::Text(typed) => {
                pieces.push(Piece::Typed(typed));
                continue;
            }
            Part::Hole(hole) => hole,
        };
        let found = source(&hole.source).and_then(|source| {
            let (there, column) = place_of(catalogue, object, &source)?;
            let field = changing(catalogue, &there, source.key)?;
            Some((catalogue.record(&there).ok()?, column, field))
        });
        let Some((there, column, field)) = found else {
            pieces.push(Writer::piece(hole, None));
            continue;
        };
        if let Entry::Vacant(own) = rows.entry(None) {
            let record = catalogue.record(object).map_err(Error::conflict)?;
            own.insert(crm_presets::row(tx, &ctx, record, id).await?);
        }
        if let Some(name) = column
            && !rows.contains_key(&column)
        {
            let next = rows[&None].as_ref().and_then(|row| row.value(name));
            let next = next.and_then(|id| id.as_str()?.parse().ok());
            let row = match next {
                Some(next) => crm_presets::row(tx, &ctx, there, next).await?,
                None => None,
            };
            rows.insert(column, row);
        }
        let value = match &rows[&column] {
            Some(row) => writer.field(tx, row, field, hole.look).await?,
            None => None,
        };
        pieces.push(Writer::piece(hole, value));
    }
    Ok(texts::whole(pieces))
}
