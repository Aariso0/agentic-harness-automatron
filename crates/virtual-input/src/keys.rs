//! Keysym/UTF-8 handling, modifier state tracking, and mouse button state.
//!
//! Tracks every pressed key, modifier, and mouse button so that an emergency
//! stop can emit exact release events instead of leaving e.g. `Ctrl` held down.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Mouse buttons supported by both seats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    /// Primary (left) button.
    Left,
    /// Middle (wheel) button.
    Middle,
    /// Secondary (right) button.
    Right,
}

/// Standard keyboard modifiers tracked by keysym-equivalent role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    /// Shift modifier.
    Shift,
    /// Control modifier.
    Ctrl,
    /// Alt / Mod1 modifier.
    Alt,
    /// Super / Meta / Logo modifier.
    Super,
}

impl Modifier {
    /// Returns the canonical X11/Wayland keysym for this modifier (left key).
    pub const fn keysym(self) -> u32 {
        match self {
            Self::Shift => 0xffe1, // XK_Shift_L
            Self::Ctrl => 0xffe3,  // XK_Control_L
            Self::Alt => 0xffe9,   // XK_Alt_L
            Self::Super => 0xffeb, // XK_Super_L
        }
    }
}

/// A normalized key event sent to a seat transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySpec {
    /// A single keysym press or release.
    Keysym {
        /// X11/Wayland keysym.
        keysym: u32,
        /// `true` for press, `false` for release.
        pressed: bool,
    },
    /// UTF-8 text entry (converted by the transport without raw keycodes).
    Text(String),
}

/// High-level event emitted by state cleanup on stop/cancel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEvent {
    /// Release a held modifier.
    ModifierUp(Modifier),
    /// Release a held keysym.
    KeyUp(u32),
    /// Release a held mouse button.
    ButtonUp(MouseButton),
}

/// Tracks currently pressed modifiers, keys, and mouse buttons.
///
/// Used by both [`crate::agent_seat::AgentSeat`] and
/// [`crate::takeover::TakeoverController`] so `stop()` releases everything
/// cleanly in reverse semantic order (keys → modifiers → buttons).
#[derive(Debug, Default, Clone)]
pub struct ModifierState {
    modifiers: BTreeSet<Modifier>,
    keys: BTreeSet<u32>,
    buttons: BTreeSet<MouseButton>,
}

impl ModifierState {
    /// Creates an empty state tracker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks a modifier as pressed.
    pub fn modifier_down(&mut self, modifier: Modifier) {
        self.modifiers.insert(modifier);
    }

    /// Marks a modifier as released.
    pub fn modifier_up(&mut self, modifier: Modifier) {
        self.modifiers.remove(&modifier);
    }

    /// Marks a keysym as pressed.
    pub fn key_down(&mut self, keysym: u32) {
        self.keys.insert(keysym);
    }

    /// Marks a keysym as released.
    pub fn key_up(&mut self, keysym: u32) {
        self.keys.remove(&keysym);
    }

    /// Marks a mouse button as pressed.
    pub fn button_down(&mut self, button: MouseButton) {
        self.buttons.insert(button);
    }

    /// Marks a mouse button as released.
    pub fn button_up(&mut self, button: MouseButton) {
        self.buttons.remove(&button);
    }

    /// Returns total count of currently held keys, modifiers, and buttons.
    pub fn pressed_count(&self) -> usize {
        self.modifiers.len() + self.keys.len() + self.buttons.len()
    }

    /// Returns `true` if nothing is currently held.
    pub fn is_empty(&self) -> bool {
        self.pressed_count() == 0
    }

    /// Returns whether `keysym` is currently held.
    pub fn is_key_down(&self, keysym: u32) -> bool {
        self.keys.contains(&keysym)
    }

    /// Returns whether `modifier` is currently held.
    pub fn is_modifier_down(&self, modifier: Modifier) -> bool {
        self.modifiers.contains(&modifier)
    }

    /// Returns whether `button` is currently held.
    pub fn is_button_down(&self, button: MouseButton) -> bool {
        self.buttons.contains(&button)
    }

    /// Drains all held state and returns the release events to emit.
    ///
    /// Order: regular keys first, then modifiers, then mouse buttons.
    pub fn drain_releases(&mut self) -> Vec<KeyEvent> {
        let mut events = Vec::with_capacity(self.pressed_count());
        for keysym in std::mem::take(&mut self.keys) {
            events.push(KeyEvent::KeyUp(keysym));
        }
        for modifier in std::mem::take(&mut self.modifiers) {
            events.push(KeyEvent::ModifierUp(modifier));
        }
        for button in std::mem::take(&mut self.buttons) {
            events.push(KeyEvent::ButtonUp(button));
        }
        events
    }
}
