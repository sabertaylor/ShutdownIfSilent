//! Windows: captures the default output device in WASAPI loopback mode.
//! Note that WASAPI delivers no packets while nothing is playing, which is why
//! silence is measured as time since the last loud sample rather than by counting samples.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use super::{Monitor, Status};

const POLL: Duration = Duration::from_millis(500);

pub fn listen(monitor: &Arc<Monitor>) -> Result<(), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device")?;
    let supported = device
        .default_output_config()
        .map_err(|e| format!("cannot query output format: {e}"))?;

    let failed = Arc::new(AtomicBool::new(false));
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &supported, monitor, &failed),
        SampleFormat::I16 => build::<i16>(&device, &supported, monitor, &failed),
        SampleFormat::I32 => build::<i32>(&device, &supported, monitor, &failed),
        SampleFormat::U8 => build::<u8>(&device, &supported, monitor, &failed),
        other => return Err(format!("unsupported sample format {other}")),
    }?;
    stream
        .play()
        .map_err(|e| format!("cannot start loopback capture: {e}"))?;

    let name = device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_else(|_| "default output".into());
    monitor.set_status(Status::Listening(name));

    loop {
        std::thread::sleep(POLL);
        if failed.load(Ordering::Relaxed) {
            return Err("loopback capture stopped".into());
        }
    }
}

fn build<T>(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    monitor: &Arc<Monitor>,
    failed: &Arc<AtomicBool>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let m = monitor.clone();
    let f = failed.clone();
    // Building an *input* stream on an *output* device enables WASAPI loopback.
    device
        .build_input_stream::<T, _, _>(
            supported.config(),
            move |data: &[T], _| {
                let peak = data
                    .iter()
                    .map(|&s| f32::from_sample_(s).abs())
                    .fold(0.0, f32::max);
                m.feed(peak);
            },
            move |_err| f.store(true, Ordering::Relaxed),
            None,
        )
        .map_err(|e| format!("cannot open loopback capture: {e}"))
}
