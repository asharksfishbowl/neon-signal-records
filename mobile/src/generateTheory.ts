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
  | "nuMetal"
  | "djent"
  | "percMetal"
  | "modalMetal"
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
        maj: ["I V vi IV", "vi IV I V", "I vi IV V", "I IV vi V", "IV I V vi", "I V vi iii IV I IV V", "I iii IV V", "Iadd9 V vi7 IVmaj7", "IV V iii vi", "I V vi iii", "I vi ii V I", "I IV I V vi IV V I", "I iii vi IV I V I I"],
        min: ["i bVI bIII bVII", "i bVII bVI bVII", "i iv bVI bVII", "i bIII bVII iv", "i bVI iv V", "bVI bVII i i", "i iv V i", "i bVI bVII i bIII bVI iv V"],
      };
    case "edm":
      return {
        maj: ["vi IV I V", "IV I V vi", "I V vi IV I V IV IV", "vi vi IV IV I I V V", "I IV vi V", "ii IV I V", "I V IV vi I V IV IV", "vi IV ii V I V IV IV", "I I IV IV vi vi V V"],
        min: ["i bVI bIII bVII", "i bVII bVI bVII", "bVI bVII i i", "i v bVI iv", "i bIII bVII bVI", "i bVI bVII V", "i i bVI bVI bIII bIII bVII bVII", "i bVI iv bVII i bVI bVII i", "i i bVII bVII bVI bVI V V"],
      };
    case "synthwave":
      return {
        maj: ["I bVII IV IV", "vi IV I V", "I bVII vi IV", "I V bVII IV", "I bIII bVII IV", "vi bVII I V", "I bVI bVII IV I bVII IV I", "I V bVI bVII I V IV IV"],
        min: ["i bVI bIII bVII", "i bVII bVI V", "i bVImaj7 bIIImaj7 bVII", "i iv bVII bIII", "i bVI iv bVII", "i bIII IV bVI", "i bVII i bVI", "i bVI i bVII i iv bVII i"],
      };
    case "hiphop":
      return {
        maj: ["ii7 V7 Imaj7 vi7", "Imaj7 IVmaj7", "IVmaj7 iii7 ii7 Imaj7", "ii9 V9 Imaj9 Imaj9", "vi7 ii7 V7 Imaj7", "Imaj7 vi7 IV7 V7", "ii7 ii7 V7 V7 Imaj7 Imaj7 vi7 vi7", "Imaj7 iii7 vi7 IVmaj7 ii7 V7 Imaj7 Imaj7"],
        min: ["i7 iv7", "i9 iv9 bVIImaj7 bIIImaj7", "i7 bVImaj7 v7 iv7", "i7 i7 bVImaj7 V7", "iiø V7b9 i7 i7", "i7 bVII7 bVImaj7 V7", "i7 iv7 i7 V7", "i7 i7 iv7 iv7 V7 V7 i7 i7"],
      };
    case "trap":
      return {
        maj: ["vi IV", "vi IV I V", "I vi", "vi bVII", "I V vi IV", "vi IV vi V", "I bVII", "vi bVI", "I vi IV IV"],
        min: ["i bVI", "i iv", "i bII", "i bVI iv V", "i v", "i bVII", "i i bVI bVII", "i bVI i bII", "i i bII bII", "i bVII i iv"],
      };
    case "rnb":
      return {
        maj: ["Imaj9 vi9 ii9 V13", "IVmaj9 iii7 ii9 Imaj9", "ii9 V13 Imaj9 Imaj9", "Imaj7 iii7 IVmaj7 V7sus4", "vi9 ii9 V7sus4 Imaj9", "Imaj9 iii7 vi9 ii9 V13 Imaj9", "IVmaj7 V7 iii7 vi7 ii7 V7 Imaj7 Imaj7", "Imaj9 Imaj9 IVmaj9 V13"],
        min: ["i9 iv9", "i9 bVImaj7 iv9 V7b9", "i9 bVIImaj7 bVImaj7 V7", "i9 iv9 V7b9 i9", "iiø V7b9 i9 iv9", "i9 bVImaj7 bVII7 V7b9", "i9 i9 iv9 iv9 V7b9 V7b9 i9 i9", "i9 bVIImaj7 iv9 V7b9"],
      };
    case "funk":
      return {
        maj: ["I7 I7 IV7 I7", "I9 IV9", "I7 bVII7 IV7 I7", "I7 I7 I7 IV7", "I9 bVII9 IV9 I9", "I7 IV7 I7 V7", "I7 I7 bVII7 bVII7 IV7 IV7 I7 I7", "I9 I9", "I7 bIII7 IV7 I7"],
        min: ["i7 IV7", "i9 IV9", "i7 i7 IV7 bVII7", "i7 bIII7 IV7 i7", "i7 i7 bVII7 IV7", "i9 i9 IV9 bVII9", "i7 IV7 i7 IV7", "i7 i7 bVII7 bVII7 IV7 IV7 i7 i7"],
      };
    case "rock":
      return {
        maj: ["I bVII IV I", "I IV V IV", "I V IV IV", "I bIII IV I", "I IV I V", "I bVII bVI bVII", "I IV bVII I", "I V bVII IV I", "I IV bVI bVII"],
        min: ["i bVII bVI bVII", "i bVI bVII i", "i iv bVII bIII", "i bIII bVII IV", "i bVII i IV", "i iv i V", "i bVI IV i", "i bVII IV i i bVI bVII i"],
      };
    case "metal":
      return {
        maj: ["i bVI bVII i", "i bII i bVII", "i bVI bIII bVII", "i i bII bVI", "i bII bIII bII", "i V bVI bVII", "i bII bVI bII i i bVII i", "i i bVI bII"],
        min: ["i bVI bVII i", "i bII i bVII", "i bVI bIII bVII", "i iv bVI V", "i i bII bVI", "i bII iv bVII", "i V bVI iv bII i", "i bIII bII i"],
      };
    case "nuMetal":
      return {
        maj: ["i i bVII i", "i bVII i IV", "i bVI i bII", "i iv bVII i", "i bII i i", "i bVI bVII i", "i i iv bVII", "i bVII bVI i"],
        min: ["i i bVII i", "i bVII i IV", "i bVI i bII", "i iv bVII i", "i bII i i", "i bVI bVII i", "i i iv bVII", "i bVII bVI i"],
      };
    case "djent":
      return {
        maj: ["i bII i i", "i i bVI bII", "i bII bIII bII", "i iv bII i", "i bVI i bVII", "i i bVII bII", "i bII iv i", "i bIII bII i"],
        min: ["i bII i i", "i i bVI bII", "i bII bIII bII", "i iv bII i", "i bVI i bVII", "i i bVII bII", "i bII iv i", "i bIII bII i"],
      };
    case "percMetal":
      return {
        maj: ["i i bII i", "i bII i bV", "i i i bII", "i bV i i", "i bII bV i", "i i bV bII", "i bII i i", "i bV bII i"],
        min: ["i i bII i", "i bII i bV", "i i i bII", "i bV i i", "i bII bV i", "i i bV bII", "i bII i i", "i bV bII i"],
      };
    case "modalMetal":
      return {
        maj: ["i bII i bII", "i bII III bII", "i bVI bII i", "i iv bII V", "i bII iv i", "i III bII i", "i bII bVI i", "i iv III bII"],
        min: ["i bII i bII", "i bII III bII", "i bVI bII i", "i iv bII V", "i bII iv i", "i III bII i", "i bII bVI i", "i iv III bII"],
      };
    case "jazz":
      return {
        maj: ["Imaj7 VI7 ii7 V7 iii7 VI7 ii7 V7", "iii7 VI7 ii7 V7 Imaj7 VI7 ii7 V7", "ii7 V7 Imaj7 VI7 ii7 V7 Imaj7 Imaj7", "Imaj7 Imaj7 ii7 V7 iii7 VI7 ii7 V7", "Imaj7 VI7 ii7 V7 iii7 VI7 ii7 V7 Imaj7 Imaj7 IV7 IV7", "ii7 V7 iii7 VI7 ii7 V7 Imaj7 VI7", "Imaj7 IV7 iii7 VI7 ii7 V7 Imaj7 Imaj7", "Imaj7 vi7 ii7 V7 iii7 VI7 ii7 V7", "iii7 VI7 ii7 V7 Imaj7 IVmaj7 V7 Imaj7"],
        min: ["iiø V7b9 i7 i7 iiø V7b9 i7 i7", "i7 iv7 bVII7 bIIImaj7 bVImaj7 iiø V7b9 i7", "i6 i6 iiø V7b9 i6 VI7 iiø V7b9", "i7 VI7 iiø V7b9 i7 iv7 V7b9 i7", "iiø V7b9 i7 VI7 iiø V7b9 i7 i7", "i7 iv7 V7b9 i7 iiø V7b9 i7 i7", "i7 VI7 iiø V7b9 i7 iv7 iiø V7b9", "i7 i7 iv7 V7b9 i7 VI7 iiø V7b9"],
      };
    case "blues":
      return {
        maj: ["I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7", "I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7", "I7 IV7 I7 I7 IV7 IV7 I7 VI7 ii7 V7 I7 V7", "I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 I7", "I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 IV7", "I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7 I7 I7", "I7 I7 I7 I7 IV7 IV7 I7 I7 V7 V7 I7 I7", "I7 IV7 I7 V7 IV7 IV7 I7 I7 V7 IV7 I7 V7"],
        min: ["i7 i7 i7 i7 iv7 iv7 i7 i7 bVI7 V7 i7 V7", "i7 iv7 i7 i7 iv7 iv7 i7 i7 V7 iv7 i7 V7", "i7 i7 i7 i7 iv7 iv7 i7 VI7 iiø V7 i7 V7", "i7 iv7 i7 i7 iv7 iv7 i7 i7 bVI7 V7 i7 i7", "i7 i7 iv7 iv7 i7 i7 V7 iv7 i7 V7 i7 i7", "i7 IV7 i7 i7 IV7 IV7 i7 i7 V7 IV7 i7 V7", "i7 i7 i7 i7 iv7 iv7 i7 i7 V7 V7 i7 i7", "i7 iv7 i7 i7 iv7 iv7 i7 i7 V7 iv7 i7 i7"],
      };
    case "reggae":
      return {
        maj: ["I IV", "I V", "IV V I I", "I vi IV V", "I IV I V", "ii V I IV", "I V IV I"],
        min: ["i iv", "i bVII", "i bVII bVI bVII", "i iv bVII i", "i bVI bVII i", "i iv i V", "i bVI", "i V", "i iv bVII V"],
      };
    case "latin":
      return {
        maj: ["I IV V IV", "I V7 V7 I", "I IV V7 I", "I IV I V7", "ii7 V7 I I", "I vi ii V7", "I IV V7 I IV V7 I I", "I I IV V7"],
        min: ["i iv V7 i", "i bVII bVI V7", "iv V7 i i", "i iv i V7", "i bVI V7 i", "iiø V7 i i", "i iv V7 V7 i i iv V7", "i bVII i V7"],
      };
    case "bossa":
      return {
        maj: ["Imaj7 II7 ii7 V7", "Imaj7 Imaj7 II7 II7 ii7 V7 Imaj7 V7", "ii7 V7 Imaj7 VI7 ii7 V7 Imaj7 Imaj7", "Imaj7 bVII7 Imaj7 bVII7", "Imaj7 iv7 Imaj7 V7", "iii7 VI7 ii7 V7 Imaj7 VI7 ii7 V7", "Imaj7 VI7 ii7 V7 Imaj7 Imaj7", "Imaj7 iv7 bVII7 Imaj7 ii7 V7 Imaj7 Imaj7"],
        min: ["i7 iv7 iiø V7b9", "i6 i6 iv7 V7b9", "i7 VI7 iiø V7b9 i7 i7 i7", "i7 iv7 V7b9 i7", "iiø V7b9 i6 VI7", "i7 bVImaj7 iiø V7b9", "i7 iv7 iiø V7b9 i7 i7 i7 i7", "i6 VI7 iiø V7b9 i6 i6 i6"],
      };
    case "afro":
      return {
        maj: ["I IV I V", "I bVII IV I", "I IV V IV", "I vi IV V", "I IV I IV", "ii V I IV", "I V IV V", "I IV vi V I IV V I"],
        min: ["i7 iv7", "i bVII IV i", "i iv i V", "i bVII i IV", "i iv bVII i", "i7 IV7 i7 bVII7", "i iv V i i iv i V", "i bVII IV V"],
      };
    case "ambient":
      return {
        maj: ["Imaj7 IVmaj7", "Isus2 IVmaj7", "Iadd9 IVmaj7", "Imaj7 iii7 IVmaj7", "I II I II", "Imaj7 vi7 IVmaj7 Imaj7", "Isus2 vi7 IVmaj7 IVmaj7", "Imaj7 Imaj7 IVmaj7 IVmaj7"],
        min: ["i9 bVImaj7", "i9 iv9", "i bVImaj7 bIIImaj7 bVII", "i9 i9 iv9 bVImaj7", "i9 bVII i9 bVImaj7", "iadd9 bVImaj7", "i9 i9 i9 bVImaj7", "i9 iv9 i9 bVImaj7"],
      };
    case "country":
      return {
        maj: ["I IV I V", "I V IV I", "I IV V I", "I I IV IV V V I I", "I IV V IV", "I V I IV", "I IV I IV I V I I"],
        min: ["i bVII i V", "i iv i V", "i bVII bVI V", "i iv V i", "i i iv iv V V i i", "i bVII i iv", "i V i IV", "i iv i iv i V i i"],
      };
    case "world":
      return {
        maj: ["I bII I bVII", "I bII I iv", "I IV V I", "I bVII I IV", "I bII bVII I", "I iv I V", "I bII I bII I IV V I"],
        min: ["i bII i bII", "i bII bIII bII", "i bVII bVI V", "i iv V7 i", "i bII iv i", "i bVII i bII", "i bII i iv i bVII i i", "i iv i bII"],
      };
    case "classical":
      return {
        maj: ["I IV V I I IV V I", "I vi ii V I IV V I", "I V vi iii IV I IV V", "I ii V7 I I IV V I", "I IV ii V I vi V I", "I V I IV ii V I I", "I iii IV V I ii V I", "I IV I V I vi ii V", "I V vi iii ii V I I"],
        min: ["i iv V i i iv V i", "i VI iv V i iv V i", "i bVI iiø V i iv V i", "i iv i V i VI V i", "i v iv V i iv V i", "i VI III VII i iv V i", "i iv bVI V i iv V i", "i VI iv iio V i V i"],
      };
    case "baroque":
      return {
        maj: ["I V vi iii IV I IV V", "I IV viio iii vi ii V I", "I IV V I vi IV V I", "I ii V I IV V I I", "I vi ii V I IV V I", "I V I IV ii V I I", "I IV I V vi ii V I", "I vi IV V I ii V I", "I V viio I IV ii V I"],
        min: ["i iv V i i iv V i", "i iv bVII III bVI iiø V i", "i v bVI III iv i V i", "i VI III VII i iv V i", "i iv i V i VI V i", "i bVII VI V i iv V i", "i V i iv iiø V i i", "i iv VI iiø V i V i"],
      };
    case "romantic":
      return {
        maj: ["I vi IV V7 I iii IV V7", "I iii IV iv I IV V7 I", "I bVI IV V7 I vi V7 I", "I vi ii V7 I IV V7 I", "I III7 vi IV I ii V7 I", "I IV iv I V7 I IV I", "I bIII IV V7 I vi V7 I", "I viio vi IV I ii V7 I", "I III vi IV iv I V7 I"],
        min: ["i iv V7 i i VI iv V7", "i bVI iv V7 i iv V7 i", "i bII V7 i i iv V7 i", "i bVI bIII V7 i iv V7 i", "i iv bVI V7 i bII V7 i", "i III iv V7 i VI V7 i", "i bVI III V7 i iv V7 i", "i iv i V7 i bVI V7 i"],
      };
    case "impressionist":
      return {
        maj: ["Imaj7 IImaj7 Imaj7 IImaj7", "Imaj9 IVmaj9 Imaj9 IVmaj9", "Iadd9 IImaj7 Iadd9 IImaj7", "Imaj7 bVIImaj7 IVmaj7 Imaj7", "vi9 IVmaj7 Imaj7 V7sus4", "Imaj7 IIImaj7 VImaj7 IVmaj7", "Imaj9 iii7 VImaj7 IVmaj7", "Imaj7 IImaj7 VImaj7 IVmaj7"],
        min: ["i9 IV9 i9 IV9", "i9 bVIImaj7 bVImaj7 bVIImaj7", "i9 i9 IV7 IV7", "i9 bIIImaj7 bVImaj7 i9", "i9 IV9 bVIImaj7 i9", "i9 v7 bVImaj7 IV9", "i9 bVImaj7 IV9 i9", "i9 IV9 v7 bVImaj7"],
      };
    case "minimalist":
      return {
        maj: ["I I IV IV", "Isus2 Isus2 IVmaj7 IVmaj7", "I V I V", "I IV I IV", "I I I IV", "vi IV vi IV", "Iadd9 Iadd9 IVmaj7 IVmaj7", "I IV V IV"],
        min: ["i i bVI bVII", "i bVII i bVII", "i i iv iv", "i bVI i bVI", "i i i bVII", "i v i v", "i bVII i bVII i i i i", "i i iv iv i i bVII bVII"],
      };
    case "cinematic":
      return {
        maj: ["I bVI bVII I", "I iii IV iv", "I II iii II", "I IV I vi V", "I V vi IV I V IV IV", "I bVII bVI bVII", "I bVI bIII bVII", "I bVI IV I I bVII IV I", "I V bVI bVII I IV I I", "I iii bVI bVII I V I I"],
        min: ["i bVI bIII bVII", "i bVI bVII i", "i iv bVI V", "i bVI iv bVII", "i bIII bVII iv", "i v bVII IV", "IV i bIII bVII", "iv bVImaj7 bIII bVII", "bVImaj7 bVII6 i bVII", "bVImaj7 v i v", "i bVI bVII v bVI i bVII IV", "i bVI bVII v bVI i bVII i", "i i bIII bIII bVII bVII v v", "i bVI v i bVI bIII bVII V", "i bII i bVII", "i i bVI bVII"],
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
  const table: Record<string, { maj: string[]; min: string[] }> = {
    pop: { maj: ["IV V iii vi", "ii V I vi", "IV iv I I", "vi ii V I"], min: ["bVI bVII i i", "iv V i i", "bIII bVII i V", "iv iv V V"] },
    edm: { maj: ["IV IV V V", "vi IV V V", "ii IV I V"], min: ["bVI bVII i i", "iv bVI bVII V", "bIII bVII i i"] },
    synthwave: { maj: ["bVII IV I I", "vi bVII IV V", "I bVI bVII I"], min: ["bVI bVII i i", "iv bVII i i", "bIII bVI bVII i"] },
    hiphop: { maj: ["IVmaj7 V7 iii7 vi7", "ii7 V7 Imaj7 Imaj7", "vi7 IV7 ii7 V7"], min: ["iv7 V7 i7 i7", "bVImaj7 V7 i7 i7", "iiø V7b9 i7 i7"] },
    trap: { maj: ["IV V vi vi", "vi IV V V", "I bVII vi vi"], min: ["bVI bVII i i", "iv bII i i", "bVI iv V V"] },
    rnb: { maj: ["IVmaj9 V13 iii7 vi9", "ii9 V13 Imaj9 Imaj9", "vi9 IV9 ii9 V13"], min: ["iv9 V7b9 i9 i9", "bVImaj7 V7b9 i9 i9", "iiø V7b9 i9 iv9"] },
    funk: { maj: ["IV9 IV9 I9 I9", "I7 IV7 bVII7 I7", "V7 IV7 I7 I7"], min: ["IV7 IV7 i7 i7", "i7 bVII7 IV7 i7", "iv7 V7 i7 i7"] },
    rock: { maj: ["IV IV I I", "bVII IV I I", "V IV I I"], min: ["bVII bVI i i", "iv bVII i i", "bVI bVII i V"] },
    metal: { maj: ["bII bVII i i", "bVI iv i i", "bII bVI bVII i"], min: ["bII bVII i i", "bVI iv i i", "bII bVI bVII i"] },
    nuMetal: { maj: ["i bVII i i", "bVI i bII i", "iv bVII i i"], min: ["i bVII i i", "bVI i bII i", "iv bVII i i"] },
    djent: { maj: ["i bII i i", "bVI bII i i", "i bVII bII i"], min: ["i bII i i", "bVI bII i i", "i bVII bII i"] },
    percMetal: { maj: ["i bII i i", "i bV i i", "bII bV i i"], min: ["i bII i i", "i bV i i", "bII bV i i"] },
    modalMetal: { maj: ["i bII i i", "III bII i i", "bVI bII i i"], min: ["i bII i i", "III bII i i", "bVI bII i i"] },
    reggae: { maj: ["IV IV I I", "V IV I I", "ii V I I"], min: ["iv iv i i", "bVII iv i i", "bVI V i i"] },
    latin: { maj: ["IV V7 I I", "ii7 V7 I I", "IV IV V7 I"], min: ["iv V7 i i", "bVI V7 i i", "iiø V7 i i"] },
    bossa: { maj: ["II7 V7 Imaj7 Imaj7", "iii7 VI7 ii7 V7", "IVmaj7 V7 Imaj7 Imaj7"], min: ["iv7 V7b9 i7 i7", "iiø V7b9 i7 i7", "VI7 iiø V7b9 i7"] },
    afro: { maj: ["IV V I I", "I IV V IV", "ii V I IV"], min: ["iv V i i", "bVII IV i i", "iv iv V i"] },
    ambient: { maj: ["IVmaj7 Imaj7", "ii7 V7 Imaj7 Imaj7", "vi7 IVmaj7"], min: ["bVImaj7 i9", "iv9 i9", "bVII i9"] },
    country: { maj: ["IV IV V V", "I IV V I", "V IV I I"], min: ["iv iv V V", "i iv V i", "bVII IV i i"] },
    world: { maj: ["bII V I I", "iv V I I", "bVII IV I I"], min: ["bII V i i", "iv V i i", "bVII bII i i"] },
    impressionist: { maj: ["IImaj7 V7sus4 Imaj7 Imaj7", "bVIImaj7 IVmaj7 Imaj7 Imaj7"], min: ["IV9 V7 i9 i9", "bVIImaj7 bVImaj7 i9 i9"] },
    minimalist: { maj: ["IV IV I I", "V V I I", "IV V I I"], min: ["bVII bVII i i", "iv iv i i", "bVI bVII i i"] },
    cinematic: { maj: ["bVI bVII I I", "IV iv I I", "ii V I I"], min: ["bVI bVII i i", "iv V i i", "bII V i i"] },
  };
  const row = table[genre];
  if (!row) return minor ? ["iv V i i", "bVI V i i"] : ["IV V I I", "ii V I I"];
  return minor ? row.min : row.maj;
}

