/** Desktop generate_theory parity — Roman numerals, genre banks, chord qualities. */

export type Genre =
  | "pop"
  | "edm"
  | "synthwave"
  | "hiphop"
  | "trap"
  | "rnb"
  | "funk"
  | "rock"
  | "metal"
  | "jazz"
  | "blues"
  | "reggae"
  | "latin"
  | "bossa"
  | "afro"
  | "ambient"
  | "country"
  | "world"
  | "classical"
  | "baroque"
  | "romantic"
  | "impressionist"
  | "minimalist"
  | "cinematic";

export type Q =
  | "maj"
  | "min"
  | "dim"
  | "aug"
  | "sus2"
  | "sus4"
  | "maj7"
  | "min7"
  | "dom7"
  | "halfDim"
  | "dim7"
  | "maj6"
  | "min6"
  | "add9"
  | "maj9"
  | "min9"
  | "dom9"
  | "dom13"
  | "dom7sus4"
  | "dom7b9";

export type TheoryChord = { offset: number; q: Q };

export const NOTE_NAMES = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"] as const;

const Q_INTERVALS: Record<Q, number[]> = {
  maj: [0, 4, 7],
  min: [0, 3, 7],
  dim: [0, 3, 6],
  aug: [0, 4, 8],
  sus2: [0, 2, 7],
  sus4: [0, 5, 7],
  maj7: [0, 4, 7, 11],
  min7: [0, 3, 7, 10],
  dom7: [0, 4, 7, 10],
  halfDim: [0, 3, 6, 10],
  dim7: [0, 3, 6, 9],
  maj6: [0, 4, 7, 9],
  min6: [0, 3, 7, 9],
  add9: [0, 4, 7, 14],
  maj9: [0, 4, 7, 11, 14],
  min9: [0, 3, 7, 10, 14],
  dom9: [0, 4, 7, 10, 14],
  dom13: [0, 4, 10, 14, 21],
  dom7sus4: [0, 5, 7, 10],
  dom7b9: [0, 4, 7, 10, 13],
};

const Q_SUFFIX: Record<Q, string> = {
  maj: "",
  min: "m",
  dim: "dim",
  aug: "aug",
  sus2: "sus2",
  sus4: "sus4",
  maj7: "maj7",
  min7: "m7",
  dom7: "7",
  halfDim: "m7b5",
  dim7: "dim7",
  maj6: "6",
  min6: "m6",
  add9: "add9",
  maj9: "maj9",
  min9: "m9",
  dom9: "9",
  dom13: "13",
  dom7sus4: "7sus4",
  dom7b9: "7b9",
};

export function chordIntervals(q: Q): number[] {
  return Q_INTERVALS[q];
}

export function chordName(keyPc: number, chord: TheoryChord): string {
  const root = (keyPc + chord.offset) % 12;
  return `${NOTE_NAMES[root]}${Q_SUFFIX[chord.q]}`;
}

export function chordNotesMidi(keyPc: number, chord: TheoryChord, octaveBase: number): number[] {
  const root = octaveBase + ((keyPc + chord.offset) % 12);
  return chordIntervals(chord.q).map((i) => root + i);
}

export class Rng {
  private s: number;
  constructor(seed: number) {
    this.s = (Math.imul(seed || 1, 0x9e3779b9) | 1) >>> 0;
  }
  next(): number {
    let x = this.s;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.s = x >>> 0;
    return this.s;
  }
  f(): number {
    return (this.next() >>> 8) / (1 << 24);
  }
  range(n: number): number {
    return n <= 0 ? 0 : this.next() % n;
  }
  chance(p: number): boolean {
    return this.f() < p;
  }
  pick<T>(items: readonly T[]): T {
    return items[this.range(items.length)]!;
  }
}

