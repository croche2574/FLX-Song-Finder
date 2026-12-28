# Detection strategies — music presence, song changes, power, retention

The operator's requirements that drive this file:

- detect music / song changes **without constantly recording and
  checking clips**;
- detection should be **fast** and **not drain the battery**;
- **no audio clips stored on device longer than necessary**.

Research date: 2026-12-28 (sources cited inline). Device context:
`device-target.md` (FLX1: no accessible DSP path → gate runs on
application cores). AcoustID constraint context: `acoustid-api.md`
(matches only from track start).

## The core principle: gate vs identifier (two stages)

Never identify continuously. Split the job:

1. **Gate (always-on, cheap)** — answers "is there music right now?"
   from tiny per-frame features. Runs continuously while the toggle
   is on.
2. **Identifier (event-driven, expensive)** — fingerprint + AcoustID
   lookup, runs ONLY when the gate triggers and the capture window is
   assembled.

This is exactly the architecture of Google's "Now Playing"
(https://arxiv.org/html/1711.10958, accessed 2026-12-28): a small
music detector (8k-parameter conv net on log-Mel features, < 10 KB,
one prediction per 640 ms, smoothed over a few seconds) runs on the
phone's DSP and wakes the application processor only when it is
confident music is present; the woken processor fingerprints a few
seconds of audio. Measured cost on Pixel 2: DSP standby overhead
< 0.4 mA, ~100 wakeups/day, **< 1 % battery/day total**.

We have no DSP path on the FLX line (kernel 4.19/Halium —
`device-target.md`), so our gate runs on the A55 cores. That is still
cheap IF the gate is feature-cheap (stage 1 below) and the expensive
stage only runs on confirmed events.

## Option matrix for "is there music?"

| # | Option | Cost while idle | Music-vs-speech accuracy | Effort | Verdict |
|---|--------|------------------|--------------------------|--------|---------|
| 1 | RMS energy + zero-crossing rate (ZCR) per ~20 ms frame | negligible (~µs/frame) | low — detects "audio present", fires on speech/TV | trivial | **Ship as stage 1** (with hysteresis; over-triggering is tolerable because downstream lookups simply fail on non-music — at the cost of one wasted API call, rate-limited) |
| 2 | + spectral features from a small FFT (256–512 pts every ~100–200 ms): spectral centroid, flux, rolloff, entropy | low (< 0.1 % of one A55 core at these rates) | moderate — music shows sustained spectral structure / low entropy / characteristic flux; speech fluctuates fast (SoundSense, Mobisys'09: https://www.cs.cornell.edu/~tanzeem/pubs/mobisys09_soundsense.pdf, accessed 2026-12-28; speech/music discrimination via spectral flux: DSP.Ear, https://ar5iv.labs.arxiv.org/html/1409.3206) | small | **Ship as stage 2** — the recommended default gate |
| 3 | Small quantized NN on log-Mel frames (Now-Playing-style, ~8–50k params, run only when stage 2 says "audio present") | near-zero when idle (not run); sub-ms inference per window when run | high (the reference system hit 75.5 % recall at ~1 false positive / 20 min of non-silent audio) | medium (training data + pipeline) | **Phase 2, behind a proposal** — add after field data shows stage 2 over/under-triggers |
| 4 | PipeWire sink monitor (capture the PLAYBACK stream instead of the mic) | same as mic capture | perfect fidelity when the phone is the sound source (no room noise); blind to external speakers | small (same capture code, `stream.capture.sink = true`) | **Optional mode, proposal-level** — big accuracy/power win when applicable; operator's requirement names the mic, so this is an add-on, not the default |
| 5 | MPRIS / player D-Bus events (TrackListChanged, playback status, position) | ~zero (event-driven) | exact metadata for phone playback; blind to external sources | small | **Phase 2 enhancement** — free "song changed" signal + instant metadata when a player is active; complements the mic path |
| 6 | Voice-activity detection (e.g. silero-style) as a negative filter | low | helps reject speech-only scenes | small | Not primary; VAD solves the opposite problem (speech). Consider only if stage 2 shows speech false-triggers dominate |

## Song-change detection without extra recording

The gate is already computing per-frame features; song change is a
byproduct, not a new recording campaign:

1. **Chroma-window divergence (primary, mic path).** From the gate's
   existing FFT, compute a 12-bin chroma-like pitch-class vector per
   ~1–2 s window (nearly free). Cosine distance between consecutive
   windows: small during one track (sections change smoothly), large
   and SUSTAINED (≥ ~8–10 s above threshold) across a track change.
   On sustained divergence: invalidate the current identification,
   clear the dedup state, re-arm onset capture for the next track
   start. No extra audio is recorded — the same stream feeds both.
2. **Fingerprint-hash dedup (post-hoc change detection + API saving).**
   Key every computed fingerprint by its (short) base64 string. Same
   hash seen within a cooldown (default 6 h) → skip the lookup
   entirely (battery + rate-limit saving, and it prevents re-adding
   the same song repeatedly). A new hash after a long continuous
   music period corroborates "new track".
3. **Player events (free when applicable).** MPRIS position resets /
   TrackListChanged are exact song-change signals for phone playback
   — zero audio processing (option 5 above).
4. **What does NOT work**: listening for the AcoustID result to notice
   a change (results arrive late and only when online); polling
   metadata sources (no such API for ambient audio).

## Track-start capture (the AcoustID interaction)

Because AcoustID matches only from a track's start
(`acoustid-api.md`), the gate's silence detector doubles as the
track-boundary detector:

- **Onset capture**: sustained near-silence (≥ ~1.5–2 s) followed by
  music → treat the resume point as a candidate track start. Keep a
  bounded RAM ring of the last ~45 s of audio (see retention below);
  when an onset is confirmed inside the ring, fingerprint from the
  onset point (or from ring start if the onset is at ring start).
  If the onset is missed (ring too short / toggle enabled mid-track),
  wait for the next boundary instead of burning a doomed lookup.
- **Continuous-music case** (gapless album, stream, or app enabled
  mid-song): mark the song "unidentified (joined mid-track)" and
  keep the gate running; optionally still attempt ONE lookup after a
  long continuous stretch (cheap probe of whether the service's
  alignment ever forgives offsets — see open question in
  `research/README.md`), but never in a loop.
- **Playback-start case** (optional mode 4/5): phone playback starts
  at 0:00 → capture from playback start → from-start fingerprint is
  guaranteed; MPRIS even supplies the metadata without any lookup.

## Power budget and expectations

- Gate + capture on one A55 core: the reference system's DSP overhead
  was < 0.4 mA (Now Playing, above); a CPU gate is more than a DSP
  but the same order IF stage 1/2 features are used (µs-scale math
  per 20 ms frame). **Measure on-device** (screen off, music playing
  through speakers; target < 2 %/hour; tune frame rate, FFT rate, and
  thresholds to hit it). → open on-device question.
- Fingerprinting 30–45 s of 44.1 kHz mono audio: chromaprint is
  fast (the library fingerprints whole albums in seconds on desktop
  hardware); expect ~0.1–0.5 s of CPU per identification on the A78
  cores — negligible at event-driven frequency. Measure on-device.
- Network: only when connectivity is Full, ≤ 3 req/s (service limit),
  dedup-skipped where possible. Radio is the real battery cost of
  lookups; batching is not possible (each track needs its own lookup)
  but the dedup cooldown and onset-gating keep the count near the
  number of actual track changes.
- Mitigations if drain is too high on-device: lower gate frame rate
  when the screen is off + nothing is playing; pause capture entirely
  when the mic kill switch is off (detect digital silence); optional
  "quiet hours" schedule (proposal-level).

## Clip retention policy (operator requirement)

- **RAM only, bounded, overwritten**: a ring buffer of the last ~45 s
  (44.1 kHz × mono × S16 ≈ 4 MB). It is continuously overwritten; the
  oldest audio is gone within 45 s of being captured.
- **PCM is discarded immediately after fingerprinting** — the
  fingerprint (a few KB of base64) replaces the audio in the pipeline;
  no audio ever reaches persistent storage.
- **What IS persisted** (all tiny, none of it is audio):
  - identified-track rows (title, artist, album, score, ids,
    timestamp, source) in SQLite;
  - a pending-lookup queue: compressed fingerprints (KB-scale, not
    playable audio) + duration + attempt count, drained when online,
    dropped after N failed attempts;
  - fingerprint hashes (the base64 strings) for dedup/cooldown.
- Worst-case exposure while listening: up to one ring-window of audio
  resident in RAM, never on disk. This satisfies "no audio clips
  stored on device longer than necessary" in the strictest reading:
  storage duration of audio = zero; RAM duration ≤ ring length.

## Recommended build order

1. **Now (scaffold in this repo)**: stage 1+2 gate (RMS/ZCR +
   spectral heuristics with hysteresis), RAM ring, onset capture,
   chroma-divergence change detection, fingerprint dedup, AcoustID
   client with user-key support + backoff, SQLite store, now-playing
   notification, quick-settings toggle via GSettings.
2. **Phase 2 (proposal)**: log-Mel NN gate (option 3) if field data
   shows false triggers; PipeWire playback mode + MPRIS metadata
   (options 4/5); quiet-hours scheduling.
3. **Only if the operator wants true mid-song identification**: an
   offset-tolerant recognition integration — a separate service
   decision, NOT an AcoustID feature (`acoustid-api.md`).
