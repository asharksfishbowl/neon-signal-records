//! Built-in plugin catalog: names, categories and parameter specs.
//!
//! Slot parameters are stored in real units (dB, ms, Hz, ratio…); the UI edits
//! them through [`ParamSpec::to_norm`] / [`ParamSpec::from_norm`] so log-scaled
//! controls (frequency, time, ratio) feel natural on a dial.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamUnit {
    Percent,
    Db,
    Ms,
    Hz,
    Ratio,
    Choice(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy)]
pub struct ParamSpec {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: ParamUnit,
    pub log: bool,
}

impl ParamSpec {
    const fn new(name: &'static str, min: f32, max: f32, default: f32, unit: ParamUnit, log: bool) -> Self {
        Self {
            name,
            min,
            max,
            default,
            unit,
            log,
        }
    }

    pub fn to_norm(&self, v: f32) -> f32 {
        let v = v.clamp(self.min, self.max);
        if self.log && self.min > 0.0 {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        }
    }

    pub fn from_norm(&self, n: f32) -> f32 {
        let n = n.clamp(0.0, 1.0);
        let v = if self.log && self.min > 0.0 {
            self.min * (self.max / self.min).powf(n)
        } else {
            self.min + n * (self.max - self.min)
        };
        match self.unit {
            ParamUnit::Choice(_) => v.round(),
            _ => v,
        }
    }

