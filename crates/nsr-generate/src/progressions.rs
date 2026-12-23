//! Progressions longer than a four-chord loop.
//!
//! Phrases of eight chords on five, six or seven different roots. Some come
//! from a small set of proven patterns, the rest are walked through a table of
//! which chord likes to follow which, so a new seed really gives a new
//! progression instead of the next entry of a list.

use crate::theory::{parse_chord, parse_progression, Chord, Genre, Rng, Q};

/// How many different chord roots a progression visits.
pub fn distinct_roots(prog: &[Chord]) -> usize {
    let mut seen = [false; 12];
    for c in prog {
        seen[c.offset as usize % 12] = true;
    }
    seen.iter().filter(|s| **s).count()
}

/// Styles that live on a short vamp. Wide progressions would break the groove.
pub fn is_vamp_genre(genre: Genre) -> bool {
    matches!(
        genre,
        Genre::Trap | Genre::Reggae | Genre::Funk | Genre::Ambient | Genre::Minimalist
    )
}

type Moves = &'static [(&'static str, &'static [(&'static str, u8)])];

const MAJOR_MOVES: Moves = &[
    ("I", &[("V", 5), ("vi", 5), ("IV", 5), ("iii", 4), ("ii", 3), ("bVII", 1)]),
    ("ii", &[("V", 6), ("IV", 2), ("iii", 2), ("viio", 1)]),
    ("iii", &[("vi", 5), ("IV", 5), ("ii", 2)]),
    ("IV", &[("V", 4), ("I", 3), ("ii", 3), ("iii", 2), ("viio", 1), ("bVII", 1)]),
    ("V", &[("vi", 4), ("I", 4), ("IV", 3), ("iii", 2)]),
    ("vi", &[("IV", 5), ("ii", 4), ("iii", 3), ("V", 3)]),
    ("viio", &[("iii", 3), ("I", 3)]),
    ("bVII", &[("IV", 4), ("I", 2), ("V", 1)]),
];

const MINOR_MOVES: Moves = &[
    ("i", &[("bVI", 5), ("iv", 5), ("bVII", 4), ("bIII", 4), ("v", 3)]),
    ("iio", &[("V", 6)]),
    ("bII", &[("V", 5), ("bVII", 1)]),
    ("bIII", &[("bVII", 5), ("bVI", 4), ("iv", 4), ("iio", 1)]),
    ("iv", &[("V", 4), ("bVII", 4), ("i", 2), ("bVI", 2), ("bII", 1)]),
    ("v", &[("bVI", 5), ("iv", 3), ("bIII", 1)]),
    ("V", &[("i", 5), ("bVI", 4)]),
    ("bVI", &[("bIII", 5), ("bVII", 4), ("iv", 4), ("iio", 2), ("bII", 1), ("V", 2)]),
    ("bVII", &[("bIII", 5), ("i", 3), ("bVI", 3), ("v", 1)]),
];

const MAJOR_PHRASES: &[&str] = &[
    "I V vi iii IV I IV V",
    "I iii vi IV I V IV V",
    "I vi ii V iii vi ii V",
    "I V vi iii IV I ii V",
    "I iii IV iv I vi ii V",
    "IV V iii vi ii V I I",
    "I ii iii IV V vi IV V",
    "I V bVII IV vi iii ii V",
    "I viio iii vi ii V IV V",
    "I IV viio iii vi ii V I",
];

const MINOR_PHRASES: &[&str] = &[
    "i bVI bIII bVII iv i bVI bVII",
    "i v bVI bIII iv i iv V",
    "i bVII bVI v iv bVII i V",
    "i iv bVII bIII bVI iv V i",
    "i bVII bVI bIII iv i V V",
    "i bIII bVII iv bVI bIII iv V",
    "i iv bVII bIII bVI iio V i",
    "i bIII bVII bVI iv bII V i",
];

fn moves_from(table: Moves, from: &str) -> &'static [(&'static str, u8)] {
    table.iter().find(|m| m.0 == from).map_or(&[], |m| m.1)
}

/// An eight-chord phrase on exactly `roots` (5 to 7) different roots.
pub fn wide_progression(genre: Genre, minor: bool, roots: usize, rng: &mut Rng) -> Vec<Chord> {
    let roots = roots.clamp(5, 7);
    let plain = if rng.chance(0.6) {
        walk(minor, roots, rng)
    } else {
        None
    };
    let plain = plain.unwrap_or_else(|| {
        let phrases = if minor { MINOR_PHRASES } else { MAJOR_PHRASES };
        let fits: Vec<Vec<Chord>> = phrases
            .iter()
            .map(|p| parse_progression(p))
            .filter(|p| distinct_roots(p) == roots)
            .collect();
        rng.pick(&fits).clone()
    });
    plain.into_iter().map(|c| dress(c, genre, rng)).collect()
}

