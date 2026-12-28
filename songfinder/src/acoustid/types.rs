//! AcoustID response/request types.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct LookupResponse {
    pub status: String,
    #[serde(default)]
    pub code: Option<u32>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub results: Vec<LookupResult>,
}

#[derive(Debug, Deserialize)]
pub struct LookupResult {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub recordings: Vec<Recording>,
}

#[derive(Debug, Deserialize)]
pub struct Recording {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artists: Vec<Artist>,
    #[serde(default, rename = "releasegroups")]
    pub release_groups: Vec<ReleaseGroup>,
}

#[derive(Debug, Deserialize)]
pub struct Artist {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseGroup {
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MatchedTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub score: f64,
    pub acoustid: Option<String>,
    pub mbid: Option<String>,
}

#[derive(Debug)]
pub enum LookupOutcome {
    Matched(MatchedTrack),
    /// Service answered, nothing above min-score.
    NoMatch,
    /// HTTP 429 / error 14 — wait, and wait longer on repeats.
    RateLimited,
    /// Error 21 — user key required (from 2027-01-01).
    UserKeyRequired,
    Error(String),
}
