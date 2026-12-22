//! App-local PIN policy. This module is for trusted native callers after
//! system authentication. Neither WebView supplies a root, a lease, or a PIN.
//! No university credential, plaintext PIN, or automatic destructive wipe.
use crate::account_alias::bound_after_system_unlock;
use pbkdf2::pbkdf2_hmac;
use rusqlite::{params, Connection, OpenFlags, Transaction, TransactionBehavior};
use sha2::Sha256;
use std::fs::{self, DirBuilder, Metadata, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

const ITERATIONS: u32 = 120_000; // bd6bf45 functional compatibility.
const APP_ID: i64 = 0x4355_5031;
const PIN_NAMESPACE: &str = "cu-app-pin-v1";
const POLICY_DB: &str = "policy.sqlite";
const MAX_ATTEMPTS: u8 = 5;
const DDL: &str = "CREATE TABLE pin_policy(slot INTEGER PRIMARY KEY CHECK(slot=1), binding BLOB NOT NULL CHECK(length(binding)=16), mode INTEGER NOT NULL CHECK(mode IN(0,1)), salt BLOB, verifier BLOB, pin_length INTEGER NOT NULL, failed INTEGER NOT NULL CHECK(failed BETWEEN 0 AND 5), biometric INTEGER NOT NULL CHECK(biometric IN(0,1)), CHECK((mode=0 AND salt IS NULL AND verifier IS NULL AND pin_length=0 AND failed=0 AND biometric=0) OR (mode=1 AND typeof(salt)='blob' AND length(salt)=16 AND typeof(verifier)='blob' AND length(verifier)=32 AND pin_length BETWEEN 4 AND 6)))";
type Result<T> = std::result::Result<T, PinError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PinError {
    Unavailable,
    DifferentAccount,
    InvalidNewPin,
    AlreadyConfigured,
    ExplicitSetupRequired,
}
impl From<rusqlite::Error> for PinError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Unavailable
    }
}
impl From<std::io::Error> for PinError {
    fn from(_: std::io::Error) -> Self {
        Self::Unavailable
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PinPolicy {
    /// No implicit OS-only access. An explicit native setup/skip choice is required.
    SetupRequired,
    SystemOnly, // an explicit user choice is persisted
    Required {
        length: u8,
        remaining: u8,
        warn: bool,
        allow_strong_biometric: bool,
    },
    LockedOut,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlatformProof {
    SystemCredential,
    VerifiedStrongBiometric,
}
impl PinPolicy {
    /// This is policy evaluation, not biometric or OS credential verification.
    pub fn admits_platform(self, proof: PlatformProof) -> bool {
        match (self, proof) {
            (Self::SystemOnly, _) => true,
            (
                Self::Required {
                    allow_strong_biometric: true,
                    ..
                },
                PlatformProof::VerifiedStrongBiometric,
            ) => true,
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Attempt {
    Verified,
    Wrong { remaining: u8, warn: bool },
    LockedOut,
    NotEnrolled,
}

/// Trusted native host proves the system/account gate before constructing this.
/// Revalidates the bound random alias before every operation. No raw UID.
pub struct AppPinStore {
    root: PathBuf,
    binding: [u8; 16],
    owner: u32,
}

struct Material {
    salt: [u8; 16],
    verifier: Zeroizing<[u8; 32]>,
    length: u8,
}
struct Enrolled {
    salt: [u8; 16],
    verifier: Zeroizing<Vec<u8>>,
    length: u8,
    failed: u8,
    biometric: bool,
}
enum Row {
    SystemOnly,
    Enrolled(Enrolled),
}

struct Secret<'a>(&'a mut [u8]);
impl Drop for Secret<'_> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

fn new_material(pin: &Secret<'_>, again: &Secret<'_>) -> Result<Material> {
    if !valid(pin.0) || !valid(again.0) || !bool::from(pin.0.ct_eq(again.0)) {
        return Err(PinError::InvalidNewPin);
    }
    let mut salt = [0; 16];
    getrandom::getrandom(&mut salt).map_err(|_| PinError::Unavailable)?;
    let verifier = derive(pin.0, &salt);
    Ok(Material {
        salt,
        verifier,
        length: pin.0.len() as u8,
    })
}
fn derive(pin: &[u8], salt: &[u8; 16]) -> Zeroizing<[u8; 32]> {
    let mut out = Zeroizing::new([0; 32]);
    pbkdf2_hmac::<Sha256>(pin, salt, ITERATIONS, &mut *out);
    out
}
fn valid(pin: &[u8]) -> bool {
    (4..=6).contains(&pin.len()) && pin.iter().all(u8::is_ascii_digit)
}
fn meta(p: &Path) -> Result<Option<Metadata>> {
    match p.symlink_metadata() {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(PinError::Unavailable),
    }
}
fn validate_dir(m: &Metadata, owner: u32) -> Result<()> {
    if m.file_type().is_dir() && m.uid() == owner && m.mode() & 0o777 == 0o700 {
        Ok(())
    } else {
        Err(PinError::Unavailable)
    }
}
fn validate_file(m: &Metadata, owner: u32) -> Result<()> {
    if m.file_type().is_file() && m.uid() == owner && m.nlink() == 1 && m.mode() & 0o777 == 0o600 {
        Ok(())
    } else {
        Err(PinError::Unavailable)
    }
}

impl AppPinStore {
    pub fn open_after_system_verification(root: &Path) -> Result<Self> {
        let binding = bound_after_system_unlock(root)
            .map_err(|_| PinError::Unavailable)?
            .ok_or(PinError::DifferentAccount)?;
        let owner = root.symlink_metadata()?.uid();
        Ok(Self {
            root: root.into(),
            binding,
            owner,
        })
    }

    pub(crate) fn matches_binding(&self, expected: [u8; 16]) -> bool {
        self.binding == expected
    }

    fn recheck(&self) -> Result<()> {
        if bound_after_system_unlock(&self.root).map_err(|_| PinError::Unavailable)?
            != Some(self.binding)
        {
            return Err(PinError::DifferentAccount);
        }
        Ok(())
    }

    fn existing(&self, writable: bool) -> Result<Option<Connection>> {
        self.recheck()?;
        let dir = self.root.join(PIN_NAMESPACE);
        let Some(dmeta) = meta(&dir)? else {
            return Ok(None);
        };
        validate_dir(&dmeta, self.owner)?;
        let db = dir.join(POLICY_DB);
        // A previously initialized namespace with a missing database is error,
        // not explicit opt-out. Do not replace unknown or malformed state.
        validate_file(&meta(&db)?.ok_or(PinError::Unavailable)?, self.owner)?;
        let c = Self::connect(&db, writable)?;
        let id: i64 = c.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let mut q = c.prepare("SELECT type,name,sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name")?;
        let objects = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(q);
        if id != APP_ID
            || version != 1
            || objects != [("table".into(), "pin_policy".into(), DDL.into())]
        {
            return Err(PinError::Unavailable);
        }
        // Validate the bound policy even for callers that never call policy().
        let _ = self.row(&c)?;
        Ok(Some(c))
    }
    fn connect(path: &Path, writable: bool) -> Result<Connection> {
        let mode = if writable {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        let c = Connection::open_with_flags(
            path,
            mode | OpenFlags::SQLITE_OPEN_NOFOLLOW | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.busy_timeout(Duration::from_millis(700))?;
        c.execute_batch(if writable {
            "PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;"
        } else {
            "PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;"
        })?;
        Ok(c)
    }
    fn initialize(&self, material: Option<&Material>) -> Result<()> {
        self.recheck()?;
        let dir = self.root.join(PIN_NAMESPACE);
        // Exclusive namespace creation ensures only one first setup can choose a policy.
        DirBuilder::new().mode(0o700).create(&dir)?;
        validate_dir(&dir.symlink_metadata()?, self.owner)?;
        let db = dir.join(POLICY_DB);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&db)?;
        validate_file(&file.metadata()?, self.owner)?;
        drop(file);
        let mut c = Self::connect(&db, true)?;
        c.execute_batch("PRAGMA journal_mode=DELETE;")?;
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(&format!(
            "PRAGMA application_id={APP_ID}; PRAGMA user_version=1; {DDL};"
        ))?;
        tx.execute(
            "INSERT INTO pin_policy VALUES(1,?1,0,NULL,NULL,0,0,0)",
            [self.binding.as_slice()],
        )?;
        if let Some(material) = material {
            Self::set_material(&tx, material)?;
        }
        tx.commit()?;
        fs::File::open(&dir)?.sync_all()?;
        fs::File::open(&self.root)?.sync_all()?;
        Ok(())
    }
    fn row(&self, c: &Connection) -> Result<Row> {
        let (slot, binding, mode, salt, verifier, length, failed, bio): (
            i64,
            Vec<u8>,
            i64,
            Option<Vec<u8>>,
            Option<Vec<u8>>,
            u8,
            u8,
            u8,
        ) = c.query_row(
            "SELECT slot,binding,mode,salt,verifier,pin_length,failed,biometric FROM pin_policy",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )?;
        if binding != self.binding {
            return Err(PinError::DifferentAccount);
        }
        if slot != 1 || failed > MAX_ATTEMPTS || bio > 1 {
            return Err(PinError::Unavailable);
        }
        match (mode, salt, verifier) {
            (0, None, None) if length == 0 && failed == 0 && bio == 0 => Ok(Row::SystemOnly),
            (1, Some(salt), Some(verifier))
                if (4..=6).contains(&length) && verifier.len() == 32 =>
            {
                let salt = salt.try_into().map_err(|_| PinError::Unavailable)?;
                Ok(Row::Enrolled(Enrolled {
                    salt,
                    verifier: Zeroizing::new(verifier),
                    length,
                    failed,
                    biometric: bio == 1,
                }))
            }
            _ => Err(PinError::Unavailable),
        }
    }
    pub fn policy(&self) -> Result<PinPolicy> {
        Ok(match self.existing(false)? {
            None => PinPolicy::SetupRequired,
            Some(c) => match self.row(&c)? {
                Row::SystemOnly => PinPolicy::SystemOnly,
                Row::Enrolled(row) if row.failed >= MAX_ATTEMPTS => PinPolicy::LockedOut,
                Row::Enrolled(row) => PinPolicy::Required {
                    length: row.length,
                    remaining: MAX_ATTEMPTS - row.failed,
                    warn: row.failed >= 3,
                    allow_strong_biometric: row.biometric,
                },
            },
        })
    }
    /// Call only for an explicit "continue with system credential only" setup.
    /// It cannot override an existing verifier, even if currently locked out.
    pub fn explicitly_skip_initial_setup(&self) -> Result<()> {
        if self.existing(false)?.is_some() {
            return Err(PinError::AlreadyConfigured);
        }
        self.initialize(None)
    }
    /// Takes scratch PIN buffers and clears both before returning, even on error.
    pub fn enroll(&self, pin: &mut [u8], repeat: &mut [u8]) -> Result<()> {
        let pin = Secret(pin);
        let repeat = Secret(repeat);
        let material = new_material(&pin, &repeat)?;
        match self.existing(true)? {
            None => self.initialize(Some(&material)),
            Some(mut c) => {
                let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
                if !matches!(self.row(&tx)?, Row::SystemOnly) {
                    return Err(PinError::AlreadyConfigured);
                }
                Self::set_material(&tx, &material)?;
                tx.commit()?;
                Ok(())
            }
        }
    }
    fn set_material(tx: &Transaction<'_>, material: &Material) -> Result<()> {
        let wrote = tx.execute("UPDATE pin_policy SET mode=1,salt=?1,verifier=?2,pin_length=?3,failed=0,biometric=0 WHERE slot=1",
            params![material.salt.as_slice(), &material.verifier[..], material.length])?;
        if wrote == 1 {
            Ok(())
        } else {
            Err(PinError::Unavailable)
        }
    }
    fn change_with_current(
        &self,
        pin: &Secret<'_>,
        action: impl FnOnce(&Transaction<'_>) -> Result<()>,
    ) -> Result<Attempt> {
        let Some(mut c) = self.existing(true)? else {
            return Err(PinError::ExplicitSetupRequired);
        };
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Row::Enrolled(row) = self.row(&tx)? else {
            return Ok(Attempt::NotEnrolled);
        };
        if row.failed >= MAX_ATTEMPTS {
            return Ok(Attempt::LockedOut);
        }
        let matches = valid(pin.0)
            && pin.0.len() == row.length as usize
            && bool::from(derive(pin.0, &row.salt)[..].ct_eq(&row.verifier));
        let outcome = if matches {
            tx.execute("UPDATE pin_policy SET failed=0 WHERE slot=1", [])?;
            action(&tx)?;
            Attempt::Verified
        } else {
            let failed = row.failed + 1;
            tx.execute("UPDATE pin_policy SET failed=?1 WHERE slot=1", [failed])?;
            if failed == MAX_ATTEMPTS {
                Attempt::LockedOut
            } else {
                Attempt::Wrong {
                    remaining: MAX_ATTEMPTS - failed,
                    warn: failed >= 3,
                }
            }
        };
        tx.commit()?;
        Ok(outcome)
    }
    pub fn verify(&self, pin: &mut [u8]) -> Result<Attempt> {
        self.change_with_current(&Secret(pin), |_| Ok(()))
    }
    /// Must be explicitly enabled in the UI while the current PIN is known.
    /// Caller still validates a strong biometric callback independently.
    pub fn set_strong_biometric_alternative(
        &self,
        current: &mut [u8],
        enabled: bool,
    ) -> Result<Attempt> {
        self.change_with_current(&Secret(current), |tx| {
            tx.execute(
                "UPDATE pin_policy SET biometric=?1 WHERE slot=1",
                [u8::from(enabled)],
            )?;
            Ok(())
        })
    }
    pub fn change(
        &self,
        current: &mut [u8],
        proposed: &mut [u8],
        repeat: &mut [u8],
    ) -> Result<Attempt> {
        let current = Secret(current);
        let material = new_material(&Secret(proposed), &Secret(repeat))?;
        self.change_with_current(&current, |tx| Self::set_material(tx, &material))
    }
    /// Explicit opt-out only after PIN verification. Existing locked-out
    /// stores are never reset here; no account data is deleted.
    pub fn disarm(&self, current: &mut [u8]) -> Result<Attempt> {
        self.change_with_current(&Secret(current), |tx| {
            tx.execute("UPDATE pin_policy SET mode=0,salt=NULL,verifier=NULL,pin_length=0,failed=0,biometric=0 WHERE slot=1", [])?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_the_frozen_baseline_kdf_parameters() {
        let salt = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        // Independent standard-library reference for the synthetic test value.
        let expected = [
            0xc2, 0xfe, 0x56, 0x26, 0x2b, 0xc4, 0xa4, 0x09, 0x51, 0x0d, 0xe1, 0xd7, 0x2c, 0x2e,
            0x4c, 0x7a, 0x9a, 0xbc, 0x5a, 0xfb, 0xf3, 0x00, 0x7a, 0x96, 0x1f, 0xe8, 0xe5, 0xc8,
            0x7b, 0x4e, 0x02, 0xdb,
        ];
        assert_eq!(*derive(b"2580", &salt), expected);
    }
}
