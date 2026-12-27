//! Authentic-ish drum grooves on a **1-bar × 16 sixteenth-note** grid.
//!
//! Sources (step indices 0–15 = 1 e & a 2 e & a 3 e & a 4 e & a):
//! - NNAud.io / common producer grids (house, boom-bap, trap, one-drop, dembow)
//! - Son clave 3-2 / 2-3 & bossa rim (Toussaint / Latin drum refs)
//! - Arabic iqaʿ maqsum (dum–tek) approximations on kit
//! - Balkan aksak mapped as accent skeleton on 16ths

use crate::styles::{GenerateStyle, GrooveFamily};

/// GM percussion (FluidR3 / channel 10).
pub(crate) const KICK: u8 = 36;
pub(crate) const RIM: u8 = 37;
pub(crate) const SNARE: u8 = 38;
pub(crate) const CLAP: u8 = 39;
pub(crate) const TOM_L: u8 = 45;
pub(crate) const TOM_M: u8 = 47;
pub(crate) const TOM_H: u8 = 50;
pub(crate) const HAT_C: u8 = 42;
pub(crate) const HAT_O: u8 = 46;
pub(crate) const CRASH: u8 = 49;
pub(crate) const RIDE: u8 = 51;
const CHINA: u8 = 52;
const RIDE_BELL: u8 = 53;
const CONGA_H: u8 = 62;
const CONGA_L: u8 = 64;
const TIMBALE: u8 = 65;
const AGOGO: u8 = 67;
const MARACAS: u8 = 70;
const CLAVE: u8 = 75;
const WOOD: u8 = 76;

fn push(step: &mut Vec<u8>, note: u8) {
    if note != 0 && !step.contains(&note) {
        step.push(note);
    }
}

fn hits(g: &mut [Vec<u8>; 16], note: u8, steps: &[usize]) {
    for &i in steps {
        if i < 16 {
            push(&mut g[i], note);
        }
    }
}

