//! The shell's keymap: which chord does which action. It is the one table the shell both acts on and shows in
//! the hint line, so a shortcut the hint line names is always the key that works.
//!
//! Actions are named by the keymap's target ids (`view:transport.toggle`, `route:project.undo`), the vocabulary of
//! the keymap presets in `crates/xyn-input` (XynOS, FL Studio and Pro Tools, PR #117). Chords are written as the
//! presets write them: `Space`, `F5`, `Ctrl+Z`, `Ctrl+Shift+T`. Until that crate is on main the shell starts from
//! [`Keys::xynos`], the XynOS preset's lines for the actions the shell has; [`Keys::from_bindings`] takes the
//! `(key, target)` pairs that `xyn_input::LoadedKeymap::describe` gives, so the preset a person picks and their own
//! overrides drop in without touching the hint line or the dispatch.

use std::fmt;

/// A key, by what is printed on it: a letter or digit as its upper case, or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Char(char),
    Space,
    Tab,
    Enter,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// F1 to F24.
    F(u8),
}

const NAMED: [(&str, Key); 16] = [
    ("Space", Key::Space),
    ("Tab", Key::Tab),
    ("Enter", Key::Enter),
    ("Escape", Key::Escape),
    ("Backspace", Key::Backspace),
    ("Delete", Key::Delete),
    ("Insert", Key::Insert),
    ("Home", Key::Home),
    ("End", Key::End),
    ("PageUp", Key::PageUp),
    ("PageDown", Key::PageDown),
    ("Up", Key::Up),
    ("Down", Key::Down),
    ("Left", Key::Left),
    ("Right", Key::Right),
    ("Esc", Key::Escape),
];

impl Key {
    /// The key a preset names, in any case: `space`, `F5`, `z`, `-`.
    pub fn named(name: &str) -> Option<Self> {
        if let Some((_, key)) = NAMED
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
        {
            return Some(*key);
        }
        if let Some(number) = name.strip_prefix(['F', 'f'])
            && let Ok(number) = number.parse::<u8>()
            && (1..=24).contains(&number)
        {
            return Some(Self::F(number));
        }
        let mut chars = name.chars();
        let letter = chars.next()?;
        (chars.next().is_none() && !letter.is_whitespace() && !letter.is_control())
            .then(|| Self::Char(letter.to_ascii_uppercase()))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(letter) => write!(out, "{letter}"),
            Self::F(number) => write!(out, "F{number}"),
            named => {
                let (name, _) = NAMED
                    .iter()
                    .find(|(_, key)| key == named)
                    .expect("every named key has a name");
                out.write_str(name)
            }
        }
    }
}

/// A key with the modifiers held for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Chord {
    pub fn plain(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    /// A chord as the presets write it: modifiers and the key joined by `+`, in any order and case.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        // "Ctrl++" is Ctrl and the plus key.
        if text.ends_with("++") {
            parts.truncate(parts.len() - 2);
            parts.push("+");
        }
        let key = Key::named(parts.pop()?)?;
        let mut chord = Self::plain(key);
        for part in parts {
            let flag = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut chord.ctrl,
                "shift" => &mut chord.shift,
                "alt" => &mut chord.alt,
                _ => return None,
            };
            if *flag {
                return None;
            }
            *flag = true;
        }
        Some(chord)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl"),
            (self.shift, "Shift"),
            (self.alt, "Alt"),
        ] {
            if held {
                write!(out, "{name}+")?;
            }
        }
        write!(out, "{}", self.key)
    }
}

/// The lines of the XynOS preset (`crates/xyn-input/keymaps/xynos.toml`) whose actions the shell has today. The
/// preset's other lines (F8 and F9, the other tool letters, Ctrl+S) wait for those parts of the shell.
pub const XYNOS: &[(&str, &str)] = &[
    ("Space", "view:transport.toggle"),
    ("Ctrl+Z", "route:project.undo"),
    // FL Studio's record key. The XynOS preset on PR #117 gives R to the typing keyboard's piano; when that
    // keyboard reaches the shell, the preset's own record chord takes over here.
    ("R", "route:transport.record"),
    ("F5", "view:arrange"),
    ("F6", "view:channel-rack"),
    ("F7", "view:piano-roll"),
    ("P", "view:tool.draw"),
    ("D", "view:tool.delete"),
    // Not in any preset yet (a gap for the keymap files): the piano roll's selected note.
    ("Delete", "view:note.delete"),
    ("Up", "view:note.up"),
    ("Down", "view:note.down"),
    // Not in any preset yet: the Settings window, on F10 as FL Studio has it.
    ("F10", "view:settings"),
];

