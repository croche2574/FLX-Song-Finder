//! Microphone capture on FuriOS/Droidian via a `parec` subprocess.
//!
//! Why a subprocess rather than in-process audio — two in-process backends
//! were tried and both fail on this platform (verified on the FLX1,
//! 2026-12-28):
//!
//!   1. Raw PipeWire (AUTOCONNECT, no explicit target): Droidian/Halium
//!      runs a minimal PipeWire with no wireplumber/session manager, so no
//!      default node is ever set. The capture stream connects but is never
//!      linked — zero buffers, mic source stuck SUSPENDED.
//!   2. PulseAudio simple API (pa_simple_new): the FuriOS libpulse
//!      17.0+furios0 fork returns "Invalid argument" (its positive-coded
//!      err 3) for every sample-spec variation, and its libpulse-simple is
//!      trimmed (no pa_simple_disconnect / pa_simple_error exports).
//!
//! What works: the PulseAudio *async* path — `parec`/`pactl` record real
//! audio (the mic is the pulse source `audio-manager-input`, and
//! pipewire-pulse routes pulse clients to the default source). So we drive
//! `parec --raw --rate=44100 --format=s16le --channels=1` and read its
//! stdout as the PCM stream. parec ships with pulseaudio-utils (present on
//! FuriOS); the packaging Depends should list it.
//!
//! Threading: one dedicated thread owns the child process and blocks on
//! stdout reads; mono S16LE bytes are converted to Vec<i16> and pushed into
//! an mpsc channel drained by the analysis thread. Stop = set an AtomicBool
//! quit flag (checked between reads — parec streams continuously, silence
//! included) and kill the child.
//!
//! Format: mono S16LE at 44.1 kHz — Chromaprint's reference input format
//! (research/acoustid-api.md); pulse does the resampling (source is 48 kHz)
//! and the stereo->mono downmix.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::Arc;

pub const CAPTURE_RATE: u32 = 44_100;

/// Handle to a running capture. stop() signals the read loop, terminates the
/// parec child (so a stalled stdout read unblocks), and joins the worker.
pub struct CaptureHandle {
    quit: Arc<AtomicBool>,
    /// PID of the parec child (0 until spawned). stop() sends it SIGTERM so a
    /// blocked stdout.read() returns and the worker thread can exit — without
    /// this, join() could hang forever if parec stalls without reaching EOF.
    child_pid: Arc<AtomicU32>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(mut self) {
        self.quit.store(true, Ordering::Relaxed);
        // Terminate parec so a stalled stdout.read() unblocks (the read
        // returns EOF/error once the child dies), letting the worker reach its
        // exit so join() can't hang. SIGTERM is graceful; no-op if it already
        // exited.
        let pid = self.child_pid.load(Ordering::Relaxed);
        if pid != 0 {
            // SAFETY: `pid` is the child we spawned in run_loop; signalling it
            // with SIGTERM is safe and is exactly what we want here.
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGTERM);
            }
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Start microphone capture via a parec subprocess. Returns Err if parec
/// cannot be spawned or produces no audio (surfaced to the UI instead of
/// failing silently).
pub fn start_mic(chunk_tx: mpsc::Sender<Vec<i16>>) -> Result<CaptureHandle, String> {
    let quit = Arc::new(AtomicBool::new(false));
    let quit_thread = quit.clone();
    let child_pid = Arc::new(AtomicU32::new(0));
    let child_pid_thread = child_pid.clone();
    let (init_tx, init_rx) = mpsc::sync_channel::<Result<(), String>>(1);

    let handle = std::thread::spawn(move || {
        run_loop(chunk_tx, quit_thread, child_pid_thread, init_tx);
    });

    match init_rx.recv() {
        Ok(Ok(())) => Ok(CaptureHandle {
            quit,
            child_pid,
            handle: Some(handle),
        }),
        Ok(Err(e)) => {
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
    child_pid: Arc<AtomicU32>,
    init_tx: mpsc::SyncSender<Result<(), String>>,
) {
    // Mono S16LE at CAPTURE_RATE; pulse handles resampling (48 kHz source)
    // and the stereo->mono downmix. stderr is inherited so any parec error
    // lands in the app log.
    let rate = CAPTURE_RATE.to_string();
    let mut child = match Command::new("parec")
        .args(["--raw", "--rate", &rate, "--format=s16le", "--channels=1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            log::error!("pulse capture: failed to spawn parec: {e}");
            let _ = init_tx.send(Err(format!("failed to spawn parec: {e}")));
            return;
        }
    };
    // Record the child PID so stop() can terminate it (unblocking a stalled
    // stdout read) — see CaptureHandle::stop.
    child_pid.store(child.id(), Ordering::Relaxed);

    let mut stdout = match child.stdout.take() {
        Some(s) => s,
        None => {
            let _ = init_tx.send(Err("parec stdout unavailable".into()));
            let _ = child.kill();
            return;
        }
    };

    // The first successful read is the init signal: it proves parec is
    // actually streaming (not merely spawned). A zero/failed first read means
    // capture is not viable, so surface it instead of hanging.
    let mut buf = vec![0u8; 2048];
    let first = match stdout.read(&mut buf) {
        Ok(0) => {
            log::error!("pulse capture: parec produced no audio (EOF)");
            let _ = init_tx.send(Err("parec produced no audio (EOF)".into()));
            let _ = child.kill();
            return;
        }
        Ok(k) => k,
        Err(e) => {
            log::error!("pulse capture: parec first read failed: {e}");
            let _ = init_tx.send(Err(format!("parec first read failed: {e}")));
            let _ = child.kill();
            return;
        }
    };
    let _ = init_tx.send(Ok(()));
    log::info!(
        "pulse capture (parec subprocess): streaming mono S16LE {} Hz, first chunk {} bytes",
        CAPTURE_RATE,
        first
    );

    // Process the first chunk, then keep reading until quit or EOF.
    // `carry` holds a trailing odd byte (the first byte of a 16-bit sample
    // split across two reads) so the next read completes it; dropping it would
    // desync sample alignment for the rest of the stream.
    let mut carry: Option<u8> = None;
    let mut buffers = 0u64;
    loop {
        if quit.load(Ordering::Relaxed) {
            break;
        }
        let n = if buffers == 0 {
            first
        } else {
            match stdout.read(&mut buf) {
                Ok(0) => {
                    log::info!("pulse capture: parec EOF after {buffers} buffers");
                    break;
                }
                Ok(k) => k,
                Err(e) => {
                    log::error!("pulse capture: parec read failed: {e}");
                    break;
                }
            }
        };

        // mono S16LE -> Vec<i16>, completing any carried-over byte first.
        // (n >= 1 here: the first chunk is >= 1 and Ok(0) breaks above.)
        let mut out: Vec<i16> = Vec::with_capacity((n + 1) / 2);
        let mut i = 0usize;
        if let Some(b) = carry.take() {
            out.push(i16::from_le_bytes([b, buf[0]]));
            i = 1;
        }
        while i + 1 < n {
            out.push(i16::from_le_bytes([buf[i], buf[i + 1]]));
            i += 2;
        }
        if i < n {
            carry = Some(buf[i]);
        }
        if !out.is_empty() {
            // Unbounded channel: the gate consumes far faster than 44.1 kHz
            // mono produces, so this cannot grow in practice.
            let _ = chunk_tx.send(out);
        }

        buffers += 1;
        if buffers % 2000 == 0 {
            log::info!("pulse capture: buffer #{} ({} bytes)", buffers, n);
        }
    }

    let _ = child.kill();
    let _ = child.wait();
    log::info!("pulse capture: read loop exited after {buffers} buffers");
}