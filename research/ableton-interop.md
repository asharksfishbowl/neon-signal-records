# Ableton interop research plan (Neon Signal compatibility layers)

> Clean-room / interoperability research only. Neon Signal Records is an **original** product inspired by Session View workflows — not a pirate or binary-compatible clone of Ableton Live.

## Objectives

Build optional **compatibility layers** so label artists and students can:

1. Understand how Live session clips relate to Neon Signal’s scene × track grid.
2. Use Push 2/3-class controllers with Neon Signal via a documented MIDI mapping.
3. Roughly mirror “device rack” mental models with Neon Signal’s plugin host API.

Use [rea](https://github.com/morluto/rea) for agent-assisted RE workflows against **publicly observable** formats and protocols — never against cracked binaries.

---

## Track A — Session clips & ALS (project exchange)

| Goal | Neon Signal target | Research notes |
|------|--------------------|----------------|
| Clip launch semantics (quantization, one-clip-per-track) | `nsr-core::Project::launch_clip` / `launch_scene` | Observe Live behavior with licensed install; document timing rules in our terms |
| Scene rows vs track columns | `Scene` + `Track` + `Clip` grid | Confirm indexing conventions for import/export stubs |
| Clip metadata (name, color, loop length) | `Clip` fields | Map to JSON export in `nsr-collab` first; ALS binary/XML later if legally clear |
| Arrangement vs session | `arrangement_markers` stub | Phase 2: timeline region mapping |

**Deliverables (planned):**

- `research/notes/session-clip-semantics.md` (to be written after observation sessions)
- Optional `nsr-core` importer that reads a **Neon-defined** interchange JSON (not a dump of proprietary ALS internals)

---

## Track B — Push 2/3 MIDI mapping

| Goal | Neon Signal target | Research notes |
|------|--------------------|----------------|
| 8×8 pad → note numbers | `nsr-midi::PadCoord::to_note` | Verify against Push hardware MIDI monitor; adjust stub constants |
| Pad RGB / palette SysEx | `PushDevice::set_pad_color` | Document SysEx frames from public community refs + own captures |
| Scene / track launch buttons | UI ↔ `PushEvent` | Map encoder/button IDs used in Live User Mode–like layouts |
| Push 2 vs Push 3 differences | `PushModel` enum | Separate capability flags (display, CV, etc.) |

**Deliverables (planned):**

- Expand `PushStub` → `PushMidir` backend behind `PushDevice`
- Mapping table: session `(track, scene)` → pad coord (already stubbed in `pad_for_clip`)

---

## Track C — Device racks & plugins

| Goal | Neon Signal target | Research notes |
|------|--------------------|----------------|
| Ordered device chain | `Track::device_rack` + `PluginHost` | Parameter automation later |
| Instrument vs audio FX | `InstrumentPreset` + `DspPlugin` | Keep Neon Signal DSP original (sine/saw/gain/clip/delay) |
| Rack macros (future) | macro → param map | Study UX patterns only; implement original NSR macros |

**Deliverables (planned):**

- JSON plugin descriptors (`GeneratedPlugin`) as the interchange format
- Teaching lessons that explain rack signal flow without Live-specific branding in the UI

---

## Phased milestones

1. **Stub complete** — traits, Session View UI, Push disconnected/connect stub.
2. **Session sequencer + Virtual Push** *(current)* — multi-track clip patterns, pad→clip launch, midir `PushMidir`, mapping notes in `research/notes/push-midi-mapping.md`.
3. **MIDI capture docs** — own-hardware captures + expanded mapping tables.
4. **Push live polish** — RGB SysEx from captures, scene/track buttons, Push 3 flags.
5. **Interchange JSON** — export/import session grid; document ALS research findings separately.
6. **Teach mode expansions** — lessons tied to each compatibility layer.

## Explicit non-goals

- Shipping Ableton Live, Max for Live devices, Pack content, or proprietary codecs.
- Circumventing license checks or reverse-engineering for piracy.
- Using Ableton trademarks as Neon Signal’s primary product name or logo.
