# Proposal: Adaptive offline fingerprint system — fuzzy matching, self-built prints, song-change detection
Date: 2026-12-30
Status: **PROPOSED** — all open questions resolved 2026-12-30 (Q1 = Option A; MB genre tags deferred as a future fallback, §6); pending go-ahead to implement; nothing applied
Applies to: songfinder/src/ (engine, app, settings), fingerprint-prototype/ (matcher, DB tooling), data/ (GSettings schema), packaging/ — design & scope proposal; this file changes no code

## 1. Problem

Song Finder identifies songs by sending mic captures to AudD (cloud). That works but is structurally weak for real-world "now playing" use:

1. **Cloud dependence.** Every identification is a paid network round-trip (AudD free tier: 300 requests, then $5/1,000/mo; the 10/day `test` token is already exhausted in normal use), fails offline, adds latency, and exposes listening to a third party.
2. **Exact-match brittleness.** The local chromaprint prototype matches by *exact* 32-bit sub-fingerprint equality — the strictest possible setting. Chromaprint is explicitly "designed to identify near-identical audio … not a general purpose … solution." In the field (background noise, quiet mic, encoding differences, mid-song clips) exact equality drops matches. The failure mode is misses — the one thing a now-playing cache must not have.
3. **Coverage gaps.** Only 144/158 test-playlist tracks have AcoustID fingerprints, and most cover just the first ~120 s. A clip from minute 3 finds nothing locally.
4. **Noisy song-change detection.** The chroma-similarity change detector misfires ~every 10 s on continuous music, causing redundant re-queries and late detection of gapless transitions.

Net: the app can't act as an efficient, private, offline-capable now-playing cache; it leans on a paid cloud and degrades outside clean, start-of-track conditions.

## 2. Evidence (measured 2026-12-30, not estimated)

- **Coverage:** 144/158 playlist tracks have usable fingerprints; 14 missing (3 with no MusicBrainz recording, 11 whose matched recording has no AcoustID print). — `fingerprint-prototype/fingerprints.json` + `verify.py`, 2026-12-30.
- **Coverage depth:** 7/144 references cover >90% of their track; median coverage ratio 0.55 (most stop ~120 s). — `verify.py`, 2026-12-30.
- **Matcher speed/precision:** exact-match scan of 144 refs = 0.19 s; a synthetic tone scored 0/75 against all 144 (zero false positives). Precision is excellent; the gap is recall under noise. — `verify.py`, 2026-12-30.
- **Self-built-print loop works:** audio → fpcalc → DB → identified at confidence 1.000. — `demo_own_fp.py`, 2026-12-30.
- **Chromaprint design intent:** "designed to identify near-identical audio … trades precision and robustness for search performance." — acoustid/chromaprint README, accessed 2026-12-30.
- **Independent eval:** chromaprint "requires queries to be taken from the beginning of the recording"; Landmark (Shazam-style) + Echoprint beat it on short/noisy queries; at 0 dB noise all struggle. — Porter, "Evaluating musical fingerprinting systems" (UPF, 2012), retrieved 2026-12-30.
- **Licensing:** AcoustID fingerprints+metadata CC BY-SA 3.0; MusicBrainz–AcoustID mapping CC0 1.0; MB core data CC0; MB genres/tags CC BY-NC-SA 3.0 (non-commercial); Chromaprint library LGPL 2.1+. — acoustid.org/license, musicbrainz.org/doc/About/Data_License, accessed 2026-12-30.
- **Sortable-DB landscape:** no granular phone-friendly chromaprint DB exists; closest is `strongthium/music-id` (self-hosted, 95M fingerprints indexed, ~431 GB data / ~6.5 GB index) — a heavy full mirror, not selective. — github.com/strongthium/music-id, accessed 2026-12-30.
- **On-device change misfires:** chroma-similarity change detector fires ~every 10 s on continuous music (sim ≈ 0.04–0.08 vs threshold 0.5). — on-device logs / `songfinder/src/engine/gate.rs`, 2026-12-29/30.
- **Power context:** two-stage gate-vs-identifier; Google "Now Playing" <1%/day battery with a DSP gate; FLX1 has no DSP path (gate runs on A55 cores). — `research/detection-strategies.md`, 2026-12-28.

