//! Which records each person sees: all of them, those of their team, or their
//! own. The person in charge of a record decides.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::Permission;
use crate::{Result, TenantTx};

/// What a role lets see with a permission. All the records when it says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Scope {
    /// Those of the people of the same team, or of the person if they have none.
    Team,
    /// Those that the person is in charge of.
    Own,
}

/// By name of permission.
pub type Scopes = BTreeMap<String, Scope>;

/// The people whose records are seen, by name of permission. Those of everyone,
/// and those of nobody, for a permission that is missing.
#[derive(Clone, Debug, Default)]
pub struct Sight(Arc<HashMap<String, Vec<Uuid>>>);

impl Sight {
    /// That of a member with these scopes.
    pub async fn read(tx: &mut TenantTx, user_id: Uuid, scopes: Scopes) -> Result<Self> {
        if scopes.is_empty() {
            return Ok(Self::default());
        }
        // With those who left: they stay in charge until someone takes over.
        let team: Vec<Uuid> = sqlx::query_scalar(
            "SELECT o.user_id
             FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
                  JOIN kernel.profiles q ON q.id = p.id OR q.team_id = p.team_id
                  JOIN kernel.members o ON o.profile_id = q.id
             WHERE m.user_id = $1 AND (o.user_id = $1 OR q.team_id = p.team_id)",
        )
        .bind(user_id)
        .fetch_all(tx.conn())
        .await?;
        let people = |scope| match scope {
            Scope::Team => team.clone(),
            Scope::Own => vec![user_id],
        };
        let sight = scopes
            .into_iter()
            .map(|(name, scope)| (name, people(scope)));
        Ok(Self(Arc::new(sight.collect())))
    }

    /// `None` when all the records are seen.
    pub fn owners(&self, permission: Permission) -> Option<&[Uuid]> {
        self.0.get(permission.name()).map(Vec::as_slice)
    }

    pub fn into_owners(self) -> HashMap<String, Vec<Uuid>> {
        Arc::unwrap_or_clone(self.0)
    }
}
