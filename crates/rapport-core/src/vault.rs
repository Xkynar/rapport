use std::cell::Cell;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::{schema, Error, Result};

/// An unlocked vault. Dropping it closes the database; the key only lives in
/// SQLCipher's memory for as long as the connection is open.
pub struct Vault {
    conn: Connection,
    path: PathBuf,
    savepoints: Cell<u64>,
}

/// A unit of work that nests: a SQLite savepoint. Outside any transaction
/// it behaves like `BEGIN … COMMIT`; inside one (e.g. an import that calls
/// the normal CRUD methods) it only commits into the outer one. Dropped
/// without `commit`, it rolls back.
pub(crate) struct Tx<'a> {
    conn: &'a Connection,
    name: String,
    done: bool,
}

impl Tx<'_> {
    pub(crate) fn commit(mut self) -> Result<()> {
        self.done = true;
        self.conn.execute_batch(&format!("RELEASE {}", self.name))?;
        Ok(())
    }
}

impl Drop for Tx<'_> {
    fn drop(&mut self) {
        if !self.done {
            let _ = self
                .conn
                .execute_batch(&format!("ROLLBACK TO {0}; RELEASE {0}", self.name));
        }
    }
}

impl std::ops::Deref for Tx<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.conn
    }
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Vault {
    /// Creates a new encrypted vault. Refuses to overwrite an existing file.
    pub fn create(path: impl AsRef<Path>, password: &str) -> Result<Self> {
        let path = path.as_ref();
        check_password(password)?;
        if path.exists() {
            return Err(Error::AlreadyExists(path.display().to_string()));
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags)?;
        match Self::init(conn, path, password) {
            Ok(v) => Ok(v),
            Err(e) => {
                let _ = std::fs::remove_file(path);
                Err(e)
            }
        }
    }

    /// Opens (unlocks) an existing vault.
    pub fn open(path: impl AsRef<Path>, password: &str) -> Result<Self> {
        let path = path.as_ref();
        if !path.is_file() {
            return Err(Error::NotFound(path.display().to_string()));
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags)?;
        Self::init(conn, path, password)
    }

    fn init(conn: Connection, path: &Path, password: &str) -> Result<Self> {
        // Keep SQLCipher from logging decrypt failures (wrong password) to stderr.
        let _ = conn.execute_batch("PRAGMA cipher_log_level = NONE");
        conn.pragma_update(None, "key", password)?;
        // The key is only checked on first read: a wrong key reads as garbage.
        match conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        }) {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == ErrorCode::NotADatabase => {
                return Err(Error::WrongPassword)
            }
            Err(e) => return Err(e.into()),
        }
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.pragma_update(None, "secure_delete", true)?;
        schema::migrate(&conn)?;
        Ok(Self {
            conn,
            path: path.to_path_buf(),
            savepoints: Cell::new(0),
        })
    }

    /// Re-encrypts the whole vault under a new master password.
    pub fn change_password(&self, new_password: &str) -> Result<()> {
        check_password(new_password)?;
        self.conn.pragma_update(None, "rekey", new_password)?;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Closes the database (same as dropping, but reports errors).
    pub fn close(self) -> Result<()> {
        self.conn.close().map_err(|(_, e)| e.into())
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Starts a (nestable) transaction; see [`Tx`].
    pub(crate) fn tx(&self) -> Result<Tx<'_>> {
        let n = self.savepoints.get() + 1;
        self.savepoints.set(n);
        let name = format!("sp{n}");
        self.conn.execute_batch(&format!("SAVEPOINT {name}"))?;
        Ok(Tx {
            conn: &self.conn,
            name,
            done: false,
        })
    }
}

fn check_password(p: &str) -> Result<()> {
    if p.is_empty() {
        return Err(Error::Invalid("master password must not be empty".into()));
    }
    Ok(())
}
