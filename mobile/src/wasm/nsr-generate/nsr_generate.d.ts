/* tslint:disable */
/* eslint-disable */

/**
 * Convenience: build input from discrete JS args (avoids TS having to match serde names).
 */
export function generate_song(seed: number, style_label: string, root: number, scale: string, surprise: boolean): string;

/**
 * Run Random Song on a blank factory project (exact Mac logic).
 *
 * `input_json` is [`SongGenerateInput`]:
 * `{ "seed", "style_label", "root", "scale", "surprise" }`
 *
 * Returns `{ "ok": true, "message": "...", "project": <nsr-core Project JSON> }`
 * or `{ "ok": false, "error": "..." }`.
 */
export function generate_song_json(input_json: string): string;

/**
 * List every Generate style label (for the mobile picker).
 */
export function list_style_labels(): string;

export function wasm_start(): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly generate_song: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly generate_song_json: (a: number, b: number) => [number, number];
    readonly list_style_labels: () => [number, number];
    readonly wasm_start: () => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
