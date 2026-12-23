use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use nsr_core::InstrumentKind;
use nsr_plugins::MidiFxEvent;
use parking_lot::Mutex;
use std::sync::Arc;
use thiserror::Error;

use crate::{
    ClipPattern, Timeline,
    AudioClipPlayer, BassArticulation, FxSlotSync, LivePlay, MeterLevels, Mixer, RecordBuffer,
    SampledBass, SampledPiano, SessionSequencer, TrackFxBank, TransportClock,
};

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
    /// FluidR3 sampled acoustic grand / EP (when SF2 is present).
    pub sampled_piano: SampledPiano,
    /// Real electric-bass WAV bank (FreePats Yamaha RBX).
    pub sampled_bass: SampledBass,
    /// Scratch buffer for per-track samples (sized to track count).
    pub track_scratch: Vec<f32>,
    /// Per-track device-rack FX (synced from UI).
    pub track_fx: TrackFxBank,
    /// Audio-clip voices (WAV + warp).
    pub audio_clips: AudioClipPlayer,
    /// Post-fader send matrix: per source track → `(return_index, amount)`.
    pub send_matrix: Vec<Vec<(usize, f32)>>,
    /// Return track indices (FX after sends).
    pub return_indices: Vec<usize>,
    /// Instrument context for MIDI FX (arpeggiator) output per track.
    pub midi_voice: Vec<Option<(InstrumentKind, f32)>>,
}

impl EngineShared {
    pub fn new(sample_rate: f32, tracks: usize) -> Self {
        // Load SF2 if already on disk (no network in constructors / tests).
        let sampled_piano = SampledPiano::try_load(sample_rate);
        let sampled_bass = SampledBass::try_load(sample_rate);
        Self {
            clock: TransportClock::new(120.0, sample_rate),
            mixer: Mixer::new(tracks),
            record: RecordBuffer::new((sample_rate as usize) * 30),
            sequencer: SessionSequencer::new(tracks, sample_rate),
            live: LivePlay::new(tracks, sample_rate),
            sampled_piano,
            sampled_bass,
            track_scratch: vec![0.0; tracks],
            track_fx: TrackFxBank::new(tracks, sample_rate),
            audio_clips: AudioClipPlayer::new(),
            send_matrix: vec![Vec::new(); tracks],
            return_indices: Vec::new(),
            midi_voice: vec![None; tracks],
        }
    }
}

/// Description of a clip to launch on the audio engine.
#[derive(Debug, Clone)]
pub struct ClipLaunch {
    pub track: usize,
    pub pattern: Arc<ClipPattern>,
}

/// One Core Audio / cpal output device.
#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
    /// Higher = likelier a real audio interface (auto-pick ranking).
    pub score: i32,
}

/// Scan all output devices (auto-search). Sorted best-first for DAW use.
pub fn list_output_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    let mut list: Vec<AudioDeviceInfo> = devices
        .filter_map(|d| {
            let name = d.name().ok()?;
            let is_default = default_name.as_ref() == Some(&name);
            let score = device_score(&name, is_default);
            Some(AudioDeviceInfo {
                name,
                is_default,
                score,
            })
        })
        .collect();
    list.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    list
}

