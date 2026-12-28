# Research index — Song Finder

Findings behind the Song Finder design, one topic per file. Every
claim carries its source and an access date (all web sources here were
fetched 2026-12-28 unless noted). Facts that can only be settled on the
target phone are listed under "Open on-device questions" and must be
verified there before they are relied on.

| File | Topic |
|---|---|
| `device-target.md` | The FuriLabs FLX line (FLX1 et al.): hardware, FuriOS/Phosh stack, what it means for the app |
| `acoustid-api.md` | AcoustID web service: endpoints, keys, rate limits, response schema — and the critical from-track-start matching constraint |
| `detection-strategies.md` | How to detect music / song changes without constant recording: option matrix, power analysis, the recommended staged design, clip-retention policy |
| `phosh-integration.md` | Quick-settings toggle (Phosh plugin system), the GSettings contract, notifications, autostart, packaging on FuriOS |
| `probe-results.md` | Empirical Chromaprint probe (feed semantics, rate sensitivity, fpcalc equivalence) — run 2026-12-28 |
| `on-device-test-plan.md` | Phased first-run validation on a real FLX phone: toolchain (rustup — trixie's apt rustc is too old), build, keys, toggle contract, recognition pipeline, hardware behavior, QS plugin finalization |

## Method

- Web sources: fetched and read on 2026-12-28; URLs cited inline.
- Design decisions trace back to a named finding in one of the files
  above; if a decision looks unmotivated, the finding is missing.
- Empirical checks that CAN run in the dev sandbox (e.g. Chromaprint
  fingerprint-format verification against `fpcalc`) are run and
  recorded in the file they inform, with the date and the command.

## Open on-device questions (verify on a real FLX phone)

- Phosh version shipped by FuriOS, and whether `pkg-config
  phosh-plugins` exists there (decides out-of-tree vs in-tree/forked
  quick-settings plugin — see `phosh-integration.md`).
- Hardware microphone kill switch: exact behavior per FLX model
  (digital silence vs no device node) when the switch is off.
- Real battery drain of the gate + capture loop (target: < 2 %/hour;
  measure with the screen off, music playing through speakers).
- PipeWire mic capture latency and default node naming on FuriOS.
- Whether FuriOS's PipeWire build exposes sink monitors the same way
  desktop PipeWire does (needed for the optional playback-capture
  mode).
- AcoustID lookups from a mid-track clip on the live service (the
  from-start constraint in `acoustid-api.md` predicts failure; confirm
  before building anything on top of mid-track matching).
