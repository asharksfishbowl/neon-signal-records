//! Offline bounce — render session scenes to PCM without a sound device.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use nsr_core::{ClipKind, InstrumentKind, Project};

use crate::{ClipFeel, FxSlotSync, Mixer, SessionSequencer, TrackFxBank, TransportClock};

/// One clip to feed into the offline sequencer.
#[derive(Debug, Clone)]
pub struct RenderLaunch {
    pub track: usize,
    pub notes: Vec<u8>,
    pub poly: Vec<Vec<u8>>,
    pub length_beats: f32,
    pub kind: InstrumentKind,
    pub gain: f32,
    pub drum_program: u8,
    pub sf_program: u8,
    pub feel: ClipFeel,
}

/// Collect non-empty clip launches for a scene index.
pub fn launches_for_scene(project: &Project, scene: usize) -> Vec<RenderLaunch> {
    let mut out = Vec::new();
    for (ti, track) in project.tracks.iter().enumerate() {
        let Some(clip) = track.clips.get(scene) else {
            continue;
        };
        if clip.kind == ClipKind::Empty || clip.notes.is_empty() {
            continue;
        }
        let preset = clip
            .instrument
            .or(track.instrument)
            .and_then(|id| project.instrument(id));
        out.push(RenderLaunch {
            track: ti,
            notes: clip.notes.clone(),
            poly: clip.poly.clone(),
            length_beats: clip.length_beats.max(0.25),
            kind: preset.map(|p| p.kind).unwrap_or(InstrumentKind::SineSynth),
            gain: preset.map(|p| p.gain).unwrap_or(0.35),
            drum_program: preset.map(|p| p.drum_program).unwrap_or(0),
            sf_program: preset.map(|p| p.sf_program).unwrap_or(0),
            feel: ClipFeel::from_clip(clip, None),
        });
    }
    out
}

/// Render `scene_count` scenes in order, each for `beats_per_scene` beats (or the
/// longest clip length in that scene when `beats_per_scene` is `None`).
pub fn render_progression(
    project: &Project,
    sample_rate: f32,
    beats_per_scene: Option<f32>,
) -> Vec<f32> {
    let tracks = project.tracks.len().max(1);
    let mut clock = TransportClock::new(project.tempo_bpm, sample_rate);
    let mut sequencer = SessionSequencer::new(tracks, sample_rate);
    let mut mixer = Mixer::new(tracks);
    let mut track_fx = TrackFxBank::new(tracks, sample_rate);
    let racks: Vec<Vec<FxSlotSync>> = project
        .tracks
        .iter()
        .map(|t| {
            t.device_rack
                .iter()
                .map(|slot| FxSlotSync {
                    name: slot.plugin.name.clone(),
                    bypassed: slot.bypassed,
                    params: slot.params.clone(),
                })
                .collect()
        })
        .collect();
    track_fx.sync(&racks);

    let any_solo = project.tracks.iter().any(|t| t.solo);
    for (i, t) in project.tracks.iter().enumerate() {
        let muted = t.muted || (any_solo && !t.solo);
        mixer.set_channel_level(i, t.volume, muted);
        mixer.set_channel_pan(i, t.controls.pan);
    }
    mixer.set_master(project.master_volume);

    let mut sampled = crate::SampledPiano::try_load(sample_rate);
    let mut bass = crate::SampledBass::try_load(sample_rate);
    let mut scratch = vec![0.0f32; tracks];
    let mut pcm = Vec::new();

    clock.playing = true;

    for scene in 0..project.scenes.len() {
        let launches = launches_for_scene(project, scene);
        if launches.is_empty() {
            continue;
        }

        let scene_beats = beats_per_scene.unwrap_or_else(|| {
            launches
                .iter()
                .map(|l| l.length_beats)
                .fold(4.0f32, f32::max)
        });

        sequencer.stop_all(&mut sampled, &mut bass);
        for launch in &launches {
            sequencer.ensure_tracks(launch.track + 1, sample_rate);
            sequencer.launch_track(
                launch.track,
                launch.notes.clone(),
                launch.poly.clone(),
                launch.length_beats,
                launch.kind,
                launch.gain,
                launch.drum_program,
                launch.sf_program,
                ClipFeel {
                    anchor_beat: Some(clock.beat_position),
                    ..launch.feel.clone()
                },
            );
        }

        let scene_start = clock.beat_position;
        let scene_end = scene_start + scene_beats as f64;
        let fade_beats = 0.125f64;

        while clock.beat_position < scene_end {
            clock.advance(1);
            scratch.fill(0.0);
            sequencer.process_tracks(clock.beat_position, &mut scratch, &mut sampled, &mut bass);
            bass.mix_into(&mut scratch);
            let sf_return = sampled.process_tracks(&mut scratch);
            // Device Rack FX per track (before mixer), matching the realtime callback.
            track_fx.process_tracks(&mut scratch);
            let (l, r) = mixer.mix_with_return(&scratch, sf_return);
            let mono = (l + r) * 0.5;

            // Short edge fades so scene cuts aren't clicks.
            let into = clock.beat_position - scene_start;
            let left = scene_end - clock.beat_position;
            let fade_in = (into / fade_beats).clamp(0.0, 1.0) as f32;
            let fade_out = (left / fade_beats).clamp(0.0, 1.0) as f32;
            pcm.push(mono * fade_in * fade_out);
        }
    }

    pcm
}

