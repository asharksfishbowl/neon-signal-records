//! Through-composed classical pieces.
//!
//! Each piece is planned the way the forms are taught: themes built as
//! eight-bar periods (a question ending on the dominant, an answer ending at
//! home), contrasting sections in related keys, returns that are ornamented
//! instead of copied, and a coda. The accompaniment figure, metre and tempo
//! belong to the genre: rippling triplets for an adagio, bass-chord-chord for a
//! waltz, wide left-hand arpeggios for a nocturne.
//!
//! The music is new for every seed; only the forms and idioms are borrowed.

use crate::styles::GenerateStyle;
use crate::theory::{parse_chord, voice_lead, Chord, Dynamic, Rng, Q};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    /// 3/8 rondo with a circling sixteenth-note refrain.
    Bagatelle,
    /// Slow movement over unbroken triplets.
    Adagio,
    Nocturne,
    Waltz,
    Minuet,
    /// Short piece built from one figure.
    Prelude,
    Impromptu,
    Sonata,
    Rondo,
}

/// The piece a style asks for, and whether a small orchestra plays it.
pub fn piece_for(style: GenerateStyle) -> Option<(PieceKind, bool)> {
    Some(match style.label() {
        "Classical Bagatelle" => (PieceKind::Bagatelle, false),
        "Moonlight Adagio" => (PieceKind::Adagio, false),
        "Chopin Nocturne" | "Romantic Nocturne" => (PieceKind::Nocturne, false),
        "Chopin Waltz" => (PieceKind::Waltz, false),
        "Chopin Prelude" | "Baroque Prelude" => (PieceKind::Prelude, false),
        "Romantic Impromptu" | "Piano Étude" => (PieceKind::Impromptu, false),
        "Piano Sonata" => (PieceKind::Sonata, false),
        "Classical Minuet" => (PieceKind::Minuet, true),
        "Classical Sonata" => (PieceKind::Sonata, true),
        "Classical Rondo" => (PieceKind::Rondo, true),
        _ => return None,
    })
}

// ───────────────────────────── Result ─────────────────────────────

/// One voice of a section, on the 16th-note clip grid.
#[derive(Debug, Clone, Default)]
pub struct Voice {
    pub steps: Vec<Vec<u8>>,
    pub holds: Vec<u8>,
    pub vels: Vec<u8>,
}

impl Voice {
    fn new(steps: usize) -> Self {
        Self {
            steps: vec![Vec::new(); steps],
            holds: vec![1; steps],
            vels: vec![0; steps],
        }
    }

    fn put(&mut self, step: usize, notes: &[u8], hold: usize, vel: i32) {
        if step >= self.steps.len() || notes.is_empty() {
            return;
        }
        let hold = hold.min(self.steps.len() - step).clamp(1, 96);
        self.steps[step] = notes.to_vec();
        self.holds[step] = hold as u8;
        self.vels[step] = vel.clamp(1, 127) as u8;
    }

    pub fn is_empty(&self) -> bool {
        self.steps.iter().all(|s| s.is_empty())
    }
}