/// Rank devices so USB interfaces win over laptop speakers / virtual sinks.
fn device_score(name: &str, is_default: bool) -> i32 {
    let n = name.to_ascii_lowercase();
    let mut score = 0i32;
    if is_default {
        score += 12;
    }

    // Deprioritize built-in / chat / loopback sinks.
    const LOW: &[&str] = &[
        "macbook",
        "built-in",
        "built in",
        "teams",
        "zoom",
        "discord",
        "slack",
        "skype",
        "webex",
        "blackhole",
        "soundflower",
        "loopback",
        "virtual",
        "dummy",
        "null",
    ];
    for s in LOW {
        if n.contains(s) {
            score -= 60;
            break;
        }
    }
    if n.contains("speaker") && (n.contains("mac") || n.contains("laptop") || n.contains("built")) {
        score -= 40;
    }

    // Common interface / audio-interface brand tokens (multi-device auto search).
    const BRANDS: &[&str] = &[
        "scarlett",
        "focusrite",
        "clarett",
        "vocaster",
        "motu",
        "rme",
        "babyface",
        "fireface",
        "ucx",
        "digiface",
        "universal audio",
        "apollo",
        "volt",
        "arrow",
        "presonus",
        "audiobox",
        "studio 2",
        "studio 6",
        "quantum",
        "behringer",
        "umc",
        "x32",
        "m-audio",
        "maudio",
        "m track",
        "m-track",
        "audient",
        "id14",
        "id4",
        "id22",
        "evo ",
        "ssl 2",
        "solid state logic",
        "steinberg",
        "ur22",
        "ur24",
        "ur44",
        "yamaha",
        "ag03",
        "ag06",
        "roland",
        "rubix",
        "native instruments",
        "komplete audio",
        "traktor audio",
        "tascam",
        "us-1",
        "us-2",
        "us-4",
        "zoom uac",
        "zoom u-",
        "esi ",
        "maya44",
        "arturia",
        "minifuse",
        "audiofuse",
        "apogee",
        "element",
        "duet",
        "antelope",
        "lynx",
        "ferrofish",
        "ikon",
        "icon upod",
        "line 6",
        "helix",
        "digidesign",
        "avid",
        "mbox",
        "ssl2",
        "thunderbolt audio",
    ];
    for b in BRANDS {
        let token = b.trim().to_ascii_lowercase();
        if !token.is_empty() && n.contains(&token) {
            score += 100;
            break;
        }
    }

    if n.contains("usb") {
        score += 35;
    }
    if n.contains("interface") || n.contains("audio interface") {
        score += 45;
    }
    if n.contains("aggregate") {
        score += 25;
    }
    if n.contains("external") {
        score += 20;
    }
    // Generic “Headphones” often means built-in jack — mild penalty unless USB.
    if n.contains("headphone") && !n.contains("usb") {
        score -= 15;
    }

    score
}

/// Auto-pick the best scanned output (interfaces first, then system default).
pub fn preferred_output_name() -> Option<String> {
    let devices = list_output_devices();
    devices.first().map(|d| d.name.clone())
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
    track_count: usize,
    /// Active Core Audio device name (empty if stub).
    device_name: String,
}

impl AudioEngine {
    pub fn start(tracks: usize) -> Result<Self, AudioError> {
        Self::start_on(tracks, preferred_output_name().as_deref())
    }

    pub fn start_on(tracks: usize, device_name: Option<&str>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = match resolve_output_device(&host, device_name) {
            Some(d) => d,
            None => {
                log::warn!("nsr-audio: no output device — running in stub mode");
                let sr = 48_000.0;
                let shared =
                    Self::after_shared(Arc::new(Mutex::new(EngineShared::new(sr, tracks))), sr);
                return Ok(Self {
                    shared,
                    status: EngineStatus::Stub,
                    _stream: None,
                    sample_rate: sr,
                    buffer_frames: 0,
                    track_count: tracks,
                    device_name: String::new(),
                });
            }
        };

        let name = device.name().unwrap_or_else(|_| "Unknown".into());
        let (stream, sample_rate, buffer_frames, shared) =
            open_output_stream(device, tracks, None)?;
        log::info!("nsr-audio: output → {name}");
        Ok(Self {
            shared,
            status: EngineStatus::Running,
            _stream: Some(stream),
            sample_rate,
            buffer_frames,
            track_count: tracks,
            device_name: name,
        })
    }

    /// Always succeeds — prefers Scarlett/interface when present, else default, else stub.
    pub fn start_or_stub(tracks: usize) -> Self {
        match Self::start(tracks) {
            Ok(e) => e,
            Err(e) => {
                log::warn!("nsr-audio: {e} — stub mode");
                let sr = 48_000.0;
                let shared = Arc::new(Mutex::new(EngineShared::new(sr, tracks)));
                hydrate_sampled_piano(&shared, sr);
                Self {
                    shared,
                    status: EngineStatus::Stub,
                    _stream: None,
                    sample_rate: sr,
                    buffer_frames: 0,
                    track_count: tracks,
                    device_name: String::new(),
                }
            }
        }
    }

