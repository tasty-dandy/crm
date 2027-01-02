//! Two records are merged: the relations of both are those of the one that stays. What both
//! have is there once, and what was between them goes.

use std::collections::HashMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::merging::{Merge, Moved, Question, Side as Chosen};
use crm_kernel::{Result, TenantTx, records};
use uuid::Uuid;

use crate::model::{Count, Type};
use crate::objects::RELATION_DELETED;
use crate::relating::{self, Row, key_of};
use crate::{MIDDLE, NAMES, RELATIONS, store};

const UNSEEN: Names = Names::new(
    "Une fiche que vous ne voyez pas",
    "A record that you do not see",
    "Una ficha que usted no ve",
    "Ein Eintrag, den Sie nicht sehen",
    "Una scheda che non vede",
);

/// What becomes of the relations of the record that does not stay.
#[derive(Default)]
struct Sorted {
    /// They lead from the one that stays from now on.
    moved: Vec<Row>,
    /// The one that stays has the same.
    same: Vec<Row>,
    /// Between the two.
    between: Vec<Row>,
    /// Only one can stay: that of the record that stays, then the other one.
    rivals: Vec<(Row, Row)>,
}

fn sort(merge: &Merge<'_>, kept: &[Row], other: Vec<Row>, types: &HashMap<Uuid, Type>) -> Sorted {
    let mut sorted = Sorted::default();
    for row in other {
        let (side, with) = (row.side(merge.other), row.other(merge.other).1);
        if with == merge.kept {
            sorted.between.push(row);
            continue;
        }
        let mut alike = kept.iter().filter(|one| one.type_id == row.type_id);
        if alike.any(|one| one.other(merge.kept).1 == with) {
            sorted.same.push(row);
            continue;
        }
        let only = types.get(&row.type_id);
        let only = only.is_some_and(|one| one.others(side) == Count::One);
        let rival = kept.iter().find(|one| {
            only && one.type_id == row.type_id
                && one.side(merge.kept) == side
                && one.other(merge.kept).1 != merge.other
        });
        match rival {
            Some(rival) => sorted.rivals.push((rival.clone(), row)),
            None => sorted.moved.push(row),
        }
    }
    sorted
}

async fn read(
    tx: &mut TenantTx,
    merge: &Merge<'_>,
) -> Result<(Vec<Row>, Sorted, HashMap<Uuid, Type>)> {
    let other = relating::rows(tx, merge.other, None).await?;
    if other.is_empty() {
        return Ok(Default::default());
    }
    let kept = relating::rows(tx, merge.kept, None).await?;
    // Those that are archived too: their relations are still there.
    let types = store::every(tx).await?.into_iter();
    let types = types.map(|one| (one.id, one)).collect();
    let sorted = sort(merge, &kept, other, &types);
    Ok((kept, sorted, types))
}

fn question(merge: &Merge<'_>, one: &Type, row: &Row) -> String {
    format!("relations.{}", key_of(one, row.side(merge.other)))
}

pub async fn questions(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Question>> {
    let (_, sorted, types) = read(tx, merge).await?;
    let mut all = Vec::new();
    for (kept, other) in &sorted.rivals {
        let Some(one) = types.get(&other.type_id) else {
            continue;
        };
        all.push(Question {
            key: question(merge, one, other),
            labels: one.name(other.side(merge.other)).clone(),
            kept: name(tx, kept.other(merge.kept)).await?,
            other: name(tx, other.other(merge.other)).await?,
        });
    }
    Ok(all)
}

async fn name(tx: &mut TenantTx, (object, id): (&str, Uuid)) -> Result<Labels> {
    let found = match relating::known(tx, object).await? {
        Some(record) => relating::one(tx, &record, id).await?,
        None => None,
    };
    Ok(match found {
        Some(found) => Labels::in_every_language(&found.name),
        None => UNSEEN.into(),
    })
}

pub async fn merge(tx: &mut TenantTx, merge: &Merge<'_>) -> Result<Vec<Moved>> {
    // A record can also tell more of a relation between two others.
    let middles = merge.follow(tx, RELATIONS, MIDDLE.1).await?;
    let (kept, sorted, types) = read(tx, merge).await?;
    let Sorted {
        mut moved,
        same,
        between,
        rivals,
    } = sorted;
    let doubles = count(same.len());
    for row in same.into_iter().chain(between) {
        remove(tx, &row).await?;
    }
    for (rival, row) in rivals {
        let Some(one) = types.get(&row.type_id) else {
            continue;
        };
        let (gone, stays) = match merge.answer(&question(merge, one, &row))? {
            Chosen::Kept => (row, None),
            Chosen::Other => (rival, Some(row)),
        };
        remove(tx, &gone).await?;
        relating::tell(tx, RELATION_DELETED, &gone).await?;
        moved.extend(stays);
    }
    let ids: Vec<Uuid> = moved.iter().map(|row| row.id).collect();
    sqlx::query(
        "UPDATE relations.relations
         SET source_id = CASE source_id WHEN $2 THEN $1 ELSE source_id END,
             target_id = CASE target_id WHEN $2 THEN $1 ELSE target_id END,
             updated_at = now()
         WHERE id = ANY ($3)",
    )
    .bind(merge.kept)
    .bind(merge.other)
    .bind(&ids)
    .execute(tx.conn())
    .await?;
    let total = match kept.is_empty() {
        true => count(ids.len()),
        false => count(relating::rows(tx, merge.kept, None).await?.len()),
    };
    Ok(vec![Moved {
        same: doubles,
        total: Some(total),
        ..Moved::new(NAMES, count(ids.len()) + middles)
    }])
}

fn count(of: usize) -> i64 {
    i64::try_from(of).unwrap_or(i64::MAX)
}

/// What was in the middle is archived, as when someone removes it.
async fn remove(tx: &mut TenantTx, row: &Row) -> Result<()> {
    sqlx::query("DELETE FROM relations.relations WHERE id = $1")
        .bind(row.id)
        .execute(tx.conn())
        .await?;
    if let (Some(object), Some(middle)) = (&row.middle_object, row.middle_id)
        && relating::known(tx, object).await?.is_some()
    {
        records::set_archived(tx, object, middle, true).await?;
    }
    Ok(())
}
