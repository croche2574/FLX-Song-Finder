//! PipeWire microphone capture (Phosh's audio system).
//!
//! Threading/ownership model (verified reference: the Handy app's
//! pipewire_recorder.rs, pipewire crate 0.10 — the pw MainLoop/Context/
//! Core/Stream objects are !Send, so ALL of them live on ONE dedicated
//! thread; only channel endpoints cross threads):
//!
//!   - this thread builds MainLoop -> Context -> Core -> Stream and blocks
//!     in mainloop.run() until quit;
//!   - the RT process callback downmixes to mono S16 and pushes Vec<i16>
//!     into an mpsc channel drained by the analysis thread;
//!   - a pw::channel sender wakes the loop to quit on stop.
//!
//! Format: we negotiate S16LE at 44.1 kHz (Chromaprint's reference input
//! format — research/acoustid-api.md); PipeWire's adapter resamples from
//! the graph rate, and channels are downmixed here.

use pipewire as pw;
use pw::{properties::properties, spa};
use spa::param::audio::{AudioFormat, AudioInfoRaw};
use spa::param::format::{MediaSubtype, MediaType};
use spa::param::format_utils;
use spa::param::ParamType;
use spa::pod::{serialize::PodSerializer, Object, Pod, Value};
use spa::utils::{Direction, SpaTypes};
use std::sync::mpsc;

pub const CAPTURE_RATE: u32 = 44_100;

