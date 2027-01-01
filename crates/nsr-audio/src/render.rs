//! Offline bounce — render session scenes to PCM without a sound device.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use std::sync::Arc;

use nsr_core::{Clip, ClipKind, InstrumentKind, Project, Track};

use crate::{
    ClipFeel, ClipPattern, FxSlotSync, Mixer, SessionSequencer, Timeline, TimelineClip,
    TrackFxBank, TransportClock,
};

/// The playable pattern of a MIDI clip on a track. `None` if it has no notes.
/// The track's instrument wins over one stored in the clip.
pub fn clip_pattern(project: &Project, track: &Track, clip: &Clip) -> Option<ClipPattern> {
    if matches!(clip.kind, ClipKind::Empty | ClipKind::Audio) || clip.notes.is_empty() {
        return None;
    }
    let preset = track
        .instrument
        .or(clip.instrument)
        .and_then(|id| project.instrument(id));
    let drums = preset.is_some_and(|p| p.kind == InstrumentKind::DrumKit);
    let shift = |n: u8| {
        if n == 0 {
            0
        } else {
            track.shift_note(n, drums).unwrap_or(0)
        }
    };
    Some(ClipPattern {
        notes: clip.notes.iter().copied().map(shift).collect(),
        poly: clip
            .poly
            .iter()
            .map(|step| step.iter().copied().map(shift).filter(|&n| n != 0).collect())
            .collect(),
        length_beats: clip.length_beats.max(0.25),
        kind: preset.map(|p| p.kind).unwrap_or(InstrumentKind::SineSynth),
        gain: preset.map(|p| p.gain).unwrap_or(0.35),
        drum_program: preset.map(|p| p.drum_program).unwrap_or(0),
        sf_program: preset.map(|p| p.sf_program).unwrap_or(0),
        feel: ClipFeel::from_clip(clip),
    })
}

/// The Arrangement as the sequencer plays it, live or offline.
pub fn project_timeline(project: &Project) -> Timeline {
    let mut clips = Vec::new();
    for region in &project.arrangement.regions {
        let Some(track) = project.tracks.get(region.track) else {
            continue;
        };
        let Some(pattern) = track
            .clips
            .get(region.scene)
            .and_then(|c| clip_pattern(project, track, c))
        else {
            continue;
        };
        clips.push(TimelineClip {
            track: region.track,
            scene: region.scene,
            start: region.start_beats as f64,
            end: region.end_beats() as f64,
            anchor: region.anchor_beats() as f64,
            pattern: Arc::new(ClipPattern {
                length_beats: pattern.length_beats * region.stretch_factor(),
                ..pattern
            }),
        });
    }
    let length = project.arrangement.length_beats as f64;
    Timeline::new(project.tracks.len(), clips, length)
}

/// Collect non-empty clip launches for a scene index.
pub fn launches_for_scene(project: &Project, scene: usize) -> Vec<(usize, ClipPattern)> {
    project
        .tracks
        .iter()
        .enumerate()
        .filter_map(|(ti, track)| {
            let clip = track.clips.get(scene)?;
            Some((ti, clip_pattern(project, track, clip)?))
        })
        .collect()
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
                .map(|(_, p)| p.length_beats)
                .fold(4.0f32, f32::max)
        });

        sequencer.stop_all(&mut sampled, &mut bass);
        let anchor = Some(clock.beat_position);
        for (track, pattern) in launches {
            sequencer.launch_track(track, Arc::new(pattern), anchor);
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

    let song_end = project
        .arrangement
        .content_end()
        .max(project.arrangement.length_beats)
        .max(4.0) as f64;
    let mut song = project.clone();
    song.arrangement.length_beats = song_end as f32;
    sequencer.set_timeline(Some(project_timeline(&song)), sample_rate);

    let fade_beats = 0.08f64;
    while clock.beat_position < song_end {
        sequencer.advance_timeline(clock.beat_position, &mut sampled, &mut bass);
        scratch.fill(0.0);
        sequencer.process_tracks(clock.beat_position, &mut scratch, &mut sampled, &mut bass);
        bass.mix_into(&mut scratch);
        let sf_return = sampled.process_tracks(&mut scratch);
        track_fx.process_tracks(&mut scratch);
        let (l, r) = mixer.mix_with_return(&scratch, sf_return);
        let left = song_end - clock.beat_position;
        let fade_out = (left / fade_beats).clamp(0.0, 1.0) as f32;
        pcm.push((l + r) * 0.5 * fade_out);
        clock.advance(1);
    }

    pcm
}