function qualityFromSuffix(suffix: string, upper: boolean): Q | null {
  switch (suffix) {
    case "":
      return upper ? "maj" : "min";
    case "7":
      return upper ? "dom7" : "min7";
    case "9":
      return upper ? "dom9" : "min9";
    case "6":
      return upper ? "maj6" : "min6";
    case "maj7":
      return "maj7";
    case "maj9":
      return "maj9";
    case "add9":
      return upper ? "add9" : "min9";
    case "sus2":
      return "sus2";
    case "sus4":
      return "sus4";
    case "7sus4":
      return "dom7sus4";
    case "ø":
    case "m7b5":
      return "halfDim";
    case "o":
    case "dim":
      return "dim";
    case "o7":
      return "dim7";
    case "+":
      return "aug";
    case "13":
      return "dom13";
    case "7b9":
      return "dom7b9";
    default:
      return null;
  }
}

export function parseChord(token: string): TheoryChord | null {
  let s = token;
  let acc = 0;
  while (s.startsWith("b") || s.startsWith("#")) {
    if (s.startsWith("b")) {
      acc -= 1;
      s = s.slice(1);
    } else {
      acc += 1;
      s = s.slice(1);
    }
  }
  const numerals: [string, number][] = [
    ["VII", 11],
    ["III", 4],
    ["IV", 5],
    ["VI", 9],
    ["II", 2],
    ["V", 7],
    ["I", 0],
  ];
  for (const [num, semis] of numerals) {
    if (s.length < num.length) continue;
    const head = s.slice(0, num.length);
    if (head.toUpperCase() !== num) continue;
    const upper = head[0]! >= "A" && head[0]! <= "Z";
    const q = qualityFromSuffix(s.slice(num.length), upper);
    if (!q) return null;
    return { offset: (((semis + acc) % 12) + 12) % 12, q };
  }
  return null;
}

export function parseProgression(text: string): TheoryChord[] {
  return text.split(/\s+/).map(parseChord).filter((c): c is TheoryChord => !!c);
}