## 3. Research findings

### 3.1 Building a sortable/queryable chromaprint DB is allowed

| Data | License | Commercial? |
|---|---|---|
| AcoustID fingerprints + metadata | CC BY-SA 3.0 | Yes (attribution + share-alike) |
| MusicBrainz–AcoustID mapping | CC0 1.0 | Yes |
| MusicBrainz core metadata (title/artist/album/length) | CC0 | Yes |
| MusicBrainz genres / tags / ratings | CC BY-NC-SA 3.0 | **No** |
| Chromaprint library | LGPL 2.1+ | Yes (embed; use FFmpeg/KissFFT for FFT) |

A derived, indexed, queryable chromaprint DB from the dump is **permitted** (fingerprints CC BY-SA; mapping + core metadata CC0). **Caveat:** MB genres/tags are non-commercial — the "adaptive offline by genre" idea is encumbered if the app is commercial; mitigate with audio-derived taste clusters or a separately-licensed genre source.

### 3.2 No usable sortable DB exists yet

The AcoustID dump is raw daily incrementals (not queryable without an index). `strongthium/music-id` is the closest (self-hosted, 95M fingerprints, text + fingerprint search) but is a ~431 GB full mirror — far too heavy and not granular for a phone. **Conclusion:** a granular, phone-sized chromaprint DB must be built (feasible + legal per 3.1) → workstream P4.

### 3.3 Chromaprint exactness is the core blocker; promising directions

Chromaprint targets near-identical audio; exact equality is its strictest setting and breaks under field conditions. Escalating-effort directions:

1. **Offset-tolerant chromaprint** — AcoustID's server already does non-exact matching (`acoustid_compare2`, PARTS splitting, index terms, `max_offset`, `min_score`); adapting it locally is the cheapest path to a scored match.
2. **Input normalization** — loudness normalization, DC removal, spectral whitening to cut mic-vs-reference mismatch.
3. **Constellation/landmark (Shazam-style)** — peak-coincidence with time/frequency tolerance; "even a small percentage of coinciding peaks … is often sufficient … in the presence of distortions" (Erlangen). More noise-robust; needs its own index.
4. **Source separation for background music** — 2025 study: separation "substantially improves peak-based AFP … when music is in the background." Heavy; research-only.
5. **Neural embeddings (CLAP/MuQ)** — powerful but 80M+ params; too heavy for this phone as a primary matcher. Research-only.

## 4. Target architecture

A user-controlled, adaptive offline now-playing engine: prefer a local fuzzy chromaprint match, fall back to AudD, and learn new songs into a user-curable local cache.

1. **User configuration** — storage budget; automation toggles (auto-pull offline data, auto-create prints, AudD fallback on/off); mode (Adaptive vs AudD-only).
2. **Gate (always-on, cheap)** — per `research/detection-strategies.md`: low-cost music-presence gate while listening; expensive identifier only on confirmed events. FLX1 has no DSP path → runs on A55 cores; keep it feature-cheap.
3. **Capture + fingerprint** — on a song-start event (P3), assemble a clip and fingerprint it.
4. **Local fuzzy match (P1)** — score the clip against the on-device DB; confidence ≥ threshold → identified locally (no cloud).
5. **AudD fallback (P5)** — if no local match and AudD enabled + network:
   - hit → record song; if within budget + permission, pull/store the print for future local matches;
   - miss → begin building a print from the captured audio (P2); flag for user review.
6. **Next-song trigger** — P3 change detection + expected-length metadata decide when a new song starts; re-run the pipeline.
7. **User review / curation UI** — confirm, edit, or improve flagged prints; "play for mic" or "point at file" to create/update.
8. **Storage manager** — enforce budget; evict/preserve per policy; respect provenance (dump vs self-built).

Data flow: mic → gate → clip → fingerprint → local DB fuzzy match → (miss) AudD → (hit) store print / (miss) create print → user review. Audio is never persisted beyond the capture window (existing policy).

## 5. Proposal

Realizing §4, six workstreams (sizes are rough LOC; research-heavy items are ranges):