    /// Hot-switch Core Audio output (keeps project/live/sequencer state).
    pub fn set_output_device(&mut self, device_name: Option<&str>) -> Result<(), AudioError> {
        // Drop the old stream first so the device can be reopened.
        self._stream = None;

        let host = cpal::default_host();
        let device = resolve_output_device(&host, device_name)
            .ok_or(AudioError::NoDevice)?;
        let name = device.name().unwrap_or_else(|_| "Unknown".into());
        let (stream, sample_rate, buffer_frames, _shared) =
            open_output_stream(device, self.track_count, Some(Arc::clone(&self.shared)))?;

        // If sample rate changed, reload the SoundFont at the new rate.
        if (sample_rate - self.sample_rate).abs() > 1.0 {
            hydrate_sampled_piano(&self.shared, sample_rate);
        }

        self._stream = Some(stream);
        self.sample_rate = sample_rate;
        self.buffer_frames = buffer_frames;
        self.device_name = name.clone();
        self.status = EngineStatus::Running;
        log::info!("nsr-audio: switched output → {name}");
        Ok(())
    }

    fn after_shared(shared: Arc<Mutex<EngineShared>>, sample_rate: f32) -> Arc<Mutex<EngineShared>> {
        hydrate_sampled_piano(&shared, sample_rate);
        shared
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

    pub fn device_name(&self) -> &str {
        &self.device_name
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
            let EngineShared {
                sequencer,
                sampled_piano,
                sampled_bass,
                record,
                clock,
                ..
            } = &mut *s;
            sequencer.stop_all(sampled_piano, sampled_bass);
            sampled_piano.all_notes_off();
            sampled_bass.all_notes_off();
            record.stop();
            clock.reset();
            clock.playing = false;
        }
    }

    pub fn set_tempo(&self, bpm: f32) {
        self.shared.lock().clock.set_tempo(bpm);
    }

    pub fn beat_position(&self) -> f64 {
        self.shared.lock().clock.beat_position
    }

    /// Jump to a timeline beat. Sounding clip notes are released.
    pub fn seek(&self, beat: f64) {
        let mut s = self.shared.lock();
        let EngineShared {
            sequencer,
            sampled_piano,
            sampled_bass,
            clock,
            ..
        } = &mut *s;
        sequencer.stop_all(sampled_piano, sampled_bass);
        clock.beat_position = beat.max(0.0);
    }

    /// Hand the Arrangement to the audio thread, or `None` for session clips.
    pub fn set_timeline(&self, timeline: Option<Timeline>) {
        self.shared
            .lock()
            .sequencer
            .set_timeline(timeline, self.sample_rate);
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
        s.sequencer
            .launch_track(launch.track, launch.pattern, None);
        s.clock.playing = true;
    }

    /// Change the notes of a clip that is playing, without restarting it.
    pub fn update_clip(&self, launch: ClipLaunch) {
        let mut s = self.shared.lock();
        if let Some(t) = s.sequencer.tracks.get_mut(launch.track) {
            t.swap(launch.pattern, None);
        }
    }

    pub fn stop_track(&self, track: usize) {
        let mut s = self.shared.lock();
        let EngineShared {
            sequencer,
            sampled_piano,
            sampled_bass,
            audio_clips,
            ..
        } = &mut *s;
        sequencer.stop_track(track, sampled_piano, sampled_bass);
        audio_clips.stop_track(track);
    }

    pub fn stop_all_clips(&self) {
        let mut s = self.shared.lock();
        let EngineShared {
            sequencer,
            sampled_piano,
            sampled_bass,
            live,
            clock,
            audio_clips,
            ..
        } = &mut *s;
        sequencer.stop_all(sampled_piano, sampled_bass);
        live.all_notes_off();
        sampled_piano.all_notes_off();
        sampled_bass.all_notes_off();
        audio_clips.stop_all();
        clock.playing = false;
        clock.reset();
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
        ensure_midi_voice(&mut s, track + 1);
        if s.track_fx.has_midi_fx(track) {
            s.midi_voice[track] = Some((kind, gain));
            s.track_fx.midi_note_on(track, note, velocity);
            return;
        }
        play_engine_note(&mut s, track, note, velocity, kind, gain);
    }

    /// Live electric bass with explicit GM program → finger/pick articulation.
    pub fn live_bass_on(
        &self,
        track: usize,
        note: u8,
        velocity: f32,
        gain: f32,
        program: u8,
    ) {
        let mut s = self.shared.lock();
        s.live.ensure_tracks(track + 1);
        s.mixer.ensure_channels(track + 1);
        if s.track_scratch.len() <= track {
            s.track_scratch.resize(track + 1, 0.0);
        }
        let vel = (velocity * gain).clamp(0.03, 1.0);
        if s.sampled_bass.is_ready() {
            s.sampled_bass.note_on(
                track,
                note,
                vel,
                BassArticulation::from_sf_program(program),
            );
            return;
        }
        s.live.note_on(
            track,
            note,
            velocity,
            InstrumentKind::ElectricBass,
            gain,
        );
    }

