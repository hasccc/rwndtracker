use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rwnd_core::error::CoreError;
use rwnd_core::model::{PlayerId, PlayerNote};
use rwnd_core::ports::{CacheEntry, CacheStore, NoteStore};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS notes (
    player_id  TEXT PRIMARY KEY,
    note       TEXT NOT NULL,
    tags       TEXT NOT NULL DEFAULT '[]',
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS cache (
    key        TEXT PRIMARY KEY,
    json       TEXT NOT NULL,
    expires_at INTEGER NOT NULL
);
";

pub struct SqliteStore {
    conn: Mutex<rusqlite::Connection>,
}

impl SqliteStore {
    pub fn default_path() -> Result<PathBuf, CoreError> {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("rwnd-tracker").join("rwnd.db"))
            .ok_or_else(|| CoreError::Storage("LOCALAPPDATA no definido".into()))
    }

    pub fn open_default() -> Self {
        match Self::default_path() {
            Ok(path) => match Self::open(&path) {
                Ok(store) => store,
                Err(e) => {
                    tracing::warn!(
                        "[store] abriendo {}: {e}; usando DB en memoria",
                        path.display()
                    );
                    Self::open_in_memory().expect("DB en memoria no falla")
                }
            },
            Err(e) => {
                tracing::warn!("[store] {e}; usando DB en memoria");
                Self::open_in_memory().expect("DB en memoria no falla")
            }
        }
    }

    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CoreError::Storage(format!("creando directorio: {e}")))?;
        }
        let conn = rusqlite::Connection::open(path)
            .map_err(|e| CoreError::Storage(format!("abriendo DB: {e}")))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = rusqlite::Connection::open_in_memory()
            .map_err(|e| CoreError::Storage(format!("DB en memoria: {e}")))?;
        Self::init(conn)
    }

    fn init(conn: rusqlite::Connection) -> Result<Self, CoreError> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")
            .map_err(db_err)?;
        conn.execute_batch(SCHEMA).map_err(db_err)?;
        let _ = conn.execute(
            "DELETE FROM cache WHERE expires_at != 0 AND expires_at <= ?1",
            rusqlite::params![rwnd_core::now_unix()],
        );
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, CoreError> {
        self.conn
            .lock()
            .map_err(|e| CoreError::Storage(format!("mutex envenenado: {e}")))
    }
}

fn db_err(e: rusqlite::Error) -> CoreError {
    CoreError::Storage(e.to_string())
}

