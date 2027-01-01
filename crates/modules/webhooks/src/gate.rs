//! What anyone may ask of the public addresses, known or not: how many at a time, how
//! often, and what happens to those who are refused again and again. In memory: another
//! program that serves the same addresses counts for itself.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

/// Messages being received, in all and from the same place. Each one can take 1 MiB.
const READING: usize = 64;
const READING_BY_PLACE: usize = 16;
/// Tokens looked for at the same time in the system database.
const LOOKING: usize = 16;
/// Messages being checked and kept, of a tenant and of a service. A tenant has five
/// connections to its database: people always find some.
const KEEPING_BY_TENANT: usize = 3;
const KEEPING_BY_SERVICE: usize = 2;
/// The same with those that wait for their turn.
const WAITING_BY_SERVICE: usize = 30;
/// Longest wait for a place.
const PATIENCE: Duration = Duration::from_secs(5);
/// Messages of a service accepted each minute.
pub const PER_MINUTE: u32 = 1200;
const MINUTE: Duration = Duration::from_secs(60);
/// Refusals in a row before whoever sends has to wait, twice as long each time.
const FREE: u32 = 10;
const MAX_WAIT: Duration = Duration::from_secs(60);
/// Without any refusal for so long, everything is forgotten.
const MEMORY: Duration = Duration::from_secs(600);
/// What is remembered at most.
const MAX_KNOWN: usize = 10_000;

/// Someone who presents a token: the end of the address, and where they call from. Others
/// with the same address are not bothered by what they do.
pub type Sender = (String, String);

#[derive(Default)]
struct State {
    refused: HashMap<Sender, (u32, Instant)>,
    accepted: HashMap<Uuid, (u32, Instant)>,
    places: HashMap<String, Arc<Semaphore>>,
    tenants: HashMap<Uuid, Arc<Semaphore>>,
    services: HashMap<Uuid, Arc<Semaphore>>,
    waiting: HashMap<Uuid, Arc<Semaphore>>,
}

pub struct Gate {
    state: Mutex<State>,
    reading: Arc<Semaphore>,
    looking: Arc<Semaphore>,
    patience: Duration,
}

