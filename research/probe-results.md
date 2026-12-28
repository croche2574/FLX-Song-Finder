# Probe results — Chromaprint fingerprinting

Run: 2026-12-28, dev sandbox (Debian trixie, x86_64).
Artifacts: probe source `/root/cp-probe/` (throwaway; the verified FFI code
lives in `songfinder/src/engine/fingerprint.rs`). Environment: libchromaprint
1.5.1 (`libchromaprint-dev`), fpcalc 1.5.1 (`libchromaprint-tools`), rustc
1.101.0.

## Why a probe at all

The fingerprint pipeline is the app's riskiest dependency, and two facts had
to be settled empirically before writing app code against them:

1. `chromaprint_feed`'s `size` parameter semantics (samples vs bytes);
2. sample-rate sensitivity (the capture format must produce fingerprints
   compatible with what AcoustID's database was built from — fpcalc output).

Also: the obvious crate choice, `chromaprint-sys-next`, **cannot build** —
its latest release (1.6.0, 2025-10-06) has a broken `build.rs`
(`E0384: cannot assign twice to immutable variable fftlib`, kissfft branch),
and no newer version exists. The app therefore uses hand-rolled FFI against
the system libchromaprint (the C API surface needed is ~7 functions; the
probe is the proof it works).

## Method

- Synthesized a deterministic 30 s "song" (4-chord progression, envelopes,
  harmonics, noise floor) at 44.1 kHz mono S16; wrote it as a canonical WAV.
- Ran `fpcalc` on it (reference fingerprint).
- Fed the same samples to libchromaprint via hand-rolled FFI, in 8192-sample
  chunks, under both `size` interpretations; compared fingerprints.
- Repeat at 48 kHz (linear resample of the same audio) to measure rate
  sensitivity, including whether fpcalc/ffmpeg normalizes internally.

## Results (verbatim output, abridged)

```
libchromaprint version: 1.5.1
fpcalc test44.wav  DURATION=30 FINGERPRINT=AQAA3YmSiEliTQCOAwCA4wAAAAAAAAAAAAAAHMh_...
probe size=SAMPLES fp=AQAA3YmSiEliTQCOAwCA4wAAAAAAAAAAAAAAHMh_...
probe size=BYTES   fp=AQAB24mSiEmSUJGC4_gBAMZh4ABwAMABHMABAwYO...
MATCH samples-vs-fpcalc: true
MATCH bytes-vs-fpcalc:   false
fpcalc test48.wav  fp=AQAA3YmSiEliTQCOAwCA4wAAAAAAAAAAAAAAHMh_...
probe 48k-declared fp=AQAA3YmSiEliTQCOAwCA4wAAAAAAAAAAAAAAHMh_...
MATCH 48k-declared-vs-fpcalc48: true
fpcalc48 == fpcalc44.1 (did ffmpeg resample?): true
duration check: samples=1323000 rate=44100 -> 30.00s
```

## Conclusions (all applied to the app code)

1. **`chromaprint_feed(ctx, data, size)` — `size` is the number of SAMPLES**,
   not bytes (matches chromaprint.h:231 "size of the data buffer (in
   samples)"). Sample-count feeding reproduces fpcalc's fingerprint
   byte-for-byte; byte-count feeding produces a different (wrong) one.
   → `fingerprint.rs` feeds `chunk.len() as c_int`.
2. **Declared sample rate must match the data's actual rate**, and the
   fingerprint is content-consistent across rates: feeding 48 kHz-resampled
   audio declared at 48000 equals fpcalc on the same audio, and fpcalc's own
   48k/44.1k fingerprints were identical (ffmpeg normalizes internally).
   → The capture pipeline still pins **44.1 kHz mono S16** via PipeWire
   (matches the reference fpcalc pipeline exactly; PipeWire's adapter
   resamples from the graph rate), but a rate mismatch in the *declaration*
   (not the content) would corrupt fingerprints — keep rate plumbing honest.
3. **Chunked/incremental feeding is equivalent** to whole-buffer feeding
   (the probe fed 8192-sample chunks; fpcalc streams too).
4. **Hand-rolled FFI against system libchromaprint works** (build + exact
   fingerprint match). App dependency decision: system libchromaprint
   (Debian `libchromaprint1` on the phone; build dep `libchromaprint-dev`),
   NOT chromaprint-sys-next (broken release). Packaging must add
   `libchromaprint1` to Depends. Static-linking chromaprint (no runtime dep)
   is a future packaging option.

## Still open (on-device)

- Fingerprint quality of real mic captures vs the synthetic probe (room noise,
  phone mic frequency response) — affects the `min-score` default; tune on a
  real FLX phone with real music.
- Whether FuriOS's libchromaprint (if present) is the same 1.5.x algorithm
  version — verify with the same probe pattern on-device before release.