    pub fn format(&self, v: f32) -> String {
        match self.unit {
            ParamUnit::Percent => format!("{:.0}%", v * 100.0),
            ParamUnit::Db => format!("{v:+.1} dB"),
            ParamUnit::Ms => {
                if v < 10.0 {
                    format!("{v:.1} ms")
                } else {
                    format!("{v:.0} ms")
                }
            }
            ParamUnit::Hz => {
                if v >= 1000.0 {
                    format!("{:.1} kHz", v / 1000.0)
                } else if v < 10.0 {
                    format!("{v:.2} Hz")
                } else {
                    format!("{v:.0} Hz")
                }
            }
            ParamUnit::Ratio => format!("{v:.1}:1"),
            ParamUnit::Choice(opts) => opts
                .get(v.round().max(0.0) as usize)
                .copied()
                .unwrap_or("?")
                .to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PluginInfo {
    /// Engine id stored in projects (stable).
    pub name: &'static str,
    /// Display name in the rack.
    pub label: &'static str,
    pub category: &'static str,
    pub about: &'static str,
    pub params: &'static [ParamSpec],
    /// Shows a gain-reduction meter.
    pub has_meter: bool,
}

use ParamUnit::*;

static CATALOG: &[PluginInfo] = &[
    PluginInfo {
        name: "NSR Compressor",
        label: "Compressor",
        category: "Dynamics",
        about: "Evens out dynamics: signal above Threshold is reduced by Ratio. Attack/Release set how fast it reacts; Makeup restores level; Mix blends dry for parallel compression.",
        params: &[
            ParamSpec::new("Threshold", -60.0, 0.0, -18.0, Db, false),
            ParamSpec::new("Ratio", 1.0, 20.0, 4.0, Ratio, true),
            ParamSpec::new("Attack", 0.1, 100.0, 10.0, Ms, true),
            ParamSpec::new("Release", 10.0, 1000.0, 150.0, Ms, true),
            ParamSpec::new("Knee", 0.0, 12.0, 6.0, Db, false),
            ParamSpec::new("Makeup", 0.0, 24.0, 0.0, Db, false),
            ParamSpec::new("Mix", 0.0, 1.0, 1.0, Percent, false),
        ],
        has_meter: true,
    },
    PluginInfo {
        name: "NSR Limiter",
        label: "Limiter",
        category: "Dynamics",
        about: "Brick-wall peak limiter: drive with Gain, nothing passes Ceiling.",
        params: &[
            ParamSpec::new("Gain", 0.0, 24.0, 0.0, Db, false),
            ParamSpec::new("Ceiling", -12.0, 0.0, -1.0, Db, false),
            ParamSpec::new("Release", 10.0, 500.0, 80.0, Ms, true),
        ],
        has_meter: true,
    },
    PluginInfo {
        name: "NSR EQ Three",
        label: "EQ Three",
        category: "EQ & Filter",
        about: "Low shelf (200 Hz), sweepable mid bell, high shelf (5 kHz).",
        params: &[
            ParamSpec::new("Low", -15.0, 15.0, 0.0, Db, false),
            ParamSpec::new("Mid", -15.0, 15.0, 0.0, Db, false),
            ParamSpec::new("Mid Freq", 200.0, 5000.0, 1000.0, Hz, true),
            ParamSpec::new("High", -15.0, 15.0, 0.0, Db, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Filter",
        label: "Filter",
        category: "EQ & Filter",
        about: "Resonant state-variable filter: low-pass, high-pass or band-pass.",
        params: &[
            ParamSpec::new("Type", 0.0, 2.0, 0.0, Choice(&["Low-pass", "High-pass", "Band-pass"]), false),
            ParamSpec::new("Cutoff", 20.0, 20000.0, 2000.0, Hz, true),
            ParamSpec::new("Resonance", 0.0, 1.0, 0.2, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Reverb",
        label: "Reverb",
        category: "Space",
        about: "Freeverb-style room/hall: Size sets decay, Damp darkens the tail.",
        params: &[
            ParamSpec::new("Size", 0.0, 1.0, 0.55, Percent, false),
            ParamSpec::new("Damp", 0.0, 1.0, 0.5, Percent, false),
            ParamSpec::new("Mix", 0.0, 1.0, 0.28, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Delay",
        label: "Delay",
        category: "Space",
        about: "Echo with feedback; Tone darkens each repeat.",
        params: &[
            ParamSpec::new("Time", 20.0, 1500.0, 375.0, Ms, true),
            ParamSpec::new("Feedback", 0.0, 0.95, 0.35, Percent, false),
            ParamSpec::new("Tone", 0.0, 1.0, 0.6, Percent, false),
            ParamSpec::new("Mix", 0.0, 1.0, 0.25, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Chorus",
        label: "Chorus",
        category: "Modulation",
        about: "Modulated short delay for width and shimmer.",
        params: &[
            ParamSpec::new("Rate", 0.1, 5.0, 0.8, Hz, true),
            ParamSpec::new("Depth", 0.0, 1.0, 0.45, Percent, false),
            ParamSpec::new("Mix", 0.0, 1.0, 0.35, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Soft Clip",
        label: "Saturator",
        category: "Distortion",
        about: "Warm tanh saturation; Output trims the level after drive.",
        params: &[
            ParamSpec::new("Drive", 0.0, 1.0, 0.25, Percent, false),
            ParamSpec::new("Output", -12.0, 6.0, 0.0, Db, false),
            ParamSpec::new("Mix", 0.0, 1.0, 1.0, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Arpeggiator",
        label: "Arpeggiator",
        category: "MIDI FX",
        about: "Holds live notes and plays them as a timed arpeggio through the track instrument. Rate sets step speed; Gate shortens each note; Octaves stacks higher registers.",
        params: &[
            ParamSpec::new("Pattern", 0.0, 4.0, 0.0, Choice(&["Up", "Down", "Up-Down", "As Played", "Random"]), false),
            ParamSpec::new("Rate", 0.0, 3.0, 2.0, Choice(&["1/4", "1/8", "1/16", "1/32"]), false),
            ParamSpec::new("Gate", 0.05, 1.0, 0.7, Percent, false),
            ParamSpec::new("Octaves", 0.0, 2.0, 0.0, Choice(&["1 oct", "+1", "+2"]), false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Phaser",
        label: "Phaser",
        category: "Modulation",
        about: "Swept all-pass notches for that classic whoosh.",
        params: &[
            ParamSpec::new("Rate", 0.05, 8.0, 0.4, Hz, true),
            ParamSpec::new("Depth", 0.0, 1.0, 0.7, Percent, false),
            ParamSpec::new("Feedback", 0.0, 0.9, 0.35, Percent, false),
            ParamSpec::new("Mix", 0.0, 1.0, 0.5, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Flanger",
        label: "Flanger",
        category: "Modulation",
        about: "Short delayed copy with feedback — jet whoosh and metallic comb.",
        params: &[
            ParamSpec::new("Rate", 0.05, 5.0, 0.25, Hz, true),
            ParamSpec::new("Depth", 0.0, 1.0, 0.6, Percent, false),
            ParamSpec::new("Feedback", 0.0, 0.9, 0.4, Percent, false),
            ParamSpec::new("Mix", 0.0, 1.0, 0.45, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Tremolo",
        label: "Tremolo",
        category: "Modulation",
        about: "Amplitude LFO for pulsing volume.",
        params: &[
            ParamSpec::new("Rate", 0.1, 20.0, 4.0, Hz, true),
            ParamSpec::new("Depth", 0.0, 1.0, 0.55, Percent, false),
        ],
        has_meter: false,
    },
    PluginInfo {
        name: "NSR Gain",
        label: "Utility Gain",
        category: "Utility",
        about: "Clean level trim.",
        params: &[ParamSpec::new("Gain", -24.0, 24.0, 0.0, Db, false)],
        has_meter: false,
    },
];

pub fn catalog() -> &'static [PluginInfo] {
    CATALOG
}

pub fn plugin_info(name: &str) -> Option<&'static PluginInfo> {
    CATALOG.iter().find(|p| p.name == name)
}

/// Default `(param, value)` list for a new slot.
pub fn default_params(name: &str) -> Vec<(String, f32)> {
    plugin_info(name)
        .map(|p| p.params.iter().map(|s| (s.name.to_string(), s.default)).collect())
        .unwrap_or_default()
}

pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn lin_to_db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_round_trips() {
        for p in catalog() {
            for s in p.params {
                let n = s.to_norm(s.default);
                let back = s.from_norm(n);
                assert!((back - s.default).abs() < 1e-2 * (s.max - s.min).max(1.0), "{} {}", p.name, s.name);
            }
        }
    }
}
