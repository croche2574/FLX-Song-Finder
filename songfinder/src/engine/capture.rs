//! Microphone capture via the PulseAudio simple API (libpulse-simple).
//!
//! Why pulse and not raw PipeWire: on Droidian/Halium (FuriOS) the mic is
//! the pulse source `audio-manager-input` (the HAL audio bridge), and
//! pipewire-pulse routes PULSE clients to the default source
//! automatically. Raw PipeWire streams using AUTOCONNECT rely on a
//! "default node" that Droidian's minimal PipeWire (no wireplumber /
//! session manager) never sets, so they connect but never link. Verified
//! on the FLX1 (2026-12-28): a raw-PipeWire AUTOCONNECT stream connected
//! cleanly yet produced zero buffers while the mic source stayed SUSPENDED
//! — meanwhile `parec` (pulse) recorded real audio fine, and so does
//! telephony (furios-phosh-phone rides the same audio-manager path).
//!
//! Threading: pa_simple is a blocking C API, so the whole capture lives on
//! ONE dedicated thread: pa_simple_new, then a blocking pa_simple_read loop
//! that downmixes stereo -> mono S16 and pushes Vec<i16> into an mpsc
//! channel drained by the analysis thread. Stop = set an AtomicBool quit
//! flag; the read loop checks it after every buffer (~23 ms) and tears
//! down (pa_simple_read blocks until a full buffer arrives — pulse keeps a
//! record stream fed continuously, silence included).
//!
//! Format: S16LE at 44.1 kHz (Chromaprint's reference input format —
//! research/acoustid-api.md); pipewire-pulse resamples from the graph rate
//! (48 kHz) and channels are downmixed here.
//!
//! Linking: libpulse-simple is linked BY SONAME (`-l:libpulse-simple.so.0`,
//! emitted from build.rs) because FuriOS ships the libpulse0 runtime
//! without the libpulse-dev `.so` symlink. Runtime dependency: libpulse0.