/// Bounce the project (arrangement when available, else session scenes) to WAV.
pub fn bounce_project_wav(
    project: &Project,
    path: &Path,
    sample_rate: f32,
) -> std::io::Result<usize> {
    bounce_project_wav_mastered(project, path, sample_rate, false)
}

/// WAV bounce, optionally through the mastering chain.
pub fn bounce_project_wav_mastered(
    project: &Project,
    path: &Path,
    sample_rate: f32,
    master: bool,
) -> std::io::Result<usize> {
    let mut pcm = render_project(project, sample_rate);
    if master {
        crate::master::master_pcm(&mut pcm, sample_rate);
    }
    write_wav(path, sample_rate as u32, &pcm)?;
    Ok(pcm.len())
}

/// MP3 bounce, optionally through the mastering chain.
pub fn bounce_project_mp3(
    project: &Project,
    path: &Path,
    sample_rate: f32,
    master: bool,
) -> std::io::Result<usize> {
    let mut pcm = render_project(project, sample_rate);
    if master {
        crate::master::master_pcm(&mut pcm, sample_rate);
    }
    crate::mp3::write_mp3(path, sample_rate as u32, &pcm)?;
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
        let header_rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
        assert_eq!(header_rate, 48_000);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wav_header_follows_the_requested_sample_rate() {
        let mut project = Project::blank();
        project.set_tempo(120.0);
        let sine = project.add_instrument("Sine", InstrumentKind::SineSynth);
        let sine = project.instruments[sine].id;
        project.tracks[0].instrument = Some(sine);
        project.tracks[0].clips[0] = Clip::midi("tone", sine, vec![69; 4], [0; 3]);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        for rate in [44_100.0, 96_000.0] {
            let path = std::env::temp_dir().join(format!("nsr-render-rate-{stamp}-{rate}.wav"));
            let n = bounce_project_wav(&project, &path, rate).unwrap();
            assert!(n > 1000);
            let bytes = std::fs::read(&path).unwrap();
            let header_rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
            assert_eq!(header_rate, rate as u32);
            let _ = std::fs::remove_file(&path);
        }
    }

    #[test]
    fn mastered_mp3_export_writes_a_frame_header() {
        let project = Project::demo();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("nsr-render-test-{stamp}.mp3"));
        let n = bounce_project_mp3(&project, &path, 44_100.0, true).unwrap();
        assert!(n > 1000);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 64);
        assert_eq!(bytes[0], 0xff, "MP3 frames start with a sync word");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn mp3_export_can_write_48khz() {
        let mut project = Project::blank();
        project.set_tempo(120.0);
        let sine = project.add_instrument("Sine", InstrumentKind::SineSynth);
        let sine = project.instruments[sine].id;
        project.tracks[0].instrument = Some(sine);
        project.tracks[0].clips[0] = Clip::midi("tone", sine, vec![69; 4], [0; 3]);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("nsr-render-test-{stamp}-48k.mp3"));
        let n = bounce_project_mp3(&project, &path, 48_000.0, false).unwrap();
        assert!(n > 1000);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes[0], 0xff);
        // MPEG-1 Layer III sample-rate index 1 is 48 kHz.
        assert_eq!((bytes[2] >> 2) & 0b11, 0b01);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn trimmed_region_is_silent_after_its_end() {
        let sr = 8_000.0;
        let mut project = Project::blank();
        project.set_tempo(120.0);
        // Sine preset: needs no SoundFont and stops at once.
        let sine = project.add_instrument("Sine", InstrumentKind::SineSynth);
        let sine = project.instruments[sine].id;
        project.tracks[0].instrument = Some(sine);
        project.tracks[0].clips[0] = Clip::midi("tone", sine, vec![69; 4], [0; 3]);
        let mut region = nsr_core::ArrangementRegion::new(0, 0, 0.0, 4.0, "tone", [0; 3]);
        region.length_beats = 2.0;
        project.arrangement.add_region(region);
        project.arrangement.length_beats = 8.0;
        let pcm = render_arrangement(&project, sr);
        let beat = (sr * 0.5) as usize;
        let energy = |a: usize, b: usize| pcm[a * beat..b * beat].iter().map(|s| s.abs()).sum::<f32>();
        assert!(energy(0, 2) > 1.0);
        assert!(energy(3, 7) < energy(0, 2) * 0.05, "{} vs {}", energy(3, 7), energy(0, 2));
    }
}