export function minorBias(genre: Genre): number {
  switch (genre) {
    case "trap":
    case "metal":
    case "nuMetal":
    case "djent":
    case "percMetal":
    case "modalMetal":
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

/** Styles that live on a short vamp. Wide progressions would break the groove. */
function isVampGenre(genre: Genre): boolean {
  return genre === "trap" || genre === "reggae" || genre === "funk" || genre === "ambient" || genre === "minimalist";
}

type Moves = Record<string, [string, number][]>;

const MAJOR_MOVES: Moves = {
  I: [["V", 5], ["vi", 5], ["IV", 5], ["iii", 4], ["ii", 3], ["bVII", 1]],
  ii: [["V", 6], ["IV", 2], ["iii", 2], ["viio", 1]],
  iii: [["vi", 5], ["IV", 5], ["ii", 2]],
  IV: [["V", 4], ["I", 3], ["ii", 3], ["iii", 2], ["viio", 1], ["bVII", 1]],
  V: [["vi", 4], ["I", 4], ["IV", 3], ["iii", 2]],
  vi: [["IV", 5], ["ii", 4], ["iii", 3], ["V", 3]],
  viio: [["iii", 3], ["I", 3]],
  bVII: [["IV", 4], ["I", 2], ["V", 1]],
};

const MINOR_MOVES: Moves = {
  i: [["bVI", 5], ["iv", 5], ["bVII", 4], ["bIII", 4], ["v", 3]],
  iio: [["V", 6]],
  bII: [["V", 5], ["bVII", 1]],
  bIII: [["bVII", 5], ["bVI", 4], ["iv", 4], ["iio", 1]],
  iv: [["V", 4], ["bVII", 4], ["i", 2], ["bVI", 2], ["bII", 1]],
  v: [["bVI", 5], ["iv", 3], ["bIII", 1]],
  V: [["i", 5], ["bVI", 4]],
  bVI: [["bIII", 5], ["bVII", 4], ["iv", 4], ["iio", 2], ["bII", 1], ["V", 2]],
  bVII: [["bIII", 5], ["i", 3], ["bVI", 3], ["v", 1]],
};

/** Walk a table of likely chord moves until the phrase visits `roots` roots (desktop progressions.rs). */
export function wideProgression(genre: Genre, minor: boolean, length: number, roots: number, rng: Rng): TheoryChord[] | null {
  const table = minor ? MINOR_MOVES : MAJOR_MOVES;
  const starts = minor ? ["i", "i", "i", "i", "bVI", "iv"] : ["I", "I", "I", "I", "vi", "IV"];
  const dominant = (c: string) => c === "V" || c === "bVII" || c === "viio";
  for (let tries = 0; tries < 200; tries++) {
    const path = [rng.pick(starts)];
    while (path.length < length) {
      const options = table[path[path.length - 1]!]!;
      let roll = rng.range(options.reduce((sum, o) => sum + o[1], 0));
      for (const [to, weight] of options) {
        if (roll < weight) {
          path.push(to);
          break;
        }
        roll -= weight;
      }
    }
    const last = path[length - 1]!;
    if (!dominant(last) && !(last.toLowerCase() === "i" && dominant(path[length - 2]!))) continue;
    const chords = parseProgression(path.join(" "));
    if (new Set(chords.map((c) => c.offset)).size !== roots) continue;
    return chords.map((c) => dressChord(c, genre, rng));
  }
  return null;
}

/** Give plain triads the chord colour of the genre. */
function dressChord(c: TheoryChord, genre: Genre, rng: Rng): TheoryChord {
  const sevenths = ["jazz", "rnb", "bossa", "hiphop", "impressionist", "ambient", "funk"].includes(genre);
  if (c.q === "maj" && c.offset === 7 && (sevenths || rng.chance(0.2))) return { ...c, q: "dom7" };
  if (!sevenths) return c;
  if (c.q === "maj") return { ...c, q: "maj7" };
  if (c.q === "min") return { ...c, q: "min7" };
  return c.q === "dim" ? { ...c, q: "halfDim" } : c;
}

export function pickProgression(genre: Genre, minor: boolean, rng: Rng, maxChords?: number): TheoryChord[] {
  const { maj, min } = banks(genre);
  let bank = minor ? min : maj;
  // Room for more than a four-chord loop: usually five to seven roots.
  if (maxChords && maxChords >= 6 && genre !== "blues" && !isOrchestral(genre) && !isVampGenre(genre) && rng.chance(0.75)) {
    const length = Math.min(8, maxChords);
    const wide = wideProgression(genre, minor, length, length >= 8 ? 5 + rng.range(3) : 5, rng);
    if (wide) return wide;
  }
  if (maxChords) {
    const fit = bank.filter((text) => text.trim().split(/\s+/).length <= maxChords);
    if (fit.length) bank = fit;
  }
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
  if (has("Baroque") || has("Renaissance") || has("Gregorian")) return "baroque";
  if (
    has("Sonata") ||
    has("Scherzo") ||
    has("Rondo") ||
    has("Classical") ||
    has("Minuet") ||
    has("Quartet") ||
    has("Étude") ||
    has("Etude") ||
    label === "Choir Hymn" ||
    has("Fanfare") ||
    label === "March" ||
    label === "Waltz"
  )
    return "classical";
  if (has("Opera") || has("Nocturne") || has("Romantic") || has("Chopin") || has("Moonlight")) return "romantic";
  if (has("Impressionist")) return "impressionist";
  if (has("Minimalist")) return "minimalist";
  if (has("Orchestral") || has("Film Score") || has("Cinematic") || has("Epic")) return "cinematic";
  if (has("Bachata") || has("Merengue") || has("Tango") || has("Reggaeton") || has("Soca")) return "latin";
  if (has("Second Line")) return "jazz";
  if (has("G-Funk")) return "funk";
  if (has("Djent") || label === "Modern Metal") return "djent";
  if (has("Percussive Metal")) return "percMetal";
  if (has("Modal Alt Metal")) return "modalMetal";
  if (has("Nu Metal") || has("Alt Metal") || has("Rap Metal")) return "nuMetal";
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