    /// Live drum-kit note with an explicit GM kit program.
    pub fn live_drum_on(&self, track: usize, note: u8, velocity: f32, gain: f32, program: u8) {
        let mut s = self.shared.lock();
        s.live.ensure_tracks(track + 1);
        s.mixer.ensure_channels(track + 1);
        if s.track_scratch.len() <= track {
            s.track_scratch.resize(track + 1, 0.0);
        }
        if s.sampled_piano.is_ready() {
            s.sampled_piano.set_drum_program(program);
            let vel = (velocity * gain * 1.2).clamp(0.03, 1.0);
            s.sampled_piano.note_on_drum(track, note, vel);
            return;
        }
        s.live
            .note_on(track, note, velocity, InstrumentKind::SamplerStub, gain);
    }

    /// Live sampled melodic SF with an explicit GM program (strings / leads / pads…).
    pub fn live_strings_on(
        &self,
        track: usize,
        note: u8,
        velocity: f32,
        gain: f32,
        program: u8,
    ) {
        let mut s = self.shared.lock();
        s.live.ensure_tracks(track + 1);
        s.mixer.ensure_channels(track + 1);
        if s.track_scratch.len() <= track {
            s.track_scratch.resize(track + 1, 0.0);
        }
        if s.sampled_piano.is_ready() {
            let prog = if program == 0 { 48 } else { program };
            let vel = (velocity * gain * 1.2).clamp(0.03, 1.0);
            s.sampled_piano.note_on_melodic(track, prog, note, vel);
            return;
        }
        s.live
            .note_on(track, note, velocity, InstrumentKind::Strings, gain);
    }

    /// Live GM melodic note (leads / pads / bass / brass / wind…) with explicit program.
    pub fn live_melodic_on(
        &self,
        track: usize,
        note: u8,
        velocity: f32,
        gain: f32,
        program: u8,
    ) {
        let mut s = self.shared.lock();
        s.live.ensure_tracks(track + 1);
        s.mixer.ensure_channels(track + 1);
        if s.track_scratch.len() <= track {
            s.track_scratch.resize(track + 1, 0.0);
        }
        // Prefer real bass samples over FluidR3 GM bass (32–35).
        if (32..=35).contains(&program) && s.sampled_bass.is_ready() {
            let vel = (velocity * gain).clamp(0.03, 1.0);
            s.sampled_bass.note_on(
                track,
                note,
                vel,
                BassArticulation::from_sf_program(program),
            );
            return;
        }
        if s.sampled_piano.is_ready() {
            let mut vel = (velocity * gain * 1.25).clamp(0.03, 1.0);
            if (32..=39).contains(&program) {
                vel = (vel * 1.12).clamp(0.03, 1.0);
            }
            s.sampled_piano.note_on_melodic(track, program, note, vel);
            return;
        }
        // SF missing — modeled bass is a better fallback than a sine for GM bass programs.
        if (32..=39).contains(&program) {
            s.live.note_on(
                track,
                note,
                velocity,
                InstrumentKind::ElectricBass,
                gain,
            );
            return;
        }
        s.live
            .note_on(track, note, velocity, InstrumentKind::SineSynth, gain);
    }

    pub fn live_note_off(&self, track: usize, note: u8) {
        let mut s = self.shared.lock();
        if s.track_fx.has_midi_fx(track) {
            s.track_fx.midi_note_off(track, note);
        }
        release_engine_note(&mut s, track, note);
    }

    pub fn live_all_notes_off(&self) {
        let mut s = self.shared.lock();
        s.sampled_piano.all_notes_off();
        s.sampled_bass.all_notes_off();
        s.live.all_notes_off();
    }

    /// Whether the FluidR3 sampled grand is loaded.
    pub fn sampled_piano_ready(&self) -> bool {
        self.shared.lock().sampled_piano.is_ready()
    }

    pub fn sampled_piano_status(&self) -> String {
        self.shared.lock().sampled_piano.status().to_string()
    }

