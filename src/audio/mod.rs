//! Watches the default audio *output* device and records when it last made sound.

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod pulse;
#[cfg(target_os = "linux")]
use pulse as backend;

#[cfg(windows)]
mod wasapi;
#[cfg(windows)]
use wasapi as backend;

/// Peak sample amplitude (full scale = 1.0) at or below which audio counts as
/// silence: 0.001 is -60 dBFS, so dither or faint electrical noise is ignored.
pub const SILENCE_THRESHOLD: f32 = 0.001;

/// Delay before trying to reconnect after the audio backend fails.
const RETRY_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub enum Status {
    Connecting,
    Listening(String),
    Error(String),
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Status::Connecting => write!(f, "Connecting to audio…"),
            Status::Listening(dev) => write!(f, "Listening to: {dev}"),
            Status::Error(e) => write!(f, "Audio unavailable (timer paused): {e}"),
        }
    }
}

/// State shared between the audio thread and the UI.
pub struct Monitor {
    last_sound: Mutex<Instant>,
    status: Mutex<Status>,
}

impl Monitor {
    pub fn new() -> Self {
        Self {
            last_sound: Mutex::new(Instant::now()),
            status: Mutex::new(Status::Connecting),
        }
    }

    pub fn last_sound(&self) -> Instant {
        *self.last_sound.lock().unwrap()
    }

    pub fn mark_sound(&self) {
        *self.last_sound.lock().unwrap() = Instant::now();
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    fn set_status(&self, status: Status) {
        *self.status.lock().unwrap() = status;
    }

    /// Feeds a block of samples; anything louder than the threshold resets the timer.
    fn feed(&self, peak: f32) {
        if peak > SILENCE_THRESHOLD {
            self.mark_sound();
        }
    }
}

/// Starts a background thread that keeps listening, reconnecting on errors or
/// when the default output device changes.
pub fn spawn_listener(monitor: Arc<Monitor>) {
    std::thread::Builder::new()
        .name("audio-listener".into())
        .spawn(move || {
            loop {
                monitor.set_status(Status::Connecting);
                // Returns Ok when it should simply reconnect (e.g. default device changed).
                if let Err(e) = backend::listen(&monitor) {
                    monitor.set_status(Status::Error(e));
                    std::thread::sleep(RETRY_DELAY);
                }
            }
        })
        .expect("failed to spawn audio thread");
}
