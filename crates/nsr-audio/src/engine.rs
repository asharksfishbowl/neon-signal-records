use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use nsr_core::InstrumentKind;
use parking_lot::Mutex;
use std::sync::Arc;
use thiserror::Error;

use crate::{Mixer, RecordBuffer, SessionSequencer, TransportClock};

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
            cpal::SampleFormat::F32 => {
                build_stream::<f32>(&device, &config.into(), channels, shared_cb)?
            }
            cpal::SampleFormat::I16 => {
                build_stream::<i16>(&device, &config.into(), channels, shared_cb)?
            }
            cpal::SampleFormat::U16 => {
                build_stream::<u16>(&device, &config.into(), channels, shared_cb)?
            }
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
        s.clock.playing = false;
        s.clock.reset();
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
                    let (l, r) = state.mixer.mix_mono(&scratch);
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