use std::ffi::CString;
use std::os::raw::{c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;

pub const CAPTURE_RATE: u32 = 44_100;

// --- libpulse-simple FFI (hand-rolled; see module docs) -----------------

/// pa_sample_format_t (pulseaudio/sample.h) — the enumerator value IS the
/// constant: U8=0, ALAW=1, ULAW=2, S16NE=3, S16LE=4, S32NE=5, ...
const PA_SAMPLE_S16LE: i32 = 4;
/// pa_stream_direction_t (pulseaudio/def.h): PLAYBACK=0, RECORD=1, ...
const PA_STREAM_RECORD: i32 = 1;

/// pa_sample_spec — must match the C layout: { enum format (c_int);
/// uint32 rate; uint8 channels; } with tail padding to 4-byte alignment.
#[repr(C)]
struct PaSampleSpec {
    format: i32,
    rate: u32,
    channels: u8,
}

/// Opaque pa_simple* handle (never dereferenced in Rust).
type PaSimple = *mut c_void;

extern "C" {
    fn pa_simple_new(
        server: *const c_char,
        name: *const c_char,
        dir: i32,
        stream_name: *const c_char,
        dev: *const c_char,
        ss: *const PaSampleSpec,
        map: *const c_void, // channel map; NULL -> pulse default for ss.channels
        attr: *const c_void, // buffer attrs; NULL -> defaults
        error: *mut i32,
    ) -> PaSimple;

    /// Blocks until `length` bytes are read (or error). Returns 0 on
    /// success, negative on failure. `length` is size_t.
    fn pa_simple_read(s: PaSimple, data: *mut c_void, length: usize, error: *mut i32) -> i32;

    /// Cleanup: frees the simple handle. NOTE: this FuriOS libpulse build
    /// (17.0+furios0) exports pa_simple_free rather than upstream's
    /// pa_simple_disconnect, and does not export pa_simple_error — hence
    /// the numeric error codes surfaced from the read path.
    fn pa_simple_free(s: PaSimple);
}

/// Handle to a running capture. stop() signals the read loop and joins it.
pub struct CaptureHandle {
    quit: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(mut self) {
        self.quit.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Start microphone capture. Returns Err if the pulse server is
/// unavailable or the stream cannot be set up (surfaced to the UI instead
/// of failing silently).
pub fn start_mic(chunk_tx: mpsc::Sender<Vec<i16>>) -> Result<CaptureHandle, String> {
    let quit = Arc::new(AtomicBool::new(false));
    let quit_thread = quit.clone();
    let (init_tx, init_rx) = mpsc::sync_channel::<Result<(), String>>(1);

    let handle = std::thread::spawn(move || {
        run_loop(chunk_tx, quit_thread, init_tx);
    });

    match init_rx.recv() {
        Ok(Ok(())) => Ok(CaptureHandle {
            quit,
            handle: Some(handle),
        }),
        Ok(Err(e)) => {
            // run_loop already sent the error and exited.
            let _ = handle.join();
            Err(e)
        }
        Err(e) => {
            let _ = handle.join();
            Err(format!("capture worker died during init: {e}"))
        }
    }
}

fn run_loop(
    chunk_tx: mpsc::Sender<Vec<i16>>,
    quit: Arc<AtomicBool>,
    init_tx: mpsc::SyncSender<Result<(), String>>,
) {
    let ss = PaSampleSpec {
        format: PA_SAMPLE_S16LE,
        rate: CAPTURE_RATE,
        channels: 2,
    };
    let name = match CString::new("Song Finder") {
        Ok(n) => n,
        Err(_) => {
            let _ = init_tx.send(Err("capture name not valid UTF-8-ish".into()));
            return;
        }
    };
    let stream_name = match CString::new("song-finder-capture") {
        Ok(n) => n,
        Err(_) => {
            let _ = init_tx.send(Err("capture stream name invalid".into()));
            return;
        }
    };

    let mut error = 0i32;
    let s = unsafe {
        pa_simple_new(
            std::ptr::null(), // default server
            name.as_ptr(),
            PA_STREAM_RECORD,
            stream_name.as_ptr(),
            std::ptr::null(), // default source (audio-manager-input on FuriOS)
            &ss,
            std::ptr::null(), // default channel map for 2 ch
            std::ptr::null(), // default buffer attrs
            &mut error,
        )
    };

    if s.is_null() {
        log::error!("pulse capture: pa_simple_new failed (pulse error {error})");
        let _ = init_tx.send(Err(format!("pa_simple_new failed (pulse error {error})")));
        return;
    }

    log::info!(
        "pulse capture: connected (S16LE {} Hz, {} ch; pipewire-pulse routes to the default source)",
        CAPTURE_RATE,
        ss.channels
    );
    let _ = init_tx.send(Ok(()));

    // Blocking read loop. pulse keeps a record stream fed continuously
    // (silence = zeros), so pa_simple_read returns roughly every buffer
    // period (~23 ms at 1024 stereo frames) and the quit flag is seen
    // promptly.
    let frame_bytes = 2 * ss.channels as usize; // S16LE
    let chunk_frames = 1024;
    let mut read_buf = vec![0u8; chunk_frames * frame_bytes];
    let channels = ss.channels as usize;
    let mut buffers = 0u64;

    loop {
        if quit.load(Ordering::Relaxed) {
            break;
        }
        let n = unsafe {
            pa_simple_read(
                s,
                read_buf.as_mut_ptr() as *mut c_void,
                read_buf.len(),
                &mut error,
            )
        };
        if n < 0 {
            // This libpulse build does not export pa_simple_error, so
            // surface the numeric pulse error code.
            log::error!("pulse capture: pa_simple_read failed (pulse error {error})");
            break;
        }
        // pa_simple_read is all-or-nothing (blocks until the full buffer is
        // read, returns 0). Some builds report the byte count instead — use
        // whichever is meaningful.
        let valid = if n > 0 { n as usize } else { read_buf.len() };
        buffers += 1;
        if buffers == 1 || buffers % 2000 == 0 {
            log::info!("pulse capture: buffer #{} ({} bytes)", buffers, valid);
        }

        // Downmix interleaved S16LE frames to mono.
        let frames = valid / frame_bytes;
        let mut out: Vec<i16> = Vec::with_capacity(frames);
        for f in 0..frames {
            let mut acc: i32 = 0;
            for c in 0..channels {
                let off = (f * channels + c) * 2;
                if off + 1 < valid {
                    acc += i16::from_le_bytes([read_buf[off], read_buf[off + 1]]) as i32;
                }
            }
            out.push((acc / channels as i32) as i16);
        }
        if !out.is_empty() {
            // Unbounded channel: the gate consumes far faster than 44.1 kHz
            // produces, so this cannot grow in practice.
            let _ = chunk_tx.send(out);
        }
    }

    unsafe {
        pa_simple_free(s);
    }
    log::info!("pulse capture: read loop exited after {buffers} buffers");
}