#[derive(Debug, Clone)]
pub struct PieceSection {
    pub label: String,
    /// Key of the section, such as "A minor".
    pub key: String,
    pub chords: Vec<Chord>,
    /// Pitch class the chord offsets count from.
    pub tonic: u8,
    pub dynamics: (Dynamic, Dynamic),
    pub role: SectionRole,
    pub beats: f32,
    pub melody: Voice,
    pub inner: Voice,
    pub bass: Voice,
    pub strings: Voice,
    pub timpani: Voice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionRole {
    Theme,
    Contrast,
    Develop,
    Frame,
}

#[derive(Debug, Clone)]
pub struct Piece {
    pub form: String,
    pub bpm: f32,
    pub beats_per_bar: f32,
    pub sections: Vec<PieceSection>,
    pub learn: Vec<&'static str>,
}

// ───────────────────────────── Harmony ─────────────────────────────

#[derive(Debug, Clone, Copy)]
struct Harm {
    chord: Chord,
    /// Bass note in semitones above the tonic (inversions and pedal points).
    bass: u8,
}

/// Chords per bar. `|` separates bars, `@n` puts the bass n semitones above the
/// tonic: `I@4` is a first inversion, `V7@0` a dominant over a tonic pedal.
fn harmony(text: &str) -> Vec<Vec<Harm>> {
    text.split('|')
        .map(|bar| {
            bar.split_whitespace()
                .map(|token| {
                    let (name, bass) = token.split_once('@').unwrap_or((token, ""));
                    let chord = parse_chord(name).unwrap_or(Chord { offset: 0, q: Q::Maj });
                    Harm {
                        chord,
                        bass: bass.parse().unwrap_or(chord.offset),
                    }
                })
                .collect()
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct Meter {
    bar: usize,
    /// Steps per counted beat.
    pulse: usize,
}

/// Where each chord of a bar starts and how long it lasts.
fn spans(bar: &[Harm], m: Meter) -> Vec<(usize, usize, Harm)> {
    match bar {
        [] => Vec::new(),
        [h] => vec![(0, m.bar, *h)],
        [a, rest @ ..] => {
            let split = (m.bar / m.pulse).div_ceil(2) * m.pulse;
            vec![(0, split, *a), (split, m.bar - split, rest[0])]
        }
    }
}

fn harm_at(bars: &[Vec<Harm>], m: Meter, step: usize) -> Harm {
    let bar = &bars[(step / m.bar).min(bars.len() - 1)];
    let within = step % m.bar;
    spans(bar, m)
        .into_iter()
        .rev()
        .find(|s| s.0 <= within)
        .map(|s| s.2)
        .unwrap_or(bar[0])
}

/// Scale of the moment: the key's own, bent to contain the current chord, so a
/// dominant in minor brings its leading tone and a borrowed chord its colour.
fn scale_for(minor: bool, chord: &Chord) -> [i32; 7] {
    let mut s = if minor {
        [0, 2, 3, 5, 7, 8, 10]
    } else {
        [0, 2, 4, 5, 7, 9, 11]
    };
    for (i, &iv) in chord.q.intervals().iter().enumerate() {
        let pc = (chord.offset as i32 + iv as i32) % 12;
        if s.contains(&pc) {
            continue;
        }
        let raise = s.iter().position(|&x| x + 1 == pc);
        let lower = s.iter().position(|&x| x == (pc + 1) % 12);
        // A foreign third is a leading tone and points up; other foreign tones
        // are borrowed from the parallel key and point down.
        let pick = if i == 1 && iv == 4 { raise.or(lower) } else { lower.or(raise) };
        if let Some(d) = pick.filter(|&d| d != 0 || pc == 1) {
            s[d] = pc;
        }
    }
    s
}

/// Semitones above the tonic for a scale step (0 = tonic, 7 = its octave).
fn semis(deg: i32, minor: bool, chord: &Chord) -> i32 {
    deg.div_euclid(7) * 12 + scale_for(minor, chord)[deg.rem_euclid(7) as usize]
}

fn is_chord_tone(deg: i32, minor: bool, chord: &Chord) -> bool {
    let pc = semis(deg, minor, chord).rem_euclid(12) as u8;
    chord
        .q
        .intervals()
        .iter()
        .any(|&iv| iv < 12 && (chord.offset + iv) % 12 == pc)
}

// ───────────────────────────── Melody ─────────────────────────────

/// A melody note as a scale step, so a theme can return in another key or mode.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Note {
    step: usize,
    len: usize,
    deg: i32,
    /// Semitone inflection, for chromatic neighbours.
    bend: i8,
}

type Tune = Vec<Note>;

/// Rhythm of one bar: note lengths in steps, negative for rests.
type Cell = &'static [i8];

/// Rhythmic vocabulary of a theme.
struct Cells {
    /// Bars of the main idea.
    idea: &'static [Cell],
    /// Bars that keep things moving.
    flow: &'static [Cell],
    /// Where a phrase comes to rest.
    rest: &'static [Cell],
}

const LOWEST: i32 = -3;
const HIGHEST: i32 = 15;

/// Notes between two fixed ones. Finds the smoothest line of `k` scale steps
/// from `a` to `b`: mostly stepwise, leaping only between chord tones.
fn connect(a: i32, b: i32, k: usize, tone: &dyn Fn(usize, i32) -> bool, rng: &mut Rng) -> Vec<i32> {
    if k == 0 {
        return Vec::new();
    }
    let lo = (a.min(b) - 6).max(LOWEST.min(a).min(b));
    let hi = (a.max(b) + 6).min(HIGHEST.max(a).max(b));
    let width = (hi - lo + 1) as usize;
    const MOVES: [i32; 9] = [-4, -3, -2, -1, 0, 1, 2, 3, 4];
    const BIG: f32 = 1e9;
    // cost[i][pos][last move], with the best previous move for the way back.
    let mut cost = vec![vec![[BIG; 9]; width]; k + 2];
    let mut from = vec![vec![[4usize; 9]; width]; k + 2];
    cost[0][(a - lo) as usize][4] = 0.0;
    for i in 1..=k + 1 {
        for pos in 0..width {
            let deg = lo + pos as i32;
            if i == k + 1 && deg != b {
                continue;
            }
            let noise = rng.f() * 1.1;
            let on_tone = i == k + 1 || tone(i, deg);
            for (mi, &mv) in MOVES.iter().enumerate() {
                let prev = pos as i32 - mv;
                if prev < 0 || prev >= width as i32 {
                    continue;
                }
                let from_tone = i == 1 || tone(i - 1, lo + prev);
                let mut step_cost = match mv.abs() {
                    1 => 0.0,
                    0 => 3.0,
                    2 => 0.9,
                    _ => 1.6,
                };
                if mv.abs() > 1 && !(on_tone && from_tone) {
                    step_cost += 3.5;
                }
                for last in 0..9 {
                    let before = cost[i - 1][prev as usize][last];
                    if before >= BIG {
                        continue;
                    }
                    let lm = MOVES[last];
                    let mut c = before + step_cost + noise;
                    if i > 1 && lm == -mv {
                        c += 0.7;
                    }
                    if lm.abs() > 2 && lm.signum() == mv.signum() {
                        c += 1.5;
                    }
                    if c < cost[i][pos][mi] {
                        cost[i][pos][mi] = c;
                        from[i][pos][mi] = last;
                    }
                }
            }
        }
    }
    let mut pos = (b - lo) as usize;
    let mut mi = (0..9)
        .min_by(|&x, &y| cost[k + 1][pos][x].total_cmp(&cost[k + 1][pos][y]))
        .unwrap_or(4);
    let mut out = Vec::with_capacity(k);
    for i in (1..=k + 1).rev() {
        let last = from[i][pos][mi];
        pos = (pos as i32 - MOVES[mi]).clamp(0, width as i32 - 1) as usize;
        mi = last;
        if i > 1 {
            out.push(lo + pos as i32);
        }
    }
    out.reverse();
    out
}

fn nearest_tone(want: i32, minor: bool, chord: &Chord) -> i32 {
    (0..7)
        .flat_map(|d| [want - d, want + d])
        .find(|&d| is_chord_tone(d, minor, chord))
        .unwrap_or(want)
}

/// Write an eight-bar theme (or a multiple: the plan repeats every eight bars).
///
/// Bars 1–2 state an idea, 3–4 continue it to a half close, 5–6 restate it and
/// 7–8 lead home. `home` is where the last bar comes to rest.
fn compose(bars: &[Vec<Harm>], minor: bool, m: Meter, cells: &Cells, centre: i32, home: bool, rng: &mut Rng) -> Tune {
    let n = bars.len();
    let idea = [*rng.pick(cells.idea), *rng.pick(cells.idea)];
    // A sentence repeats its idea at once; a period saves it for the answer.
    let sentence = rng.chance(0.4);
    let flow = [*rng.pick(cells.flow), *rng.pick(cells.flow)];
    let half = *rng.pick(cells.rest);
    let close = *rng.pick(cells.rest);
    let rise = 2 + rng.range(3) as i32;

    let mut tune: Tune = Vec::new();
    // Shape of the idea's bars, relative to their first note.
    let mut shapes: [Vec<i32>; 2] = [Vec::new(), Vec::new()];
    let mut cur = centre;
    for bar in 0..n {
        let slot = bar % 8;
        let last = bar + 1 == n;
        let (cell, repeats) = match slot {
            _ if last => (close, None),
            0 | 1 => (idea[slot], (bar >= 8).then_some(slot)),
            2 if sentence => (idea[0], Some(0)),
            2 => (flow[0], None),
            3 => (half, None),
            4 | 5 => (idea[slot - 4], Some(slot - 4)),
            6 => (flow[1], None),
            _ => (close, None),
        };
        let mut onsets: Vec<(usize, usize)> = Vec::new();
        let mut at = 0usize;
        for &len in cell {
            if len > 0 {
                onsets.push((at, len as usize));
            }
            at += len.unsigned_abs() as usize;
        }
        if onsets.is_empty() {
            continue;
        }
        let start = bar * m.bar;
        let chord = |s: usize| harm_at(bars, m, start + s).chord;
        let strong = |i: usize| i == 0 || onsets[i].0 % m.pulse == 0 && onsets[i].1 >= 2 || onsets[i].0 % (m.pulse * 2) == 0;

        // The line climbs to a high point two thirds through and comes back.
        let arc = [0, 1, 2, 1, 1, 3, 4, 0][slot] * rise / 3;
        let target = centre + arc;
        let ends = last || slot == 3 || slot == 7;

        let mut degs: Vec<i32> = Vec::with_capacity(onsets.len());
        let copied = repeats.filter(|&r| shapes[r].len() == onsets.len());
        if let Some(r) = copied {
            let first = if slot >= 4 || bar >= 8 {
                // The answer starts like the question.
                tune.iter().find(|x| x.step >= (bar % 4) * m.bar).map_or(cur, |x| x.deg)
            } else {
                cur
            };
            let mut shift = 0;
            for (i, &rel) in shapes[r].iter().enumerate() {
                let c = chord(onsets[i].0);
                let mut d = first + rel + shift;
                if strong(i) {
                    let fit = nearest_tone(d, minor, &c);
                    shift += fit - d;
                    d = fit;
                }
                degs.push(d.clamp(LOWEST, HIGHEST));
            }
        } else {
            // Strong notes first, on chord tones near the arc...
            let anchors: Vec<usize> = (0..onsets.len()).filter(|&i| strong(i)).collect();
            let mut fixed: Vec<(usize, i32)> = Vec::new();
            let mut prev = cur;
            for &i in &anchors {
                let c = chord(onsets[i].0);
                let final_note = ends && i + 1 == onsets.len();
                let pick = (LOWEST + 1..HIGHEST)
                    .filter(|&d| is_chord_tone(d, minor, &c))
                    .map(|d| {
                        let mut cost = (d - target).abs() as f32 * 0.7
                            + (d - prev).abs() as f32 * 0.45
                            + rng.f() * 1.6;
                        if d == prev {
                            cost += 2.4;
                        }
                        if final_note && (last || slot == 7) && home && d.rem_euclid(7) != 0 {
                            cost += 30.0;
                        }
                        (d, cost)
                    })
                    .min_by(|x, y| x.1.total_cmp(&y.1))
                    .map_or(prev, |x| x.0);
                fixed.push((i, pick));
                prev = pick;
            }
            // ...then the notes between them.
            for (j, &(i, d)) in fixed.iter().enumerate() {
                degs.push(d);
                let (next_i, next_d) = fixed.get(j + 1).copied().unwrap_or((onsets.len(), d));
                let k = next_i - i - 1;
                let tone = |s: usize, deg: i32| {
                    let on = onsets.get(i + s).map_or(m.bar - 1, |o| o.0);
                    is_chord_tone(deg, minor, &chord(on))
                };
                let goal = if next_i == onsets.len() {
                    // Open end of the bar: head towards the next bar's height.
                    let next = harm_at(bars, m, (start + m.bar).min(n * m.bar - 1)).chord;
                    nearest_tone(d + *rng.pick(&[-2, -1, 1, 2]), minor, &next)
                } else {
                    next_d
                };
                degs.extend(connect(d, goal, k, &tone, rng));
            }
            if ends && home && (last || slot == 7) && degs.len() == onsets.len() && !strong(degs.len() - 1) {
                let l = degs.len() - 1;
                degs[l] = nearest_home(degs[l]);
            }
        }
        if slot < 2 && bar < 8 {
            shapes[slot] = degs.iter().map(|d| d - degs[0]).collect();
        }
        for (&(s, len), &deg) in onsets.iter().zip(&degs) {
            tune.push(Note { step: start + s, len, deg, bend: 0 });
            cur = deg;
        }
    }
    tune
}

fn nearest_home(d: i32) -> i32 {
    ((d as f32 / 7.0).round() as i32) * 7
}

/// Make a theme agree with new harmony: strong notes move to the closest chord
/// tone, and the notes after them move along.
fn refit(tune: &Tune, bars: &[Vec<Harm>], minor: bool, m: Meter) -> Tune {
    let end = bars.len() * m.bar;
    let mut shift = 0;
    tune.iter()
        .filter(|n| n.step < end)
        .map(|n| {
            let chord = harm_at(bars, m, n.step).chord;
            let mut deg = n.deg + shift;
            if n.step % m.pulse == 0 && n.bend == 0 && !is_chord_tone(deg, minor, &chord) {
                let fit = nearest_tone(deg, minor, &chord);
                shift = fit - n.deg;
                deg = fit;
            } else if n.step % m.bar == 0 {
                shift = 0;
                deg = n.deg;
            }
            Note { deg, len: n.len.min(end - n.step), ..*n }
        })
        .collect()
}

/// Fill long notes with runs and turns that lead into the next note, the way a
/// singer decorates a repeat. Higher levels decorate more and faster.
fn ornament(tune: &Tune, level: u8, bars: &[Vec<Harm>], minor: bool, m: Meter, rng: &mut Rng) -> Tune {
    if level == 0 {
        return tune.clone();
    }
    let (odds, share) = if level == 1 { (0.45, 0.5) } else { (0.75, 0.7) };
    let mut out: Tune = Vec::with_capacity(tune.len() * 2);
    for (i, note) in tune.iter().enumerate() {
        let next = tune.get(i + 1).filter(|n| n.step == note.step + note.len);
        let (Some(next), true) = (next, note.len >= 4 && rng.chance(odds)) else {
            out.push(*note);
            continue;
        };
        let unit = if note.len >= 8 && level < 2 { 2 } else { 1 };
        let k = ((note.len as f32 * share) as usize / unit).clamp(2, 8);
        let main = note.len - k * unit;
        out.push(Note { len: main, ..*note });
        let first = note.step + main;
        let tone = |s: usize, deg: i32| {
            is_chord_tone(deg, minor, &harm_at(bars, m, first + (s - 1) * unit).chord)
        };
        for (j, deg) in connect(note.deg, next.deg, k, &tone, rng).into_iter().enumerate() {
            out.push(Note { step: first + j * unit, len: unit, deg, bend: 0 });
        }
    }
    out
}

/// The bagatelle's refrain: a circling figure on two neighbouring notes that
/// tips over into a broken chord. Eight bars of 3/8.
fn circling_theme(bars: &[Vec<Harm>], minor: bool, m: Meter, rng: &mut Rng) -> Tune {
    let mut tune: Tune = Vec::new();
    let pivot = *rng.pick(&[11, 9, 11, 7]);
    // Lower neighbours are a semitone away, upper ones a scale step.
    let upper = rng.chance(0.35);
    let neighbour = |step: usize| {
        if upper {
            Note { step, len: 1, deg: pivot + 1, bend: 0 }
        } else {
            Note { step, len: 1, deg: pivot, bend: -1 }
        }
    };
    let circles = |tune: &mut Tune, bar: usize| {
        let s = bar * m.bar;
        for i in 0..5 {
            tune.push(if i % 2 == 0 {
                Note { step: s + i, len: 1, deg: pivot, bend: 0 }
            } else {
                neighbour(s + i)
            });
        }
        tune.push(Note { step: s + 5, len: 1, deg: pivot - 2 - (pivot % 2), bend: 0 });
    };
    let lands = [
        nearest_tone(7 + rng.range(3) as i32 - 1, minor, &bars[1][0].chord),
        nearest_tone(6 + rng.range(4) as i32 - 1, minor, &bars[2][0].chord),
    ];
    let lifts = rng.chance(0.7);
    for half in 0..2usize {
        let b = half * 4;
        circles(&mut tune, b);
        for (k, &land) in lands.iter().enumerate() {
            let bar = b + 1 + k;
            let s = bar * m.bar;
            let land = nearest_tone(land, minor, &bars[bar][0].chord);
            tune.push(Note { step: s, len: 2, deg: land, bend: 0 });
            // Three rising (or falling) chord tones lead into the next landing.
            let next = lands.get(k + 1).copied().unwrap_or(7);
            let chord = harm_at(bars, m, s + 3).chord;
            let mut d = if lifts { next - 5 } else { next + 5 };
            for i in 0..3 {
                d = nearest_tone(d, minor, &chord);
                tune.push(Note { step: s + 3 + i, len: 1, deg: d, bend: 0 });
                d += if lifts { 2 } else { -2 };
            }
        }
        let s = (b + 3) * m.bar;
        let rest = nearest_tone(7, minor, &bars[b + 3][0].chord);
        if half == 0 {
            tune.push(Note { step: s, len: 2, deg: rest, bend: 0 });
            // Climb back up to the circling notes.
            for (i, d) in connect(rest, pivot, 3, &|_, _| true, rng).into_iter().enumerate() {
                tune.push(Note { step: s + 3 + i, len: 1, deg: d, bend: 0 });
            }
        } else {
            tune.push(Note { step: s, len: 4, deg: rest, bend: 0 });
        }
    }
    tune
}

// ───────────────────────────── Accompaniment ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Figure {
    /// Bass, fifth and octave swept upwards, then silence.
    SweepUp,
    Triplets,
    /// Bass note and a wide arch of chord tones.
    WideArp,
    /// Bass, chord, chord.
    BassChord,
    RepeatedChords,
    BrokenChord,
    Alberti,
    Rolling,
    /// Hammered pedal note under chords.
    Pedal,
    /// Bass in broken octaves with off-beat chords.
    Octaves,
    Block,
}

/// Play the harmony with a figure into the inner and bass voices.
fn accompany(
    figure: Figure,
    bars: &[Vec<Harm>],
    m: Meter,
    tonic: u8,
    silent: &[usize],
    rng: &mut Rng,
) -> (Voice, Voice) {
    let steps = bars.len() * m.bar;
    let (mut inner, mut bass) = (Voice::new(steps), Voice::new(steps));
    let mut prev: Vec<u8> = Vec::new();
    let mut low = 43i32;
    let mut last_root = None;
    let mut soft = |v: i32| v + rng.range(7) as i32 - 3;
    for (b, bar) in bars.iter().enumerate() {
        if silent.contains(&b) {
            continue;
        }
        for (at, len, h) in spans(bar, m) {
            let s = b * m.bar + at;
            let voicing = voice_lead(&h.chord, tonic, &prev, 52, 69);
            if voicing.is_empty() {
                continue;
            }
            prev = voicing.clone();
            // Bass: closest octave to the last note, between E1 and E3.
            let pc = (tonic + h.bass) as i32 % 12;
            let root = (28..=52)
                .filter(|n| n % 12 == pc)
                .min_by_key(|n| (n - low).abs() + (n - 40).abs() / 2)
                .unwrap_or(40);
            low = root;
            let bass_note = root as u8;
            // Chord tones above the bass for spread figures.
            let ladder: Vec<u8> = (bass_note + 5..=74)
                .filter(|n| {
                    let rel = (n + 12 - tonic % 12) % 12;
                    h.chord.q.intervals().iter().any(|&iv| iv < 12 && (h.chord.offset + iv) % 12 == rel)
                })
                .collect();
            let rung = |i: usize| ladder[i.min(ladder.len() - 1)];
            match figure {
                Figure::SweepUp => {
                    bass.put(s, &[bass_note], len, soft(74));
                    if len >= 3 {
                        inner.put(s + 1, &[rung(0)], len - 1, soft(62));
                        inner.put(s + 2, &[rung(2)], len - 2, soft(64));
                    }
                }
                Figure::Triplets => {
                    bass.put(s, &[bass_note, bass_note + 12], len, soft(72));
                    let v = [voicing[0], voicing[1], voicing[2]];
                    for i in 0..len {
                        inner.put(s + i, &[v[i % 3]], 3, soft(if i % 3 == 0 { 66 } else { 58 }));
                    }
                }
                Figure::WideArp => {
                    bass.put(s, &[bass_note], len, soft(76));
                    let order = [0usize, 1, 3, 2, 1];
                    for (i, o) in order.iter().enumerate() {
                        let on = (i + 1) * 2;
                        if on < len {
                            inner.put(s + on, &[rung(*o)], 4.min(len - on), soft(60));
                        }
                    }
                }
                Figure::BassChord => {
                    // Alternate root and fifth while the harmony stands still.
                    let same = last_root == Some((h.chord.offset, h.bass)) && h.bass == h.chord.offset;
                    let note = if same && b % 2 == 1 { bass_note - if bass_note >= 36 { 5 } else { 0 } } else { bass_note };
                    bass.put(s, &[note], m.pulse, soft(80));
                    let mut on = m.pulse;
                    if at > 0 {
                        inner.put(s, &voicing, m.pulse - 1, soft(62));
                    }
                    while on < len {
                        inner.put(s + on, &voicing, m.pulse - 1, soft(62));
                        on += m.pulse;
                    }
                }
                Figure::RepeatedChords => {
                    bass.put(s, &[bass_note], len, soft(66));
                    for i in (0..len).step_by(2) {
                        inner.put(s + i, &voicing, 2, soft(if i == 0 { 64 } else { 56 }));
                    }
                }
                Figure::BrokenChord => {
                    let mut on = 0;
                    while on < len {
                        bass.put(s + on, &[bass_note], 8.min(len - on), soft(72));
                        for (i, r) in [0usize, 1, 2, 3, 1, 2, 3].iter().enumerate() {
                            if on + 1 + i < len {
                                let hold = if i == 0 { 7 } else { 2 };
                                inner.put(s + on + 1 + i, &[rung(*r + 1)], hold, soft(64));
                            }
                        }
                        on += 8;
                    }
                }
                Figure::Alberti => {
                    bass.put(s, &[bass_note], len.min(m.pulse * 2), soft(72));
                    let (lo, mid, hi) = (voicing[0], voicing[1], voicing[voicing.len() - 1]);
                    for (i, n) in [lo, hi, mid, hi].iter().cycle().take(len / 2).enumerate() {
                        inner.put(s + i * 2, &[*n], 2, soft(if i % 4 == 0 { 68 } else { 58 }));
                    }
                }
                Figure::Rolling => {
                    bass.put(s, &[bass_note], len, soft(76));
                    for (i, r) in [0usize, 2, 3, 4, 3, 2, 1].iter().enumerate() {
                        let on = (i + 1) * 2;
                        if on < len {
                            inner.put(s + on, &[rung(*r)], 3.min(len - on), soft(60));
                        }
                    }
                }
                Figure::Pedal => {
                    for i in 0..len {
                        bass.put(s + i, &[bass_note], 1, soft(if i == 0 { 84 } else { 68 }));
                    }
                    for i in (0..len).step_by(m.pulse) {
                        inner.put(s + i, &voicing, m.pulse, soft(66));
                    }
                }
                Figure::Octaves => {
                    for i in (0..len).step_by(2) {
                        let n = if i % 4 == 0 { bass_note } else { bass_note + 12 };
                        bass.put(s + i, &[n], 2, soft(if i == 0 { 84 } else { 72 }));
                    }
                    for i in (m.pulse / 2..len).step_by(m.pulse) {
                        inner.put(s + i, &voicing, m.pulse / 2, soft(66));
                    }
                }
                Figure::Block => {
                    bass.put(s, &[bass_note, bass_note + 12], len, soft(74));
                    inner.put(s, &voicing, len, soft(66));
                }
            }
            last_root = Some((h.chord.offset, h.bass));
        }
    }
    (inner, bass)
}

// ───────────────────────────── Sections ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Double {
    No,
    /// Melody in octaves.
    Octave,
    /// A chord tone a third or sixth below the long notes.
    Third,
}

struct Section {
    label: &'static str,
    /// Semitones above the home tonic, and the mode there.
    key: (u8, bool),
    bars: Vec<Vec<Harm>>,
    tune: Tune,
    figure: Figure,
    double: Double,
    dynamics: (Dynamic, Dynamic),
    role: SectionRole,
    /// Bars where only the melody plays.
    silent: Vec<usize>,
}

struct Writer<'a> {
    m: Meter,
    rng: &'a mut Rng,
    sections: Vec<Section>,
}

