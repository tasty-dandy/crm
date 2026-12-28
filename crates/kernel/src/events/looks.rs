//! When to look for something to handle in the database of each tenant.
//! Looking everywhere all the time would keep a connection to each of them.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use uuid::Uuid;

/// Longest wait before looking again. What this program saves is noticed at
/// once: this is for what another one does.
const QUIET: Duration = Duration::from_secs(60);

/// The next look at each tenant. A tenant not in there was never looked at.
#[derive(Default)]
pub(crate) struct Looks(Mutex<HashMap<Uuid, Instant>>);

impl Looks {
    /// Something may be waiting there.
    pub fn now(&self, tenant: Uuid) {
        self.within(tenant, Duration::ZERO);
    }

    /// There will be something to handle after this time.
    pub fn within(&self, tenant: Uuid, time: Duration) {
        let mut looks = self.0.lock().expect("never poisoned");
        let next = Instant::now() + time.min(QUIET);
        // Never later: something may have been saved since the last look.
        looks
            .entry(tenant)
            .and_modify(|known| *known = next.min(*known))
            .or_insert(next);
    }

    /// Whether it is time to look. If so, the others who ask are told no.
    pub fn take(&self, tenant: Uuid) -> bool {
        let mut looks = self.0.lock().expect("never poisoned");
        let now = Instant::now();
        let due = looks.get(&tenant).is_none_or(|next| *next <= now);
        if due {
            looks.insert(tenant, now + QUIET);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_tenant_is_left_alone() {
        let looks = Looks::default();
        let (one, other) = (Uuid::now_v7(), Uuid::now_v7());
        assert!(looks.take(one));
        assert!(!looks.take(one));
        assert!(looks.take(other));
        // Saved while looking: it counts for the next time.
        looks.now(one);
        looks.within(one, Duration::from_secs(30));
        assert!(looks.take(one));
        looks.within(one, Duration::from_secs(30));
        assert!(!looks.take(one));
    }
}