fn walk(minor: bool, roots: usize, rng: &mut Rng) -> Option<Vec<Chord>> {
    let table = if minor { MINOR_MOVES } else { MAJOR_MOVES };
    let starts: &[&str] = if minor {
        &["i", "i", "i", "i", "bVI", "iv"]
    } else {
        &["I", "I", "I", "I", "vi", "IV"]
    };
    for _ in 0..200 {
        let mut path = vec![*rng.pick(starts)];
        while path.len() < 8 {
            let options = moves_from(table, path[path.len() - 1]);
            let total: usize = options.iter().map(|o| o.1 as usize).sum();
            if total == 0 {
                break;
            }
            let mut roll = rng.range(total);
            for &(to, weight) in options {
                if roll < weight as usize {
                    path.push(to);
                    break;
                }
                roll -= weight as usize;
            }
        }
        if path.len() < 8 {
            continue;
        }
        // The end has to lead back to the top: a dominant, or home after one.
        let dominant = |c: &str| matches!(c, "V" | "bVII" | "viio");
        let closes = dominant(path[7]) || (matches!(path[7], "I" | "i") && dominant(path[6]));
        // Two identical halves are a four-chord loop again.
        if !closes || path[..4] == path[4..] {
            continue;
        }
        let prog: Vec<Chord> = path.iter().filter_map(|c| parse_chord(c)).collect();
        if distinct_roots(&prog) == roots {
            return Some(prog);
        }
    }
    None
}

/// Give plain triads the chord colour of the genre.
fn dress(c: Chord, genre: Genre, rng: &mut Rng) -> Chord {
    let sevenths = matches!(
        genre,
        Genre::Jazz | Genre::RnB | Genre::Bossa | Genre::HipHop | Genre::Impressionist | Genre::Ambient | Genre::Funk
    );
    let q = match c.q {
        Q::Maj if c.offset == 7 && (sevenths || rng.chance(0.2)) => Q::Dom7,
        Q::Maj if sevenths && c.offset == 10 && genre == Genre::Funk => Q::Dom7,
        Q::Maj if sevenths => {
            if rng.chance(0.3) { Q::Maj9 } else { Q::Maj7 }
        }
        Q::Min if sevenths => {
            if rng.chance(0.3) { Q::Min9 } else { Q::Min7 }
        }
        Q::Dim if sevenths => Q::HalfDim,
        Q::Maj if matches!(genre, Genre::Pop | Genre::Edm | Genre::Synthwave) && rng.chance(0.12) => Q::Add9,
        q => q,
    };
    Chord { q, ..c }
}

/// Turn a short loop into an eight-chord phrase whose second half answers the
/// first: one or two chords are swapped for relatives that share two notes.
pub fn answer_phrase(prog: &[Chord], minor: bool, genre: Genre, rng: &mut Rng) -> Vec<Chord> {
    if prog.is_empty() || prog.len() > 4 {
        return prog.to_vec();
    }
    let mut out: Vec<Chord> = prog.iter().copied().cycle().take(8).collect();
    let swap = |c: Chord, rng: &mut Rng| -> Option<Chord> {
        let options: &[&str] = match (minor, c.offset) {
            (false, 0) => &["vi", "iii"],
            (false, 2) => &["IV", "vi"],
            (false, 4) => &["I", "vi"],
            (false, 5) => &["ii", "vi"],
            (false, 7) => &["iii", "ii"],
            (false, 9) => &["IV", "ii", "iii"],
            (false, 10) => &["IV", "ii"],
            (true, 0) => &["bVI", "bIII"],
            (true, 3) => &["i", "bVI", "v"],
            (true, 5) => &["bVI", "bII"],
            (true, 7) => &["bVII", "bIII"],
            (true, 8) => &["iv", "i"],
            (true, 10) => &["V", "v", "iv"],
            _ => return None,
        };
        parse_chord(rng.pick(options))
    };
    // Never the first chord of the answer: hearing it again is what makes it one.
    let first = 5 + rng.range(2);
    for i in [first, 7] {
        if i == 7 && rng.chance(0.35) {
            continue;
        }
        if let Some(c) = swap(out[i], rng) {
            if out[i - 1].offset != c.offset && (i == 7 || out[i + 1].offset != c.offset) {
                out[i] = dress(c, genre, rng);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_progressions_hit_the_requested_roots() {
        for seed in 1..60u32 {
            let mut rng = Rng::new(seed);
            for minor in [false, true] {
                for roots in 5..=7 {
                    let p = wide_progression(Genre::Pop, minor, roots, &mut rng);
                    assert_eq!(p.len(), 8);
                    assert_eq!(distinct_roots(&p), roots, "{p:?}");
                }
            }
        }
    }

    #[test]
    fn walks_rarely_repeat() {
        let all: std::collections::HashSet<Vec<u8>> = (1..200u32)
            .map(|seed| {
                wide_progression(Genre::Rock, seed % 2 == 0, 5 + seed as usize % 3, &mut Rng::new(seed))
                    .iter()
                    .map(|c| c.offset)
                    .collect()
            })
            .collect();
        assert!(all.len() > 90, "only {} different progressions", all.len());
    }

    #[test]
    fn every_move_leads_somewhere() {
        for table in [MAJOR_MOVES, MINOR_MOVES] {
            for (from, options) in table {
                assert!(parse_chord(from).is_some(), "{from}");
                for (to, _) in *options {
                    assert!(!moves_from(table, to).is_empty(), "{from} to {to} is a dead end");
                }
            }
        }
    }

    #[test]
    fn answers_keep_the_first_half() {
        let loop4 = parse_progression("I V vi IV");
        let mut changed = 0;
        for seed in 1..40u32 {
            let p = answer_phrase(&loop4, false, Genre::Pop, &mut Rng::new(seed));
            assert_eq!(p.len(), 8);
            assert_eq!(p[..4], loop4[..]);
            assert_eq!(p[4], loop4[0]);
            changed += (p[4..] != loop4[..]) as usize;
        }
        assert!(changed > 30, "{changed}");
    }
}