**P1 — Build a fuzzy, noise-tolerant local matcher (~600–1200 LOC, research-heavy)**
Replace exact 32-bit equality with a scored, tolerance-based comparison; add mic-characteristic normalization; emit a 0–1 confidence. Prototype in `fingerprint-prototype/matcher.py`, then port to Rust in `songfinder/src/engine/`. Steps: (a) noise-degradation baseline (exact-match recall vs SNR); (b) offset-tolerant alignment + sub-fingerprint tolerance (AcoustID-style); (c) input normalization; (d) go/no-go on landmark matching if tolerance is insufficient. *Success:* identifies songs under realistic room noise where exact-match scores 0; confidence tracks match quality.

**P2 — Create and refine fingerprints from mic/audio input (~300–600 LOC)**
Pipeline to fingerprint mic-captured or user-supplied audio into the local DB; extend coverage past ~120 s by fingerprinting longer audio; refine via multi-capture averaging + quality gating. Where: `fingerprint-prototype/` → `songfinder/src/engine/`. Steps: (a) long-clip capture; (b) quality gate (reject noise-dominated prints); (c) provenance flag (dump vs self-built); (d) user-review hook. *Success:* a self-built full-length print identifies a minute-3 clip a dump print misses.

**P3 — Improve song-change detection (~200–400 LOC + tuning)**
Reliable new-song-start detection: matcher-confidence-over-time (sustained high = same song; drop/switch = change) + spectral onset/chroma features + expected-length metadata. Where: `songfinder/src/engine/gate.rs`. Steps: (a) instrument matcher confidence as a change signal; (b) tune chroma/onset thresholds (current ~10 s misfires); (c) fuse with metadata; (d) evaluate on real playlists incl. gapless transitions. *Success:* ≤5% false changes, ≤10% missed changes on a labeled real playlist.

**P4 — Build a granular offline chromaprint DB (~400–800 LOC)**
Indexed, queryable DB (dump + self-built prints) supporting selective pulls (artist / era / coverage / taste-cluster) within a user storage budget. Where: new `db` tooling + on-device storage format; licensing per §3.1 (avoid MB NC tags for commercial genre filtering). Steps: (a) schema (fingerprint, metadata, provenance, coverage, taste-cluster); (b) build index from the dump (reuse extraction pipeline); (c) query/subset API; (d) on-device budget + eviction. *Success:* a query like "artist X, 2015–2020, full coverage" returns a compact subset that fits budget.

**P5 — Integrate the adaptive-offline architecture with user controls + UX (~800–1500 LOC + UI)**
Wire the full pipeline (capture → gate → local fuzzy match → AudD fallback → print creation → user review) with granular controls and a print-creation/update UI. Where: `songfinder/src/app.rs`, `songfinder/src/engine/`, `data/` schema, `packaging/`. Steps: implement §4; settings for storage budget + routine toggles; UI flow to create/update a print (play-for-mic or point-at-file). *Success:* end-to-end — unknown song plays → AudD fallback → print created + flagged → user confirms → later play matches locally with network disabled.

**P6 — Keep an AudD-only mode, with the improved timing (~100–200 LOC)**
A simple "just use AudD" mode that still uses P3's change detector / timing (re-query at song boundaries, not a fixed timer). Where: `songfinder/src/` mode toggle + engine. *Success:* AudD-only mode re-queries correctly on real playlists via P3.

## Verification plan

1. **P1:** noise-degradation report (exact-match recall vs SNR); then fuzzy matcher identifies ≥N/M clips under realistic room noise where exact-match scores 0; confidence correlates with subjective quality.
2. **P2:** fingerprint a full-length song from clean file + mic capture; self-built full-length print identifies a minute-3 clip the 120 s dump print misses; refinement raises confidence.
3. **P3:** run change detector over a real playlist with gapless transitions; measure false/missed-change vs labeled ground truth; target ≤5% / ≤10%.
4. **P4:** build indexed DB; run granular query ("artist X, 2015–2020"); confirm compact subset fits budget + licensing metadata attached.
5. **P5:** end-to-end — unknown song → AudD fallback → print created + flagged → user confirms → subsequent play matches locally with network disabled.
6. **P6:** AudD-only mode re-queries at song boundaries (via P3), not on a fixed interval.
7. **Regression:** clean-audio identification (144-track DB, zero false positives) preserved; always-on gate battery draw within `detection-strategies.md` budget.