    /// Push project track volumes / mutes / pans + master into the realtime mixer.
    /// `muted` should already include solo logic (effective mute).
    pub fn sync_levels(&self, track_volumes: &[(f32, bool, f32)], master: f32) {
        let mut s = self.shared.lock();
        s.mixer.ensure_channels(track_volumes.len());
        for (i, &(vol, muted, pan)) in track_volumes.iter().enumerate() {
            s.mixer.set_channel_level(i, vol, muted);
            s.mixer.set_channel_pan(i, pan);
        }
        s.mixer.set_master(master);
        // SoundFont voices use CC7 for per-track level so faders actually work.
        let vols: Vec<(f32, bool)> = track_volumes
            .iter()
            .map(|&(vol, muted, _)| (vol, muted))
            .collect();
        s.sampled_piano.sync_track_volumes(&vols);
        s.sampled_bass.sync_track_volumes(&vols);
    }

    /// Rebuild per-track FX racks from Device Rack slots (UI → audio thread).
    pub fn sync_track_fx(&self, racks: &[Vec<FxSlotSync>]) {
        let mut s = self.shared.lock();
        s.track_fx.sync(racks);
    }

    /// Live gain reduction (dB) for each slot on a track's rack.
    pub fn fx_meters(&self, track: usize) -> Vec<f32> {
        self.shared.lock().track_fx.meters(track)
    }

    /// Sync send matrix + return track indices for the mixer.
    pub fn sync_sends(&self, matrix: Vec<Vec<(usize, f32)>>, returns: Vec<usize>) {
        let mut s = self.shared.lock();
        s.send_matrix = matrix;
        s.return_indices = returns;
    }

    /// Launch a warped audio clip on a track.
    pub fn launch_audio_clip(
        &self,
        track: usize,
        samples: Vec<f32>,
        file_sr: f32,
        rate: f32,
        length_beats: f32,
        gain: f32,
        start_secs: f64,
    ) {
        let mut s = self.shared.lock();
        s.audio_clips
            .launch(track, samples, file_sr, rate, length_beats, gain, start_secs);
    }

    pub fn stop_audio_track(&self, track: usize) {
        self.shared.lock().audio_clips.stop_track(track);
    }

    /// Push one track's instrument dials (attack / hardness / …) into its own
    /// SoundFont channel and tone filter. Call for every track; pan is a mixer job.
    pub fn sync_tone(
        &self,
        track: usize,
        attack: f32,
        hardness: f32,
        brightness: f32,
        release: f32,
        cutoff: f32,
        resonance: f32,
        tone_gain: f32,
    ) {
        let mut s = self.shared.lock();
        s.sampled_piano.apply_tone(
            track, attack, hardness, brightness, release, cutoff, resonance, tone_gain,
        );
    }

    pub fn set_master_level(&self, gain: f32) {
        self.shared.lock().mixer.set_master(gain);
    }

    pub fn set_track_level(&self, track: usize, gain: f32, muted: bool) {
        let mut s = self.shared.lock();
        s.mixer.set_channel_level(track, gain, muted);
        let n = s.mixer.channel_gains.len();
        let vols: Vec<(f32, bool)> = (0..n)
            .map(|i| {
                (
                    s.mixer.channel_gains.get(i).copied().unwrap_or(0.8),
                    s.mixer.channel_muted.get(i).copied().unwrap_or(false),
                )
            })
            .collect();
        s.sampled_piano.sync_track_volumes(&vols);
        s.sampled_bass.sync_track_volumes(&vols);
    }

    /// Peak meters for the Levels UI (green→red gauges). Applies release ballistics.
    pub fn meter_snapshot(&self) -> MeterLevels {
        // Softer release so gauges linger between notes.
        self.shared.lock().mixer.snapshot_meters(0.90)
    }

    /// Non-mutating check so the UI can sleep once live notes decay to silence.
    pub fn meters_active(&self) -> bool {
        self.shared.lock().mixer.has_active_signal()
    }
}

fn resolve_output_device(
    host: &cpal::Host,
    preferred: Option<&str>,
) -> Option<cpal::Device> {
    if let Some(want) = preferred {
        if let Ok(devices) = host.output_devices() {
            for d in devices {
                if let Ok(name) = d.name() {
                    if name == want || name.contains(want) {
                        return Some(d);
                    }
                }
            }
        }
    }
    host.default_output_device()
}

