//! Per-track device-rack FX chains running on the audio thread.

use nsr_plugins::{MidiFxEvent, PluginHost};

/// Snapshot of one plugin slot for syncing UI → audio.
#[derive(Debug, Clone)]
pub struct FxSlotSync {
    pub name: String,
    pub bypassed: bool,
    pub params: Vec<(String, f32)>,
}

/// One track’s realtime FX rack (owned by the audio engine).
pub struct TrackFxRack {
    host: PluginHost,
    /// Parallel bypass flags matching host instance order.
    bypassed: Vec<bool>,
    /// Plugin names currently loaded (detect rebuild vs param-only sync).
    loaded_names: Vec<String>,
}

impl std::fmt::Debug for TrackFxRack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackFxRack")
            .field("plugins", &self.host.len())
            .field("bypassed", &self.bypassed)
            .finish()
    }
}

impl TrackFxRack {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            host: PluginHost::new(sample_rate),
            bypassed: Vec::new(),
            loaded_names: Vec::new(),
        }
    }

    pub fn sync_slots(&mut self, sample_rate: f32, slots: &[FxSlotSync]) {
        let names: Vec<String> = slots.iter().map(|s| s.name.clone()).collect();
        let structure_changed = names != self.loaded_names;
        if structure_changed {
            self.host = PluginHost::new(sample_rate);
            self.bypassed.clear();
            self.loaded_names.clear();
            for slot in slots {
                // Unknown plugins become a 0 dB passthrough so slot indices stay aligned.
                if self.host.load(&slot.name).is_err() {
                    let _ = self.host.load("NSR Gain");
                }
                self.bypassed.push(slot.bypassed);
                self.loaded_names.push(slot.name.clone());
            }
        } else {
            self.bypassed.clear();
            for slot in slots {
                self.bypassed.push(slot.bypassed);
            }
        }

        for (i, slot) in slots.iter().enumerate() {
            if let Some(p) = self.host.get_mut(i) {
                for (k, v) in &slot.params {
                    p.set_param(k, *v);
                }
            }
        }
    }

    /// Gain reduction (dB) per slot, in rack order.
    pub fn meters(&self) -> Vec<f32> {
        (0..self.host.len())
            .map(|i| self.host.get(i).map(|p| p.meter()).unwrap_or(0.0))
            .collect()
    }


    pub fn has_midi_fx(&self) -> bool {
        (0..self.host.len()).any(|i| {
            !self.bypassed.get(i).copied().unwrap_or(false)
                && self.host.get(i).map(|p| p.is_midi_fx()).unwrap_or(false)
        })
    }

    pub fn midi_note_on(&mut self, note: u8, velocity: f32) {
        for i in 0..self.host.len() {
            if self.bypassed.get(i).copied().unwrap_or(false) {
                continue;
            }
            if let Some(p) = self.host.get_mut(i) {
                if p.is_midi_fx() {
                    p.midi_note_on(note, velocity);
                }
            }
        }
    }

    pub fn midi_note_off(&mut self, note: u8) {
        for i in 0..self.host.len() {
            if self.bypassed.get(i).copied().unwrap_or(false) {
                continue;
            }
            if let Some(p) = self.host.get_mut(i) {
                if p.is_midi_fx() {
                    p.midi_note_off(note);
                }
            }
        }
    }

    pub fn midi_tick(&mut self, beat: f64, tempo_bpm: f32) -> MidiFxEvent {
        for i in 0..self.host.len() {
            if self.bypassed.get(i).copied().unwrap_or(false) {
                continue;
            }
            if let Some(p) = self.host.get_mut(i) {
                if p.is_midi_fx() {
                    let ev = p.midi_tick(beat, tempo_bpm);
                    if ev != MidiFxEvent::None {
                        return ev;
                    }
                }
            }
        }
        MidiFxEvent::None
    }

    /// Process a mono frame (single sample) through the rack.
    pub fn process_sample(&mut self, sample: f32) -> f32 {
        if self.host.is_empty() {
            return sample;
        }
        let mut buf = [sample];
        for i in 0..self.host.len() {
            if self.bypassed.get(i).copied().unwrap_or(false) {
                continue;
            }
            if let Some(p) = self.host.get_mut(i) {
                p.process(&mut buf);
            }
        }
        buf[0]
    }
}

