# Push MIDI mapping (clean-room notes)

> Observable MIDI behavior for Neon Signal’s Push adapter (`nsr-midi`).  
> Captures should come from hardware you own + MIDI monitor. Use [rea](https://github.com/morluto/rea) only for agent-assisted analysis of **public/documentable** surfaces — never cracked Ableton binaries.

## Session pad grid (User Mode–style)

Neon Signal uses the common 8×8 pad note layout:

| | col0 | col1 | … | col7 |
|---|------|------|---|------|
| **row7** (top) | 92 | 93 | … | 99 |
| … | | | | |
| **row0** (bottom) | 36 | 37 | … | 43 |

Formula (already in `PadCoord`):

```text
note = 36 + row * 8 + col
row = (note - 36) / 8
col = (note - 36) % 8
```

### Neon Signal session mapping

| Push | Neon Signal |
|------|-------------|
| Pad `(row, col)` | Scene `row`, Track `col` |
| Note On vel > 0 | `PushEvent::PadPressed` → launch clip |
| Note Off / Note On vel 0 | `PushEvent::PadReleased` |

Demo project is 4 scenes × 5 tracks (Progression + Pads/Lead/Bass/Drums) — only the bottom-left 4×5 pads hit clips; others report “outside demo grid”.

## Lighting (phase 1)

Until clean-room RGB SysEx frames are documented from own-hardware captures:

- `PushMidir::set_pad_color` sends **Note On** with a velocity palette approximation.
- `clear_pads` sends velocity 0 for notes 36–99.

## Connect flow in the app

1. **Connect** tries `PushMidir` (midir open of a port named like `Push` / `Ableton`, else first MIDI input).
2. On failure, falls back to `PushStub` (software pads still work via **Virtual Push**).
3. **Virtual Push** panel mirrors the same `(row, col)` → `(scene, track)` map for teaching without hardware.

## Next capture checklist

- [ ] Note list for scene launch buttons / track select (Push 2 vs 3)
- [ ] Encoder CC numbers used in Live User Mode–like layouts
- [ ] Pad RGB SysEx frame structure (document only from own captures + public refs)
- [ ] Push 3–only capability flags (display / CV) in `PushModel`

## Non-goals

- Redistributing Ableton firmware, Live installers, or proprietary pack content.
- Claiming bit-perfect Live compatibility.
