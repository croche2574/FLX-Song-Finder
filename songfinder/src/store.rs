//! SQLite persistence for identified tracks.
//!
//! Retention invariant (research/detection-strategies.md): NOTHING
//! audio-derived is stored — only track metadata (artist/title/album) and
//! the identification timestamp. Audio itself never touches disk.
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
    pub source: String,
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
        // `pending` / `seen` were the AcoustID-era fingerprint queue + dedup
        // ledger. The AudD flow never reads or writes them, so they are no
        // longer created — and any pre-existing copies are dropped below so
        // old databases come out clean. (`identified` keeps its acoustid /
        // mbid / fp_key columns for schema stability; AudD just leaves them
        // NULL/empty.)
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
             DROP TABLE IF EXISTS pending;
             DROP TABLE IF EXISTS seen;",
        )?;
        Ok(Store { conn })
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

    pub fn insert_identified(&self, t: &NewIdentified) -> rusqlite::Result<IdentifiedTrack> {
        let ts = chrono::Utc::now().timestamp();
        self.conn.execute(
            "INSERT INTO identified(ts, title, artist, album, score, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![ts, t.title, t.artist, t.album, t.score, t.source],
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
