//! Chromaprint fingerprinting (AcoustID's algorithm).
//!
//! Hand-rolled FFI against libchromaprint (system library). Why not the
//! `chromaprint-sys-next` crate: its latest release (1.6.0, 2025-10) has a
//! broken build.rs (E0384 in the kissfft branch — the crate cannot build),
//! and the C API surface needed here is tiny. Runtime dependency:
//! libchromaprint (Debian: libchromaprint1 — in the FuriOS archive; the
//! packaging must list it in Depends). A statically linked chromaprint
//! (no runtime dep) is a future packaging option once an upstream fix or a
//! vendored build exists.
//!
//! Probe-verified facts (research/probe-results.md, 2026-12-28, against
//! libchromaprint 1.5.1 + fpcalc 1.5.1):
//!   - `chromaprint_feed`'s `size` parameter is the number of SAMPLES
//!     (chromaprint.h:231; probe: sample-count feed reproduces fpcalc's
//!     fingerprint byte-for-byte, byte-count does not);
//!   - the declared sample rate must match the data's actual rate; the
//!     fingerprint is content-consistent across rates (a 48 kHz-declared
//!     feed of resampled audio equals fpcalc on the same audio);
//!   - incremental (chunked) feeding is equivalent to whole-buffer feeding.
//!
//! Input contract: mono S16 at the declared rate (the capture pipeline pins
//! 44.1 kHz via PipeWire — research/acoustid-api.md).
//!
//! The PCM is consumed here and discarded by the caller immediately — audio
//! never reaches disk (retention policy: research/detection-strategies.md).

use std::ffi::{c_char, c_void, CStr};
use std::os::raw::c_int;

#[link(name = "chromaprint")]
extern "C" {
    fn chromaprint_new(algorithm: c_int) -> *mut c_void;
    fn chromaprint_free(ctx: *mut c_void);
    fn chromaprint_start(
        ctx: *mut c_void,
        sample_rate: c_int,
        num_channels: c_int,
    ) -> c_int;
    fn chromaprint_feed(ctx: *mut c_void, data: *const i16, size: c_int) -> c_int;
    fn chromaprint_finish(ctx: *mut c_void) -> c_int;
    fn chromaprint_get_fingerprint(
        ctx: *mut c_void,
        fingerprint: *mut *mut c_char,
    ) -> c_int;
    fn chromaprint_dealloc(ptr: *mut c_void);
}

/// CHROMAPRINT_ALGORITHM_DEFAULT = CHROMAPRINT_ALGORITHM_TEST2 = 1
/// (chromaprint.h enum: TEST1=0, TEST2=1, ...).
const ALG_DEFAULT: c_int = 1;

/// Fingerprint `samples` (mono S16 at `sample_rate`). Returns
/// (base64 fingerprint, duration in seconds) or None on failure.
pub fn fingerprint(samples: &[i16], sample_rate: u32) -> Option<(String, u32)> {
    if samples.is_empty() {
        return None;
    }
    unsafe {
        let ctx = chromaprint_new(ALG_DEFAULT);
        if ctx.is_null() || chromaprint_start(ctx, sample_rate as c_int, 1) != 1 {
            if !ctx.is_null() {
                chromaprint_free(ctx);
            }
            return None;
        }

        // Feed in chunks; `size` is the SAMPLE COUNT (probe-verified).
        let mut ok = true;
        for chunk in samples.chunks(8192) {
            if chromaprint_feed(ctx, chunk.as_ptr(), chunk.len() as c_int) != 1 {
                ok = false;
                break;
            }
        }
        if !ok || chromaprint_finish(ctx) != 1 {
            chromaprint_free(ctx);
            return None;
        }

        let mut fp: *mut c_char = std::ptr::null_mut();
        let got = chromaprint_get_fingerprint(ctx, &mut fp) == 1;
        let result = if got {
            let s = CStr::from_ptr(fp).to_string_lossy().into_owned();
            chromaprint_dealloc(fp as *mut c_void);
            Some(s)
        } else {
            None
        };
        chromaprint_free(ctx);

        result.map(|fp| {
            let duration = (samples.len() as f64 / sample_rate as f64).round() as u32;
            (fp, duration.max(1))
        })
    }
}