/// Given back when it is dropped.
#[must_use]
pub struct Place(#[allow(dead_code)] Vec<OwnedSemaphorePermit>);

fn shared<K: std::hash::Hash + Eq>(
    all: &mut HashMap<K, Arc<Semaphore>>,
    key: K,
    size: usize,
) -> Arc<Semaphore> {
    // Nobody has the others.
    all.retain(|_, places| Arc::strong_count(places) > 1);
    let new = || Arc::new(Semaphore::new(size));
    all.entry(key).or_insert_with(new).clone()
}

impl Gate {
    pub fn new() -> Self {
        Self {
            state: Mutex::default(),
            reading: Arc::new(Semaphore::new(READING)),
            looking: Arc::new(Semaphore::new(LOOKING)),
            patience: PATIENCE,
        }
    }

    /// One after the other, those of the sender alone first: whoever waits behind itself
    /// keeps nothing from the others.
    async fn take(&self, places: impl IntoIterator<Item = Arc<Semaphore>>) -> Option<Place> {
        let all = async {
            let mut taken = Vec::new();
            for place in places {
                taken.push(place.acquire_owned().await.ok()?);
            }
            Some(Place(taken))
        };
        tokio::time::timeout(self.patience, all).await.ok()?
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("never poisoned")
    }

    /// To read a message. None when too many are read already.
    pub async fn reading(&self, place: &str) -> Option<Place> {
        let own = {
            let places = &mut self.state().places;
            shared(places, place.to_owned(), READING_BY_PLACE)
        };
        self.take([own, self.reading.clone()]).await
    }

    /// To look for whom a token is, before anything is known of it.
    pub async fn looking(&self) -> Option<Place> {
        self.take([self.looking.clone()]).await
    }

    /// To check and keep a message of this service. None when too many wait.
    pub async fn keeping(&self, tenant: Uuid, service: Uuid) -> Option<Place> {
        let (turn, places) = {
            let state = &mut *self.state();
            let waiting = shared(&mut state.waiting, service, WAITING_BY_SERVICE);
            let places = [
                shared(&mut state.services, service, KEEPING_BY_SERVICE),
                shared(&mut state.tenants, tenant, KEEPING_BY_TENANT),
            ];
            (waiting.try_acquire_owned().ok()?, places)
        };
        let mut taken = self.take(places).await?;
        taken.0.push(turn);
        Some(taken)
    }

    /// How long this sender still has to wait, after too many refusals in a row.
    pub fn closed(&self, sender: &Sender, now: Instant) -> Option<Duration> {
        let state = self.state();
        let (count, last) = state.refused.get(sender)?;
        let over = *last + wait(*count)?;
        over.checked_duration_since(now)
            .filter(|left| !left.is_zero())
    }

    pub fn refused(&self, sender: Sender, now: Instant) {
        let refused = &mut self.state().refused;
        if refused.len() >= MAX_KNOWN {
            refused.retain(|_, (_, last)| now.saturating_duration_since(*last) < MEMORY);
        }
        if refused.len() >= MAX_KNOWN && !refused.contains_key(&sender) {
            return;
        }
        let (count, last) = refused.entry(sender).or_insert((0, now));
        if now.saturating_duration_since(*last) >= MEMORY {
            *count = 0;
        }
        (*count, *last) = (count.saturating_add(1), now);
    }

    /// A message proved where it comes from. None if the service had too many of them this
    /// minute: then, how long is left of it.
    pub fn accepted(
        &self,
        sender: &Sender,
        service: Uuid,
        now: Instant,
    ) -> std::result::Result<(), Duration> {
        let state = &mut *self.state();
        state.refused.remove(sender);
        let accepted = &mut state.accepted;
        accepted.retain(|_, (_, since)| now.saturating_duration_since(*since) < MINUTE);
        let (count, since) = accepted.entry(service).or_insert((0, now));
        if *count >= PER_MINUTE {
            return Err(MINUTE - now.saturating_duration_since(*since));
        }
        *count += 1;
        Ok(())
    }
}

fn wait(refusals: u32) -> Option<Duration> {
    let more = refusals.checked_sub(FREE)?;
    Some(MAX_WAIT.min(Duration::from_secs(1 << more.min(10))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sender(token: &str, place: &str) -> Sender {
        (token.to_owned(), place.to_owned())
    }

    #[test]
    fn refusals_in_a_row_close_the_gate_for_their_sender_only() {
        let (gate, start) = (Gate::new(), Instant::now());
        let shop = sender("a", "203.0.113.7");
        for _ in 1..FREE {
            gate.refused(shop.clone(), start);
        }
        assert_eq!(gate.closed(&shop, start), None);
        gate.refused(shop.clone(), start);
        assert_eq!(gate.closed(&shop, start), Some(Duration::from_secs(1)));
        assert_eq!(gate.closed(&shop, start + Duration::from_secs(1)), None);
        for other in [sender("b", "203.0.113.7"), sender("a", "203.0.113.8")] {
            assert_eq!(gate.closed(&other, start), None);
        }
        for _ in 0..40 {
            gate.refused(shop.clone(), start);
        }
        assert_eq!(gate.closed(&shop, start), Some(MAX_WAIT));
        // A good one, and it is forgotten.
        gate.accepted(&shop, Uuid::now_v7(), start).unwrap();
        gate.refused(shop.clone(), start);
        assert_eq!(gate.closed(&shop, start), None);
    }

    #[test]
    fn a_service_has_so_many_messages_a_minute() {
        let (gate, start) = (Gate::new(), Instant::now());
        let (shop, one, other) = (sender("a", "-"), Uuid::now_v7(), Uuid::now_v7());
        for _ in 0..PER_MINUTE {
            gate.accepted(&shop, one, start).unwrap();
        }
        let later = start + Duration::from_secs(20);
        let left = gate.accepted(&shop, one, later);
        assert_eq!(left, Err(Duration::from_secs(40)));
        assert!(gate.accepted(&shop, other, later).is_ok());
        assert!(gate.accepted(&shop, one, start + MINUTE).is_ok());
    }

    #[test]
    fn what_is_remembered_has_an_end() {
        let (gate, start) = (Gate::new(), Instant::now());
        for number in 0..MAX_KNOWN + 10 {
            gate.refused(sender(&number.to_string(), "-"), start);
        }
        assert_eq!(gate.state().refused.len(), MAX_KNOWN);
        gate.refused(sender("new", "-"), start + MEMORY);
        assert_eq!(gate.state().refused.len(), 1);
    }

    #[tokio::test]
    async fn a_service_that_sends_a_lot_leaves_room_for_the_others() {
        let gate = Gate {
            patience: Duration::from_millis(20),
            ..Gate::new()
        };
        let (tenant, one, other) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let taken = [
            gate.keeping(tenant, one).await.unwrap(),
            gate.keeping(tenant, one).await.unwrap(),
        ];
        assert!(gate.keeping(tenant, one).await.is_none());
        assert!(gate.keeping(tenant, other).await.is_some());
        drop(taken);
        assert!(gate.keeping(tenant, one).await.is_some());
    }
}