/// Handle to a running capture. Dropping/stopping it tears the pipeline
/// down cleanly (quit the pw loop, join the thread).
pub struct CaptureHandle {
    quit_tx: Option<pw::channel::Sender<()>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(mut self) {
        if let Some(quit) = self.quit_tx.take() {
            let _ = quit.send(());
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// State owned by the listener on the pw loop thread (never crosses a
/// thread boundary, so !Send is fine).
struct CaptureState {
    format: AudioInfoRaw,
    chunk_tx: mpsc::Sender<Vec<i16>>,
    /// Audio buffers received so far (diagnostic heartbeat).
    buffers: u64,
}

/// Start microphone capture. Returns Err if PipeWire is unavailable or the
/// stream cannot be set up (surfaced to the UI instead of failing silently).
pub fn start_mic(chunk_tx: mpsc::Sender<Vec<i16>>) -> Result<CaptureHandle, String> {
    let (quit_tx, quit_rx) = pw::channel::channel::<()>();
    let (init_tx, init_rx) = mpsc::sync_channel::<Result<(), String>>(1);

    let handle = std::thread::spawn(move || {
        run_loop(chunk_tx, quit_rx, init_tx);
    });

    match init_rx.recv() {
        Ok(Ok(())) => Ok(CaptureHandle {
            quit_tx: Some(quit_tx),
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
    quit_rx: pw::channel::Receiver<()>,
    init_tx: mpsc::SyncSender<Result<(), String>>,
) {
    let setup = (|| -> Result<(), pw::Error> {
        pw::init();

        let mainloop = pw::main_loop::MainLoopRc::new(None)?;
        let context = pw::context::ContextRc::new(&mainloop, None)?;
        let core = context.connect_rc(None)?;

        // Quit receiver attached to THIS loop (callback runs on the loop
        // thread, so it can safely stop the non-Send loop). The guard must
        // outlive the run.
        let _quit_guard = quit_rx.attach(mainloop.loop_(), {
            let mainloop = mainloop.clone();
            move |_| mainloop.quit()
        });

        // Advertise as an audio capture stream with a stable identity
        // (shows up in wpctl status with its own volume/routing).
        let props = properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Communication",
            *pw::keys::APP_NAME => "Song Finder",
            *pw::keys::NODE_NAME => "song-finder-capture",
        };

        let stream = pw::stream::StreamBox::new(&core, "Song Finder", props)?;

        let _listener = stream
            .add_local_listener_with_user_data(CaptureState {
                format: AudioInfoRaw::default(),
                chunk_tx,
                buffers: 0,
            })
            .param_changed(|_stream, state, id, param| {
                let Some(param) = param else {
                    return;
                };
                if id != ParamType::Format.as_raw() {
                    return;
                }
                let Ok((media_type, media_subtype)) = format_utils::parse_format(param) else {
                    return;
                };
                if media_type != MediaType::Audio || media_subtype != MediaSubtype::Raw {
                    return;
                }
                if state.format.parse(param).is_err() {
                    log::warn!("PipeWire: failed to parse negotiated audio format");
                    return;
                }
                log::info!(
                    "PipeWire capture negotiated: rate={} Hz, channels={}",
                    state.format.rate(),
                    state.format.channels()
                );
            })
            // RT callback (data thread): downmix interleaved S16LE frames to
            // mono and push into the channel. Allocation-free enough for a
            // scaffold; a ring scratch buffer is a future optimization.
            .process(|stream, state| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let datas = buffer.datas_mut();
                if datas.is_empty() {
                    return;
                }
                let channels = state.format.channels().max(1) as usize;
                let data = &mut datas[0];
                // chunk().size() is the VALID byte count (may be < allocated).
                let byte_len = data.chunk().size() as usize;
                state.buffers += 1;
                if state.buffers == 1 || state.buffers % 2000 == 0 {
                    log::info!(
                        "PipeWire capture: buffer #{} ({} bytes)",
                        state.buffers,
                        byte_len
                    );
                }
                let sample_count = byte_len / 2; // S16LE = 2 bytes/sample
                if let Some(raw) = data.data() {
                    let frames = sample_count / channels;
                    let mut out: Vec<i16> = Vec::with_capacity(frames);
                    for frame in 0..frames {
                        let mut acc: i32 = 0;
                        for ch in 0..channels {
                            let off = (frame * channels + ch) * 2;
                            if off + 1 < raw.len() {
                                acc += i16::from_le_bytes([raw[off], raw[off + 1]]) as i32;
                            }
                        }
                        out.push((acc / channels as i32) as i16);
                    }
                    if !out.is_empty() {
                        // Unbounded channel: the gate consumes far faster
                        // than 44.1 kHz produces, so this cannot grow in
                        // practice; a bounded channel + drop counter is a
                        // future hardening step.
                        let _ = state.chunk_tx.send(out);
                    }
                }
            })
            .register()?;

        // EnumFormat POD: S16LE at the pinned rate; channels free (we
        // downmix). Shape matches the pipewire-rs upstream audio-capture
        // example.
        let mut audio_info = AudioInfoRaw::new();
        audio_info.set_format(AudioFormat::S16LE);
        audio_info.set_rate(CAPTURE_RATE);
        let obj = Object {
            type_: SpaTypes::ObjectParamFormat.as_raw(),
            id: ParamType::EnumFormat.as_raw(),
            properties: audio_info.into(),
        };
        let values: Vec<u8> = PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &Value::Object(obj),
        )
        .expect("failed to serialize EnumFormat POD")
        .0
        .into_inner();
        let mut params = [Pod::from_bytes(&values).expect("serialized POD is malformed")];

        // Connect as INPUT (we consume from the default source):
        // AUTOCONNECT (session manager wires the mic), MAP_BUFFERS (CPU
        // access), RT_PROCESS (realtime data thread).
        if let Err(e) = stream.connect(
            Direction::Input,
            None,
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
            &mut params,
        ) {
            log::error!("PipeWire capture: stream.connect failed: {e}");
            return Err(e);
        }
        log::info!(
            "PipeWire capture: connect requested (AUTOCONNECT); awaiting link + format negotiation"
        );

        let _ = init_tx.send(Ok(()));
        // `_listener`, `stream`, `_quit_guard`, `core` stay owned here for
        // the whole run.
        mainloop.run();
        Ok(())
    })();

    if let Err(e) = setup {
        let _ = init_tx.send(Err(format!("PipeWire capture setup failed: {e}")));
    }
}