/** Desktop banks(genre) — major / minor Roman-numeral progressions. */
function banks(genre: Genre): { maj: string[]; min: string[] } {
  switch (genre) {
    case "pop":
      return {
        maj: ["I V vi IV", "vi IV I V", "I vi IV V", "I IV vi V", "IV I V vi", "I V vi iii IV I IV V", "I iii IV V", "Iadd9 V vi7 IVmaj7", "IV V iii vi", "I V vi iii"],
        min: ["i bVI bIII bVII", "i bVII bVI bVII", "i iv bVI bVII", "i bIII bVII iv", "i bVI iv V", "bVI bVII i i"],
      };
    case "edm":
      return {
        maj: ["I V vi IV", "IV V vi vi", "vi IV I V", "IV I V vi"],
        min: ["i bVI bIII bVII", "i bVII bVI bVII", "bVI bVII i i", "i v bVI iv", "i bIII bVII bVI", "i bVI bVII V"],
      };
    case "synthwave":
      return {
        maj: ["I bVII IV IV", "vi IV I V", "I V vi IV"],
        min: ["i bVI bIII bVII", "i bVII bVI V", "i bVImaj7 bIIImaj7 bVII", "i iv bVII bIII", "i bVI iv bVII"],
      };
    case "hiphop":
      return {
        maj: ["ii7 V7 Imaj7 vi7", "Imaj7 IVmaj7", "IVmaj7 iii7 ii7 Imaj7", "ii9 V9 Imaj9 Imaj9", "vi7 ii7 V7 Imaj7"],
        min: ["i7 iv7", "i9 iv9 bVIImaj7 bIIImaj7", "i7 bVImaj7 v7 iv7", "i7 i7 bVImaj7 V7", "iiø V7b9 i7 i7"],
      };
    case "trap":
      return {
        maj: ["vi IV", "I vi IV V"],
        min: ["i bVI", "i iv", "i bII", "i bVI iv V", "i bVI bIII bVII", "i v bVI bVII", "i i bVI V"],
      };
    case "rnb":
      return {
        maj: ["Imaj9 vi9 ii9 V13", "IVmaj9 iii7 ii9 Imaj9", "ii9 V13 Imaj9 Imaj9", "Imaj7 iii7 IVmaj7 V7sus4", "vi9 ii9 V7sus4 Imaj9"],
        min: ["i9 iv9", "i9 bVImaj7 iv9 V7b9", "i9 bVIImaj7 bVImaj7 V7"],
      };
    case "funk":
      return {
        maj: ["I7 I7 IV7 I7", "I9 IV9", "I7 bVII7 IV7 I7"],
        min: ["i7 IV7", "i9 IV9", "i7 i7 IV7 bVII7", "i7 bIII7 IV7 i7"],
      };
    case "rock":
      return {
        maj: ["I bVII IV I", "I IV V IV", "I V IV IV", "I bIII IV I", "I IV I V", "vi IV I V", "I V vi IV"],
        min: ["i bVII bVI bVII", "i bVI bVII i", "i iv bVII bIII", "i bIII bVII IV"],
      };
    case "metal":
      return {
        maj: ["i bVI bVII i"],
        min: ["i bVI bVII i", "i bII i bVII", "i bVI bIII bVII", "i iv bVI V", "i i bII bVI"],
      };
    case "jazz":
      return {
        maj: ["ii7 V7 Imaj7 VI7", "Imaj7 vi7 ii7 V7", "iii7 VI7 ii7 V7", "Imaj7 VI7 ii7 V7", "Imaj7 VI7 ii7 V7 iii7 VI7 ii7 V7", "ii7 V7 Imaj7 Imaj7 iiø V7b9 vi7 vi7"],
        min: ["iiø V7b9 i7 i7", "i7 iv7 bVII7 bIIImaj7 bVImaj7 iiø V7b9 i7", "i6 i6 iiø V7b9"],
      };
    case "blues":
      return {
        maj: ["I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7", "I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7", "I7 IV7 I7 I7 IV7 IV7 I7 VI7 ii7 V7 I7 V7"],
        min: ["i7 i7 i7 i7 iv7 iv7 i7 i7 bVI7 V7 i7 V7"],
      };
    case "reggae":
      return {
        maj: ["I IV", "I V", "I vi IV V", "IV V I I", "ii V"],
        min: ["i iv", "i bVII", "i bVII bVI bVII", "i iv bVII i"],
      };
    case "latin":
      return {
        maj: ["I IV V IV", "I V7 V7 I", "I IV V7 I"],
        min: ["i iv V7 i", "i bVII bVI V7", "i bVI bVII i", "iv V7 i i"],
      };
    case "bossa":
      return {
        maj: ["Imaj7 II7 ii7 V7", "Imaj7 Imaj7 II7 II7 ii7 V7 Imaj7 V7", "ii7 V7 Imaj7 VI7", "Imaj7 bVII7 Imaj7 bVII7"],
        min: ["i7 iv7 iiø V7b9", "i6 i6 iv7 V7b9"],
      };
    case "afro":
      return {
        maj: ["I vi IV V", "vi IV I V", "IVmaj7 V7 iii7 vi7", "ii7 iii7 IVmaj7 V", "I IV vi V"],
        min: ["i7 iv7", "i9 iv9 bVII9 bIIImaj7", "i bVI bVII i"],
      };
    case "ambient":
      return {
        maj: ["Imaj7 IVmaj7", "Isus2 vi7 IVmaj7 IVmaj7", "Iadd9 Iadd9 IVmaj7 IVmaj7", "Imaj7 iii7 IVmaj7 IVmaj7", "I II I II"],
        min: ["i9 bVImaj7", "i bVImaj7 bIIImaj7 bVII", "i9 i9 iv9 bVImaj7"],
      };
    case "country":
      return {
        maj: ["I IV I V", "I V IV I", "I IV V I", "I vi IV V", "I I IV IV V V I I"],
        min: ["i bVII bVI bVII", "vi IV I V"],
      };
    case "world":
      return {
        maj: ["I bII I bVII", "I bII I iv", "I IV V I"],
        min: ["i bII i bII", "i bII bIII bII", "i bVII bVI V", "i iv V7 i"],
      };
    case "classical":
      return {
        maj: ["I IV V I", "I vi ii V", "I V vi iii IV I IV V", "I ii V I", "I IV ii V"],
        min: ["i iv V i", "i bVI iiø V", "i iv bVII bIII bVI iiø V i"],
      };
    case "baroque":
      return {
        maj: ["I IV V I", "I V vi iii IV I IV V", "I IV viio iii vi ii V I", "I vi IV V", "I V vi IV ii V I I"],
        min: ["i iv V i", "i iv bVII bIII bVI iiø V i", "i bVII bVI V", "i v bVI bIII iv i iv V"],
      };
    case "romantic":
      return {
        maj: ["I vi IV V7", "I iii IV iv", "I bVI IV V7", "I vi ii V7", "I III7 vi IV"],
        min: ["i iv V7 i", "i bVI iv V7", "i bII V7 i", "i bVI bIII V7", "i iv bVI V7"],
      };
    case "impressionist":
      return {
        maj: ["Imaj7 IImaj7", "Imaj9 IVmaj9", "Iadd9 IImaj7 Iadd9 IImaj7", "Imaj7 bVIImaj7 IVmaj7 Imaj7", "vi9 IVmaj7 Imaj7 V7sus4"],
        min: ["i9 IV9", "i9 bVIImaj7 bVImaj7 bVIImaj7", "i9 i9 IV7 IV7"],
      };
    case "minimalist":
      return {
        maj: ["I V vi IV", "Isus2 Isus2 IVmaj7 IVmaj7", "vi IV I V", "I I IV IV"],
        min: ["i bVI bIII bVII", "i i bVI bVII", "i bVII bVI bVII"],
      };
    case "cinematic":
      return {
        maj: ["I V vi IV", "I bVI bVII I", "IV I V vi", "I iii IV iv"],
        min: ["i bVI bIII bVII", "i bVI bVII i", "i iv bVI V", "i bVI iv bVII", "i bIII bVII iv"],
      };
  }
}

