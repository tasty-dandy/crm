use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use sqlx::PgPool;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{Error, Reason, Result};

const MIN_LENGTH: usize = 12;
const MAX_LENGTH: usize = 200;
/// Wrong passwords allowed per address in a quarter of an hour.
const MAX_FAILURES: i32 = 10;

/// Hashing is slow and takes 19 MB on purpose: limit how many run at once.
static HASHING: Semaphore = Semaphore::const_new(4);

pub fn check_strength(password: &str) -> Result<()> {
    let length = password.chars().count();
    if (MIN_LENGTH..=MAX_LENGTH).contains(&length) {
        Ok(())
    } else {
        Err(Error::invalid(Reason::PasswordLength {
            min: MIN_LENGTH,
            max: MAX_LENGTH,
        })
        .on("password"))
    }
}

pub async fn hash(password: &str) -> Result<String> {
    let password = password.to_owned();
    in_background(move || hash_now(&password)).await?
}

fn hash_now(password: &str) -> Result<String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|error| Error::Internal(error.to_string()))
}

/// Of a short secret, always the same for the same owner: it is found again by it. As slow as
/// for a password, which a short one needs.
pub async fn fingerprint(secret: String, owner: Uuid) -> Result<String> {
    in_background(move || {
        let mut hash = [0; 32];
        Argon2::default()
            .hash_password_into(secret.as_bytes(), owner.as_bytes(), &mut hash)
            .map(|()| hex::encode(hash))
            .map_err(|error| Error::Internal(error.to_string()))
    })
    .await?
}

/// Checks the password of an address, counting failures. `stored` is `None`
/// for an unknown address or an account without password: it takes the same
/// time and gives the same answer as a wrong password.
pub async fn verify(
    pool: &PgPool,
    email: &str,
    password: &str,
    stored: Option<String>,
) -> Result<()> {
    if password.chars().count() > MAX_LENGTH {
        return Err(wrong_credentials());
    }
    // The attempt is counted before knowing its result, so that simultaneous
    // ones cannot exceed the limit.
    sqlx::query(
        "DELETE FROM system.login_failures WHERE started_at < now() - interval '15 minutes'",
    )
    .execute(pool)
    .await?;
    let failures: i32 = sqlx::query_scalar(
        "INSERT INTO system.login_failures AS f (email, failures) VALUES ($1, 1)
         ON CONFLICT (email) DO UPDATE SET failures = LEAST(f.failures, 1000) + 1
         RETURNING failures",
    )
    .bind(email)
    .fetch_one(pool)
    .await?;
    if failures > MAX_FAILURES {
        return Err(Error::TooManyAttempts);
    }

    let known = stored.is_some();
    let password = password.to_owned();
    let matches = in_background(move || {
        static DUMMY: OnceLock<String> = OnceLock::new();
        let hash = match stored {
            Some(hash) => hash,
            None => match DUMMY.get() {
                Some(hash) => hash.clone(),
                None => {
                    let hash = hash_now("no such account")?;
                    DUMMY.get_or_init(|| hash).clone()
                }
            },
        };
        Ok::<_, Error>(
            Argon2::default()
                .verify_password(password.as_bytes(), hash.as_str())
                .is_ok(),
        )
    })
    .await??;
    if !(known && matches) {
        return Err(wrong_credentials());
    }
    sqlx::query("DELETE FROM system.login_failures WHERE email = $1")
        .bind(email)
        .execute(pool)
        .await?;
    Ok(())
}

fn wrong_credentials() -> Error {
    Error::forbidden(Reason::WrongCredentials)
}

async fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    let _permit = HASHING
        .acquire()
        .await
        .map_err(|error| Error::Internal(error.to_string()))?;
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Internal(error.to_string()))
}
