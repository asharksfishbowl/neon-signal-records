//! Export project MIDI clips as a Standard MIDI File (Type 1).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::{ClipKind, InstrumentKind, Project, TrackKind};

const TPQN: u32 = 480; // ticks per quarter note

/// Write a multi-track SMF (.mid) from the project's MIDI clips.
///
/// When the arrangement has regions, those are written in timeline order.
/// Otherwise each non-empty session clip is written scene-by-scene.
pub fn export_project_midi(project: &Project, path: &Path) -> std::io::Result<usize> {
    let bytes = build_smf(project);
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(&bytes)?;
    file.flush()?;
    Ok(bytes.len())
}

/// Build SMF bytes in memory (handy for tests / mobile downloads).
pub fn build_smf(project: &Project) -> Vec<u8> {
    let mut tracks: Vec<Vec<u8>> = Vec::new();

    // Tempo track
    let mut tempo = Vec::new();
    write_vlq(&mut tempo, 0);
    let us_per_quarter = (60_000_000.0 / project.tempo_bpm.max(1.0)).round() as u32;
    tempo.extend_from_slice(&[0xFF, 0x51, 0x03]);
    tempo.push(((us_per_quarter >> 16) & 0xFF) as u8);
    tempo.push(((us_per_quarter >> 8) & 0xFF) as u8);
    tempo.push((us_per_quarter & 0xFF) as u8);
    // Track name
    write_meta_text(&mut tempo, 0, 0x03, &project.name);
    write_end_of_track(&mut tempo, 0);
    tracks.push(tempo);

    let events_by_track = collect_note_events(project);
    for (ti, events) in events_by_track.into_iter().enumerate() {
        if events.is_empty() {
            continue;
        }
        let track = &project.tracks[ti];
        let mut data = Vec::new();
        write_meta_text(&mut data, 0, 0x03, &track.name);

        let channel = midi_channel(project, ti);
        if let Some(prog) = program_for_track(project, ti) {
            write_vlq(&mut data, 0);
            data.push(0xC0 | (channel & 0x0F));
            data.push(prog);
        }

        let mut last_tick = 0u32;
        for ev in events {
            let delta = ev.tick.saturating_sub(last_tick);
            write_vlq(&mut data, delta);
            data.push(ev.status | (channel & 0x0F));
            data.push(ev.note);
            data.push(ev.vel);
            last_tick = ev.tick;
        }
        write_end_of_track(&mut data, 0);
        tracks.push(data);
    }

    encode_smf(&tracks)
}

#[derive(Clone)]
struct MidiEv {
    tick: u32,
    status: u8, // 0x90 note on, 0x80 note off (channel OR'd later)
    note: u8,
    vel: u8,
}

fn collect_note_events(project: &Project) -> Vec<Vec<MidiEv>> {
    let mut out: Vec<Vec<MidiEv>> = project.tracks.iter().map(|_| Vec::new()).collect();

    if !project.arrangement.regions.is_empty() && project.arrangement.length_beats > 0.25 {
        for region in &project.arrangement.regions {
            if region.track >= project.tracks.len() {
                continue;
            }
            let track = &project.tracks[region.track];
            if track.kind != TrackKind::Midi {
                continue;
            }
            let Some(clip) = track.clips.get(region.scene) else {
                continue;
            };
            if clip.kind == ClipKind::Empty || clip.notes.is_empty() {
                continue;
            }
            append_clip_events(
                &mut out[region.track],
                clip,
                region.start_beats,
                region.length_beats,
                region.anchor_beats(),
                region.stretch_factor(),
            );
        }
    } else {
        let mut cursor = 0.0f32;
        for scene in 0..project.scenes.len() {
            let mut scene_len = 4.0f32;
            for (ti, track) in project.tracks.iter().enumerate() {
                if track.kind != TrackKind::Midi {
                    continue;
                }
                let Some(clip) = track.clips.get(scene) else {
                    continue;
                };
                if clip.kind == ClipKind::Empty || clip.notes.is_empty() {
                    continue;
                }
                scene_len = scene_len.max(clip.length_beats);
                append_clip_events(&mut out[ti], clip, cursor, clip.length_beats, cursor, 1.0);
            }
            cursor += scene_len;
        }
    }

    for events in &mut out {
        events.sort_by(|a, b| {
            a.tick
                .cmp(&b.tick)
                .then_with(|| a.status.cmp(&b.status)) // note-offs (0x80) before note-ons (0x90) at same tick
        });
    }
    out
}

