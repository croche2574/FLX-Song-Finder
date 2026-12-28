# AcoustID web service — facts and constraints

Primary source: https://acoustid.org/webservice (fetched 2026-12-28).
Supporting: matching-design posts by AcoustID's author (below),
chromaprint issue tracker, and the project's own probe (recorded at
the end of this file).

## Endpoints

- **Lookup by fingerprint**: `POST https://api.acoustid.org/v2/lookup`
  (GET also works; compressed POST bodies are preferred — GZip request
  bodies with `Content-Encoding: gzip` are supported).
- **Submit** (add new fingerprints to the DB):
  `POST https://api.acoustid.org/v2/submit` — needs a user key; not
  used by Song Finder's core flow (optional future feature).
- Response format: `format=json` (default when unspecified).

## Lookup parameters

| Name | Required | Notes |
|---|---|---|
| `client` | yes | application API key (developer key, registered at https://acoustid.org/new-application) |
| `user` | **from 2027-01-01** | end-user API key; without one, lookups are refused with error code 21 `user_key_required` from 1 January 2027 — **4 days after this research date**. Submissions always need it. |
| `duration` | yes | duration of the WHOLE audio file, in seconds (integer) |
| `fingerprint` | yes | Chromaprint fingerprint, base64 form (the `FINGERPRINT=` string from fpcalc / `chromaprint_get_fingerprint`) |
| `meta` | no | selectors: `recordings`, `recordingids`, `releases`, `releaseids`, `releasegroups`, `releasegroupids`, `tracks`, `compress`, `usermeta`, `sources`, `isrcs`. For song info we want `recordings` (title, artists, duration, release groups) — e.g. `meta=recordings releasegroups`. |
| `format` | no | `json` |

Keys may be sent as HTTP headers instead of params — **preferred in new
code** (keys in URLs end up in server/proxy logs):

| Parameter | Header |
|---|---|
| `client` | `Acoustid-App-Key` |
| `user` | `Acoustid-User-Key` |

## Keys and user onboarding (design-critical)

- **App key**: belongs to the application; register at
  https://acoustid.org/new-application and ship it with the app. The
  example key on the docs page stops working after a few days — never
  ship it.
- **User key** (required for lookups from 2027-01-01, error 21):
  belongs to the END USER, never hardcode it. Two acquisition flows
  documented by AcoustID:
  1. **Copy-paste**: every signed-in user has a key on
     https://acoustid.org/api-key — paste into app settings. Works
     with any application.
  2. **App-linked key**: app calls
     `POST /v2/user/request_link?client=...&device=...`, gets back a
     user key + a `link` object (`code`, `url`, `expires`); user opens
     `https://acoustid.org/link?code=...` (or types the code) on any
     device and approves; the key then works. Poll
     `/v2/user/link_status` (states: pending/approved/declined/
     expired/revoked/unknown). A linked key works only with the
     requesting app, the user can disconnect it, and it expires after
     a year without use.
- **Song Finder must ship user-key support from day one** (settings
  entry for a pasted key + optionally the link flow), because the
  2027-01-01 cutoff makes keyless lookups impossible within days of
  this writing.

## Usage rules and rate limits

- **Non-commercial use only** (commercial use requires acoustid.biz).
- **Rate limit: ~3 requests/second per user of the application**; the
  service also sheds load across all users at busy times, so requests
  can be slowed even when within 3/s.
- A refused request returns **HTTP 429 with error code 14
  `too_many_requests`**; the documented response is to WAIT and to
  wait LONGER on repeated refusals (exponential backoff; never
  retry immediately).
- Significant-traffic deployments should notify info@acoustid.org in
  advance. (Song Finder is per-user, low volume; still worth an email
  before any public release.)

## Response schema (lookup, JSON)

```
{ "status": "ok",            // or "error" with .code/.error/.message
  "results": [ {
      "id": "<AcoustID track UUID>",
      "score": 0.0..1.0,     // match confidence
      "recordings": [ {      // present when meta=recordings
          "id": "<MusicBrainz recording UUID>",
          "title": "...",
          "artists": [ { "id": "...", "name": "..." } ],
          "duration": 639,   // seconds
          "releasegroups": [ { "id": "...", "title": "...", "type": "Album" } ]
      } ]
  } ] }
```

Song Finder stores: title, first artist name, release-group title (if
present), score, AcoustID track id, MB recording id, detection
timestamp, and the detection source (see `detection-strategies.md`).
Match threshold: configurable, default suggested ~0.75–0.9 for mic
captures (mic audio scores lower than clean file rips; tune on-device
— open question).

## THE critical constraint: matches are from the START of a track

AcoustID's server is designed for **file identification**, not
ambient recognition:

- The author's design posts state the search index covers only a
  ~15-second window of each stored track fingerprint, taken from a
  fixed region near the beginning (0:10–0:25 per the 2011 post;
  0:25–0:40 per the 2010 post), and that lookups "can assume that
  the query is extracted from the beginning of the audio":
  - https://lalinsky.com/2010-08-31/acoustid.html
  - https://lalinsky.com/2011-12-15/inside-the-acoustid-server.html
  - (both accessed 2026-12-28)
- Clients conventionally fingerprint at most the first ~120 s of a
  file (fpcalc default).
- Direct evidence from 2025: chromaprint issue #146 (open, no
  working snippet support) — a user tested 5–60 s snippets and a 120 s
  snippet starting 30 s into a track; **no match was returned for any
  snippet; only whole-track-from-the-start fingerprints matched**:
  https://github.com/acoustid/chromaprint/issues/146 (accessed
  2026-12-28).

