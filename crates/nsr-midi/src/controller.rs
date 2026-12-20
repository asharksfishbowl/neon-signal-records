//! Generic MIDI controller input — any midir-visible device (keys, pads, knobs).
//!
//! Native CoreMIDI / WinMM / ALSA via midir. Not Web MIDI.

use midir::{Ignore, MidiInput, MidiInputConnection};
use parking_lot::Mutex;
use std::sync::Arc;

use crate::MidiError;

/// Parsed MIDI events from a connected controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerEvent {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    Connected,
    Disconnected,
}

/// Open MIDI input on a user-selected (or first available) port.
pub struct MidiController {
    connected: bool,
    port_name: Option<String>,
    port_index: Option<usize>,
    events: Arc<Mutex<Vec<ControllerEvent>>>,
    /// Running-status + partial-message state shared with the midir callback.
    parse_state: Arc<Mutex<ParseState>>,
    /// Optional UI repaint hook so MIDI wakes the event loop without idle polling.
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
    _input: Option<MidiInputConnection<()>>,
}

#[derive(Debug, Default)]
struct ParseState {
    running_status: u8,
    /// Leftover bytes when WinMM / drivers deliver a short message across callbacks.
    pending: Vec<u8>,
}

impl Default for MidiController {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiController {
    pub fn new() -> Self {
        Self {
            connected: false,
            port_name: None,
            port_index: None,
            events: Arc::new(Mutex::new(Vec::new())),
            parse_state: Arc::new(Mutex::new(ParseState::default())),
            waker: None,
            _input: None,
        }
    }