/// Open a low-latency stream. If `existing` is set, reuse EngineShared (device switch).
fn open_output_stream(
    device: cpal::Device,
    tracks: usize,
    existing: Option<Arc<Mutex<EngineShared>>>,
) -> Result<(cpal::Stream, f32, u32, Arc<Mutex<EngineShared>>), AudioError> {
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::Config(e.to_string()))?;
    let sample_rate = supported.sample_rate().0 as f32;
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();

    let shared = match existing {
        Some(s) => s,
        None => AudioEngine::after_shared(
            Arc::new(Mutex::new(EngineShared::new(sample_rate, tracks))),
            sample_rate,
        ),
    };

    let candidates: &[u32] = &[256, 512];
    let mut last_err = None;
    for &frames in candidates {
        let shared_cb = Arc::clone(&shared);
        let mut config: cpal::StreamConfig = supported.clone().into();
        config.buffer_size = cpal::BufferSize::Fixed(frames);

        let built = match sample_format {
            cpal::SampleFormat::F32 => build_stream::<f32>(&device, &config, channels, shared_cb),
            cpal::SampleFormat::I16 => build_stream::<i16>(&device, &config, channels, shared_cb),
            cpal::SampleFormat::U16 => build_stream::<u16>(&device, &config, channels, shared_cb),
            other => {
                return Err(AudioError::Config(format!(
                    "unsupported sample format {other:?}"
                )));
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
                return Ok((stream, sample_rate, frames, shared));
            }
            Err(e) => {
                log::warn!("nsr-audio: buffer {frames} rejected ({e}) — trying larger");
                last_err = Some(e);
            }
        }
    }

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
    Ok((stream, sample_rate, 0, shared))
}

fn hydrate_sampled_piano(shared: &Arc<Mutex<EngineShared>>, sample_rate: f32) {
    // Always (re)load when called after a sample-rate change; try_load is cheap if missing.
    if shared.lock().sampled_piano.is_ready() && sample_rate > 0.0 {
        // Reload at new rate so oxisynth matches the device clock.
        let piano = SampledPiano::try_load(sample_rate);
        if piano.is_ready() {
            shared.lock().sampled_piano = piano;
        } else {
            let piano = SampledPiano::ensure_and_load(sample_rate);
            shared.lock().sampled_piano = piano;
        }
    } else {
        let piano = SampledPiano::ensure_and_load(sample_rate);
        shared.lock().sampled_piano = piano;
    }
    let mut bass = SampledBass::try_load(sample_rate);
    bass.set_sample_rate(sample_rate);
    shared.lock().sampled_bass = bass;
}


fn ensure_midi_voice(s: &mut EngineShared, tracks: usize) {
    if s.midi_voice.len() < tracks {
        s.midi_voice.resize(tracks, None);
    }
}

fn play_engine_note(
    s: &mut EngineShared,
    track: usize,
    note: u8,
    velocity: f32,
    kind: InstrumentKind,
    gain: f32,
) {
    s.live.ensure_tracks(track + 1);
    s.mixer.ensure_channels(track + 1);
    if s.track_scratch.len() <= track {
        s.track_scratch.resize(track + 1, 0.0);
    }
    if matches!(kind, InstrumentKind::ElectricBass) && s.sampled_bass.is_ready() {
        let vel = (velocity * gain).clamp(0.03, 1.0);
        s.sampled_bass.note_on(
            track,
            note,
            vel,
            BassArticulation::from_sf_program(kind.default_sf_program()),
        );
        return;
    }
    if s.sampled_piano.is_ready() {
        let vel = (velocity * gain * 1.2).clamp(0.03, 1.0);
        if matches!(kind, InstrumentKind::DrumKit) {
            s.sampled_piano.note_on_drum(track, note, vel);
            return;
        }
        if kind.uses_sf_melodic() {
            let prog = if matches!(kind, InstrumentKind::GrandPiano) {
                0
            } else {
                kind.default_sf_program()
            };
            s.sampled_piano.note_on_melodic(track, prog, note, vel);
            return;
        }
    }
    s.live.note_on(track, note, velocity, kind, gain);
}