## Risks and edge cases

- **Mic audio may never match clean references well enough.** The fuzzy matcher must bridge a real quality gap (quiet noisy mic vs studio master). If P1's tolerance + normalization can't close it, local matching stays best-effort and AudD remains primary — set expectations.
- **Chromaprint's design ceiling.** Built for near-identical audio; heavy noise / speed / pitch changes may exceed what tolerance fixes. The landmark/constellation fallback (P1d) is a larger effort with its own index — decide via P1's go/no-go.
- **Genre-tag licensing (NC).** MB genres/tags are non-commercial. If Song Finder becomes commercial, genre-based offline selection must use audio-derived clusters or a licensed source, not MB tags. Clarify posture early (Q1).
- **Coverage is dump-limited.** Most prints stop ~120 s; 14/158 tracks have none. Self-built prints (P2) fix this only for songs the user plays/provides; no bulk fix for commercial audio.
- **Battery on a DSP-less phone.** Gate + matching run on A55 cores; an always-on gate plus per-event fingerprinting must stay feature-cheap or drain battery (see `detection-strategies.md`).
- **Storage pressure.** Prints are compact (~few KB), so thousands fit in tens of MB, but a budget + eviction policy is required; unbounded growth is unacceptable.
- **Continued AudD dependence for unknown songs.** First-time identification of anything not local still needs AudD (cost, rate limits, network); the cache reduces but doesn't eliminate this.
- **Change-detector timing.** If P3 fires late/early, identification is missed/duplicated; gapless albums and silent gaps must be tested explicitly.
- **Privacy of stored prints.** Local fingerprints + match history are personal data; the storage manager + provenance flags should keep what's stored inspectable and deletable.

## Scope and effort

- **New:** fuzzy scored matcher (P1); self-built-print pipeline (P2); improved change detector (P3); granular offline DB + index tooling (P4); adaptive-offline integration, settings, review UI (P5); AudD-only mode toggle (P6).
- **Modified:** `songfinder/src/engine/gate.rs` + `mod.rs` (change detection, local-match wiring); `songfinder/src/app.rs` (UI, settings, review flow); `data/org.songfinder.SongFinder.gschema.xml` (storage budget + routine toggles); `fingerprint-prototype/matcher.py` (prototype → port).
- **Regenerated:** `fingerprints.json` (extended with self-built prints + provenance); offline DB index (built from dump).
- **Assessed-unchanged:** `packaging/` (deb layout mostly stands); `notify.rs`, `netwatch.rs`, Phosh QS plugin (reuse as-is).
- **Total effort:** large, multi-phase. Rough: P1 ~600–1200, P2 ~300–600, P3 ~200–400 + tuning, P4 ~400–800, P5 ~800–1500 + UI, P6 ~100–200. Phased so each workstream lands a usable increment.
- **Suggested sequencing:** P1 → P3 → P2 → P4 → P5 → P6, one logged pass (P1 + P3 foundational; P2/P4 add capability; P5 integrates; P6 is a small variant that may ride with P3).

### Open questions (with recommendations)

