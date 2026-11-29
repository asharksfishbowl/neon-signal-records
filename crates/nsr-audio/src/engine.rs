use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use nsr_core::InstrumentKind;
use parking_lot::Mutex;
use std::sync::Arc;
use thiserror::Error;

use crate::{LivePlay, MeterLevels, Mixer, RecordBuffer, SessionSequencer, TransportClock};

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("no output device")]
    NoDevice,
    #[error("cpal stream error: {0}")]
    Stream(String),
    #[error("cpal config error: {0}")]
    Config(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineStatus {
    /// Silent / offline — no device or stream not started.
    Stub,
    /// cpal output stream running.
    Running,
    Error,
}

/// Shared realtime state filled by the UI / sequencer.
#[derive(Debug)]
pub struct EngineShared {
    pub clock: TransportClock,
    pub mixer: Mixer,
    pub record: RecordBuffer,
    pub sequencer: SessionSequencer,
    pub live: LivePlay,
    /// Scratch buffer for per-track samples (sized to track count).
    pub track_scratch: Vec<f32>,
}

impl EngineShared {
    pub fn new(sample_rate: f32, tracks: usize) -> Self {
        Self {
            clock: TransportClock::new(120.0, sample_rate),
            mixer: Mixer::new(tracks),
            record: RecordBuffer::new((sample_rate as usize) * 30),
            sequencer: SessionSequencer::new(tracks, sample_rate),
            live: LivePlay::new(tracks, sample_rate),
            track_scratch: vec![0.0; tracks],
        }
    }
}

/// Description of a clip to launch on the audio engine.
#[derive(Debug, Clone)]
pub struct ClipLaunch {
    pub track: usize,
    pub notes: Vec<u8>,
    pub length_beats: f32,
    pub kind: InstrumentKind,
    pub gain: f32,
}

/// Audio output engine. Falls back to stub mode if cpal cannot open a device.
pub struct AudioEngine {
    shared: Arc<Mutex<EngineShared>>,
    status: EngineStatus,
    /// Keep stream alive.
    _stream: Option<cpal::Stream>,
    sample_rate: f32,
    /// Requested / negotiated callback buffer size in frames.
    buffer_frames: u32,
}

impl AudioEngine {
    pub fn start(tracks: usize) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = match host.default_output_device() {
            Some(d) => d,
            None => {
                log::warn!("nsr-audio: no output device — running in stub mode");
                let sr = 48_000.0;
                return Ok(Self {
                    shared: Arc::new(Mutex::new(EngineShared::new(sr, tracks))),
                    status: EngineStatus::Stub,
                    _stream: None,
                    sample_rate: sr,
                    buffer_frames: 0,
                });
            }
        };

        let supported = device
            .default_output_config()
            .map_err(|e| AudioError::Config(e.to_string()))?;
        let sample_rate = supported.sample_rate().0 as f32;
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let shared = Arc::new(Mutex::new(EngineShared::new(sample_rate, tracks)));

        // Prefer low-latency fixed buffers; fall back if the device rejects them.
        let candidates: &[u32] = &[128, 256, 512];
        let mut last_err = None;
        for &frames in candidates {
            let shared_cb = Arc::clone(&shared);
            let mut config: cpal::StreamConfig = supported.clone().into();
            config.buffer_size = cpal::BufferSize::Fixed(frames);

            let built = match sample_format {
                cpal::SampleFormat::F32 => {
                    build_stream::<f32>(&device, &config, channels, shared_cb)
                }
                cpal::SampleFormat::I16 => {
                    build_stream::<i16>(&device, &config, channels, shared_cb)
                }
                cpal::SampleFormat::U16 => {
                    build_stream::<u16>(&device, &config, channels, shared_cb)
                }
                other => {
                    log::warn!("nsr-audio: unsupported sample format {other:?} — stub mode");
                    return Ok(Self {
                        shared,
                        status: EngineStatus::Stub,
                        _stream: None,
                        sample_rate,
                        buffer_frames: 0,
                    });
                }
            };

            match built {
                Ok(stream) => {
                    stream
                        .play()
                        .map_err(|e| AudioError::Stream(e.to_string()))?;
                    let latency_ms = (frames as f32 / sample_rate) * 1000.0;
                    log::info!(
                        "nsr-audio: low-latency stream {frames} frames (~{latency_ms:.1} ms @ {sample_rate:.0} Hz)"
                    );
                    return Ok(Self {
                        shared,
                        status: EngineStatus::Running,
                        _stream: Some(stream),
                        sample_rate,
                        buffer_frames: frames,
                    });
                }
                Err(e) => {
                    log::warn!("nsr-audio: buffer {frames} rejected ({e}) — trying larger");
                    last_err = Some(e);
                }
            }
        }

        // Last resort: device default buffer size.
        let shared_cb = Arc::clone(&shared);
        let config: cpal::StreamConfig = supported.into();
        let stream = match sample_format {
            cpal::SampleFormat::F32 => build_stream::<f32>(&device, &config, channels, shared_cb)?,
            cpal::SampleFormat::I16 => build_stream::<i16>(&device, &config, channels, shared_cb)?,
            cpal::SampleFormat::U16 => build_stream::<u16>(&device, &config, channels, shared_cb)?,
            _ => {
                return Err(last_err.unwrap_or(AudioError::Config(
                    "unsupported sample format".into(),
                )));
            }
        };
        stream
            .play()
            .map_err(|e| AudioError::Stream(e.to_string()))?;
        log::info!("nsr-audio: using device default buffer size");
        Ok(Self {
            shared,
            status: EngineStatus::Running,
            _stream: Some(stream),
            sample_rate,
            buffer_frames: 0,
        })
    }

    /// Always succeeds — prefers real device, else silent stub.
    pub fn start_or_stub(tracks: usize) -> Self {
        match Self::start(tracks) {
            Ok(e) => e,
            Err(e) => {
                log::warn!("nsr-audio: {e} — stub mode");
                let sr = 48_000.0;
                Self {
                    shared: Arc::new(Mutex::new(EngineShared::new(sr, tracks))),
                    status: EngineStatus::Stub,
                    _stream: None,
                    sample_rate: sr,
                    buffer_frames: 0,
                }
            }
        }
    }

    pub fn status(&self) -> EngineStatus {
        self.status
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    /// One-way buffer latency estimate in milliseconds (0 if unknown / default).
    pub fn latency_ms(&self) -> f32 {
        if self.buffer_frames == 0 || self.sample_rate <= 0.0 {
            return 0.0;
        }
        (self.buffer_frames as f32 / self.sample_rate) * 1000.0
    }

    pub fn shared(&self) -> Arc<Mutex<EngineShared>> {
        Arc::clone(&self.shared)
    }

    pub fn set_playing(&self, playing: bool) {
        let mut s = self.shared.lock();
        s.clock.playing = playing;
        if !playing {
            s.sequencer.stop_all();
            s.record.stop();
            s.clock.reset();
            s.clock.playing = false;
        }
    }

    pub fn set_tempo(&self, bpm: f32) {
        self.shared.lock().clock.set_tempo(bpm);
    }

    pub fn beat_position(&self) -> f64 {
        self.shared.lock().clock.beat_position
    }

    pub fn start_record(&self) {
        self.shared.lock().record.start();
    }

    /// Launch (or replace) a clip pattern on a track and ensure transport is running.
    pub fn launch_clip(&self, launch: ClipLaunch) {
        let mut s = self.shared.lock();
        s.sequencer.ensure_tracks(launch.track + 1, self.sample_rate);
        s.mixer.ensure_channels(launch.track + 1);
        if s.track_scratch.len() <= launch.track {
            s.track_scratch.resize(launch.track + 1, 0.0);
        }
        s.sequencer.launch_track(
            launch.track,
            launch.notes,
            launch.length_beats,
            launch.kind,
            launch.gain,
        );
        s.clock.playing = true;
    }

    pub fn stop_track(&self, track: usize) {
        self.shared.lock().sequencer.stop_track(track);
    }

    pub fn stop_all_clips(&self) {
        let mut s = self.shared.lock();
        s.sequencer.stop_all();
        s.live.all_notes_off();
        s.clock.playing = false;
        s.clock.reset();
    }

    /// Live MIDI note from a connected controller onto a track.
    pub fn live_note_on(
        &self,
        track: usize,
        note: u8,
        velocity: f32,
        kind: InstrumentKind,
        gain: f32,
    ) {
        let mut s = self.shared.lock();
        s.live.ensure_tracks(track + 1);
        s.mixer.ensure_channels(track + 1);
        if s.track_scratch.len() <= track {
            s.track_scratch.resize(track + 1, 0.0);
        }
        s.live.note_on(track, note, velocity, kind, gain);
    }

    pub fn live_note_off(&self, track: usize, note: u8) {
        self.shared.lock().live.note_off(track, note);
    }

    pub fn live_all_notes_off(&self) {
        self.shared.lock().live.all_notes_off();
    }

    /// Push project track volumes / mutes + master into the realtime mixer.
    pub fn sync_levels(&self, track_volumes: &[(f32, bool)], master: f32) {
        let mut s = self.shared.lock();
        s.mixer.ensure_channels(track_volumes.len());
        for (i, &(vol, muted)) in track_volumes.iter().enumerate() {
            s.mixer.set_channel_level(i, vol, muted);
        }
        s.mixer.set_master(master);
    }

    pub fn set_master_level(&self, gain: f32) {
        self.shared.lock().mixer.set_master(gain);
    }

    pub fn set_track_level(&self, track: usize, gain: f32, muted: bool) {
        self.shared.lock().mixer.set_channel_level(track, gain, muted);
    }

    /// Peak meters for the Levels UI (green→red gauges). Applies release ballistics.
    pub fn meter_snapshot(&self) -> MeterLevels {
        self.shared.lock().mixer.snapshot_meters(0.82)
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    shared: Arc<Mutex<EngineShared>>,
) -> Result<cpal::Stream, AudioError>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let err_fn = |e| log::error!("nsr-audio stream error: {e}");
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let mut state = shared.lock();
                let ch = channels.max(1);
                let frames = data.len() / ch;

                for frame_idx in 0..frames {
                    if state.clock.playing {
                        state.clock.advance(1);
                    }
                    let beat = state.clock.beat_position;
                    let mut scratch = std::mem::take(&mut state.track_scratch);
                    scratch.fill(0.0);
                    state.sequencer.process_tracks(beat, &mut scratch);
                    state.live.mix_into(&mut scratch);
                    let (l, r) = state.mixer.mix_mono(&mut scratch);
                    let sample = (l + r) * 0.5;
                    state.track_scratch = scratch;

                    if state.record.is_recording() {
                        state.record.push(sample);
                    }

                    let base = frame_idx * ch;
                    for i in 0..ch {
                        data[base + i] = T::from_sample(if i == 0 { sample } else { r });
                    }
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| AudioError::Stream(e.to_string()))
}