fn release_engine_note(s: &mut EngineShared, track: usize, note: u8) {
    if s.sampled_piano.is_ready() {
        s.sampled_piano.note_off_melodic(track, note);
        s.sampled_piano.note_off_drum(note);
    }
    s.sampled_bass.note_off(track, note);
    s.live.note_off(track, note);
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

                    let EngineShared {
                        sequencer,
                        sampled_piano,
                        sampled_bass,
                        live,
                        mixer,
                        record,
                        track_scratch,
                        track_fx,
                        audio_clips,
                        send_matrix,
                        return_indices,
                        clock,
                        midi_voice,
                        ..
                    } = &mut *state;

                    let tempo = clock.tempo_bpm;
                    let sr = clock.sample_rate;

                    // MIDI FX (arpeggiator) clock → live/sampled voices.
                    let n_fx = track_fx.racks.len().max(midi_voice.len());
                    for t in 0..n_fx {
                        let ev = track_fx.midi_tick(t, beat, tempo);
                        if let Some((kind, gain)) = midi_voice.get(t).copied().flatten() {
                            match ev {
                                MidiFxEvent::NoteOn { note, velocity } => {
                                    // Release previous engine note handled by gate offs.
                                    if matches!(kind, InstrumentKind::ElectricBass) && sampled_bass.is_ready() {
                                        let vel = (velocity * gain).clamp(0.03, 1.0);
                                        sampled_bass.note_on(
                                            t,
                                            note,
                                            vel,
                                            BassArticulation::from_sf_program(kind.default_sf_program()),
                                        );
                                    } else if sampled_piano.is_ready() && kind.uses_sf_melodic() {
                                        let vel = (velocity * gain * 1.2).clamp(0.03, 1.0);
                                        let prog = if matches!(kind, InstrumentKind::GrandPiano) {
                                            0
                                        } else {
                                            kind.default_sf_program()
                                        };
                                        sampled_piano.note_on_melodic(t, prog, note, vel);
                                    } else if sampled_piano.is_ready() && matches!(kind, InstrumentKind::DrumKit) {
                                        let vel = (velocity * gain * 1.2).clamp(0.03, 1.0);
                                        sampled_piano.note_on_drum(t, note, vel);
                                    } else {
                                        live.note_on(t, note, velocity, kind, gain);
                                    }
                                }
                                MidiFxEvent::NoteOff { note } => {
                                    if sampled_piano.is_ready() {
                                        sampled_piano.note_off_melodic(t, note);
                                        sampled_piano.note_off_drum(note);
                                    }
                                    sampled_bass.note_off(t, note);
                                    live.note_off(t, note);
                                }
                                MidiFxEvent::None => {}
                            }
                        }
                    }

                    if clock.playing {
                        sequencer.advance_timeline(beat, sampled_piano, sampled_bass);
                    }
                    sequencer.process_tracks(beat, &mut scratch, sampled_piano, sampled_bass);
                    live.mix_into(&mut scratch);
                    audio_clips.mix_into(&mut scratch, tempo, sr);
                    sampled_bass.mix_into(&mut scratch);

                    // SoundFont: each MIDI channel lands in its own track's input,
                    // pre-fader, exactly like any other instrument.
                    let sf_return = sampled_piano.process_tracks(&mut scratch);
                    mixer.ensure_channels(scratch.len());

                    // FX on sources, then sends into returns, then FX on returns.
                    let returns = return_indices.clone();
                    if returns.is_empty() {
                        track_fx.process_tracks(&mut scratch);
                    } else {
                        let n = scratch.len();
                        let source_idxs: Vec<usize> =
                            (0..n).filter(|i| !returns.contains(i)).collect();
                        track_fx.process_indices(&mut scratch, &source_idxs);
                        mixer.apply_sends(&mut scratch, send_matrix);
                        track_fx.process_indices(&mut scratch, &returns);
                    }

                    let (out_l, out_r) = mixer.mix_with_return(&scratch, sf_return);
                    *track_scratch = scratch;
                    let mono = (out_l + out_r) * 0.5;

                    if record.is_recording() {
                        record.push(mono);
                    }

                    let base = frame_idx * ch;
                    for i in 0..ch {
                        let s = if i == 0 {
                            out_l
                        } else if i == 1 {
                            out_r
                        } else {
                            mono
                        };
                        data[base + i] = T::from_sample(s);
                    }
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| AudioError::Stream(e.to_string()))
}
