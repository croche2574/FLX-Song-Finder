//! SQLite persistence: identified tracks, pending-lookup queue, and the
//! fingerprint dedup ledger.
//!
//! Retention invariant (research/detection-strategies.md): NOTHING
//! audio-derived beyond KB-scale fingerprints is stored. The `pending`
//! table holds compressed fingerprints (not playable audio) only until a
//! lookup resolves; audio itself never touches disk.
//!
//! Multiple threads open separate connections to the same file (WAL mode).

use rusqlite::Connection;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct IdentifiedTrack {
    pub id: i64,
    pub ts: i64,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub score: f64,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct NewIdentified {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub score: f64,
    pub acoustid: Option<String>,
    pub mbid: Option<String>,
    pub fp_key: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct PendingLookup {
    pub id: i64,
    pub fp_key: String,
    pub fingerprint: String,
    pub duration: u32,
    pub attempts: i64,
}

/// Default DB location: $XDG_DATA_HOME/song-finder/songfinder.db (or
/// ~/.local/share fallback).
pub fn default_path() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("HOME")
                .map(|h| PathBuf::from(h).join(".local/share"))
                .unwrap_or_else(|_| PathBuf::from("."))
        });
    base.join("song-finder").join("songfinder.db")
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: PathBuf) -> rusqlite::Result<Store> {
        if let Some(dir) = path.parent() {
            // Best-effort: Connection::open below surfaces real failures.
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(&path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS identified (
                 id INTEGER PRIMARY KEY,
                 ts INTEGER NOT NULL,
                 title TEXT NOT NULL,
                 artist TEXT NOT NULL,
                 album TEXT,
                 score REAL NOT NULL,
                 acoustid TEXT,
                 mbid TEXT,
                 fp_key TEXT,
                 source TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pending (
                 id INTEGER PRIMARY KEY,
                 fp_key TEXT NOT NULL,
                 fingerprint TEXT NOT NULL,
                 duration INTEGER NOT NULL,
                 attempts INTEGER NOT NULL DEFAULT 0,
                 created INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS seen (
                 fp_key TEXT PRIMARY KEY,
                 first_seen INTEGER NOT NULL,
                 last_seen INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_pending_created ON pending(created);",
        )?;
        Ok(Store { conn })
    }

    /// True if this fingerprint was seen within `cooldown_secs`.
    pub fn seen_recent(&self, fp_key: &str, cooldown_secs: i64) -> bool {
        let cutoff = chrono::Utc::now().timestamp() - cooldown_secs;
        // query_row returns Ok(()) iff a row came back.
        self.conn
            .query_row(
                "SELECT 1 FROM seen WHERE fp_key = ?1 AND last_seen >= ?2",
                rusqlite::params![fp_key, cutoff],
                |_| Ok(()),
            )
            .is_ok()
    }

    /// True if a track with this artist+title was identified within
    /// `cooldown_secs` — the AudD result-dedup check (don't re-add the same
    /// song while it is the one playing).
    pub fn identified_recent(&self, artist: &str, title: &str, cooldown_secs: i64) -> bool {
        let cutoff = chrono::Utc::now().timestamp() - cooldown_secs;
        self.conn
            .query_row(
                "SELECT 1 FROM identified WHERE artist = ?1 AND title = ?2 AND ts >= ?3",
                rusqlite::params![artist, title, cutoff],
                |_| Ok(()),
            )
            .is_ok()
    }

    /// Queue a fingerprint for lookup. Records the dedup sighting.
    /// Returns false if already pending (same fp_key) — caller skips.
    pub fn queue_lookup(&self, fp_key: &str, fingerprint: &str, duration: u32) -> bool {
        let now = chrono::Utc::now().timestamp();
        // .ok() discards errors incl. QueryReturnedNoRows -> None.
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM pending WHERE fp_key = ?1",
                rusqlite::params![fp_key],
                |r| r.get(0),
            )
            .ok();
        if existing.is_some() {
            return false;
        }
        self.conn
            .execute(
                "INSERT INTO seen(fp_key, first_seen, last_seen) VALUES (?1, ?2, ?2)
                 ON CONFLICT(fp_key) DO UPDATE SET last_seen = ?2",
                rusqlite::params![fp_key, now],
            )
            .ok();
        self.conn
            .execute(
                "INSERT INTO pending(fp_key, fingerprint, duration, attempts, created)
                 VALUES (?1, ?2, ?3, 0, ?4)",
                rusqlite::params![fp_key, fingerprint, duration, now],
            )
            .is_ok()
    }

    /// Claim the oldest pending lookup (increments attempts).
    pub fn next_pending(&self) -> Option<PendingLookup> {
        // .ok() discards errors incl. QueryReturnedNoRows -> None.
        let row: Option<(i64, String, String, i64, i64)> = self
            .conn
            .query_row(
                "SELECT id, fp_key, fingerprint, duration, attempts
                 FROM pending ORDER BY created LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .ok();
        let (id, fp_key, fingerprint, duration, attempts) = row?;
        self.conn
            .execute(
                "UPDATE pending SET attempts = attempts + 1 WHERE id = ?1",
                rusqlite::params![id],
            )
            .ok();
        Some(PendingLookup {
            id,
            fp_key,
            fingerprint,
            duration: duration as u32,
            attempts: attempts + 1,
        })
    }

    /// Resolve a pending lookup. `resolved=true` deletes it; otherwise it
    /// stays queued (for retry) unless it has exhausted its attempts.
    pub fn finish_pending(&self, id: i64, resolved: bool) {
        if resolved {
            let _ = self.conn.execute("DELETE FROM pending WHERE id = ?1", rusqlite::params![id]);
        } else {
            let _ = self.conn.execute(
                "DELETE FROM pending WHERE id = ?1 AND attempts >= 4",
                rusqlite::params![id],
            );
        }
    }

    pub fn insert_identified(&self, t: &NewIdentified) -> rusqlite::Result<IdentifiedTrack> {
        let ts = chrono::Utc::now().timestamp();
        self.conn.execute(
            "INSERT INTO identified(ts, title, artist, album, score, acoustid, mbid, fp_key, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                ts,
                t.title,
                t.artist,
                t.album,
                t.score,
                t.acoustid,
                t.mbid,
                t.fp_key,
                t.source
            ],
        )?;
        Ok(IdentifiedTrack {
            id: self.conn.last_insert_rowid(),
            ts,
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            score: t.score,
            source: t.source.clone(),
        })
    }

    pub fn list_identified(&self, limit: i64) -> Vec<IdentifiedTrack> {
        self.conn
            .prepare(
                "SELECT id, ts, title, artist, album, score, source
                 FROM identified ORDER BY ts DESC LIMIT ?1",
            )
            .and_then(|mut stmt| {
                stmt.query_map(rusqlite::params![limit], |r| {
                    Ok(IdentifiedTrack {
                        id: r.get(0)?,
                        ts: r.get(1)?,
                        title: r.get(2)?,
                        artist: r.get(3)?,
                        album: r.get(4)?,
                        score: r.get(5)?,
                        source: r.get(6)?,
                    })
                })
                .map(|rows| rows.filter_map(Result::ok).collect())
            })
            .unwrap_or_default()
    }

    /// Delete every identified track (the "Clear" action). Only the
    /// `identified` table is touched — the dedup ledger is left alone, so
    /// a cleared song can be re-identified and re-added afterwards.
    pub fn clear_identified(&self) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM identified", [])?;
        Ok(())
    }
}