/// Bank of per-track FX racks.
#[derive(Debug)]
pub struct TrackFxBank {
    pub racks: Vec<TrackFxRack>,
    sample_rate: f32,
}

impl TrackFxBank {
    pub fn new(tracks: usize, sample_rate: f32) -> Self {
        Self {
            racks: (0..tracks).map(|_| TrackFxRack::new(sample_rate)).collect(),
            sample_rate,
        }
    }

    pub fn ensure_tracks(&mut self, n: usize) {
        while self.racks.len() < n {
            self.racks.push(TrackFxRack::new(self.sample_rate));
        }
    }

    pub fn sync(&mut self, racks: &[Vec<FxSlotSync>]) {
        self.ensure_tracks(racks.len());
        for (i, slots) in racks.iter().enumerate() {
            if let Some(rack) = self.racks.get_mut(i) {
                rack.sync_slots(self.sample_rate, slots);
            }
        }
    }

    pub fn meters(&self, track: usize) -> Vec<f32> {
        self.racks.get(track).map(|r| r.meters()).unwrap_or_default()
    }


    pub fn has_midi_fx(&self, track: usize) -> bool {
        self.racks.get(track).map(|r| r.has_midi_fx()).unwrap_or(false)
    }

    pub fn midi_note_on(&mut self, track: usize, note: u8, velocity: f32) {
        self.ensure_tracks(track + 1);
        if let Some(r) = self.racks.get_mut(track) {
            r.midi_note_on(note, velocity);
        }
    }

    pub fn midi_note_off(&mut self, track: usize, note: u8) {
        if let Some(r) = self.racks.get_mut(track) {
            r.midi_note_off(note);
        }
    }

    pub fn midi_tick(&mut self, track: usize, beat: f64, tempo_bpm: f32) -> MidiFxEvent {
        self.racks
            .get_mut(track)
            .map(|r| r.midi_tick(beat, tempo_bpm))
            .unwrap_or(MidiFxEvent::None)
    }

    pub fn process_tracks(&mut self, samples: &mut [f32]) {
        self.ensure_tracks(samples.len());
        for (i, s) in samples.iter_mut().enumerate() {
            if let Some(rack) = self.racks.get_mut(i) {
                *s = rack.process_sample(*s);
            }
        }
    }

    pub fn process_indices(&mut self, samples: &mut [f32], indices: &[usize]) {
        self.ensure_tracks(samples.len());
        for &i in indices {
            if let (Some(s), Some(rack)) = (samples.get_mut(i), self.racks.get_mut(i)) {
                *s = rack.process_sample(*s);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_plugin_changes_the_track_level() {
        let mut rack = TrackFxRack::new(48_000.0);
        rack.sync_slots(
            48_000.0,
            &[FxSlotSync {
                name: "NSR Gain".into(),
                bypassed: false,
                params: vec![("Gain".into(), -12.0)],
            }],
        );
        let out = rack.process_sample(0.5);
        let expect = 0.5 * 10f32.powf(-12.0 / 20.0);
        assert!(
            (out - expect).abs() < 0.01,
            "gain plugin should drop the sample, got {out} expected {expect}"
        );

        rack.sync_slots(
            48_000.0,
            &[FxSlotSync {
                name: "NSR Gain".into(),
                bypassed: false,
                params: vec![("Gain".into(), 0.0)],
            }],
        );
        let unity = rack.process_sample(0.5);
        assert!((unity - 0.5).abs() < 0.01, "unity gain drifted to {unity}");
    }
}
