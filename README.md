# Shutdown If Silent

![Shutdown If Silent running on Windows 11](docs/images/WindowsScreenshot.png)

App created with Opus 5.5 in a single prompt. Code not modified after. Tested on both Linux and Windows 11.

## Alternate to the GUI App

I had a user report that the audio playing was not detected on Windows. You may want to try using the standalone ShutdownIfSilent.ps1 PowerShell script instead if that happens. ShutdownIfSilent.ps1 was my first attempt at this before writing the Rust app.

## What it does

Listens to your default audio **output** device and shuts the computer down after 45 seconds of continuous silence. Handy for falling asleep to music, a podcast, or a video. A countdown dial shows how long is left, and any sound resets it.

Run from source code:
```
cargo run --release               # normal mode
cargo run --release -- --dry-run  # everything except the actual shutdown
```

Run from downloaded release:
```
ShutdownIfSilent
```
or doubleclick.

## Code rundown

| File | Purpose |
| --- | --- |
| [`src/main.rs`](src/main.rs) | Entry point. Starts the audio listener, opens the window, and runs a 50 ms timer that updates the dial and calls shutdown when the countdown reaches zero. Supports `--dry-run`. |
| [`src/audio/mod.rs`](src/audio/mod.rs) | Shared `Monitor` state (time of last sound plus connection status) and a background thread that keeps reconnecting to the audio backend. Peaks above -60 dBFS count as sound. |
| [`src/audio/pulse.rs`](src/audio/pulse.rs) | Linux backend. Records the default sink's monitor source through PulseAudio (also works with PipeWire via pipewire-pulse). |
| [`src/audio/wasapi.rs`](src/audio/wasapi.rs) | Windows backend. Captures the default output device in WASAPI loopback mode using `cpal`. |
| [`src/shutdown.rs`](src/shutdown.rs) | Powers off the OS: `systemctl poweroff` on Linux, `shutdown /s /t 0` on Windows. |
| [`ui/app.slint`](ui/app.slint) | [Slint](https://slint.dev) UI: a clock-style countdown dial that turns from green to amber to red, plus a status line. |
| [`build.rs`](build.rs) | Compiles the Slint UI at build time. |

**Fail-safe:** if the audio device can't be read, the timer is paused rather than counting down, so a broken audio connection never triggers a shutdown.
