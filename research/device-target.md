# Device target — the FuriLabs FLX line

Fetched and read 2026-12-28.

## What the line is

"Furi FLX" = the FuriLabs FLX series of Linux phones (FuriLabs is the
company founded by former Purism/Librem people; the FLX1 is the
original, released 2024).

- **FLX1 (oldest model — our floor)**: Mediatek Dimensity 900 SoC
  (2× Cortex-A78 @ 2.4 GHz + 6× Cortex-A55 @ 2.0 GHz, Mali-G68 MC4
  GPU), **6 GB RAM**, 128 GB storage, dual nanoSIM + microSD.
  Source: The Register hands-on, 2025-02-03,
  https://www.the_register.com/on-prem/2025-02-03/furiphone-flx1-a-debian-powered-smartphone/689714
  (also summaries at computingforgeeks.com/best-linux-phone and
  altphones.com/furi-flx1s, accessed 2026-12-28).
- **Line successors**: FLX1s, FLX1s+ (8 GB RAM), FLX1X (4th gen,
  upgraded glass/USB/speakers). All run the same software stack.
  Sources: furilabs.com/shop/flx1s, /shop/flx1x (accessed 2026-12-28).

## Software stack (what the app actually runs against)

- **FuriOS**: Debian-based OS ("based on Debian testing"), aarch64
  userland, NOT the Debian kernel — it runs a Krypton build of kernel
  4.19 and uses **Halium** to reach Android drivers. Bootloader
  unlocked. Source: The Register article above; furilabs.com/faq.
- **Shell: Phosh** (pure FOSS user-facing stack; GNOME apps run
  natively). Source: The Register article above.
- Consequence for packaging: the userland is Debian-trixie-like, so
  Debian package names/versions apply (libgtk-4, libadwaita-1,
  pipewire, libchromaprint1 are all in the archive). Source: same.

## What this means for Song Finder

1. **ABI target**: `aarch64-unknown-linux-gnu`. Build on-device or
   cross-compile; glibc from the Debian-trixie-like userland.
2. **6 GB RAM is not the binding constraint** — the app should idle
   well under 150 MB RSS. The real constraints are **battery** and
   **big-core vs little-core CPU budget** (the gate runs 24/7 while
   enabled; see `detection-strategies.md`).
3. **Kernel 4.19 + Halium**: no accessible DSP/audio-APU path for
   always-on sensing (unlike Pixel-class devices where Google's
   "Now Playing" runs its detector on the DSP). The gate must run on
   application cores (A55s preferred) and must be cheap enough that
   this is acceptable. The reference architecture (staged gate →
   fingerprint only on trigger) comes from
   https://arxiv.org/html/1711.10958 ("Now Playing: Continuous
   low-power music recognition", accessed 2026-12-28) — see
   `detection-strategies.md`.
4. **PipeWire is the audio system** (Phosh standard). Mic capture and
   (optionally) sink-monitor capture go through PipeWire; see
   `phosh-integration.md` and the capture design in
   `detection-strategies.md`.
5. **Hardware microphone kill switch**: the FLX line ships with
   hardware privacy switches that cut mic power (documented for
   FLX1s+ by computingforgeeks/altphones summaries; FLX1
   configuration to be confirmed on-device). If the switch is off,
   capture yields digital silence (or no device). The app must detect
   sustained all-zero capture frames and surface a warning instead of
   silently "listening". → open on-device question.
6. **Phosh version on FuriOS is unknown** and decides how the
   quick-settings toggle ships (out-of-tree plugin vs fork). Verify
   `pkg-config --exists phosh-plugins` on-device. →
   `phosh-integration.md`, open question.

## Performance floor worth remembering

The oldest supported model (FLX1) has 6 GB RAM and an octa-core
Dimensity 900 — plenty for this app. Any design that needs more than
~150 MB RSS or keeps a big core busy 100% of the time is wrong for
this target; the staged-gate design in `detection-strategies.md`
exists precisely to keep the always-on cost near zero.