**Consequences for Song Finder** (drive the whole detection design,
see `detection-strategies.md`):

1. A clip captured MID-TRACK will almost never match, no matter how
   good the fingerprint is. Attempting such lookups burns rate-limit
   budget for near-zero yield.
2. Reliable identification therefore requires capturing audio
   **from a track's start**. Two practical sources of track starts:
   - **Onset capture**: detect a music gap (≥ ~1.5–2 s of silence or
     near-silence between tracks) and fingerprint from the resume
     point. Works for tracks played with gaps (most radio/playlists;
     fails for gapless albums and continuous streams — documented
     limitation).
   - **Player-start capture**: when the phone itself plays the music,
     playback begins at 0:00; capturing from the playback start (or
     reading MPRIS metadata directly) gives a from-start fingerprint
     for free. (Optional enhancement — the operator's requirement
     names the mic as the source; this is the power/accuracy win when
     applicable. Proposal-level decision.)
3. When the app is enabled while music is ALREADY mid-track playing,
   the honest behavior is: mark the current song "unidentified
   (joined mid-track)" and wait for the next track boundary rather
   than spamming doomed lookups.
4. Offset-tolerant recognition (true Shazam-style mid-song
   identification) is NOT something the hosted AcoustID service does.
   If the operator wants it, it is a separate integration/proposal
   decision (different service or self-hosted matching), not an
   AcoustID parameter.

## Chromaprint input format (fingerprint side)

- Chromaprint fingerprints 16-bit PCM; the reference toolchain
  (`fpcalc`) standardizes on **44.1 kHz** input (its own docs show
  `arecord --format=S16 --rate=44100 --channels=1 | fpcalc -` —
  https://oxygene.sk/2016/12/chromaprint-1-4-released/, accessed
  2026-12-28). Issue #92 asks whether other rates hurt
  (https://github.com/acoustid/chromaprint/issues/92, open; the
  algorithm's default input rate is 44100).
- **Design decision**: pin the capture format to **44.1 kHz, mono,
  S16LE** and let PipeWire resample/downmix (its adapter does this
  natively), so fingerprints are computed at the reference format.
- **Probe (run 2026-12-28, sandbox — full results in `probe-results.md`)**:
  hand-rolled FFI against system libchromaprint 1.5.1 reproduces fpcalc's
  fingerprint byte-for-byte when `chromaprint_feed`'s `size` is the sample
  COUNT (chromaprint.h:231); the declared rate must match the data's actual
  rate; fingerprints are content-consistent across rates; chunked feeding is
  equivalent. The `chromaprint-sys-next` crate was rejected: its latest
  release (1.6.0) has a broken build.rs and cannot build.

## Rust client choices (recorded decisions)

- Fingerprinting: hand-rolled FFI against system libchromaprint
  (`songfinder/src/engine/fingerprint.rs`; probe-verified —
  `probe-results.md`). Preferred over shelling out to fpcalc (no ffmpeg
  dependency, no process spawn per clip) and over the `chromaprint-sys-next`
  crate (https://crates.io/crates/chromaprint-sys-next, accessed
  2026-12-28): its latest release 1.6.0 has a broken build.rs (E0384,
  kissfft branch) and cannot build. Runtime dep: libchromaprint1 (Debian);
  packaging must list it. Static-linking chromaprint (vendored build, no
  runtime dep) is a future packaging option.
- HTTP: blocking client (`ureq`) on a dedicated network thread — the
  app has no async runtime; lookups are queued and rate-limited
  (≥ ~350 ms apart, exponential backoff on 429).
- Connectivity gating via `gio::NetworkMonitor` (already in the GTK
  dependency tree): only drain the lookup queue when connectivity is
  Full; requeue on transport errors.
