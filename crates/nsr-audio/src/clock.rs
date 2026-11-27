/// Musical transport clock (beats / samples).
#[derive(Debug, Clone)]
pub struct TransportClock {
    pub tempo_bpm: f32,
    pub sample_rate: f32,
    pub playing: bool,
    /// Position in beats from project start.
    pub beat_position: f64,
    sample_counter: u64,
}

impl TransportClock {
    pub fn new(tempo_bpm: f32, sample_rate: f32) -> Self {
        Self {
            tempo_bpm,
            sample_rate,
            playing: false,
            beat_position: 0.0,
            sample_counter: 0,
        }
    }

    pub fn beats_per_sample(&self) -> f64 {
        (self.tempo_bpm as f64 / 60.0) / self.sample_rate as f64
    }

    pub fn advance(&mut self, frames: usize) {
        if !self.playing {
            return;
        }
        self.sample_counter += frames as u64;
        self.beat_position += frames as f64 * self.beats_per_sample();
    }

    pub fn reset(&mut self) {
        self.beat_position = 0.0;
        self.sample_counter = 0;
        self.playing = false;
    }

    pub fn set_tempo(&mut self, bpm: f32) {
        self.tempo_bpm = bpm.clamp(40.0, 300.0);
    }
}
