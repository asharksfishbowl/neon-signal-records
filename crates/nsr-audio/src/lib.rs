//! Neon Signal Records — audio engine.
//!
//! Clock, mixer, record buffer, and preset instrument stubs (sine / saw).
//! Uses `cpal` for output when a device is available; otherwise runs in silent stub mode.

mod assets;
mod audio_clip;
mod bass;
mod clock;
mod engine;
mod instruments;
mod levels;
mod live;
mod master;
mod mixer;
mod mp3;
mod piano;
mod record;
mod render;
mod sampled_bass;
mod section;
mod sequencer;
mod sf_piano;
mod track_fx;

pub use assets::{assets_root, bass_samples_dir, soundfonts_dir};
pub use audio_clip::{load_wav_mono, AudioClipPlayer};

pub use clock::TransportClock;
pub use engine::{
    list_output_devices, AudioDeviceInfo, AudioEngine, AudioError, ClipLaunch, EngineStatus,
};
pub use bass::{BassPoly, BassVoice};
pub use instruments::{SawVoice, SineVoice, Voice};
pub use levels::{
    generate_gains_rs, generate_gains_ts, measure_factory_bank, measure_instrument, InstrumentLevel,
    PEAK_CEILING_DB, TARGET_RMS_DB,
};
pub use live::{LivePlay, LiveTrackVoice};
pub use mixer::{MeterLevels, Mixer};
pub use piano::{PianoPoly, PianoVoice};
pub use record::RecordBuffer;
pub use master::{master_pcm, MASTER_CEILING};
pub use mp3::write_mp3;
pub use render::{
    bounce_project_mp3, bounce_project_wav, bounce_project_wav_mastered, clip_pattern,
    launches_for_scene, project_timeline,
    render_arrangement, render_progression, render_project, write_wav,
};
pub use sampled_bass::{BassArticulation, SampledBass};
pub use section::{SectionPoly, SectionVoice};
pub use sequencer::{ClipFeel, ClipPattern, SessionSequencer, Timeline, TimelineClip, TrackClipPlayer};
pub use sf_piano::SampledPiano;
pub use track_fx::{FxSlotSync, TrackFxBank};