- **Q1 — Commercial or personal posture?** Determines whether MB genre/tag data (NC) can drive genre-based offline selection. *Recommendation:* decide early; if commercial, use audio-derived taste clusters instead of MB tags.
- **Q2 — Default on-device storage budget?** *Recommendation:* ~50–100 MB (several thousand prints), user-adjustable, provenance-aware eviction.
- **Q3 — Pursue landmark/constellation matching if chromaprint tolerance is insufficient?** *Recommendation:* defer to P1's go/no-go; take it on only if the noise study shows chromaprint can't reach usable recall.
- **Q4 — Auto-create prints, or always require user review?** *Recommendation:* default "flag for review" (matches the operator's sketch), with an optional auto-accept setting.
- **Q5 — Offline DB source: build granular (P4) vs ship a music-id-style mirror?** *Recommendation:* build granular; a 431 GB mirror is infeasible on a phone.

## 6. Operator decisions (2026-12-30)

The operator reviewed the proposal and answered the open questions. Context: **personal use, code hosted publicly on GitHub (an "open source app").**

- **Q1 — Posture: personal use, public GitHub → Option A confirmed (2026-12-30).** No MB genre/tag data. Genre/mood/season "taste clusters" derived from the audio + match history + CC0 metadata. **Option B (MB tags) retained as a future fallback** if Option A's clusters prove too broad or coarse.
- **Q2 — Storage budget: 100 MB default**, user-adjustable, provenance-aware eviction.
- **Q3 — Pursue landmark matching, and be creative on chromaprint.** P1 scope widened: try several chromaprint variants (tolerance / normalization prototypes) *and* a landmark/constellation prototype, then compare. Different prototypes per approach are fine.
- **Q4 — "Flag for review" default.** The print-creation workflow is part of the review UI (P5): flagged prints can be confirmed/edited/improved; the user can also create/update a print by playing a song for the mic or pointing the app at a file.
- **Q5 — Assess a hosted granular mirror with an API for block selection.** → Assessment in §7. Example: the app hears Christmas music in December and prompts (unless auto-select is on) whether to download "Christmas data."

### Q1 licensing note — resolved 2026-12-30: Option A

"Open source" and MusicBrainz genre/tag data are in tension: MB tags are **CC BY-NC-SA**, and a non-commercial clause is **incompatible with the OSI Open Source Definition** (OSD §6 — a license must not restrict any field of endeavor). So an app that bakes MB genre tags into its data cannot honestly ship as "open source" even with public code — it would be "source-available, non-commercial."

- **Option A (recommended) — stay genuinely open source:** do not use MB genre/tag data. Derive genre/mood/season "taste clusters" from the audio + match history instead (license-clean). Keep the fingerprint core on AcoustID's CC BY-SA data + MB's CC0 core metadata (both open-compatible). Ship the app code under an OSI license.
- **Option B — use MB tags for convenience:** legally fine for personal/non-commercial use, but the project becomes "source-available, non-commercial" rather than "open source," and public hosting would not permit others' commercial use.

*Recommendation:* Option A, to keep the "open source" label honest. **Operator: confirm A or B.**

**Decision (2026-12-30): Option A.** The app will not use MB genre/tag data. Genre/mood/season "taste clusters" will be derived from the audio + match history + CC0 metadata, keeping the project genuinely open source. **Option B (MB tags) is retained as a future fallback:** if Option A's audio-derived clusters prove too broad or coarse to be useful, genre labels (from MB tags or another source) can be layered on for block categorization — accepting that the project would then become "source-available, non-commercial" rather than open source.

### Option A block dimensions (all license-clean)

MusicBrainz splits data into **core** (CC0, public domain) and **supplementary** (CC BY-NC-SA — exactly annotations, genres, ratings, tags). Option A uses only core data + curated/derived sources, so every dimension below is license-clean for an open-source app:

*Explicit core metadata (reliable, from the MB `mbdump`, CC0):*
- **Language** — recording/release language. The key win: it is core CC0, *unlike* genres/tags (which are NC supplementary). Enables "English / Japanese / Korean / Spanish" blocks.
- **Artist** — group by performer.
- **Era / year / decade** — from release date.
- **Country / area** — artist's or release's origin ("Japanese artists", "UK indie"); complements language.
- **Label** — record label (meaningful to fans: "Blue Note", "Motown").
- **Release type** — album / single / EP / live (release-group type).
- **Album** — group by release.

*Curated / derived (not MB tags):*
- **Seasonal** — a small curated list + the app's own recognition (it already knows a track is a holiday song).
- **Mood / similarity clusters** — audio-derived ("songs that sound like this"); the one genuinely fuzzy dimension, and the most likely to feel "too broad".
- **Match history** — "your favorites", "songs you identify often".

Genres/tags stay excluded (NC). If Option A's audio-derived clusters prove too coarse, Option B (layering MB genre labels for block naming) remains the documented fallback.

## 7. Granular mirror assessment (Q5)

**Goal:** a hosted, granular fingerprint DB from which the app (or user) selects data "blocks" — by genre/season/artist/era/coverage — e.g. a "holiday" pack in December.

**Feasibility: yes.** The AcoustID dump is public (CC BY-SA) and downloadable. Precedent: `strongthium/music-id` self-hosts a *full* indexed mirror (~431 GB) — powerful but heavy and not selective; no existing "selective fingerprint pack" service was found, so this would be novel. A granular approach is lighter and a better fit for a phone.

**Two hosting models:**

- **(A) Static block packs — recommended starting point.** Pre-compute curated blocks (`holiday-2026.pack`, `artist-gorillaz.pack`, `90s-alternative.pack`) as compact files; host them as static assets (GitHub Releases / CDN / simple file server) beside a JSON manifest (name, size, contents, license, version). The app downloads packs over HTTPS. No live server, no query engine, minimal ops, best privacy (no tracking). Blocks are versioned and refreshed on a schedule.
- **(B) Live queryable service — later/optional.** A hosted API (selective music-id) answering block queries on demand. More flexible (arbitrary subsets) but heavier ops (server, index, uptime) and privacy considerations. Only worth it if static packs prove insufficient.

**Block definition / chunking:**
- Blocks are defined by **license-clean metadata**: MB core (artist/title/album/length, CC0) + audio-derived mood/genre clusters. Avoid MB NC tags (per §6).
- **Season/mood** ("Christmas") is not native to MB. Simplest path: a small curated seasonal list (artist/track/keyword) compiled into a pack + context detection from the app's own recent matches (it already knows a song is "All I Want for Christmas Is You"). Audio-derived mood clusters (labeled once) are a fallback.
- Block size target: ~5–25 MB each (prints are ~2.5 KB each; a 1000-track pack ≈ 2.5 MB of prints + metadata/index).

**Client selection logic:**
- The app detects context (season from date; genre/mood from recent matches) and offers the relevant block: "Download holiday music data? (~X MB)" — unless the user enabled auto-select.
- Auto-select (optional): automatically pull blocks matching demonstrated taste/context, within the storage budget.
- The storage manager (P5) enforces the 100 MB budget with provenance-aware eviction (dump vs self-built vs block pack).

**Hosting / cost:**
- Static packs (A): near-zero cost — GitHub Releases/CDN, no server. Refresh = a scheduled job re-derives packs from the dump.
- Live service (B): VPS + storage + bandwidth; the index is the main cost.
- Who hosts: the operator or a community sponsor. For a public open-source project, packs can live in a public repo/Release (fits "public on GitHub").

**Licensing:** serve CC BY-SA fingerprint data (open-compatible; attribution + share-alike on derivatives). Keep block metadata license-clean (no NC MB tags). Attribute AcoustID/MusicBrainz in the manifest.

**Privacy:** the static-pack model tracks nothing (just file downloads). A live service would see queries — minimize/avoid logging.

**Open items for Q5 (need operator input):**
- **M1 — Hosting model:** start with static packs (A) or go straight to a live service (B)? *Recommendation:* start with A; revisit B only if needed.
- **M2 — Where to host:** GitHub Releases (free, versioned, fits "public on GitHub") vs a dedicated server? *Recommendation:* GitHub Releases for packs + manifest; no server needed for A.
- **M3 — Block curation:** how are blocks (especially seasonal/mood) assembled and kept fresh? *Recommendation:* a semi-automated curation script (MB core metadata + audio-derived clusters + a small curated seasonal list), rebuilt on a schedule.
- **M4 — Block granularity/size:** default pack size + how many blocks? *Recommendation:* ~5–25 MB packs; a handful of broadly useful blocks (era, popular artists, seasonal) rather than an explosion of tiny ones.

**Verdict:** feasible and a good fit, *if* it starts with static, license-clean block packs (A) hosted on GitHub Releases (M2), curated semi-automatically (M3). That delivers the "Christmas in December" experience with no server, no NC-licensed data, and full open-source compatibility.

### Mirror decisions (M1–M4, 2026-12-30)

Operator accepted the recommendations:
- **M1 — Static block packs (A)** first; revisit a live queryable service (B) only if packs prove insufficient.
- **M2 — Host on GitHub Releases** (packs + JSON manifest); no server to run.
- **M3 — Semi-automated curation** (MB core CC0 metadata + audio-derived clusters + a small curated seasonal list), rebuilt on a schedule.
- **M4 — ~5–25 MB packs**, a handful of broadly useful blocks (era, popular artists, seasonal) rather than many tiny ones.