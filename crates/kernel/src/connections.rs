//! Shares the connections of a server between the databases it holds. Each
//! database has its own pool: together, they never have more connections than
//! the server is allowed.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Most connections to the database of one tenant.
pub(crate) const PER_TENANT: u32 = 5;
/// Databases whose schema changes at the same time: it can be long.
const UPGRADES: usize = 4;
/// Before looking again for a connection to close.
const PAUSE: Duration = Duration::from_millis(5);

/// Connections of this program to the databases of one server.
pub(crate) struct Room {
    limit: usize,
    /// One for each transaction in progress.
    seats: Arc<Semaphore>,
    /// For the work that nobody waits for.
    pub background: Semaphore,
    pub upgrades: Semaphore,
    pools: Mutex<Vec<Known>>,
}

struct Known {
    pool: PgPool,
    /// Transactions about to take a connection.
    coming: usize,
    used: Instant,
}

impl Known {
    fn idle(&self) -> usize {
        self.pool.num_idle()
    }

    /// Connections once those who come have theirs.
    fn expected(&self) -> usize {
        let size = usize::try_from(self.pool.size()).unwrap_or(usize::MAX);
        size + self.coming.saturating_sub(self.idle())
    }
}

impl Room {
    pub fn new(limit: usize) -> Arc<Self> {
        let limit = limit.max(1);
        Arc::new(Self {
            limit,
            seats: Arc::new(Semaphore::new(limit)),
            background: Semaphore::new(limit.div_ceil(4)),
            upgrades: Semaphore::new(UPGRADES),
            pools: Mutex::default(),
        })
    }

    /// The way in to a database of the server, through a pool of its own.
    pub fn door(self: &Arc<Self>, pool: PgPool) -> Door {
        self.pools.lock().expect("never poisoned").push(Known {
            pool: pool.clone(),
            coming: 0,
            used: Instant::now(),
        });
        Door {
            pool,
            share: Arc::new(Semaphore::new(PER_TENANT as usize)),
            room: self.clone(),
        }
    }

    /// Waits until a new connection to this database would fit. An unused one
    /// to another database gives up its place.
    async fn make_place(self: &Arc<Self>, pool: &PgPool) -> Coming {
        loop {
            let spare = {
                let mut pools = self.pools.lock().expect("never poisoned");
                pools.retain(|known| !known.pool.is_closed() || known.coming > 0);
                let index = pools.iter().position(|known| same(&known.pool, pool));
                let Some(index) = index else {
                    // Closed meanwhile: the caller will be told.
                    return Coming(None);
                };
                pools[index].coming += 1;
                let known = &pools[index];
                let expected: usize = pools.iter().map(Known::expected).sum();
                if known.coming <= known.idle() || expected <= self.limit {
                    return Coming(Some((self.clone(), pool.clone())));
                }
                pools[index].coming -= 1;
                // That of the tenant left alone for the longest time.
                let idle = pools.iter().filter(|known| known.idle() > known.coming);
                let spare = idle.min_by_key(|known| known.used);
                spare.and_then(|known| known.pool.try_acquire())
            };
            match spare {
                Some(connection) => {
                    if let Err(error) = connection.close().await {
                        tracing::debug!(%error, "connection closed abruptly");
                    }
                }
                None => tokio::time::sleep(PAUSE).await,
            }
        }
    }
}

fn same(one: &PgPool, other: &PgPool) -> bool {
    Arc::ptr_eq(&one.connect_options(), &other.connect_options())
}

/// Tells that a transaction is about to take a connection, until dropped.
struct Coming(Option<(Arc<Room>, PgPool)>);

impl Drop for Coming {
    fn drop(&mut self) {
        let Some((room, pool)) = &self.0 else { return };
        let mut pools = room.pools.lock().expect("never poisoned");
        if let Some(known) = pools.iter_mut().find(|known| same(&known.pool, pool)) {
            known.coming -= 1;
            known.used = Instant::now();
        }
    }
}

/// The way in to the database of a tenant.
#[derive(Clone)]
pub(crate) struct Door {
    pool: PgPool,
    /// Taken first: those who wait for a busy tenant take nobody's seat.
    share: Arc<Semaphore>,
    room: Arc<Room>,
}

/// Allows one connection at a time to a database, until dropped.
pub(crate) struct Seat {
    _share: OwnedSemaphorePermit,
    _seat: OwnedSemaphorePermit,
}

/// A connection, and what allows it.
pub(crate) struct Kept {
    pub connection: PoolConnection<Postgres>,
    _seat: Seat,
}

impl Door {
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn room(&self) -> &Arc<Room> {
        &self.room
    }

    async fn sit(&self) -> Seat {
        let share = self.share.clone().acquire_owned().await;
        let seat = self.room.seats.clone().acquire_owned().await;
        Seat {
            _share: share.expect("never closed"),
            _seat: seat.expect("never closed"),
        }
    }

    /// Opens a transaction as soon as there is a place for it.
    pub async fn begin(&self) -> sqlx::Result<(Transaction<'static, Postgres>, Seat)> {
        let seat = self.sit().await;
        let _coming = self.room.make_place(&self.pool).await;
        Ok((self.pool.begin().await?, seat))
    }

    /// Takes a connection as soon as there is a place for it.
    pub async fn acquire(&self) -> sqlx::Result<Kept> {
        let seat = self.sit().await;
        let _coming = self.room.make_place(&self.pool).await;
        Ok(Kept {
            connection: self.pool.acquire().await?,
            _seat: seat,
        })
    }
}
