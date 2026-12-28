//! AudD music-recognition client — the mid-song-capable replacement for
//! AcoustID.
//!
//! Why AudD and not AcoustID (research/acoustid-api.md + on-device testing
//! 2026-12-28): AcoustID's chromaprint fingerprints are POSITION-DEPENDENT —
//! the MusicBrainz index is built from each track's START, so a snippet from
//! the middle of a song matches nothing. AudD uses Shazam-style
//! constellation fingerprinting, which is position-INDEPENDENT: a clip from
//! anywhere in a song identifies it (and reports the matched timecode).
//! Verified on the FLX1: a 14 s quiet-mic clip (rms 0.0025) taken from ~2
//! minutes into a track was identified correctly ("Foster the People —
//! Houdini", timecode 01:58).
//!
//! API (docs.audd.io): POST https://api.audd.io/ with multipart form
//! { api_token, file }. The standard endpoint analyses up to the first 12 s
//! of the clip and returns the top match (artist/title/album/timecode/…) or
//! `result: null`. The free `test` token works without an account (10
//! req/day); a real token from dashboard.audd.io gets 300 free requests.
//!
//! Privacy: the clip is sent over HTTPS and is NOT persisted — the audio
//! lives only in the RAM ring and this transient request body (the project's
//! retention invariant: nothing audio-derived reaches disk).

use serde::Deserialize;

const LOOKUP_URL: &str = "https://api.audd.io/";
/// Multipart boundary. Arbitrary, but must not appear in the payload; the
/// WAV body is binary so a long random-ish string is safe.
const BOUNDARY: &str = "----SongFinderAuddBoundary9f3c2a71de4b";

/// A track AudD identified.
#[derive(Debug, Clone)]
pub struct AuddTrack {
    pub artist: String,
    pub title: String,
    pub album: Option<String>,
    pub release_date: Option<String>,
    /// Where in the track the clip matched (e.g. "01:58").
    pub timecode: Option<String>,
    pub song_link: Option<String>,
}

#[derive(Deserialize)]
struct AuddResponse {
    status: String,
    #[serde(default)]
    result: Option<AuddResultFields>,
}

#[derive(Deserialize)]
struct AuddResultFields {
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    release_date: Option<String>,
    #[serde(default)]
    timecode: Option<String>,
    #[serde(default)]
    song_link: Option<String>,
}

/// Perform one recognition. Blocking — call from the lookup worker thread
/// only. `Ok(None)` = no match; `Err` = transport/API error (retryable).
pub fn recognize(token: &str, wav: &[u8]) -> Result<Option<AuddTrack>, String> {
    if token.is_empty() {
        return Err("No AudD API token configured (Settings -> AudD).".into());
    }
    let body = build_multipart(token, wav);
    let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
    let resp = ureq::post(LOOKUP_URL)
        .set("Content-Type", &content_type)
        .timeout(std::time::Duration::from_secs(20))
        .send_bytes(&body)
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("AudD HTTP {code}"),
            ureq::Error::Transport(t) => format!("transport error: {t}"),
        })?;

    let text = resp
        .into_string()
        .map_err(|e| format!("response read error: {e}"))?;
    let parsed: AuddResponse =
        serde_json::from_str(&text).map_err(|e| format!("malformed response: {e}"))?;

    if parsed.status != "success" {
        return Err(format!("AudD status '{}' (token/quota?).", parsed.status));
    }
    Ok(parsed.result.and_then(|r| {
        // A match always carries a title; treat a title-less result as no
        // match rather than storing an unusable row.
        let title = r.title?;
        Some(AuddTrack {
            artist: r.artist.unwrap_or_else(|| "Unknown artist".into()),
            title,
            album: r.album,
            release_date: r.release_date,
            timecode: r.timecode,
            song_link: r.song_link,
        })
    }))
}

/// Build the multipart/form-data body: api_token field + the WAV file field.
/// Hand-rolled because ureq 2.x's multipart API differs across versions; this
/// is stable and dependency-free.
fn build_multipart(token: &str, wav: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav.len() + 512);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"api_token\"\r\n\r\n{token}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"clip.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// Wrap mono S16LE PCM in a canonical 44-byte RIFF/WAVE header. AudD's
/// standard endpoint accepts WAV; this avoids any encoder dependency.
pub fn pcm_to_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + samples.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    // fmt chunk (PCM, mono, 16-bit).
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // format = PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // channels = mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    // data chunk.
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}