    /// Register a callback fired from the MIDI driver thread whenever events arrive.
    pub fn set_waker(&mut self, waker: impl Fn() + Send + Sync + 'static) {
        self.waker = Some(Arc::new(waker));
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn port_name(&self) -> Option<&str> {
        self.port_name.as_deref()
    }

    pub fn port_index(&self) -> Option<usize> {
        self.port_index
    }

    /// Connect to the input at `index` from a fresh midir scan.
    pub fn connect_index(&mut self, index: usize) -> Result<(), MidiError> {
        self.disconnect();

        let mut midi_in = MidiInput::new("neon-signal-controller-in")
            .map_err(|e| MidiError::Init(e.to_string()))?;
        // Drop active-sensing chatter; keep notes/CC/sysex. Helps flaky USB class keyboards.
        midi_in.ignore(Ignore::ActiveSense);
        let ports = midi_in.ports();
        let port = ports.get(index).cloned().ok_or(MidiError::NoPorts)?;
        let name = midi_in
            .port_name(&port)
            .unwrap_or_else(|_| format!("MIDI In {index}"));

        self.finish_connect(midi_in, port, index, name)
    }

    /// Connect by exact port name (preferred — indices can shift after re-plug).
    pub fn connect_name(&mut self, want: &str) -> Result<(), MidiError> {
        self.disconnect();

        let mut midi_in = MidiInput::new("neon-signal-controller-in")
            .map_err(|e| MidiError::Init(e.to_string()))?;
        midi_in.ignore(Ignore::ActiveSense);
        let ports = midi_in.ports();

        let mut found: Option<(usize, midir::MidiInputPort, String)> = None;
        for (i, p) in ports.iter().enumerate() {
            if let Ok(name) = midi_in.port_name(p) {
                if name == want {
                    found = Some((i, p.clone(), name));
                    break;
                }
            }
        }
        if found.is_none() {
            let want_l = want.to_lowercase();
            for (i, p) in ports.iter().enumerate() {
                if let Ok(name) = midi_in.port_name(p) {
                    if name.to_lowercase().contains(&want_l) {
                        found = Some((i, p.clone(), name));
                        break;
                    }
                }
            }
        }

        let (index, port, name) = found.ok_or(MidiError::NoPorts)?;
        self.finish_connect(midi_in, port, index, name)
    }

    fn finish_connect(
        &mut self,
        midi_in: MidiInput,
        port: midir::MidiInputPort,
        index: usize,
        name: String,
    ) -> Result<(), MidiError> {
        let events = Arc::clone(&self.events);
        let parse_state = Arc::clone(&self.parse_state);
        let waker = self.waker.clone();
        {
            let mut state = parse_state.lock();
            state.running_status = 0;
            state.pending.clear();
        }

        let conn = midi_in
            .connect(
                &port,
                "nsr-controller",
                move |_stamp, message, _| {
                    let parsed = {
                        let mut state = parse_state.lock();
                        parse_midi_stream(message, &mut state)
                    };
                    if !parsed.is_empty() {
                        events.lock().extend(parsed);
                        if let Some(wake) = &waker {
                            wake();
                        }
                    }
                },
                (),
            )
            .map_err(|e| MidiError::Connect(e.to_string()))?;

        self._input = Some(conn);
        self.port_name = Some(name.clone());
        self.port_index = Some(index);
        self.connected = true;
        self.events.lock().push(ControllerEvent::Connected);
        log::info!("nsr-midi: controller connected ({name})");
        Ok(())
    }

    /// Connect by substring match on port name (case-insensitive), else first input.
    pub fn connect_named_or_first(&mut self, hint: Option<&str>) -> Result<(), MidiError> {
        let mut midi_in = MidiInput::new("neon-signal-controller-scan")
            .map_err(|e| MidiError::Init(e.to_string()))?;
        midi_in.ignore(Ignore::ActiveSense);
        let ports = midi_in.ports();
        if ports.is_empty() {
            return Err(MidiError::NoPorts);
        }

        let mut chosen = 0usize;
        if let Some(hint) = hint {
            let h = hint.to_lowercase();
            for (i, p) in ports.iter().enumerate() {
                if let Ok(name) = midi_in.port_name(p) {
                    if name.to_lowercase().contains(&h) {
                        chosen = i;
                        break;
                    }
                }
            }
        }

        // Drop the scan client before opening the real connection.
        drop(midi_in);
        self.connect_index(chosen)
    }

    pub fn disconnect(&mut self) {
        if self.connected {
            self.events.lock().push(ControllerEvent::Disconnected);
        }
        self._input = None;
        self.connected = false;
        self.port_name = None;
        self.port_index = None;
        let mut state = self.parse_state.lock();
        state.running_status = 0;
        state.pending.clear();
    }

    pub fn poll(&mut self) -> Vec<ControllerEvent> {
        std::mem::take(&mut *self.events.lock())
    }

    /// True when the event queue has unconsumed controller activity (for UI repaint).
    pub fn has_pending_events(&self) -> bool {
        !self.events.lock().is_empty()
    }
}

fn status_data_len(status: u8) -> usize {
    match status & 0xF0 {
        0xC0 | 0xD0 => 1,
        0xF0 => match status {
            0xF1 | 0xF3 => 1,
            0xF2 => 2,
            _ => 0,
        },
        _ => 2,
    }
}

fn parse_midi_stream(message: &[u8], state: &mut ParseState) -> Vec<ControllerEvent> {
    let mut out = Vec::new();
    // WinMM sometimes splits a 3-byte note across callbacks — stitch with pending.
    let mut bytes = std::mem::take(&mut state.pending);
    bytes.extend_from_slice(message);
    let mut i = 0;
    while i < bytes.len() {
        let mut status = bytes[i];
        if status < 0x80 {
            // Running status — reuse previous channel voice status.
            if state.running_status == 0 {
                i += 1;
                continue;
            }
            status = state.running_status;
        } else {
            i += 1;
            // Active sensing / clock / realtime — skip, keep running status.
            if (0xF8..=0xFF).contains(&status) {
                if status == 0xFF || status == 0xF7 {
                    state.running_status = 0;
                }
                continue;
            }
            if status < 0xF0 {
                state.running_status = status;
            } else if status == 0xF0 {
                // SysEx start — skip until F7 or end of buffer (carry remainder).
                state.running_status = 0;
                while i < bytes.len() && bytes[i] != 0xF7 {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == 0xF7 {
                    i += 1;
                } else {
                    // Incomplete SysEx — drop; next packet usually starts fresh.
                    break;
                }
                continue;
            }
        }

        let need = status_data_len(status);
        if i + need > bytes.len() {
            // Incomplete short message — keep status + remaining data for next callback.
            let mut carry = Vec::with_capacity(1 + bytes.len().saturating_sub(i));
            carry.push(status);
            carry.extend_from_slice(&bytes[i..]);
            state.pending = carry;
            break;
        }
        let mut buf = Vec::with_capacity(1 + need);
        buf.push(status);
        buf.extend_from_slice(&bytes[i..i + need]);
        i += need;

        if let Some(ev) = event_from_complete(&buf) {
            out.push(ev);
        }
    }
    out
}

fn event_from_complete(message: &[u8]) -> Option<ControllerEvent> {
    if message.is_empty() {
        return None;
    }
    let status = message[0];
    let kind = status & 0xF0;
    let channel = status & 0x0F;

    match kind {
        0x90 if message.len() >= 3 => {
            let note = message[1];
            let velocity = message[2];
            if velocity == 0 {
                Some(ControllerEvent::NoteOff { channel, note })
            } else {
                Some(ControllerEvent::NoteOn {
                    channel,
                    note,
                    velocity,
                })
            }
        }
        0x80 if message.len() >= 3 => Some(ControllerEvent::NoteOff {
            channel,
            note: message[1],
        }),
        0xB0 if message.len() >= 3 => Some(ControllerEvent::ControlChange {
            channel,
            controller: message[1],
            value: message[2],
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_note_on_off_and_cc() {
        let mut state = ParseState::default();
        assert_eq!(
            parse_midi_stream(&[0x90, 60, 100], &mut state),
            vec![ControllerEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100
            }]
        );
        assert_eq!(
            parse_midi_stream(&[0x90, 60, 0], &mut state),
            vec![ControllerEvent::NoteOff {
                channel: 0,
                note: 60
            }]
        );
        assert_eq!(
            parse_midi_stream(&[0x80, 64, 0], &mut state),
            vec![ControllerEvent::NoteOff {
                channel: 0,
                note: 64
            }]
        );
        assert_eq!(
            parse_midi_stream(&[0xB0, 7, 90], &mut state),
            vec![ControllerEvent::ControlChange {
                channel: 0,
                controller: 7,
                value: 90
            }]
        );
    }

    #[test]
    fn parses_running_status_notes() {
        let mut state = ParseState::default();
        let events = parse_midi_stream(&[0x90, 60, 100, 64, 90, 67, 80], &mut state);
        assert_eq!(
            events,
            vec![
                ControllerEvent::NoteOn {
                    channel: 0,
                    note: 60,
                    velocity: 100
                },
                ControllerEvent::NoteOn {
                    channel: 0,
                    note: 64,
                    velocity: 90
                },
                ControllerEvent::NoteOn {
                    channel: 0,
                    note: 67,
                    velocity: 80
                },
            ]
        );
    }

    #[test]
    fn stitches_fragmented_note_across_callbacks() {
        // WinMM / USB class keyboards (Donner etc.) can split a short message.
        let mut state = ParseState::default();
        assert!(parse_midi_stream(&[0x90, 60], &mut state).is_empty());
        assert!(!state.pending.is_empty());
        let events = parse_midi_stream(&[100], &mut state);
        assert_eq!(
            events,
            vec![ControllerEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100
            }]
        );
        assert!(state.pending.is_empty());
    }
}