/// Chords and the actions they do.
#[derive(Debug, Clone, Default)]
pub struct Keys {
    bindings: Vec<(Chord, String)>,
}

impl Keys {
    /// The XynOS preset's bindings for what the shell can do.
    pub fn xynos() -> Self {
        Self::from_bindings(XYNOS.iter().copied()).expect("the XynOS lines parse")
    }

    /// Bindings as a keymap describes them: the chord as written and the target. A later binding of the same
    /// chord replaces the earlier one, as an override does; the target `none` unbinds it.
    pub fn from_bindings<K: AsRef<str>, T: AsRef<str>>(
        bindings: impl IntoIterator<Item = (K, T)>,
    ) -> Result<Self, String> {
        let mut keys = Self::default();
        for (chord, target) in bindings {
            let (chord, target) = (chord.as_ref(), target.as_ref());
            let parsed =
                Chord::parse(chord).ok_or_else(|| format!("{chord:?} is not a key or chord"))?;
            keys.bindings.retain(|(bound, _)| *bound != parsed);
            if target != "none" {
                keys.bindings.push((parsed, target.to_owned()));
            }
        }
        Ok(keys)
    }

    /// The action a chord does, if any.
    pub fn target(&self, chord: Chord) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(bound, _)| *bound == chord)
            .map(|(_, target)| target.as_str())
    }

    /// The chords that do an action, as the hint line writes them (`Space`, `Ctrl+Z`), the first bound first.
    pub fn shortcut(&self, target: &str) -> Option<String> {
        let chords: Vec<String> = self
            .bindings
            .iter()
            .filter(|(_, bound)| bound == target)
            .map(|(chord, _)| chord.to_string())
            .collect();
        (!chords.is_empty()).then(|| chords.join(" or "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_read_and_write_as_the_presets_write_them() {
        for (written, shown) in [
            ("Space", "Space"),
            ("space", "Space"),
            ("F5", "F5"),
            ("z", "Z"),
            ("Ctrl+Z", "Ctrl+Z"),
            ("shift+ctrl+t", "Ctrl+Shift+T"),
            ("-", "-"),
            ("Ctrl++", "Ctrl++"),
        ] {
            let chord = Chord::parse(written).unwrap_or_else(|| panic!("{written}"));
            assert_eq!(chord.to_string(), shown, "{written}");
            assert_eq!(Chord::parse(shown), Some(chord));
        }
        for wrong in ["", "Ctrl+", "Hyper+Z", "Ctrl+Ctrl+Z", "F25", "ZZ"] {
            assert_eq!(Chord::parse(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn the_shell_starts_from_the_xynos_preset() {
        let keys = Keys::xynos();
        assert_eq!(
            keys.target(Chord::plain(Key::Space)),
            Some("view:transport.toggle")
        );
        assert_eq!(
            keys.shortcut("route:project.undo").as_deref(),
            Some("Ctrl+Z")
        );
        assert_eq!(keys.shortcut("view:mixer"), None);
    }

    #[test]
    fn an_override_moves_or_unbinds_a_chord() {
        let keys = Keys::from_bindings(
            XYNOS
                .iter()
                .copied()
                .chain([("Space", "none"), ("Enter", "view:transport.toggle")]),
        )
        .unwrap();
        assert_eq!(keys.target(Chord::plain(Key::Space)), None);
        assert_eq!(
            keys.shortcut("view:transport.toggle").as_deref(),
            Some("Enter")
        );
        let both = Keys::from_bindings([
            ("Space", "view:transport.toggle"),
            ("Enter", "view:transport.toggle"),
        ])
        .unwrap();
        assert_eq!(
            both.shortcut("view:transport.toggle").as_deref(),
            Some("Space or Enter")
        );
        assert!(Keys::from_bindings([("Hyper+Q", "view:mixer")]).is_err());
    }
}
