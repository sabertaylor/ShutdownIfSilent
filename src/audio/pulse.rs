//! Linux: records the default sink's monitor source through the PulseAudio
//! protocol, which PipeWire also provides (pipewire-pulse).

use std::sync::Arc;
use std::time::Duration;

use futures::executor::block_on;
use pulseaudio::{Client, protocol};

use super::{Monitor, Status};

const POLL: Duration = Duration::from_secs(2);

pub fn listen(monitor: &Arc<Monitor>) -> Result<(), String> {
    let client = Client::from_env(c"ShutdownIfSilent")
        .map_err(|e| format!("cannot connect to PulseAudio/PipeWire: {e}"))?;

    let sink = default_sink(&client)?;
    let monitor_source = sink
        .monitor_source_name
        .clone()
        .ok_or("default output device has no monitor source")?;

    let channels = sink.channel_map.num_channels().max(1);
    let rate = sink.sample_spec.sample_rate;
    let params = protocol::RecordStreamParams {
        sample_spec: protocol::SampleSpec {
            format: protocol::SampleFormat::Float32Le,
            channels,
            sample_rate: rate,
        },
        channel_map: sink.channel_map,
        source_name: Some(monitor_source),
        buffer_attr: protocol::stream::BufferAttr {
            // Deliver roughly every 100 ms.
            fragment_size: rate * channels as u32 * 4 / 10,
            ..Default::default()
        },
        ..Default::default()
    };

    let m = monitor.clone();
    let mut pending: Vec<u8> = Vec::new();
    let _stream = block_on(client.create_record_stream(params, move |buf: &[u8]| {
        // Packets are not guaranteed to end on a sample boundary.
        pending.extend_from_slice(buf);
        let whole = pending.len() / 4 * 4;
        let peak = pending[..whole]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]).abs())
            .fold(0.0, f32::max);
        pending.drain(..whole);
        m.feed(peak);
    }))
    .map_err(|e| format!("cannot record from output monitor: {e}"))?;

    let name = sink
        .description
        .as_ref()
        .unwrap_or(&sink.name)
        .to_string_lossy()
        .into_owned();
    monitor.set_status(Status::Listening(name));

    // Keep the stream alive; reconnect if the default output changes or the server goes away.
    loop {
        std::thread::sleep(POLL);
        if default_sink(&client)?.name != sink.name {
            return Ok(());
        }
    }
}

fn default_sink(client: &Client) -> Result<protocol::SinkInfo, String> {
    block_on(client.sink_info_by_name(protocol::DEFAULT_SINK.to_owned()))
        .map_err(|e| format!("cannot find default output device: {e}"))
}