/// Write the notes a clip plays between `start_beats` and its end, looping from
/// `anchor_beats` (where step 0 falls) and stretched by `stretch`.
fn append_clip_events(
    events: &mut Vec<MidiEv>,
    clip: &crate::Clip,
    start_beats: f32,
    length_beats: f32,
    anchor_beats: f32,
    stretch: f32,
) {
    let steps = clip.notes.len().max(1);
    let (start, anchor) = (start_beats as f64, anchor_beats as f64);
    let end = start + length_beats.max(0.25) as f64;
    let step_beats = clip.length_beats.max(0.25) as f64 * stretch as f64 / steps as f64;
    let tick = |beat: f64| (beat.max(0.0) * TPQN as f64).round() as u32;

    let mut index = ((start - anchor) / step_beats - 1e-6).ceil() as i64;
    loop {
        let on = anchor + index as f64 * step_beats;
        if on >= end - 1e-6 {
            break;
        }
        let si = index.rem_euclid(steps as i64) as usize;
        index += 1;
        let hits = clip.hits_at(si);
        if hits.is_empty() {
            continue;
        }
        let vel = clip.velocity_at(si).clamp(1, 127);
        let off = (on + clip.hold_at(si) as f64 * step_beats).min(end);
        let on_tick = tick(on);
        let off_tick = tick(off).max(on_tick + TPQN / 16);
        for n in hits {
            events.push(MidiEv { tick: on_tick, status: 0x90, note: n, vel });
            events.push(MidiEv { tick: off_tick, status: 0x80, note: n, vel: 0 });
        }
    }
}

fn midi_channel(project: &Project, track: usize) -> u8 {
    let is_drums = project
        .tracks
        .get(track)
        .and_then(|t| t.instrument)
        .and_then(|id| project.instrument(id))
        .map(|i| i.kind == InstrumentKind::DrumKit)
        .unwrap_or(false);
    if is_drums {
        9 // GM drum channel
    } else {
        let mut ch = (track % 15) as u8;
        if ch >= 9 {
            ch += 1; // skip drum channel
        }
        ch
    }
}

fn program_for_track(project: &Project, track: usize) -> Option<u8> {
    let preset = project
        .tracks
        .get(track)?
        .instrument
        .and_then(|id| project.instrument(id))?;
    if preset.kind == InstrumentKind::DrumKit {
        None
    } else {
        Some(preset.sf_program)
    }
}

fn encode_smf(tracks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes()); // format 1
    out.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    out.extend_from_slice(&(TPQN as u16).to_be_bytes());
    for track in tracks {
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&(track.len() as u32).to_be_bytes());
        out.extend_from_slice(track);
    }
    out
}

fn write_vlq(buf: &mut Vec<u8>, mut value: u32) {
    let mut stack = [0u8; 5];
    let mut n = 0;
    stack[n] = (value & 0x7F) as u8;
    n += 1;
    value >>= 7;
    while value > 0 {
        stack[n] = ((value & 0x7F) as u8) | 0x80;
        n += 1;
        value >>= 7;
    }
    for i in (0..n).rev() {
        buf.push(stack[i]);
    }
}

fn write_meta_text(buf: &mut Vec<u8>, delta: u32, meta: u8, text: &str) {
    write_vlq(buf, delta);
    buf.push(0xFF);
    buf.push(meta);
    let bytes = text.as_bytes();
    write_vlq(buf, bytes.len() as u32);
    buf.extend_from_slice(bytes);
}

fn write_end_of_track(buf: &mut Vec<u8>, delta: u32) {
    write_vlq(buf, delta);
    buf.extend_from_slice(&[0xFF, 0x2F, 0x00]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Project;

    #[test]
    fn demo_exports_valid_smf_header() {
        let project = Project::demo();
        let bytes = build_smf(&project);
        assert!(bytes.len() > 20);
        assert_eq!(&bytes[0..4], b"MThd");
        assert_eq!(&bytes[8..10], &[0x00, 0x01]); // format 1
    }

    fn note_ons(region: crate::ArrangementRegion) -> Vec<(u32, u8)> {
        let mut project = Project::blank();
        let inst = project.tracks[0].instrument.unwrap();
        // Four quarter notes: C D E F.
        project.tracks[0].clips[0] =
            crate::Clip::midi("scale", inst, vec![60, 62, 64, 65], [0; 3]);
        project.arrangement.add_region(region);
        collect_note_events(&project)[0]
            .iter()
            .filter(|e| e.status == 0x90)
            .map(|e| (e.tick / TPQN, e.note))
            .collect()
    }

    #[test]
    fn export_follows_trim_loop_and_stretch() {
        let region = |start, len| crate::ArrangementRegion::new(0, 0, start, len, "r", [0; 3]);
        assert_eq!(
            note_ons(region(4.0, 6.0)),
            vec![(4, 60), (5, 62), (6, 64), (7, 65), (8, 60), (9, 62)],
            "a longer region loops the clip"
        );
        let mut trimmed = region(4.0, 2.0);
        trimmed.offset_beats = 2.0;
        assert_eq!(note_ons(trimmed), vec![(4, 64), (5, 65)]);
        let mut slow = region(0.0, 8.0);
        slow.stretch = 2.0;
        assert_eq!(note_ons(slow), vec![(0, 60), (2, 62), (4, 64), (6, 65)]);
    }
}
