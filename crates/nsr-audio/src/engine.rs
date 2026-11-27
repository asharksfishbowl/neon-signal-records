use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use std::sync::Arc;
use thiserror::Error;

use crate::{Mixer, RecordBuffer, TransportClock};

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

/// Shared realtime state filled by the UI / sequencer stubs.
#[derive(Debug)]
pub struct EngineShared {
    pub clock: TransportClock,
    pub mixer: Mixer,
    pub record: RecordBuffer,
    /// Pending mono levels per track (written by UI tick, read by callback).
    pub track_levels: Vec<f32>,
    /// Simple demo tone frequency when playing (0 = silence).
    pub demo_hz: f32,
    pub demo_phase: f32,
}

impl EngineShared {
    pub fn new(sample_rate: f32, tracks: usize) -> Self {
        Self {
            clock: TransportClock::new(120.0, sample_rate),
            mixer: Mixer::new(tracks),
            record: RecordBuffer::new((sample_rate as usize) * 30),
            track_levels: vec![0.0; tracks],
            demo_hz: 0.0,
            demo_phase: 0.0,
        }
    }
}

/// Audio output engine. Falls back to stub mode if cpal cannot open a device.
pub struct AudioEngine {
    shared: Arc<Mutex<EngineShared>>,
    status: EngineStatus,
    /// Keep stream alive.
    _stream: Option<cpal::Stream>,
    sample_rate: f32,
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
                });
            }
        };

        let config = device
            .default_output_config()
            .map_err(|e| AudioError::Config(e.to_string()))?;
        let sample_rate = config.sample_rate().0 as f32;
        let channels = config.channels() as usize;
        let shared = Arc::new(Mutex::new(EngineShared::new(sample_rate, tracks)));
        let shared_cb = Arc::clone(&shared);

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => build_stream::<f32>(&device, &config.into(), channels, shared_cb)?,
            cpal::SampleFormat::I16 => build_stream::<i16>(&device, &config.into(), channels, shared_cb)?,
            cpal::SampleFormat::U16 => build_stream::<u16>(&device, &config.into(), channels, shared_cb)?,
            _ => {
                log::warn!("nsr-audio: unsupported sample format — stub mode");
                return Ok(Self {
                    shared,
                    status: EngineStatus::Stub,
                    _stream: None,
                    sample_rate,
                });
            }
        };

        stream
            .play()
            .map_err(|e| AudioError::Stream(e.to_string()))?;

        Ok(Self {
            shared,
            status: EngineStatus::Running,
            _stream: Some(stream),
            sample_rate,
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

    pub fn shared(&self) -> Arc<Mutex<EngineShared>> {
        Arc::clone(&self.shared)
    }

    pub fn set_playing(&self, playing: bool) {
        let mut s = self.shared.lock();
        s.clock.playing = playing;
        if !playing {
            s.demo_hz = 0.0;
            s.record.stop();
        }
    }

    pub fn set_tempo(&self, bpm: f32) {
        self.shared.lock().clock.set_tempo(bpm);
    }

    pub fn set_demo_tone(&self, hz: f32) {
        self.shared.lock().demo_hz = hz;
    }

    pub fn start_record(&self) {
        self.shared.lock().record.start();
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
                let frames = data.len() / channels.max(1);
                state.clock.advance(frames);

                for frame in data.chunks_mut(channels) {
                    let tone = if state.demo_hz > 0.0 && state.clock.playing {
                        let s = state.demo_phase.sin() * 0.15;
                        state.demo_phase = (state.demo_phase
                            + std::f32::consts::TAU * state.demo_hz / state.clock.sample_rate)
                            % std::f32::consts::TAU;
                        s
                    } else {
                        0.0
                    };

                    let levels = state.track_levels.clone();
                    let (l, r) = state.mixer.mix_mono(&levels);
                    let sample = (l + r) * 0.5 + tone;

                    if state.record.is_recording() {
                        state.record.push(sample);
                    }

                    let out = T::from_sample(sample);
                    for (i, s) in frame.iter_mut().enumerate() {
                        *s = if i == 0 {
                            out
                        } else {
                            T::from_sample(r + tone)
                        };
                    }
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| AudioError::Stream(e.to_string()))
}
