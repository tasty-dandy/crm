//! How much anyone can ask of the public forms: at the same time, and from the same place.
//! In memory: another program that serves the same addresses counts for itself. Someone who
//! sends too much is slowed down, then refused for a while; the other forms and the other
//! places go on.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

/// Requests being answered, in all, from the same place, and for the same form. A tenant has
/// five connections to its database: people always find some.
const ALL: usize = 32;
const BY_PLACE: usize = 8;
const BY_FORM: usize = 2;
/// Longest wait for a turn.
const PATIENCE: Duration = Duration::from_secs(5);
/// What a place sends to a form in this time: the first ones at once, the next ones slowly,
/// and no more.
const WINDOW: Duration = Duration::from_secs(600);
pub const AT_ONCE: u32 = 15;
pub const AT_MOST: u32 = 40;
/// How long a slow one waits.
pub const SLOW: Duration = Duration::from_secs(3);
/// What a form is sent in a minute, wherever it comes from.
const MINUTE: Duration = Duration::from_secs(60);
pub const PER_MINUTE: u32 = 600;
/// Pages asked for from a place in a minute, whatever they are.
pub const PAGES: u32 = 240;
/// What is remembered at most.
const MAX_KNOWN: usize = 20_000;

type Counts<K> = HashMap<K, (u32, Instant)>;

#[derive(Default)]
struct State {
    sent: Counts<(String, String)>,
    forms: Counts<Uuid>,
    pages: Counts<String>,
    places: HashMap<String, Arc<Semaphore>>,
    turns: HashMap<Uuid, Arc<Semaphore>>,
}

pub struct Gate {
    state: Mutex<State>,
    all: Arc<Semaphore>,
}

/// Given back when it is dropped.
#[must_use]
pub struct Turn(#[allow(dead_code)] Vec<OwnedSemaphorePermit>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    AtOnce,
    Slow,
    /// Nothing more before this time.
    Closed(Duration),
}

fn shared<K: Hash + Eq>(
    all: &mut HashMap<K, Arc<Semaphore>>,
    key: K,
    size: usize,
) -> Arc<Semaphore> {
    // Nobody has the others.
    all.retain(|_, turns| Arc::strong_count(turns) > 1);
    let new = || Arc::new(Semaphore::new(size));
    all.entry(key).or_insert_with(new).clone()
}

/// One more, in its window. Gives how many there are, and how long is left of it.
fn count<K: Hash + Eq>(
    all: &mut Counts<K>,
    key: K,
    window: Duration,
    now: Instant,
) -> (u32, Duration) {
    if all.len() >= MAX_KNOWN {
        all.retain(|_, (_, since)| now.saturating_duration_since(*since) < window);
    }
    if all.len() >= MAX_KNOWN && !all.contains_key(&key) {
        // So many places at once are not visitors: new ones are slowed down.
        return (AT_ONCE + 1, window);
    }
    let (count, since) = all.entry(key).or_insert((0, now));
    if now.saturating_duration_since(*since) >= window {
        (*count, *since) = (0, now);
    }
    *count = count.saturating_add(1);
    (*count, window - now.saturating_duration_since(*since))
}

impl Gate {
    pub fn new() -> Self {
        Self {
            state: Mutex::default(),
            all: Arc::new(Semaphore::new(ALL)),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("never poisoned")
    }

    async fn take(&self, turns: impl IntoIterator<Item = Arc<Semaphore>>) -> Option<Turn> {
        let all = async {
            let mut taken = Vec::new();
            for turn in turns {
                taken.push(turn.acquire_owned().await.ok()?);
            }
            Some(Turn(taken))
        };
        tokio::time::timeout(PATIENCE, all).await.ok()?
    }

    /// To be answered at all. None when too many are already.
    pub async fn enter(&self, place: &str) -> Option<Turn> {
        let own = shared(&mut self.state().places, place.to_owned(), BY_PLACE);
        // That of the place first: whoever waits behind itself keeps nothing from the others.
        self.take([own, self.all.clone()]).await
    }

    /// To use the database of a form.
    pub async fn turn(&self, form: Uuid) -> Option<Turn> {
        let own = shared(&mut self.state().turns, form, BY_FORM);
        self.take([own]).await
    }

    /// A place asks for a page.
    pub fn page(&self, place: &str, now: Instant) -> Result<(), Duration> {
        let pages = &mut self.state().pages;
        let (count, left) = count(pages, place.to_owned(), MINUTE, now);
        if count > PAGES { Err(left) } else { Ok(()) }
    }

    /// A place sends something to an address, whatever it is.
    pub fn sent(&self, token: &str, place: &str, now: Instant) -> Pace {
        let key = (token.to_owned(), place.to_owned());
        match count(&mut self.state().sent, key, WINDOW, now) {
            (1..=AT_ONCE, _) => Pace::AtOnce,
            (..=AT_MOST, _) => Pace::Slow,
            (_, left) => Pace::Closed(left),
        }
    }

    /// A form is sent something, that looks right.
    pub fn form(&self, form: Uuid, now: Instant) -> Result<(), Duration> {
        let (count, left) = count(&mut self.state().forms, form, MINUTE, now);
        if count > PER_MINUTE {
            Err(left)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_that_sends_too_much_is_slowed_then_refused() {
        let (gate, start) = (Gate::new(), Instant::now());
        for rank in 1..=AT_MOST {
            let expected = match rank {
                ..=AT_ONCE => Pace::AtOnce,
                _ => Pace::Slow,
            };
            assert_eq!(gate.sent("a", "203.0.113.7", start), expected, "{rank}");
        }
        let later = start + Duration::from_secs(60);
        let left = WINDOW - Duration::from_secs(60);
        assert_eq!(gate.sent("a", "203.0.113.7", later), Pace::Closed(left));
        // The others go on.
        assert_eq!(gate.sent("b", "203.0.113.7", later), Pace::AtOnce);
        assert_eq!(gate.sent("a", "203.0.113.8", later), Pace::AtOnce);
        // For a while only.
        assert_eq!(gate.sent("a", "203.0.113.7", start + WINDOW), Pace::AtOnce);
    }

    #[test]
    fn a_form_takes_so_many_a_minute() {
        let (gate, start) = (Gate::new(), Instant::now());
        let (one, other) = (Uuid::now_v7(), Uuid::now_v7());
        for _ in 0..PER_MINUTE {
            assert_eq!(gate.form(one, start), Ok(()));
        }
        assert_eq!(gate.form(one, start), Err(MINUTE));
        assert_eq!(gate.form(other, start), Ok(()));
        assert_eq!(gate.form(one, start + MINUTE), Ok(()));
    }

    #[test]
    fn what_is_remembered_has_an_end() {
        let (gate, start) = (Gate::new(), Instant::now());
        for number in 0..MAX_KNOWN + 10 {
            let _ = gate.sent("a", &number.to_string(), start);
        }
        assert_eq!(gate.state().sent.len(), MAX_KNOWN);
        assert_eq!(gate.sent("a", "new", start), Pace::Slow);
        assert_eq!(gate.sent("a", "new", start + WINDOW), Pace::AtOnce);
        assert_eq!(gate.state().sent.len(), 1);
    }
}
