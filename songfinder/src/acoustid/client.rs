//! AcoustID web service client.
//!
//! Facts and constraints this module implements (research/acoustid-api.md):
//!   - POST https://api.acoustid.org/v2/lookup with keys in HEADERS
//!     (Acoustid-App-Key / Acoustid-User-Key — preferred over URL params
//!     so keys stay out of server/proxy logs);
//!   - lookups REQUIRE a user key from 2027-01-01 (error code 21,
//!     `user_key_required`) — surfaced to the user, never worked around;
//!   - rate limit ~3 req/s per user; HTTP 429 + error code 14
//!     (`too_many_requests`) means WAIT, and wait longer on repeats
//!     (the worker applies exponential backoff);
//!   - `duration` = duration of the WHOLE audio in seconds;
//!   - `meta=recordings releasegroups` yields title / artist / album.

use super::types::LookupResponse;
pub use super::types::{LookupOutcome, MatchedTrack};

const LOOKUP_URL: &str = "https://api.acoustid.org/v2/lookup";

/// Perform one lookup. Blocking — call from the lookup worker thread only.
pub fn lookup(
    app_key: &str,
    user_key: &str,
    fingerprint: &str,
    duration_secs: u32,
    min_score: f64,
) -> LookupOutcome {
    if app_key.is_empty() {
        return LookupOutcome::Error(
            "No AcoustID application key configured (Settings -> AcoustID).".into(),
        );
    }

    let dur = duration_secs.to_string();
    let fp = fingerprint.to_string();
    let form = [
        ("duration", dur.as_str()),
        ("fingerprint", fp.as_str()),
        ("meta", "recordings releasegroups"),
        ("format", "json"),
    ];

    let base = ureq::post(LOOKUP_URL)
        .set("Acoustid-App-Key", app_key)
        .timeout(std::time::Duration::from_secs(20));

    let resp = if user_key.is_empty() {
        base.send_form(&form)
    } else {
        base.set("Acoustid-User-Key", user_key).send_form(&form)
    };

    let body = match resp {
        Ok(r) => match r.into_string() {
            Ok(b) => b,
            Err(e) => return LookupOutcome::Error(format!("response read error: {e}")),
        },
        Err(ureq::Error::Status(429, _)) => return LookupOutcome::RateLimited,
        Err(ureq::Error::Status(code, _)) => {
            return LookupOutcome::Error(format!("AcoustID HTTP {code}"))
        }
        Err(e) => return LookupOutcome::Error(format!("transport error: {e}")),
    };

    let parsed: LookupResponse = match serde_json::from_str(&body) {
        Ok(p) => p,
        Err(e) => return LookupOutcome::Error(format!("malformed response: {e}")),
    };

    if parsed.status == "error" {
        return match parsed.code {
            Some(21) => LookupOutcome::UserKeyRequired,
            Some(14) => LookupOutcome::RateLimited,
            _ => LookupOutcome::Error(
                parsed
                    .message
                    .or(parsed.error)
                    .unwrap_or_else(|| "unknown AcoustID error".into()),
            ),
        };
    }

    // status == "ok": take the best-scoring result that carries a recording.
    let best = parsed
        .results
        .iter()
        .filter_map(|r| {
            let rec = r.recordings.first()?;
            Some((r.score.unwrap_or(0.0), r, rec))
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    // Diagnostic: surface what AcoustID actually returned. The outcome enum
    // discards the score on NoMatch, but the best score is exactly what we
    // need to tune min_score against this device's quiet-mic fingerprints.
    match &best {
        Some((score, _, _)) => log::info!(
            "acoustid: {} result(s), best score {:.3} (min_score {:.2})",
            parsed.results.len(),
            score,
            min_score
        ),
        None => log::info!(
            "acoustid: {} result(s), none carried a recording (min_score {:.2})",
            parsed.results.len(),
            min_score
        ),
    }

    match best {
        Some((score, res, rec)) if score >= min_score => LookupOutcome::Matched(
            MatchedTrack {
                title: rec
                    .title
                    .clone()
                    .unwrap_or_else(|| "Unknown title".into()),
                artist: rec
                    .artists
                    .first()
                    .and_then(|a| a.name.clone())
                    .unwrap_or_else(|| "Unknown artist".into()),
                album: rec.release_groups.first().and_then(|g| g.title.clone()),
                score,
                acoustid: res.id.clone(),
                mbid: rec.id.clone(),
            },
        ),
        _ => LookupOutcome::NoMatch,
    }
}