impl Writer<'_> {
    fn add(
        &mut self,
        label: &'static str,
        key: (u8, bool),
        bars: &[Vec<Harm>],
        tune: Tune,
        figure: Figure,
        dynamics: (Dynamic, Dynamic),
        role: SectionRole,
    ) -> &mut Section {
        self.sections.push(Section {
            label,
            key,
            bars: bars.to_vec(),
            tune,
            figure,
            double: Double::No,
            dynamics,
            role,
            silent: Vec::new(),
        });
        self.sections.last_mut().expect("just pushed")
    }

    fn pick(&mut self, minor: bool, major_bank: &[&str], minor_bank: &[&str]) -> Vec<Vec<Harm>> {
        let bank = if minor { minor_bank } else { major_bank };
        harmony(self.rng.pick(bank))
    }

    /// An eight-bar phrase: the question of one bank entry, the answer of another.
    fn phrase(&mut self, minor: bool, major_bank: &[&str], minor_bank: &[&str]) -> Vec<Vec<Harm>> {
        let mut bars = self.pick(minor, major_bank, minor_bank);
        let answer = self.pick(minor, major_bank, minor_bank);
        bars.truncate(4);
        bars.extend(answer.into_iter().skip(4));
        bars
    }

    fn write(&mut self, bars: &[Vec<Harm>], minor: bool, cells: &Cells, centre: i32, home: bool) -> Tune {
        compose(bars, minor, self.m, cells, centre, home, self.rng)
    }

    fn vary(&mut self, tune: &Tune, level: u8, bars: &[Vec<Harm>], minor: bool) -> Tune {
        ornament(tune, level, bars, minor, self.m, self.rng)
    }
}

