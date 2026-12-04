// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
mod shutdown;

use std::sync::Arc;
use std::time::{Duration, Instant};

use audio::{Monitor, Status};

slint::include_modules!();

/// Seconds of continuous silence before the OS is shut down.
const SILENCE_SECONDS: f32 = 45.0;

/// How often the dial is refreshed.
const TICK: Duration = Duration::from_millis(50);

fn main() -> Result<(), slint::PlatformError> {
    // `--dry-run` exercises the whole program without actually shutting down.
    let dry_run = std::env::args().any(|a| a == "--dry-run");

    let monitor = Arc::new(Monitor::new());
    audio::spawn_listener(monitor.clone());

    let ui = AppWindow::new()?;
    let ui_weak = ui.as_weak();
    let timer = slint::Timer::default();
    let mut fired = false;

    timer.start(slint::TimerMode::Repeated, TICK, move || {
        let Some(ui) = ui_weak.upgrade() else { return };
        if fired {
            return;
        }

        let status = monitor.status();
        let remaining = match &status {
            Status::Listening(_) => {
                let silent_for = Instant::now().duration_since(monitor.last_sound());
                (SILENCE_SECONDS - silent_for.as_secs_f32()).max(0.0)
            }
            // Fail safe: if we can't hear the output we must not count silence.
            _ => {
                monitor.mark_sound();
                SILENCE_SECONDS
            }
        };

        ui.set_remaining(remaining);
        ui.set_listening(matches!(status, Status::Listening(_)));
        ui.set_status(status.to_string().into());

        if remaining <= 0.0 {
            fired = true;
            if dry_run {
                ui.set_status("Dry run: the OS would shut down now.".into());
            } else {
                match shutdown::power_off() {
                    Ok(()) => ui.set_status("Shutting down…".into()),
                    Err(e) => ui.set_status(format!("Shutdown failed: {e}").into()),
                }
            }
        }
    });

    ui.run()?;

    // The window was closed: exit right away without waiting on the audio thread.
    std::process::exit(0);
}
