/// Circular-ish record buffer stub for armed tracks.
#[derive(Debug, Clone)]
pub struct RecordBuffer {
    samples: Vec<f32>,
    capacity: usize,
    write_pos: usize,
    recording: bool,
}

impl RecordBuffer {
    pub fn new(capacity_samples: usize) -> Self {
        Self {
            samples: vec![0.0; capacity_samples],
            capacity: capacity_samples,
            write_pos: 0,
            recording: false,
        }
    }

    pub fn start(&mut self) {
        self.recording = true;
        self.write_pos = 0;
        self.samples.fill(0.0);
    }

    pub fn stop(&mut self) {
        self.recording = false;
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn push(&mut self, sample: f32) {
        if !self.recording || self.capacity == 0 {
            return;
        }
        self.samples[self.write_pos % self.capacity] = sample;
        self.write_pos += 1;
    }

    pub fn len_written(&self) -> usize {
        self.write_pos.min(self.capacity)
    }

    pub fn as_slice(&self) -> &[f32] {
        let n = self.len_written();
        &self.samples[..n]
    }
}