/// Eight bars: a question to the dominant, an answer home.
const THEME_MAJOR: &[&str] = &[
    "I | V7@2 | I@4 | V | I | IV | I@7 V7 | I",
    "I | vi | ii@5 | V7 | I | VI7@1 | ii@5 V7 | I",
    "I | iii | IV | V7 | vi | ii@5 | I@7 V7 | I",
    "I | IV@0 | V7@11 | V7 | vi | II7@6 | I@7 V7 | I",
    "I | V@11 | vi | iii@7 | IV | I@4 | ii7@5 V7 | I",
];
const THEME_MINOR: &[&str] = &[
    "i | V7@2 | i@3 | V | i | iv | i@7 V7 | i",
    "i | iv | bVII7 | bIII | bVI | iiø@5 | i@7 V7 | i",
    "i | i@10 | bVI | V7 | i | bII@5 | i@7 V7 | i",
    "i | v@10 | iv@8 | V7 | i | v@10 | iiø@5 V7 | i",
    "i | viio7@11 | i | V7 | bVI | bII@5 | i@7 V7 | i",
];
/// Eight bars that end open, on the dominant.
const CONTRAST_MAJOR: &[&str] = &[
    "V7 | I | V7 | I | vi | II7@6 | V | V7",
    "IV | I@4 | V7@2 | I | IV | iv@8 | I@7 | V7",
    "I | V7@11 | vi | iii | IV | I@4 | II7@6 | V7",
    "I | III7@8 | vi | II7@6 | V | bVI | I@7 | V7",
];
const CONTRAST_MINOR: &[&str] = &[
    "i | iv | V7 | i | bVI | bIII@7 | iiø@5 | V7",
    "iv | i@3 | V7@2 | i | iv | bII@5 | i@7 | V7",
    "bVI | bIII | iv | i | bII@5 | bVI | iiø@5 | V7",
];
/// Eight bars that close in their own key.
const CLOSED_MAJOR: &[&str] = &[
    "I | V7@11 | I | IV | ii@5 | V7 | I@7 V7 | I",
    "I | I7@10 | IV@9 | iv@8 | I@7 | VI7@1 | ii@5 V7 | I",
    "I | vi | IV | V7 | iii | vi | ii@5 V7 | I",
];
const CLOSED_MINOR: &[&str] = &[
    "i | V7@11 | i | iv@8 | bII@5 | V7 | i@7 V7 | i",
    "i | bVI | bIII@7 | bVII | iv | V7@11 | i@7 V7 | i",
];
const CODA_MAJOR: &[&str] = &[
    "I@0 | V7@0 | I@0 | IV@0 | iv@0 | I@0 | V7 | I",
    "IV | iv@8 | I@7 | V7 | I | IV@0 | I | I",
];
const CODA_MINOR: &[&str] = &[
    "i@0 | V7@0 | i@0 | iv@0 | bII@5 | V7 | i | i",
    "bVI | iv | i@7 | V7 | i | iv@0 | i | i",
];

/// Tonic of the related key a contrasting section moves to.
fn relative(minor: bool) -> (u8, bool) {
    if minor {
        (3, false)
    } else {
        (9, true)
    }
}

/// Compose a piece. `minor` is the home mode.
pub fn compose_piece(kind: PieceKind, style_bpm: f32, key: u8, minor: bool, rng: &mut Rng) -> Piece {
    let sway = |rng: &mut Rng, spread: usize| rng.range(spread * 2 + 1) as f32 - spread as f32;
    let bpm = (style_bpm + sway(rng, 3)).max(40.0);
    let (bar, pulse) = match kind {
        PieceKind::Bagatelle => (6, 2),
        PieceKind::Adagio => (12, 3),
        PieceKind::Nocturne => (24, 6),
        PieceKind::Waltz | PieceKind::Minuet => (12, 4),
        _ => (16, 4),
    };
    let m = Meter { bar, pulse };
    let mut w = Writer { m, rng, sections: Vec::new() };
    let (form, learn): (String, Vec<&'static str>) = match kind {
        PieceKind::Bagatelle => bagatelle(&mut w, minor),
        PieceKind::Adagio => adagio(&mut w, minor),
        PieceKind::Nocturne => nocturne(&mut w, minor),
        PieceKind::Waltz => waltz(&mut w, minor),
        PieceKind::Minuet => minuet(&mut w, minor),
        PieceKind::Prelude => prelude(&mut w, minor),
        PieceKind::Impromptu => impromptu(&mut w, minor),
        PieceKind::Sonata => sonata(&mut w, minor),
        PieceKind::Rondo => rondo(&mut w, minor),
    };
    let sections = std::mem::take(&mut w.sections);
    let count = sections.len();
    let sections = sections
        .into_iter()
        .enumerate()
        .map(|(i, s)| render(s, m, key, i + 1 == count, w.rng))
        .collect();
    Piece {
        form,
        bpm,
        beats_per_bar: bar as f32 / 4.0,
        sections,
        learn,
    }
}