fn parse_tags(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

impl NoteStore for SqliteStore {
    fn get(&self, id: &PlayerId) -> Result<Option<PlayerNote>, CoreError> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare("SELECT note, tags, updated_at FROM notes WHERE player_id = ?1")
            .map_err(db_err)?;
        let mut rows = stmt
            .query_map([id.as_str()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(db_err)?;
        match rows.next() {
            Some(Ok((note, tags, updated_at))) => Ok(Some(PlayerNote {
                player_id: id.to_string(),
                note,
                tags: parse_tags(&tags),
                updated_at,
            })),
            Some(Err(e)) => Err(db_err(e)),
            None => Ok(None),
        }
    }

    fn set(&self, note: PlayerNote) -> Result<(), CoreError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO notes (player_id, note, tags, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(player_id) DO UPDATE SET
                note = excluded.note,
                tags = excluded.tags,
                updated_at = excluded.updated_at",
            rusqlite::params![
                note.player_id,
                note.note,
                serde_json::to_string(&note.tags).unwrap_or_else(|_| "[]".into()),
                note.updated_at
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn delete(&self, id: &PlayerId) -> Result<(), CoreError> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM notes WHERE player_id = ?1",
            rusqlite::params![id.as_str()],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn all(&self) -> Result<Vec<PlayerNote>, CoreError> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare("SELECT player_id, note, tags, updated_at FROM notes ORDER BY updated_at DESC")
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PlayerNote {
                    player_id: row.get(0)?,
                    note: row.get(1)?,
                    tags: parse_tags(&row.get::<_, String>(2)?),
                    updated_at: row.get(3)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(db_err)?);
        }
        Ok(out)
    }
}

impl CacheStore for SqliteStore {
    fn get_json(&self, key: &str) -> Result<Option<String>, CoreError> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare("SELECT json, expires_at FROM cache WHERE key = ?1")
            .map_err(db_err)?;
        let mut rows = stmt
            .query_map([key], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(db_err)?;
        let Some(Ok((json, expires_at))) = rows.next() else {
            return Ok(None);
        };
        if expires_at != 0 && rwnd_core::now_unix() >= expires_at {
            drop(rows);
            drop(stmt);
            let _ = conn.execute("DELETE FROM cache WHERE key = ?1", rusqlite::params![key]);
            return Ok(None);
        }
        Ok(Some(json))
    }

    fn peek_json(&self, key: &str) -> Result<Option<CacheEntry>, CoreError> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare("SELECT json, expires_at FROM cache WHERE key = ?1")
            .map_err(db_err)?;
        let mut rows = stmt
            .query_map([key], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(db_err)?;
        let Some(Ok((json, expires_at))) = rows.next() else {
            return Ok(None);
        };
        let fresh = expires_at == 0 || rwnd_core::now_unix() < expires_at;
        Ok(Some(CacheEntry { json, fresh }))
    }

    fn put_json(&self, key: &str, json: &str, ttl_secs: u64) -> Result<(), CoreError> {
        let expires_at = if ttl_secs == 0 {
            0
        } else {
            rwnd_core::now_unix() + ttl_secs as i64
        };
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO cache (key, json, expires_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET json = excluded.json, expires_at = excluded.expires_at",
            rusqlite::params![key, json, expires_at],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn purge_expired(&self) -> Result<u64, CoreError> {
        let conn = self.conn()?;
        let n = conn
            .execute(
                "DELETE FROM cache WHERE expires_at != 0 AND expires_at <= ?1",
                rusqlite::params![rwnd_core::now_unix()],
            )
            .map_err(db_err)?;
        Ok(n as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> SqliteStore {
        SqliteStore::open_in_memory().unwrap()
    }

    fn pid(s: &str) -> PlayerId {
        s.to_string()
    }

    #[test]
    fn notes_roundtrip() {
        let s = store();
        s.set(PlayerNote {
            player_id: "p1".into(),
            note: "stack habitual".into(),
            tags: vec!["stack".into(), "duo".into()],
            updated_at: 100,
        })
        .unwrap();
        let n = s.get(&pid("p1")).unwrap().unwrap();
        assert_eq!(n.note, "stack habitual");
        assert_eq!(n.tags, vec!["stack".to_string(), "duo".to_string()]);
        assert_eq!(n.updated_at, 100);

        s.set(PlayerNote {
            player_id: "p1".into(),
            note: "cambiado".into(),
            tags: vec![],
            updated_at: 200,
        })
        .unwrap();
        assert_eq!(s.all().unwrap().len(), 1);
        assert_eq!(s.get(&pid("p1")).unwrap().unwrap().note, "cambiado");

        s.delete(&pid("p1")).unwrap();
        assert!(s.get(&pid("p1")).unwrap().is_none());
        assert!(s.all().unwrap().is_empty());
    }

    #[test]
    fn notes_all_ordered_by_updated_at() {
        let s = store();
        for (id, ts) in [("a", 1i64), ("b", 3), ("c", 2)] {
            s.set(PlayerNote {
                player_id: id.into(),
                note: id.into(),
                tags: vec![],
                updated_at: ts,
            })
            .unwrap();
        }
        let ids: Vec<String> = s.all().unwrap().into_iter().map(|n| n.player_id).collect();
        assert_eq!(ids, vec!["b".to_string(), "c".to_string(), "a".to_string()]);
    }

    #[test]
    fn corrupt_tags_do_not_lose_note() {
        let s = store();
        {
            let conn = s.conn().unwrap();
            conn.execute(
                "INSERT INTO notes (player_id, note, tags, updated_at) VALUES ('x', 'n', '{roto', 1)",
                rusqlite::params![],
            )
            .unwrap();
        }
        let n = s.get(&pid("x")).unwrap().unwrap();
        assert_eq!(n.note, "n");
        assert!(n.tags.is_empty());
    }

    #[test]
    fn cache_roundtrip_and_expiry() {
        let s = store();
        s.put_json("k1", "{\"a\":1}", 0).unwrap();
        assert_eq!(s.get_json("k1").unwrap().as_deref(), Some("{\"a\":1}"));

        s.put_json("k2", "v2", 3600).unwrap();
        assert!(s.get_json("k2").unwrap().is_some());

        {
            let conn = s.conn().unwrap();
            conn.execute(
                "UPDATE cache SET expires_at = 1 WHERE key = 'k2'",
                rusqlite::params![],
            )
            .unwrap();
        }
        assert!(s.get_json("k2").unwrap().is_none());
        assert!(s.get_json("k2").unwrap().is_none());

        assert!(s.get_json("nope").unwrap().is_none());
    }

    #[test]
    fn cache_peek_serves_stale_and_purge_clears() {
        let s = store();
        s.put_json("fresh", "v-fresh", 3600).unwrap();
        s.put_json("stale", "v-stale", 3600).unwrap();
        s.put_json("eternal", "v-eternal", 0).unwrap();
        {
            let conn = s.conn().unwrap();
            conn.execute(
                "UPDATE cache SET expires_at = 1 WHERE key = 'stale'",
                rusqlite::params![],
            )
            .unwrap();
        }

        let e = s.peek_json("fresh").unwrap().unwrap();
        assert!(e.fresh && e.json == "v-fresh");
        let e = s.peek_json("stale").unwrap().unwrap();
        assert!(!e.fresh && e.json == "v-stale");
        let e = s.peek_json("eternal").unwrap().unwrap();
        assert!(e.fresh && e.json == "v-eternal");
        assert!(s.peek_json("nope").unwrap().is_none());

        assert!(s.get_json("stale").unwrap().is_none());
        assert_eq!(s.purge_expired().unwrap(), 0);

        {
            let conn = s.conn().unwrap();
            conn.execute(
                "INSERT INTO cache (key, json, expires_at) VALUES ('gone', 'v', 1)
                 ON CONFLICT(key) DO UPDATE SET expires_at = 1",
                rusqlite::params![],
            )
            .unwrap();
        }
        assert_eq!(s.purge_expired().unwrap(), 1);
        assert!(s.peek_json("gone").unwrap().is_none());
        assert!(s.peek_json("fresh").unwrap().is_some());
    }

    #[test]
    fn open_purges_expired_entries() {
        let dir = std::env::temp_dir().join(format!("rwnd-store-purge-{}", std::process::id()));
        let path = dir.join("rwnd.db");
        {
            let s = SqliteStore::open(&path).unwrap();
            s.put_json("old", "v", 3600).unwrap();
            s.put_json("keep", "v", 3600).unwrap();
            let conn = s.conn().unwrap();
            conn.execute(
                "UPDATE cache SET expires_at = 1 WHERE key = 'old'",
                rusqlite::params![],
            )
            .unwrap();
        }
        let s = SqliteStore::open(&path).unwrap();
        assert!(s.peek_json("old").unwrap().is_none());
        assert!(s.peek_json("keep").unwrap().is_some());
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_db_uses_wal() {
        let dir = std::env::temp_dir().join(format!("rwnd-store-test-{}", std::process::id()));
        let path = dir.join("rwnd.db");
        let s = SqliteStore::open(&path).unwrap();
        {
            let conn = s.conn().unwrap();
            let mode: String = conn
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap();
            assert_eq!(mode, "wal");
        }
        s.set(PlayerNote {
            player_id: "z".into(),
            note: "persiste".into(),
            tags: vec![],
            updated_at: 7,
        })
        .unwrap();
        drop(s);
        let s2 = SqliteStore::open(&path).unwrap();
        assert_eq!(s2.get(&pid("z")).unwrap().unwrap().note, "persiste");
        drop(s2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