/// `bar` is 0-based scene/bar index — used for 2-bar clave direction.
pub fn groove_bar(
    style: GenerateStyle,
    bar: usize,
    seed: &mut u32,
    wild: f32,
) -> [Vec<u8>; 16] {
    let mut g: [Vec<u8>; 16] = std::array::from_fn(|_| Vec::new());
    let family = style.family();
    let wild = wild.clamp(0.0, 1.0);

    let label = style.label();
    if label.contains("Percussive Metal") {
        // Double-kick chatter, china accents, toms and extra percussion under drop-tuned chugs.
        hits(&mut g, KICK, &[0, 1, 2, 4, 5, 8, 9, 10, 12, 13]);
        if label.contains("Drive") {
            hits(&mut g, KICK, &[3, 6, 7, 11, 14, 15]);
        }
        hits(&mut g, SNARE, &[4, 12]);
        hits(&mut g, HAT_C, &[0, 2, 6, 8, 10, 14]);
        push(&mut g[0], CHINA);
        hits(&mut g, TOM_H, &[6]);
        hits(&mut g, TOM_L, &[14]);
        hits(&mut g, CONGA_H, &[3, 11]);
        hits(&mut g, TIMBALE, &[7, 15]);
        if bar % 2 == 1 {
            hits(&mut g, TOM_M, &[13, 15]);
        }
        if wild > 0.3 {
            push(&mut g[11], SNARE);
        }
        return g;
    }
    if label.contains("Modal Alt Metal") {
        // Punk-metal drive with a stop on the last two sixteenths of odd bars.
        hits(&mut g, KICK, &[0, 6, 8, 10]);
        if label.contains("Drive") {
            hits(&mut g, KICK, &[3, 11, 14]);
        }
        hits(&mut g, SNARE, &[4, 12]);
        hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12]);
        if bar % 2 == 0 {
            push(&mut g[14], HAT_O);
        } else {
            // Stop-start: leave the turnaround empty so the next downbeat hits harder.
            g[14].clear();
            g[15].clear();
        }
        if rng(seed) < 0.45 {
            push(&mut g[0], CRASH);
        }
        return g;
    }
    if label.contains("Nu Metal") || label.contains("Alt Metal") || label.contains("Rap Metal") {
        // Syncopated kick, backbeat (or half-time snare), 8th hats — hip-hop pocket under down-tuned riffs.
        hits(&mut g, KICK, &[0, 3, 6, 10]);
        if label.contains("Rap") || rng(seed) < 0.35 {
            push(&mut g[7], KICK);
            push(&mut g[14], KICK);
        }
        if label.contains("Groove") || rng(seed) < 0.4 {
            hits(&mut g, SNARE, &[8]);
        } else {
            hits(&mut g, SNARE, &[4, 12]);
        }
        hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
        if wild > 0.25 {
            push(&mut g[15], HAT_O);
        }
        if rng(seed) < 0.4 {
            push(&mut g[0], CRASH);
        }
        return g;
    }
    if label.contains("Djent") || label == "Modern Metal" {
        // Tight 16th hats, syncopated kick grouping (3+3+2), snare on 2 and 4.
        hits(&mut g, KICK, &[0, 3, 6, 10, 13]);
        if label.contains("Prog") {
            hits(&mut g, KICK, &[1, 8]);
        } else if label == "Modern Metal" && rng(seed) < 0.5 {
            hits(&mut g, KICK, &[2, 8, 14]);
        }
        hits(&mut g, SNARE, &[4, 12]);
        for i in 0..16 {
            push(&mut g[i], HAT_C);
        }
        if rng(seed) < 0.35 {
            push(&mut g[0], CRASH);
        }
        return g;
    }

    match family {
        GrooveFamily::FourOnFloor | GrooveFamily::Disco | GrooveFamily::Trance => {
            // Kick every quarter; clap 2 & 4; open hats on offbeat 8ths.
            hits(&mut g, KICK, &[0, 4, 8, 12]);
            hits(&mut g, CLAP, &[4, 12]);
            hits(&mut g, HAT_O, &[2, 6, 10, 14]);
            if wild > 0.35 {
                hits(&mut g, HAT_C, &[1, 3, 5, 7, 9, 11, 13, 15]);
            }
        }
        GrooveFamily::Techno => {
            hits(&mut g, KICK, &[0, 4, 8, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            hits(&mut g, HAT_O, &[2, 6, 10, 14]);
            if rng(seed) < 0.4 {
                hits(&mut g, RIM, &[6, 14]);
            }
        }
        GrooveFamily::BoomBap => {
            // Kick 1, a-of-2, &-of-3; snare 2 & 4; 8th hats. Swing implied by pocket.
            match rng_usize(seed, 3) {
                0 => hits(&mut g, KICK, &[0, 7, 10]),
                1 => hits(&mut g, KICK, &[0, 6, 10]),
                _ => hits(&mut g, KICK, &[0, 7, 8, 10]),
            }
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            if wild > 0.3 {
                push(&mut g[15], HAT_O);
                if rng(seed) < 0.4 {
                    push(&mut g[11], RIM); // ghost
                }
            }
        }
        GrooveFamily::Trap => {
            // Half-time snare on 3; sparse kicks; busy hats.
            hits(&mut g, KICK, &[0, 7, 14]);
            hits(&mut g, SNARE, &[8]);
            for i in 0..16 {
                push(&mut g[i], HAT_C);
            }
            // End-of-bar hat roll feel (extra open).
            hits(&mut g, HAT_O, &[13, 14, 15]);
            if rng(seed) < 0.35 {
                push(&mut g[3], KICK);
            }
        }
        GrooveFamily::Rock | GrooveFamily::Metal => {
            hits(&mut g, KICK, &[0, 8]);
            if family == GrooveFamily::Metal || rng(seed) < 0.5 {
                hits(&mut g, KICK, &[0, 4, 8, 12]);
            }
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            if rng(seed) < 0.45 {
                push(&mut g[0], CRASH);
            }
            if family == GrooveFamily::Metal && rng(seed) < 0.4 {
                hits(&mut g, KICK, &[2, 6, 10, 14]);
            }
        }
        GrooveFamily::Country => {
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            hits(&mut g, RIM, &[4, 12]);
        }
        GrooveFamily::Funk => {
            hits(&mut g, KICK, &[0, 6, 10]);
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 3, 4, 6, 8, 10, 11, 12, 14]);
            push(&mut g[7], HAT_O);
            if wild > 0.25 {
                push(&mut g[9], RIM);
            }
        }
        GrooveFamily::Breakbeat => {
            match rng_usize(seed, 2) {
                0 => {
                    hits(&mut g, KICK, &[0, 2, 7, 8, 10]);
                    hits(&mut g, SNARE, &[4, 12]);
                }
                _ => {
                    hits(&mut g, KICK, &[0, 3, 6, 10]);
                    hits(&mut g, SNARE, &[4, 7, 12]);
                }
            }
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            if rng(seed) < 0.5 {
                hits(&mut g, TOM_L, &[13]);
                hits(&mut g, TOM_M, &[14]);
                hits(&mut g, TOM_H, &[15]);
            }
        }
        GrooveFamily::DnB => {
            // Amen-ish: kick 1 + late; snare 2 & 4.
            hits(&mut g, KICK, &[0, 10]);
            hits(&mut g, SNARE, &[4, 12]);
            if rng(seed) < 0.5 {
                push(&mut g[6], KICK);
            }
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            hits(&mut g, HAT_O, &[7, 15]);
        }
        GrooveFamily::Ambient => {
            hits(&mut g, KICK, &[0]);
            hits(&mut g, HAT_O, &[0, 8]);
            if rng(seed) < 0.4 {
                push(&mut g[8], RIDE);
            }
        }
        GrooveFamily::JazzSwing => {
            // Ride: ding-dinga-ding on swing skeleton (approx on 16ths).
            hits(&mut g, RIDE, &[0, 3, 4, 7, 8, 11, 12, 15]);
            hits(&mut g, KICK, &[0, 10]);
            hits(&mut g, RIM, &[4, 12]);
            if rng(seed) < 0.45 {
                push(&mut g[4], RIDE_BELL);
            }
            if wild > 0.3 {
                push(&mut g[14], HAT_C);
            }
        }
        GrooveFamily::Blues => {
            // Shuffle pocket: kick 1 & "a" of 2; snare 2 & 4; swung hats.
            hits(&mut g, KICK, &[0, 6]);
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 3, 4, 7, 8, 11, 12, 15]);
        }
        GrooveFamily::OneDrop => {
            // Nothing on 1; kick+rim together on beat 3; skank on offbeats.
            hits(&mut g, KICK, &[8]);
            hits(&mut g, RIM, &[8]);
            hits(&mut g, HAT_C, &[2, 6, 10, 14]);
            if wild > 0.35 {
                hits(&mut g, HAT_C, &[0, 4, 8, 12]);
            }
        }
        GrooveFamily::Ska => {
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, SNARE, &[4, 12]);
            // Offbeat skank (the ska guitar).
            hits(&mut g, HAT_C, &[2, 6, 10, 14]);
            hits(&mut g, RIM, &[2, 6, 10, 14]);
        }
        GrooveFamily::Clave32 => {
            // Son clave 3-2 across two bars (bar even = 3-side, odd = 2-side).
            if bar % 2 == 0 {
                hits(&mut g, CLAVE, &[0, 6, 12]); // 1, &, 4
                hits(&mut g, KICK, &[0, 8]);
            } else {
                hits(&mut g, CLAVE, &[4, 8]); // 2, 3
                hits(&mut g, KICK, &[0, 8]);
            }
            hits(&mut g, CONGA_H, &[4]); // tumbao slap on 2
            hits(&mut g, CONGA_L, &[12, 14]); // open on 4 &
            hits(&mut g, HAT_C, &[0, 4, 8, 12]);
            hits(&mut g, RIDE_BELL, &[0, 8]);
        }
        GrooveFamily::Clave23 => {
            if bar % 2 == 0 {
                hits(&mut g, CLAVE, &[4, 8]);
            } else {
                hits(&mut g, CLAVE, &[0, 6, 12]);
            }
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, CONGA_H, &[4]);
            hits(&mut g, CONGA_L, &[12, 14]);
            hits(&mut g, HAT_C, &[0, 4, 8, 12]);
        }
        GrooveFamily::Samba => {
            // Surdo-ish kick on beats; busy rim/shaker.
            hits(&mut g, KICK, &[0, 4, 8, 12]);
            push(&mut g[3], KICK); // soft anticipation feel via extra hit
            push(&mut g[11], KICK);
            hits(&mut g, RIM, &[0, 2, 3, 6, 9, 10, 13, 15]);
            hits(&mut g, MARACAS, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
            hits(&mut g, AGOGO, &[0, 6, 8, 14]);
        }
        GrooveFamily::Bossa => {
            // Cross-stick bossa clave + soft surdo kick.
            hits(&mut g, RIM, &[0, 3, 6, 10, 13]); // bossa rim figure
            hits(&mut g, KICK, &[0, 4, 8, 12]);
            push(&mut g[3], KICK);
            push(&mut g[11], KICK);
            hits(&mut g, HAT_C, &[0, 4, 8, 12]);
            hits(&mut g, RIDE, &[0, 4, 8, 12]);
        }
        GrooveFamily::Cumbia => {
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            hits(&mut g, TIMBALE, &[4, 12]);
            hits(&mut g, MARACAS, &[2, 6, 10, 14]);
        }
        GrooveFamily::Maqsum => {
            // Dum (kick) on 1 & 3; tek (rim/snare) on 2 & 4 — maqsum skeleton.
            hits(&mut g, KICK, &[0, 8]); // dum
            hits(&mut g, TOM_L, &[0]); // dum color
            hits(&mut g, RIM, &[4, 12]); // tek
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            if rng(seed) < 0.4 {
                push(&mut g[6], RIM); // ka
            }
        }
        GrooveFamily::Bhangra => {
            // Dhol-ish: heavy 1 & 3, syncopated fills.
            hits(&mut g, KICK, &[0, 6, 8, 14]);
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, TOM_L, &[0, 8]);
            hits(&mut g, HAT_C, &[0, 2, 3, 4, 6, 8, 10, 11, 12, 14]);
            hits(&mut g, HAT_O, &[7, 15]);
        }
        GrooveFamily::Afrobeat => {
            // Syncopated kick; clap 2&4; rim 3-3-2 skipping.
            hits(&mut g, KICK, &[0, 6, 8]);
            if bar % 2 == 1 {
                push(&mut g[14], KICK);
            }
            hits(&mut g, CLAP, &[4, 12]);
            hits(&mut g, RIM, &[0, 3, 6, 10, 12]);
            hits(&mut g, MARACAS, &[0, 2, 4, 6, 8, 10, 12, 14]);
            hits(&mut g, CONGA_H, &[2, 7, 11, 15]);
        }
        GrooveFamily::Highlife => {
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, SNARE, &[4, 12]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            hits(&mut g, CONGA_L, &[6, 14]);
            hits(&mut g, RIDE_BELL, &[0, 6, 8, 14]); // bell timeline hint
        }
        GrooveFamily::Triplet68 | GrooveFamily::Waltz => {
            // Compound feel on 16ths: group as 3+3+3+3+4 or waltz 3.
            if family == GrooveFamily::Waltz {
                hits(&mut g, KICK, &[0, 6, 11]); // soft 3 feel
                hits(&mut g, RIM, &[4, 9, 14]);
                hits(&mut g, RIDE, &[0, 4, 6, 8, 11, 12]);
            } else {
                hits(&mut g, KICK, &[0, 6, 12]);
                hits(&mut g, SNARE, &[3, 9]);
                hits(&mut g, HAT_C, &[0, 2, 3, 5, 6, 8, 9, 11, 12, 14]);
            }
        }
        GrooveFamily::Aksak7 => {
            // 2+2+3 over ~14/16: accents on 0, 4, 8 (short-short-long feel).
            hits(&mut g, KICK, &[0, 4, 8]);
            hits(&mut g, SNARE, &[2, 6, 11]);
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 11, 13]);
            hits(&mut g, WOOD, &[0, 4, 8]);
            // Soft rest in last two sixteenths to imply 7/8 wrap.
        }
        GrooveFamily::March | GrooveFamily::Polka => {
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, SNARE, &[4, 12]);
            if family == GrooveFamily::Polka {
                hits(&mut g, SNARE, &[4, 6, 12, 14]); // oom-pah chatter
            }
            hits(&mut g, HAT_C, &[0, 2, 4, 6, 8, 10, 12, 14]);
            if rng(seed) < 0.35 {
                push(&mut g[0], CRASH);
            }
        }
        GrooveFamily::Taiko => {
            hits(&mut g, TOM_L, &[0, 8]);
            hits(&mut g, TOM_M, &[4, 12]);
            hits(&mut g, TOM_H, &[2, 6, 10, 14]);
            hits(&mut g, KICK, &[0, 8]);
            hits(&mut g, WOOD, &[0, 4, 8, 12]);
        }
        GrooveFamily::Powwow => {
            // Steady heartbeat with honor accents.
            hits(&mut g, TOM_L, &[0, 4, 8, 12]);
            hits(&mut g, TOM_M, &[2, 6, 10, 14]);
            hits(&mut g, KICK, &[0, 8]);
            if bar % 4 == 3 {
                hits(&mut g, TOM_H, &[0, 2, 4, 6, 8, 10, 12, 14]); // honor beats
            }
        }
    }

    // Mild ornamentation — never strip backbeats / clave.
    if wild > 0.45 {
        for i in [1usize, 5, 9, 13] {
            if g[i].is_empty() && rng(seed) < wild * 0.2 {
                push(&mut g[i], HAT_C);
            }
        }
    }

    g
}

pub fn render_drums(
    steps: usize,
    style: GenerateStyle,
    bar: usize,
    seed: &mut u32,
    wild: f32,
) -> Vec<Vec<u8>> {
    if steps == 0 {
        return Vec::new();
    }
    let groove = groove_bar(style, bar, seed, wild);
    if steps == 16 {
        return groove.to_vec();
    }
    // Resample 16ths → fewer/more steps, preserving pocket.
    (0..steps)
        .map(|i| {
            let src = ((i as f32 + 0.5) * 16.0 / steps as f32).floor() as usize % 16;
            groove[src].clone()
        })
        .collect()
}

fn rng(seed: &mut u32) -> f32 {
    *seed = seed
        .wrapping_mul(1664525)
        .wrapping_add(1013904223);
    (*seed >> 8) as f32 / (0x00FF_FFFF as f32)
}

fn rng_usize(seed: &mut u32, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    (rng(seed) * n as f32).floor() as usize % n
}