type Plan = (String, Vec<&'static str>);

fn bagatelle(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const LYRIC: Cells = Cells {
        idea: &[&[4, 2], &[3, 1, 2], &[2, 2, 2]],
        flow: &[&[2, 1, 1, 1, 1], &[1, 1, 1, 1, 1, 1], &[2, 2, 2]],
        rest: &[&[4, -2], &[6]],
    };
    const STORM: Cells = Cells {
        idea: &[&[6], &[4, 2], &[2, 2, 2]],
        flow: &[&[2, 2, 2], &[4, 1, 1]],
        rest: &[&[6], &[4, -2]],
    };
    let home = (0, minor);
    let refrain = w.phrase(
        minor,
        &[
            "V | I | V7 | I | V | I | V7 | I",
            "V | I | IV | V7 | V | I | ii@5 V7 | I",
            "V | I | vi | V7 | V | I | V7@2 | I",
        ],
        &[
            "V | i | V7 | i | V | i | V7 | i",
            "V | i | iv | V7 | V | i | iiø@5 V7 | i",
            "V | i | bVI | V7 | V | i | V7@2 | i",
        ],
    );
    let theme = circling_theme(&refrain, minor, w.m, w.rng);
    let double_bars: Vec<Vec<Harm>> = refrain.iter().chain(&refrain).cloned().collect();
    let len = refrain.len() * w.m.bar;
    let twice = |a: &Tune, b: &Tune| -> Tune {
        a.iter().copied().chain(b.iter().map(|n| Note { step: n.step + len, ..*n })).collect()
    };
    let silent = vec![0, 4, 8, 12];
    let state = |w: &mut Writer, label, tune, dynamics| {
        w.add(label, home, &double_bars, tune, Figure::SweepUp, dynamics, SectionRole::Theme).silent = silent.clone();
    };
    state(w, "Refrain", twice(&theme, &theme), (P, P));

    let rel = relative(minor);
    let mut bars = w.phrase(rel.1, CONTRAST_MAJOR, CONTRAST_MINOR);
    bars.extend(w.phrase(rel.1, CLOSED_MAJOR, CLOSED_MINOR));
    let tune = w.write(&bars, rel.1, &LYRIC, 8, true);
    w.add("Episode 1", rel, &bars, tune, Figure::SweepUp, (Mp, Mf), SectionRole::Contrast);

    // Second time the answer goes up an octave.
    let up: Tune = theme.iter().map(|n| Note { deg: n.deg + if n.step >= len / 2 { 7 } else { 0 }, ..*n }).collect();
    state(w, "Refrain 2", twice(&theme, &up), (P, Mp));

    let mut bars = harmony(if minor {
        "i@0 | i@0 | viio7@0 | viio7@0 | i@0 | iv@0 | viio7@0 | i@0"
    } else {
        "i@0 | i@0 | viio7@0 | viio7@0 | bVI@0 | iv@0 | viio7@0 | i@0"
    });
    bars.extend(harmony("bVI@8 | bVI@8 | bII@5 | bII@5 | iv | viio7@11 | i@7 | V7"));
    let tune = w.write(&bars, true, &STORM, 7, false);
    w.add("Episode 2", (0, true), &bars, tune, Figure::Pedal, (Mp, F), SectionRole::Develop).double = Double::Third;

    // One long scale unwinds over the dominant and lands in the refrain.
    let bars = harmony("V7 | V7 | viio7@11 | V7 | V7 | V7 | V7 | V7");
    let run: Tune = (0..7 * w.m.bar)
        .map(|s| {
            let wave = [14, 13, 12, 11, 10, 11][s % 6] - (s / 6) as i32;
            Note { step: s, len: 1, deg: wave, bend: 0 }
        })
        .chain([Note { step: 7 * w.m.bar, len: 6, deg: 4, bend: 0 }])
        .collect();
    w.add("Retransition", home, &bars, run, Figure::Block, (F, P), SectionRole::Develop);

    let dressed = w.vary(&theme, 1, &refrain, minor);
    state(w, "Refrain 3", twice(&theme, &dressed), (P, P));
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let tune = w.write(&bars, minor, &LYRIC, 7, true);
    w.add("Coda", home, &bars, tune, Figure::SweepUp, (P, Pp), SectionRole::Frame);
    (
        "Rondo form (A B A C A coda), 3/8".into(),
        vec!["refrain and episodes", "chromatic neighbour notes", "tonic pedal point", "diminished seventh"],
    )
}

fn adagio(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const SONG: Cells = Cells {
        idea: &[&[-9, 2, 1], &[9, 3], &[8, 1, 3], &[12]],
        flow: &[&[6, 6], &[6, 3, 3], &[9, 3], &[12]],
        rest: &[&[12], &[9, -3]],
    };
    let home = (0, minor);
    let intro = w.pick(
        minor,
        &["I | I@11 | vi ii@5 | I@7 V7", "I | vi | IV | V7"],
        &["i | i@10 | bVI bII@5 | i@7 V7", "i | v@10 | bVI | V7", "i | iv@0 | viio7@0 | i"],
    );
    w.add("Introduction", home, &intro, Vec::new(), Figure::Triplets, (Pp, P), SectionRole::Frame);

    let theme_bars = w.phrase(minor, THEME_MAJOR, THEME_MINOR);
    let theme = w.write(&theme_bars, minor, &SONG, 9, true);
    w.add("Theme", home, &theme_bars, theme.clone(), Figure::Triplets, (P, Mp), SectionRole::Theme);

    // The middle wanders: the fifth above, or the relative key.
    let away = if w.rng.chance(0.5) { (7, minor) } else { relative(minor) };
    let bars = w.phrase(away.1, CONTRAST_MAJOR, CONTRAST_MINOR);
    let tune = w.write(&bars, away.1, &SONG, 8, false);
    w.add("Middle", away, &bars, tune, Figure::Triplets, (Mp, Mf), SectionRole::Contrast);

    // Arpeggios climb over a dominant pedal.
    let bars = harmony(if minor {
        "V7@7 | i@7 | viio7@7 | i@7 | V7b9@7 | iv@7 | viio7@7 | V7@7"
    } else {
        "V7@7 | I@7 | ii7@7 | I@7 | V7b9@7 | iv@7 | viio7@7 | V7@7"
    });
    let climb: Tune = (0..8 * w.m.bar)
        .map(|s| {
            let bar = (s / w.m.bar) as i32;
            let chord = harm_at(&bars, w.m, s).chord;
            // Up through the chord for three beats, back for one.
            let i = (s % 12) as i32;
            let height = if i < 8 { i } else { 15 - i };
            Note { step: s, len: 1, deg: nearest_tone(bar / 2 + 2 + height * 3 / 2, minor, &chord), bend: 0 }
        })
        .collect();
    w.add("Dominant Pedal", home, &bars, climb, Figure::Block, (P, F), SectionRole::Develop);

    let sung = w.vary(&theme, 1, &theme_bars, minor);
    w.add("Theme Returns", home, &theme_bars, sung, Figure::Triplets, (Mf, P), SectionRole::Theme).double = Double::Octave;
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let tune = w.write(&bars, minor, &SONG, 4, true);
    w.add("Coda", home, &bars, tune, Figure::Triplets, (P, Pp), SectionRole::Frame);
    (
        "Slow movement (introduction, theme, middle, dominant pedal, return, coda)".into(),
        vec!["unbroken triplets", "dominant pedal point", "Neapolitan chord", "sostenuto bass octaves"],
    )
}

fn nocturne(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const ARIA: Cells = Cells {
        idea: &[&[12, 6, 6], &[6, 6, 12], &[10, 2, 12], &[18, 6]],
        flow: &[&[6, 4, 2, 6, 6], &[12, 4, 2, 6], &[4, 2, 6, 12], &[6, 6, 6, 6]],
        rest: &[&[18, -6], &[12, -12], &[6, 12, -6]],
    };
    const DARK: Cells = Cells {
        idea: &[&[6, 6, 12], &[12, 12], &[9, 3, 12]],
        flow: &[&[6, 6, 6, 6], &[9, 3, 9, 3]],
        rest: &[&[18, -6], &[24]],
    };
    let home = (0, minor);
    let bars_a = w.phrase(minor, THEME_MAJOR, THEME_MINOR);
    let a = w.write(&bars_a, minor, &ARIA, 9, true);
    w.add("A", home, &bars_a, a.clone(), Figure::WideArp, (P, P), SectionRole::Theme);
    let a1 = w.vary(&a, 1, &bars_a, minor);
    w.add("A ornamented", home, &bars_a, a1, Figure::WideArp, (P, Mp), SectionRole::Theme);

    let away = if minor { (3, false) } else { *w.rng.pick(&[(7u8, false), (9, true)]) };
    let bars_b = w.phrase(away.1, CONTRAST_MAJOR, CONTRAST_MINOR);
    let b = w.write(&bars_b, away.1, &ARIA, 10, false);
    w.add("B", away, &bars_b, b, Figure::WideArp, (Mp, F), SectionRole::Contrast).double = Double::Third;
    let a2 = w.vary(&a, 2, &bars_a, minor);
    w.add("A, second return", home, &bars_a, a2, Figure::WideArp, (P, Mp), SectionRole::Theme);

    let storm = w.rng.chance(0.5);
    if storm {
        // Middle section in the parallel or submediant key, then the aria once more.
        let dark = if minor { (8, false) } else { (0, true) };
        let bars = w.phrase(dark.1, CLOSED_MAJOR, CLOSED_MINOR);
        let tune = w.write(&bars, dark.1, &DARK, 6, true);
        w.add("Middle Section", dark, &bars, tune, Figure::RepeatedChords, (Mf, Ff), SectionRole::Develop).double =
            Double::Octave;
        let a3 = w.vary(&a, 2, &bars_a, minor);
        w.add("A, last return", home, &bars_a, a3, Figure::WideArp, (Mf, P), SectionRole::Theme);
    }
    let bars = harmony(if minor { "i@0 | iv@0 | V7@0 | I@0" } else { "I@0 | iv@0 | V7@0 | I@0" });
    let tune = w.write(&bars, minor, &ARIA, 11, true);
    w.add("Coda", home, &bars, tune, Figure::WideArp, (P, Pp), SectionRole::Frame);
    (
        if storm { "Nocturne (A A B A C A coda), 12/8" } else { "Nocturne (A A B A coda), 12/8" }.into(),
        vec!["ornamented returns", "singing melody over wide arpeggios", "tonic pedal in the coda"],
    )
}

fn waltz(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const DANCE: Cells = Cells {
        idea: &[&[8, 4], &[4, 4, 4], &[6, 2, 4], &[12]],
        flow: &[&[2, 2, 2, 2, 2, 2], &[4, 2, 2, 2, 2], &[6, 2, 4]],
        rest: &[&[8, -4], &[12], &[4, 4, -4]],
    };
    const WHIRL: Cells = Cells {
        idea: &[&[2, 2, 2, 2, 2, 2]],
        flow: &[&[2, 2, 2, 2, 2, 2]],
        rest: &[&[4, 4, -4], &[8, -4]],
    };
    const SONG: Cells = Cells {
        idea: &[&[12], &[8, 4]],
        flow: &[&[4, 4, 4], &[8, 4], &[8, 2, 2]],
        rest: &[&[12], &[8, -4]],
    };
    let home = (0, minor);
    let mut bars_a = w.phrase(minor, CONTRAST_MAJOR, CONTRAST_MINOR);
    bars_a.extend(w.phrase(minor, THEME_MAJOR, THEME_MINOR));
    let a = w.write(&bars_a, minor, &DANCE, 9, true);
    w.add("Waltz A", home, &bars_a, a.clone(), Figure::BassChord, (Mp, Mf), SectionRole::Theme);

    let rel = relative(minor);
    let mut bars = w.phrase(rel.1, THEME_MAJOR, THEME_MINOR);
    bars.extend(w.phrase(rel.1, CLOSED_MAJOR, CLOSED_MINOR));
    let b = w.write(&bars, rel.1, &WHIRL, 9, true);
    w.add("Waltz B", rel, &bars, b, Figure::BassChord, (P, F), SectionRole::Contrast);
    let a1 = w.vary(&a, 1, &bars_a, minor);
    w.add("Waltz A returns", home, &bars_a, a1, Figure::BassChord, (Mp, Mf), SectionRole::Theme);

    // Trio: slower-breathing tune in the subdominant (or parallel major).
    let trio = if minor { (0, false) } else { (5, false) };
    let mut bars = w.phrase(false, CLOSED_MAJOR, CLOSED_MINOR);
    bars.extend(w.phrase(false, THEME_MAJOR, THEME_MINOR));
    let c = w.write(&bars, false, &SONG, 8, true);
    w.add("Trio", trio, &bars, c, Figure::BassChord, (P, Mp), SectionRole::Contrast).double = Double::Third;

    w.add("Waltz A, last time", home, &bars_a, a, Figure::BassChord, (Mf, F), SectionRole::Theme).double =
        Double::Octave;
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let tune = w.write(&bars, minor, &WHIRL, 10, true);
    w.add("Coda", home, &bars, tune, Figure::BassChord, (F, Ff), SectionRole::Frame);
    (
        "Waltz (A B A trio A coda), 3/4".into(),
        vec!["bass-chord-chord accompaniment", "sixteen-bar strains", "trio in a new key"],
    )
}

fn minuet(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const COURTLY: Cells = Cells {
        idea: &[&[4, 4, 4], &[4, 2, 2, 4], &[2, 2, 4, 4]],
        flow: &[&[2, 2, 2, 2, 4], &[2, 2, 2, 2, 2, 2], &[4, 2, 2, 2, 2]],
        rest: &[&[8, -4], &[4, 4, -4]],
    };
    let home = (0, minor);
    let bars_a = w.phrase(minor, THEME_MAJOR, THEME_MINOR);
    let a = w.write(&bars_a, minor, &COURTLY, 8, true);
    let away = if minor { (3, false) } else { (7, false) };
    let bars_b = w.phrase(away.1, CONTRAST_MAJOR, CONTRAST_MINOR);
    let b = w.write(&bars_b, away.1, &COURTLY, 8, false);
    let first = |w: &mut Writer, labels: [&'static str; 3], level: u8| {
        let a_again = w.vary(&a, level, &bars_a, minor);
        w.add(labels[0], home, &bars_a, a.clone(), Figure::BassChord, (Mf, Mf), SectionRole::Theme);
        w.add(labels[1], away, &bars_b, b.clone(), Figure::Alberti, (P, Mf), SectionRole::Contrast);
        w.add(labels[2], home, &bars_a, a_again, Figure::BassChord, (Mf, F), SectionRole::Theme);
    };
    first(w, ["Minuet A", "Minuet B", "Minuet A returns"], 0);
    let trio = if minor { (0, false) } else { (5, false) };
    let bars = w.phrase(false, CLOSED_MAJOR, CLOSED_MINOR);
    let c = w.write(&bars, false, &COURTLY, 7, true);
    w.add("Trio", trio, &bars, c.clone(), Figure::Alberti, (P, P), SectionRole::Develop).double = Double::Third;
    let c1 = w.vary(&c, 1, &bars, false);
    w.add("Trio, repeat", trio, &bars, c1, Figure::Alberti, (P, Mp), SectionRole::Develop).double = Double::Third;
    first(w, ["Da capo A", "Da capo B", "Da capo A returns"], 1);
    (
        "Minuet and trio (A B A, trio, da capo), 3/4".into(),
        vec!["da capo form", "trio in a new key", "modulation to a related key"],
    )
}

fn prelude(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const SIGH: Cells = Cells {
        idea: &[&[12, 4], &[12, 3, 1], &[16]],
        flow: &[&[8, 8], &[12, 4], &[4, 4, 8]],
        rest: &[&[16], &[12, -4]],
    };
    let home = (0, minor);
    // Repeated chords sinking by half steps, or a flowing broken-chord figure.
    let sinking = w.rng.chance(0.5);
    let figure = if sinking { Figure::RepeatedChords } else { Figure::BrokenChord };
    let bars_a = if sinking {
        w.pick(
            minor,
            &["I@4 | V7@2 | v@2 | VI7@1 | ii@0 | II7@0 | V7@11 | I@7"],
            &["i@3 | V7@2 | v@2 | VI7@1 | iv@0 | II7@0 | iiø@0 | V7@11", "i@3 | viio7@2 | v@2 | VI7@1 | iv@0 | iv@0 | i@7 | V7"],
        )
    } else {
        w.pick(
            minor,
            &["I | ii7@0 | V7@11 | I | vi@0 | II7@0 | V@11 | Imaj7@11", "I | IV@0 | V7@0 | I | vi | II7@6 | V | V7"],
            &["i | iiø@0 | V7@11 | i | bVI@0 | iv@0 | viio7@11 | V7", "i | iv@0 | viio7@0 | i | bVI | iiø@5 | V | V7"],
        )
    };
    let a = w.write(&bars_a, minor, &SIGH, 7, false);
    w.add("Opening", home, &bars_a, a.clone(), figure, (P, P), SectionRole::Theme);
    let bars = w.pick(
        minor,
        &["I | vi@9 | IV | ii | III7@8 | vi | II7@6 | V7", "vi | iii@7 | IV | I@4 | ii | VI7@1 | ii | V7"],
        &["i | bVI | iv | iiø | bVII7@2 | bIII | bII@5 | V7", "bVI | bIII@7 | iv | i@3 | iiø | viio7@11 | i | V7"],
    );
    let b = refit(&a, &bars, minor, w.m);
    let b = w.vary(&b, 1, &bars, minor);
    w.add("Continuation", home, &bars, b, figure, (Mp, F), SectionRole::Develop);
    let bars = harmony(if minor {
        "bVI | bVI | bII@5 | bII@5 | i@7 | viio7@7 | i@7 | V7"
    } else {
        "IV | iv@8 | I@7 | viio7@7 | I@7 | II7@7 | V7sus4 | V7"
    });
    let c = w.write(&bars, minor, &SIGH, 11, false);
    w.add("Climax", home, &bars, c, figure, (F, Mf), SectionRole::Contrast).double = Double::Octave;
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let d = w.write(&bars, minor, &SIGH, 5, true);
    w.add("Close", home, &bars, d, figure, (P, Pp), SectionRole::Frame);
    (
        "Prelude (one figure: opening, continuation, climax, close)".into(),
        vec![
            if sinking { "bass sinking by half steps" } else { "broken-chord figuration" },
            "one figure throughout",
            "climax before the close",
        ],
    )
}

fn impromptu(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const RUN: Cells = Cells {
        idea: &[
            &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
            &[-1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        ],
        flow: &[
            &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
            &[2, 1, 1, 2, 1, 1, 2, 1, 1, 2, 1, 1],
        ],
        rest: &[&[1, 1, 1, 1, 1, 1, 1, 1, 4, -4], &[2, 1, 1, 1, 1, 1, 1, 8]],
    };
    const SONG: Cells = Cells {
        idea: &[&[8, 4, 4], &[12, 4], &[6, 2, 8]],
        flow: &[&[4, 4, 4, 4], &[8, 6, 2], &[6, 2, 4, 4]],
        rest: &[&[12, -4], &[16]],
    };
    let home = (0, minor);
    let open = harmony(if minor { "V | V | V7 | V7" } else { "V7 | V7 | V7@11 | V7" });
    w.add("Introduction", home, &open, Vec::new(), Figure::Rolling, (F, P), SectionRole::Frame);
    let mut bars_a = w.phrase(minor, CONTRAST_MAJOR, CONTRAST_MINOR);
    bars_a.extend(w.phrase(minor, THEME_MAJOR, THEME_MINOR));
    let a = w.write(&bars_a, minor, &RUN, 9, true);
    w.add("A", home, &bars_a, a.clone(), Figure::Rolling, (Mp, F), SectionRole::Theme);

    let away = if minor { (0, false) } else { (9, true) };
    let bars_b = w.phrase(away.1, CLOSED_MAJOR, CLOSED_MINOR);
    let b = w.write(&bars_b, away.1, &SONG, 8, true);
    w.add("B cantabile", away, &bars_b, b.clone(), Figure::Rolling, (P, Mp), SectionRole::Contrast);
    let b1 = w.vary(&b, 2, &bars_b, away.1);
    w.add("B ornamented", away, &bars_b, b1, Figure::Rolling, (Mp, Mf), SectionRole::Contrast);

    w.add("A returns", home, &bars_a, a, Figure::Rolling, (Mf, Ff), SectionRole::Theme).double = Double::Octave;
    // The slow tune comes back once more, quietly, in the home key.
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let echo = refit(&b, &bars, minor, w.m).into_iter().map(|n| Note { deg: n.deg - 7, ..n }).collect();
    w.add("Coda", home, &bars, echo, Figure::Rolling, (P, Pp), SectionRole::Frame);
    (
        "Ternary form (A B A coda)".into(),
        vec!["running sixteenths against slower waves", "cantabile middle section", "the middle theme echoes in the coda"],
    )
}

fn sonata(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const BOLD: Cells = Cells {
        idea: &[&[4, 4, 2, 2, 4], &[6, 2, 4, 4], &[4, 2, 2, 8], &[8, 2, 2, 2, 2]],
        flow: &[&[2, 2, 2, 2, 2, 2, 2, 2], &[4, 4, 2, 2, 2, 2], &[6, 2, 2, 2, 4]],
        rest: &[&[8, -8], &[4, 4, 4, -4], &[12, -4]],
    };
    const SINGING: Cells = Cells {
        idea: &[&[8, 4, 4], &[12, 2, 2], &[6, 2, 8]],
        flow: &[&[4, 4, 4, 4], &[8, 2, 2, 4], &[4, 4, 6, 2]],
        rest: &[&[12, -4], &[8, 4, -4]],
    };
    const BUSY: Cells = Cells {
        idea: &[&[2, 1, 1, 2, 1, 1, 2, 1, 1, 2, 1, 1], &[1, 1, 1, 1, 1, 1, 1, 1, 4, 4], &[4, 1, 1, 1, 1, 4, 1, 1, 1, 1]],
        flow: &[&[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1], &[2, 2, 2, 2, 2, 2, 2, 2]],
        rest: &[&[4, 4, 4, -4], &[8, -8]],
    };
    let home = (0, minor);
    let bars_1 = w.phrase(minor, THEME_MAJOR, THEME_MINOR);
    let first = w.write(&bars_1, minor, &BOLD, 8, true);
    w.add("First Theme", home, &bars_1, first.clone(), Figure::Alberti, (F, Mf), SectionRole::Theme);

    // The bridge drives to the dominant of the new key.
    let bars = w.pick(
        minor,
        &["I | IV | ii@5 | V | vi | II7@6 | V@2 | II7", "I | V7@11 | I | vi | II7@6 | V | II7@6 | II7"],
        &["i | iv@8 | bVII7 | bIII | bVI | iv | bVII | bVII7", "i | V7@11 | i | bVI | iv | bVII7@2 | bIII@7 | bVII7"],
    );
    let bridge = w.write(&bars, minor, &BUSY, 8, false);
    w.add("Transition", home, &bars, bridge.clone(), Figure::Octaves, (Mf, F), SectionRole::Develop);

    let second_key = if minor { (3, false) } else { (7, false) };
    let which = w.rng.range(CLOSED_MAJOR.len());
    let bars_2 = harmony(CLOSED_MAJOR[which]);
    let second = w.write(&bars_2, false, &SINGING, 8, true);
    w.add("Second Theme", second_key, &bars_2, second.clone(), Figure::Alberti, (P, Mp), SectionRole::Contrast);
    let closing_major = harmony("I | IV | I@7 V7 | I");
    let closing = w.write(&closing_major, false, &BUSY, 9, true);
    w.add("Closing Theme", second_key, &closing_major, closing.clone(), Figure::Octaves, (Mf, F), SectionRole::Frame);

    // Development: the first theme's opening travels through distant keys.
    let model = |minor: bool| {
        harmony(if minor { "i | i@3 | viio7@11 | V7@11" } else { "I | I@4 | viio7@11 | V7@11" })
    };
    let route: [(u8, bool); 3] = *w.rng.pick(&if minor {
        [[(3, true), (5, true), (7, true)], [(5, true), (10, true), (8, false)], [(7, true), (2, true), (8, false)]]
    } else {
        [[(7, true), (2, true), (9, true)], [(9, true), (4, true), (5, false)], [(0, true), (8, false), (5, true)]]
    });
    let labels = ["Development 1", "Development 2", "Development 3"];
    for (i, &k) in route.iter().enumerate() {
        let bars = model(k.1);
        let motif = refit(&first, &bars, k.1, w.m);
        let motif = w.vary(&motif, i as u8, &bars, k.1);
        let dynamics = [(P, Mf), (Mf, F), (F, Ff)][i];
        let figure = if i == 0 { Figure::RepeatedChords } else { Figure::Octaves };
        w.add(labels[i], k, &bars, motif, figure, dynamics, SectionRole::Develop).double =
            if i == 2 { Double::Octave } else { Double::No };
    }
    let bars = harmony(if minor { "i@7 | viio7@7 | i@7 | V7" } else { "I@7 | viio7@7 | i@7 | V7" });
    let wait = w.write(&bars, minor, &BUSY, 6, false);
    w.add("Retransition", home, &bars, wait, Figure::Pedal, (F, P), SectionRole::Develop);

    w.add("Recapitulation", home, &bars_1, first.clone(), Figure::Alberti, (F, F), SectionRole::Theme);
    // This time the bridge stays home, and so does the second theme.
    let bars = harmony(if minor { "i | iv | iiø@5 | V7" } else { "I | IV | II7@6 | V7" });
    let short = refit(&bridge, &bars, minor, w.m);
    w.add("Transition, recap", home, &bars, short, Figure::Octaves, (Mf, F), SectionRole::Develop);
    let bars_2 = if minor { harmony(CLOSED_MINOR[which % CLOSED_MINOR.len()]) } else { bars_2 };
    let second_home = refit(&second, &bars_2, minor, w.m);
    w.add("Second Theme, home key", home, &bars_2, second_home, Figure::Alberti, (P, Mf), SectionRole::Contrast);
    let bars = if minor { harmony("i | iv | i@7 V7 | i") } else { closing_major };
    let closing = refit(&closing, &bars, minor, w.m);
    w.add("Closing Theme, recap", home, &bars, closing, Figure::Octaves, (Mf, F), SectionRole::Frame);
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let end = refit(&first, &bars, minor, w.m);
    w.add("Coda", home, &bars, end, Figure::Octaves, (Mf, Ff), SectionRole::Frame).double = Double::Octave;
    (
        "Sonata form (exposition, development, recapitulation)".into(),
        vec![
            "two themes in two keys",
            "development of the opening motif",
            "second theme returns in the home key",
        ],
    )
}

fn rondo(w: &mut Writer, minor: bool) -> Plan {
    use Dynamic::*;
    const PLAYFUL: Cells = Cells {
        idea: &[&[2, 2, 2, 2, 4, 4], &[2, 2, 4, 2, 2, 4], &[4, 2, 2, 4, 4], &[1, 1, 2, 1, 1, 2, 4, 4]],
        flow: &[&[2, 2, 2, 2, 2, 2, 2, 2], &[4, 2, 2, 2, 2, 4]],
        rest: &[&[4, 4, -8], &[8, -8], &[4, 4, 4, -4]],
    };
    const SONG: Cells = Cells {
        idea: &[&[8, 4, 4], &[6, 2, 8]],
        flow: &[&[4, 4, 4, 4], &[8, 2, 2, 4]],
        rest: &[&[12, -4], &[8, -8]],
    };
    let home = (0, minor);
    let bars_a = w.phrase(minor, THEME_MAJOR, THEME_MINOR);
    let a = w.write(&bars_a, minor, &PLAYFUL, 9, true);
    w.add("Rondo A", home, &bars_a, a.clone(), Figure::Alberti, (Mp, Mf), SectionRole::Theme);
    let away = if minor { (3, false) } else { (7, false) };
    let bars = w.phrase(away.1, CONTRAST_MAJOR, CONTRAST_MINOR);
    let b = w.write(&bars, away.1, &PLAYFUL, 8, false);
    w.add("Episode B", away, &bars, b, Figure::RepeatedChords, (Mf, F), SectionRole::Contrast);
    let a1 = w.vary(&a, 1, &bars_a, minor);
    w.add("Rondo A, second time", home, &bars_a, a1, Figure::Alberti, (P, Mf), SectionRole::Theme);
    let dark = if minor { (8, false) } else { *w.rng.pick(&[(9u8, true), (0, true)]) };
    let mut bars = w.phrase(dark.1, CLOSED_MAJOR, CLOSED_MINOR);
    bars.extend(w.phrase(dark.1, CONTRAST_MAJOR, CONTRAST_MINOR));
    let c = w.write(&bars, dark.1, &SONG, 7, false);
    w.add("Episode C", dark, &bars, c, Figure::Rolling, (Mp, F), SectionRole::Develop).double = Double::Third;
    let a2 = w.vary(&a, 1, &bars_a, minor);
    w.add("Rondo A, last time", home, &bars_a, a2, Figure::Alberti, (Mf, F), SectionRole::Theme).double = Double::Octave;
    let bars = w.phrase(minor, CODA_MAJOR, CODA_MINOR);
    let tune = refit(&a, &bars, minor, w.m);
    w.add("Coda", home, &bars, tune, Figure::Octaves, (F, Ff), SectionRole::Frame);
    (
        "Rondo form (A B A C A coda)".into(),
        vec!["refrain and episodes", "episodes in related keys", "varied refrain"],
    )
}

// ───────────────────────────── Rendering ─────────────────────────────

fn render(s: Section, m: Meter, home: u8, last: bool, rng: &mut Rng) -> PieceSection {
    let tonic = (home + s.key.0) % 12;
    let minor = s.key.1;
    let steps = s.bars.len() * m.bar;
    // Melody tonic between G3 and F#4, so step 7 sits around middle register.
    let base = if tonic >= 7 { 48 + tonic as i32 } else { 60 + tonic as i32 };
    let mut melody = Voice::new(steps);
    let notes = s.tune.len().max(1) as f32;
    for (i, n) in s.tune.iter().enumerate() {
        let chord = harm_at(&s.bars, m, n.step).chord;
        let pitch = (base + semis(n.deg, minor, &chord) + n.bend as i32).clamp(45, 100) as u8;
        let mut stack = vec![pitch];
        match s.double {
            Double::Octave if n.len >= 2 || n.step % m.pulse == 0 => stack.insert(0, pitch - 12),
            Double::Third if n.len >= m.pulse.min(4) && n.bend == 0 => {
                let below = (2..=5).map(|d| n.deg - d).find(|&d| is_chord_tone(d, minor, &chord));
                if let Some(d) = below {
                    let p = (base + semis(d, minor, &chord)) as u8;
                    if pitch > p + 2 {
                        stack.insert(0, p);
                    }
                }
            }
            _ => {}
        }
        // Lean into bar lines and swell towards the middle of the section.
        let place = n.step % m.bar;
        let accent = if place == 0 { 8 } else if place % m.pulse == 0 { 3 } else { -5 };
        let swell = (8.0 * (std::f32::consts::PI * i as f32 / notes).sin()) as i32;
        melody.put(n.step, &stack, n.len, 90 + accent + swell + rng.range(7) as i32 - 3);
    }

    let (mut inner, mut bass) = accompany(s.figure, &s.bars, m, tonic, &s.silent, rng);
    if last {
        // End on one held chord.
        let at = steps - m.bar;
        let h = harm_at(&s.bars, m, at);
        for v in [&mut inner, &mut bass] {
            v.steps[at..].iter_mut().for_each(|x| x.clear());
            v.vels[at..].iter_mut().for_each(|x| *x = 0);
        }
        let root = 36 + (tonic + h.chord.offset) % 12;
        bass.put(at, &[root - if root >= 40 { 12 } else { 0 }, root], m.bar, 76);
        inner.put(at, &voice_lead(&h.chord, tonic, &[], 52, 69), m.bar, 68);
    }

    let loud = s.dynamics.0.max(s.dynamics.1) >= Dynamic::F;
    let mut strings = Voice::new(steps);
    let mut timpani = Voice::new(steps);
    let mut prev: Vec<u8> = Vec::new();
    for (b, bar) in s.bars.iter().enumerate() {
        for (at, len, h) in spans(bar, m) {
            let v = voice_lead(&h.chord, tonic, &prev, 55, 76);
            strings.put(b * m.bar + at, &v, len, 60);
            prev = v;
        }
        // Two drums, tonic and dominant: cadences, and downbeats when it's loud.
        let h = bar[0];
        let drum = match h.chord.offset {
            0 => Some(tonic),
            7 => Some((tonic + 7) % 12),
            _ => None,
        };
        if let Some(pc) = drum.filter(|_| b % 4 == 3 || (loud && b % 2 == 0)) {
            let note = 41 + (pc + 12 - 5) % 12;
            timpani.put(b * m.bar, &[note], m.bar.min(12), if loud { 78 } else { 62 });
        }
    }

    PieceSection {
        label: s.label.to_string(),
        key: format!(
            "{} {}",
            crate::theory::NOTE_NAMES[tonic as usize],
            if minor { "minor" } else { "major" }
        ),
        chords: s.bars.iter().flatten().map(|h| h.chord).collect(),
        tonic,
        dynamics: s.dynamics,
        role: s.role,
        beats: steps as f32 / 4.0,
        melody,
        inner,
        bass,
        strings,
        timpani,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progressions::distinct_roots;

    const KINDS: [PieceKind; 9] = [
        PieceKind::Bagatelle,
        PieceKind::Adagio,
        PieceKind::Nocturne,
        PieceKind::Waltz,
        PieceKind::Minuet,
        PieceKind::Prelude,
        PieceKind::Impromptu,
        PieceKind::Sonata,
        PieceKind::Rondo,
    ];

    fn each_piece(mut check: impl FnMut(PieceKind, bool, &Piece)) {
        for kind in KINDS {
            for minor in [false, true] {
                for seed in [1u32, 7, 42, 99, 1234] {
                    let piece = compose_piece(kind, 90.0, (seed % 12) as u8, minor, &mut Rng::new(seed));
                    check(kind, minor, &piece);
                }
            }
        }
    }

    #[test]
    fn every_harmony_token_parses() {
        let banks = [
            THEME_MAJOR, THEME_MINOR, CONTRAST_MAJOR, CONTRAST_MINOR, CLOSED_MAJOR, CLOSED_MINOR, CODA_MAJOR, CODA_MINOR,
        ];
        for text in banks.iter().flat_map(|b| b.iter()) {
            assert_eq!(text.split('|').count(), 8, "{text}");
            for token in text.split(['|', ' ']).filter(|t| !t.is_empty()) {
                let name = token.split('@').next().unwrap();
                assert!(parse_chord(name).is_some(), "{token} in {text}");
            }
        }
    }

    #[test]
    fn sections_fit_the_grid_and_the_keyboard() {
        each_piece(|kind, minor, p| {
            assert!(p.sections.len() >= 4, "{kind:?}");
            for s in &p.sections {
                // Mobile lays sections out in blocks of four beats.
                assert_eq!(s.beats % 4.0, 0.0, "{kind:?} {} is {} beats", s.label, s.beats);
                for v in [&s.melody, &s.inner, &s.bass, &s.strings, &s.timpani] {
                    assert_eq!(v.steps.len() as f32, s.beats * 4.0);
                    for (i, notes) in v.steps.iter().enumerate() {
                        assert!(i + v.holds[i] as usize <= v.steps.len());
                        assert!(notes.iter().all(|n| (24..=103).contains(n)), "{kind:?} {}: {notes:?}", s.label);
                    }
                }
                assert!(!s.bass.is_empty() && !s.inner.is_empty(), "{kind:?} {} minor={minor}", s.label);
            }
        });
    }

    #[test]
    fn melodies_sing() {
        each_piece(|kind, _, p| {
            for s in &p.sections {
                let line: Vec<(usize, i32)> = s
                    .melody
                    .steps
                    .iter()
                    .enumerate()
                    .filter_map(|(i, n)| n.last().map(|&n| (i, n as i32)))
                    .collect();
                if line.len() < 8 {
                    continue;
                }
                let leaps = line.windows(2).filter(|w| (w[1].1 - w[0].1).abs() > 12).count();
                assert!(leaps * 8 <= line.len(), "{kind:?} {}: {leaps} wide leaps in {}", s.label, line.len());
                let same = line.windows(2).filter(|w| w[1].1 == w[0].1).count();
                assert!(same * 2 <= line.len(), "{kind:?} {}: stuck on one note", s.label);
                // One line: notes stop before the next one starts.
                for w in line.windows(2) {
                    assert!(w[0].0 + s.melody.holds[w[0].0] as usize <= w[1].0, "{kind:?} {} overlaps", s.label);
                }
            }
        });
    }

    #[test]
    fn pieces_leave_home_and_come_back() {
        each_piece(|kind, _, p| {
            let last = p.sections.last().unwrap();
            assert_eq!(last.chords.last().unwrap().offset, 0, "{kind:?} ends away from the tonic");
            let roots: Vec<Chord> = p
                .sections
                .iter()
                .flat_map(|s| s.chords.iter().map(|c| Chord { offset: (c.offset + s.tonic) % 12, ..*c }))
                .collect();
            assert!(distinct_roots(&roots) >= 6, "{kind:?} uses {} roots", distinct_roots(&roots));
            if kind != PieceKind::Prelude {
                assert!(p.sections.iter().any(|s| s.key != p.sections[0].key), "{kind:?} never changes key");
            }
        });
    }

    #[test]
    fn seeds_write_different_themes() {
        for kind in KINDS {
            let themes: std::collections::HashSet<Vec<Vec<u8>>> = (1..20u32)
                .map(|seed| {
                    let p = compose_piece(kind, 90.0, 9, true, &mut Rng::new(seed * 7919));
                    p.sections.iter().find(|s| !s.melody.is_empty()).unwrap().melody.steps.clone()
                })
                .collect();
            assert!(themes.len() >= 14, "{kind:?}: only {} themes from 19 seeds", themes.len());
        }
    }

    #[test]
    fn returning_themes_are_varied_not_copied() {
        let p = compose_piece(PieceKind::Nocturne, 66.0, 9, false, &mut Rng::new(5));
        let count = |v: &Voice| v.steps.iter().filter(|s| !s.is_empty()).count();
        let (first, again) = (&p.sections[0], &p.sections[1]);
        assert_eq!(first.chords, again.chords);
        assert!(count(&again.melody) > count(&first.melody), "the return adds ornaments");
        assert_eq!(first.melody.steps[0], again.melody.steps[0], "but it is the same tune");
    }

    #[test]
    fn recapitulation_brings_the_second_theme_home() {
        for minor in [false, true] {
            let p = compose_piece(PieceKind::Sonata, 108.0, 0, minor, &mut Rng::new(3));
            let key = |label: &str| p.sections.iter().find(|s| s.label == label).unwrap().key.clone();
            assert_eq!(key("First Theme"), key("Recapitulation"));
            assert_ne!(key("Second Theme"), key("First Theme"));
            assert_eq!(key("Second Theme, home key"), key("First Theme"));
        }
    }
}