function bridgeBank(genre: Genre, minor: boolean): string[] {
  if (genre === "jazz") return minor ? ["bVImaj7 bVImaj7 iiø V7b9", "iv7 iv7 bVII7 bIIImaj7"] : ["III7 III7 VI7 VI7 II7 II7 V7 V7", "iv7 bVII7 Imaj7 Imaj7"];
  if (genre === "blues") return ["IV7 IV7 I7 I7 V7 V7 I7 I7"];
  if (genre === "classical" || genre === "baroque" || genre === "romantic") {
    return minor
      ? ["bVI iv V i", "iv bVII bIII bVI", "bII V i i", "iv V i bVI"]
      : ["vi ii V I", "iii vi ii V", "I7 IV iv I", "IV ii V vi"];
  }
  return minor
    ? ["bVI bVII i i", "iv v bVI bVII", "bIII bVII iv V", "bVI iv V V"]
    : ["vi IV I V", "IV V vi vi", "ii V I vi", "bVI bVII I I", "iv iv I I"];
}

export function minorBias(genre: Genre): number {
  switch (genre) {
    case "trap":
    case "metal":
    case "synthwave":
      return 0.9;
    case "edm":
    case "world":
      return 0.7;
    case "cinematic":
      return 0.75;
    case "romantic":
      return 0.6;
    case "hiphop":
    case "rnb":
    case "latin":
      return 0.55;
    case "ambient":
    case "funk":
    case "afro":
    case "baroque":
    case "minimalist":
      return 0.45;
    case "reggae":
      return 0.4;
    case "rock":
    case "pop":
    case "jazz":
    case "bossa":
    case "classical":
      return 0.35;
    case "impressionist":
      return 0.3;
    case "blues":
    case "country":
      return 0.15;
  }
}

export function isOrchestral(genre: Genre): boolean {
  return (
    genre === "classical" ||
    genre === "baroque" ||
    genre === "romantic" ||
    genre === "impressionist" ||
    genre === "minimalist" ||
    genre === "cinematic"
  );
}

export function pickProgression(genre: Genre, minor: boolean, rng: Rng, maxChords?: number): TheoryChord[] {
  const { maj, min } = banks(genre);
  const bank = minor ? min : maj;
  let chords = parseProgression(rng.pick(bank));
  if (maxChords && chords.length > maxChords) chords = chords.slice(0, maxChords);
  return chords;
}