/// Write mono f32 samples as 16-bit PCM WAV.
pub fn write_wav(path: &Path, sample_rate: u32, samples: &[f32]) -> std::io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * u32::from(channels) * u32::from(bits_per_sample) / 8;
    let block_align = channels * bits_per_sample / 8;
    let data_len = (samples.len() * 2) as u32;
    let riff_chunk_size = 36 + data_len;

    file.write_all(b"RIFF")?;
    file.write_all(&riff_chunk_size.to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?; // PCM fmt chunk size
    file.write_all(&1u16.to_le_bytes())?; // audio format = PCM
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits_per_sample.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_len.to_le_bytes())?;

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let i = (clamped * i16::MAX as f32).round() as i16;
        file.write_all(&i.to_le_bytes())?;
    }
    file.flush()?;
    Ok(())
}

/// Offline bounce that prefers the Arrangement timeline when present.
pub fn render_project(project: &Project, sample_rate: f32) -> Vec<f32> {
    if !project.arrangement.regions.is_empty() && project.arrangement.length_beats > 0.25 {
        render_arrangement(project, sample_rate)
    } else {
        render_progression(project, sample_rate, None)
    }
}

/// Render the Arrangement timeline (song form) to mono PCM.
pub fn render_arrangement(project: &Project, sample_rate: f32) -> Vec<f32> {
    let tracks = project.tracks.len().max(1);
    let mut clock = TransportClock::new(project.tempo_bpm, sample_rate);
    let mut sequencer = SessionSequencer::new(tracks, sample_rate);
    let mut mixer = Mixer::new(tracks);
    let mut track_fx = TrackFxBank::new(tracks, sample_rate);
    let racks: Vec<Vec<FxSlotSync>> = project
        .tracks
        .iter()
        .map(|t| {
            t.device_rack
                .iter()
                .map(|slot| FxSlotSync {
                    name: slot.plugin.name.clone(),
                    bypassed: slot.bypassed,
                    params: slot.params.clone(),
                })
                .collect()
        })
        .collect();
    track_fx.sync(&racks);

    let any_solo = project.tracks.iter().any(|t| t.solo);
    for (i, t) in project.tracks.iter().enumerate() {
        let muted = t.muted || (any_solo && !t.solo);
        mixer.set_channel_level(i, t.volume, muted);
        mixer.set_channel_pan(i, t.controls.pan);
    }
    mixer.set_master(project.master_volume);

    let mut sampled = crate::SampledPiano::try_load(sample_rate);
    let mut bass = crate::SampledBass::try_load(sample_rate);
    let mut scratch = vec![0.0f32; tracks];
    let mut pcm = Vec::new();
    clock.playing = true;

    // Boundary beats: every region start + song end.
    let mut bounds: Vec<f32> = project
        .arrangement
        .regions
        .iter()
        .map(|r| r.start_beats)
        .collect();
    let song_end = project
        .arrangement
        .regions
        .iter()
        .map(|r| r.end_beats())
        .fold(project.arrangement.length_beats, f32::max)
        .max(4.0);
    bounds.push(0.0);
    bounds.push(song_end);
    bounds.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    bounds.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    for w in bounds.windows(2) {
        let start = w[0];
        let end = w[1];
        let dur = end - start;
        if dur < 1e-4 {
            continue;
        }

        // Launch every region active at this window start.
        sequencer.stop_all(&mut sampled, &mut bass);
        let mut any = false;
        for region in &project.arrangement.regions {
            if region.start_beats > start + 1e-4 || region.end_beats() <= start + 1e-4 {
                continue;
            }
            let Some(track) = project.tracks.get(region.track) else {
                continue;
            };
            let Some(clip) = track.clips.get(region.scene) else {
                continue;
            };
            if clip.kind == ClipKind::Empty || clip.notes.is_empty() {
                continue;
            }
            let preset = clip
                .instrument
                .or(track.instrument)
                .and_then(|id| project.instrument(id));
            // Offset into the clip so mid-region windows stay in sync.
            let into = (start - region.start_beats).max(0.0);
            sequencer.ensure_tracks(region.track + 1, sample_rate);
            sequencer.launch_track(
                region.track,
                clip.notes.clone(),
                clip.poly.clone(),
                clip.length_beats.max(0.25),
                preset.map(|p| p.kind).unwrap_or(InstrumentKind::SineSynth),
                preset.map(|p| p.gain).unwrap_or(0.35),
                preset.map(|p| p.drum_program).unwrap_or(0),
                preset.map(|p| p.sf_program).unwrap_or(0),
                ClipFeel::from_clip(clip, Some(clock.beat_position - into as f64)),
            );
            any = true;
        }
        if !any {
            // Keep timeline length even through silence.
            let samples = ((dur as f64) * (60.0 / project.tempo_bpm as f64) * sample_rate as f64)
                .round() as usize;
            for _ in 0..samples {
                clock.advance(1);
                pcm.push(0.0);
            }
            continue;
        }

        let scene_start = clock.beat_position;
        let scene_end = scene_start + dur as f64;
        let fade_beats = 0.08f64;
        while clock.beat_position < scene_end {
            clock.advance(1);
            scratch.fill(0.0);
            sequencer.process_tracks(clock.beat_position, &mut scratch, &mut sampled, &mut bass);
            bass.mix_into(&mut scratch);
            let sf_return = sampled.process_tracks(&mut scratch);
            track_fx.process_tracks(&mut scratch);
            let (l, r) = mixer.mix_with_return(&scratch, sf_return);
            let mono = (l + r) * 0.5;
            let into = clock.beat_position - scene_start;
            let left = scene_end - clock.beat_position;
            let fade_in = (into / fade_beats).clamp(0.0, 1.0) as f32;
            let fade_out = (left / fade_beats).clamp(0.0, 1.0) as f32;
            pcm.push(mono * fade_in * fade_out);
        }
    }

    pcm
}

/// Bounce the project (arrangement when available, else session scenes) to WAV.
pub fn bounce_project_wav(
    project: &Project,
    path: &Path,
    sample_rate: f32,
) -> std::io::Result<usize> {
    let pcm = render_project(project, sample_rate);
    write_wav(path, sample_rate as u32, &pcm)?;
    Ok(pcm.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn demo_progression_has_energy() {
        let project = Project::demo();
        let pcm = render_progression(&project, 48_000.0, Some(2.0));
        assert!(!pcm.is_empty());
        let energy: f32 = pcm.iter().map(|s| s.abs()).sum();
        assert!(energy > 1.0, "expected audible energy, got {energy}");
    }

    #[test]
    fn writes_readable_wav_header() {
        let project = Project::demo();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("nsr-render-test-{stamp}.wav"));
        let n = bounce_project_wav(&project, &path, 48_000.0).unwrap();
        assert!(n > 1000);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        let _ = std::fs::remove_file(&path);
    }
}