export function pickSongProgressions(genre: Genre, minor: boolean, rng: Rng): [TheoryChord[], TheoryChord[], TheoryChord[]] {
  const { maj, min } = banks(genre);
  const bank = minor ? min : maj;
  const aIdx = rng.range(bank.length);
  let bIdx = rng.range(bank.length);
  if (bank.length > 1) {
    while (bIdx === aIdx) bIdx = rng.range(bank.length);
  }
  return [parseProgression(bank[aIdx]!), parseProgression(bank[bIdx]!), parseProgression(rng.pick(bridgeBank(genre, minor)))];
}

/** Map style label + groove family → songwriting genre (desktop genre_for). */
export function genreForStyle(label: string, family: string): Genre {
  const has = (s: string) => label.includes(s);
  if (has("Synthwave")) return "synthwave";
  if (has("Neo-Soul") || has("UK Garage") || has("Quiet Storm") || has("Slow Jam") || has("New Jack")) return "rnb";
  if (has("Lo-Fi") || has("Boom-Bap") || has("East Coast") || has("West Coast")) return "hiphop";
  if (has("Dubstep") || has("Future Bass") || has("Grime") || has("Jersey Club") || has("Footwork")) return "edm";
  if (
    has("Disco") ||
    has("City Pop") ||
    has("K-Pop") ||
    has("J-Pop") ||
    has("Bollywood") ||
    has("Synth Pop") ||
    has("Electropop") ||
    has("Dance Pop") ||
    has("Hyperpop") ||
    has("Eurodance")
  )
    return "pop";
  if (has("Amapiano") || has("Gqom")) return "afro";
  if (has("Ballad")) return "pop";
  if (has("Baroque")) return "baroque";
  if (has("Sonata") || has("Scherzo") || has("Rondo")) return "classical";
  if (has("Nocturne") || has("Romantic")) return "romantic";
  if (has("Impressionist")) return "impressionist";
  if (has("Minimalist")) return "minimalist";
  if (has("Orchestral") || has("Film Score") || has("Cinematic") || has("Epic")) return "cinematic";
  if (has("Bachata") || has("Merengue") || has("Tango") || has("Reggaeton") || has("Soca")) return "latin";
  if (has("Second Line")) return "jazz";
  if (has("G-Funk")) return "funk";
  if (has("Pop") && !has("City")) return "pop";
  switch (family) {
    case "fourOnFloor":
    case "techno":
    case "trance":
    case "breakbeat":
      return "edm";
    case "disco":
      return "pop";
    case "boomBap":
      return "hiphop";
    case "trap":
      return "trap";
    case "funk":
      return "funk";
    case "rock":
      return "rock";
    case "metal":
      return "metal";
    case "country":
    case "polka":
      return "country";
    case "jazz":
      return "jazz";
    case "blues":
      return "blues";
    case "oneDrop":
    case "ska":
      return "reggae";
    case "clave":
    case "cumbia":
      return "latin";
    case "bossa":
    case "samba":
      return "bossa";
    case "afrobeat":
    case "highlife":
      return "afro";
    case "ambient":
      return label.includes("Classical") || label.includes("Orchestral") || label.includes("Baroque") || label.includes("Romantic") || label.includes("Film") || label.includes("Minimalist") || label.includes("Impressionist") || label.includes("Epic") || label.includes("Nocturne") || label.includes("Sonata") || label.includes("Pizzicato") || label.includes("Symphony") || label.includes("Prelude") || label.includes("Rondo") || label.includes("Scherzo")
        ? label.includes("Baroque")
          ? "baroque"
          : label.includes("Romantic") || label.includes("Nocturne")
            ? "romantic"
            : label.includes("Impressionist")
              ? "impressionist"
              : label.includes("Minimalist")
                ? "minimalist"
                : label.includes("Film") || label.includes("Epic") || label.includes("Orchestral") || label.includes("Cinematic")
                  ? "cinematic"
                  : "classical"
        : "ambient";
    case "march":
    case "waltz":
      return label === "March" || label === "Waltz" ? "classical" : "world";
    case "maqsum":
    case "bhangra":
    case "aksak7":
    case "triplet":
    case "taiko":
    case "powwow":
      return "world";
    default:
      return "pop";
  }
}
