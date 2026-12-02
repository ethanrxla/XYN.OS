//! The hint line: what the pointer is over, named as FL Studio's hint bar names it, with its current value and the
//! shortcut that does the same thing (docs/design/03-components.md, "Top bar"; docs/design/01-principles.md).
//!
//! A control takes part in two steps:
//!
//! 1. It has a variant of [`Over`], small and copyable, that says which control the pointer is on (a strip's
//!    fader, a step of the rack), and an arm in [`describe`] that turns it into a [`Hint`] from the state as it is
//!    now. The hint is made afresh each time the window is drawn, so a value follows a drag or a change made
//!    elsewhere while the pointer rests.
//! 2. The part of the window that draws the control reports when the pointer comes onto it and leaves it (in the
//!    Iced shell: `Message::Hover(over)` and `Message::Unhover(over)`, or `hint::hinted` around a widget).
//!
//! The shortcut is never written in the hint: a hint names its action by the keymap's target id
//! ([`Hint::action`]), and the hint line asks the keymap ([`crate::keys::Keys`]) which chord does it. A control
//! with no action, or an action no chord is bound to, shows no shortcut. A value the session does not report is
//! not shown.

use crate::keys::Keys;
use crate::mixer::{Kind, Mixer, Strip, db_text};
use crate::paint::{Control, Hit};
use crate::playlist::{Arrangement, Spot, Transport};

/// Which control the pointer is on. Each part of the window adds its own variants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Over {
    /// Something on the mixer's strips.
    Strip(Hit),
    /// Something in the playlist.
    Lane(Spot),
    /// A key or display of the top bars.
    Bar(Button),
}

/// The top bars' keys and displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Play,
    Stop,
    Position,
    Tempo,
    AddTrack,
    RestartEngine,
    Undo,
}

/// What the hint line says of a control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// What it is: "Kick volume", "Play".
    pub name: String,
    /// Its value now, as the session reports it: "-6.0 dB", "Muted". None when it has no value, or the session
    /// reports none.
    pub value: Option<String>,
    /// What a press on it does, when the name does not say: "right-click to solo".
    pub does: Option<String>,
    /// The keymap target id of the action it does, for its shortcut: `view:transport.toggle`.
    pub action: Option<&'static str>,
}

impl Hint {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
            does: None,
            action: None,
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn does(mut self, does: impl Into<String>) -> Self {
        self.does = Some(does.into());
        self
    }

    pub fn action(mut self, action: &'static str) -> Self {
        self.action = Some(action);
        self
    }
}

/// The hint line as it is drawn: the name in the bold face, then the value, then what a press does, and the
/// shortcut at the right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub rest: String,
    pub shortcut: Option<String>,
}

impl Line {
    pub fn of(hint: &Hint, keys: &Keys) -> Self {
        let rest = [hint.value.as_deref(), hint.does.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        Self {
            name: hint.name.clone(),
            rest,
            shortcut: hint.action.and_then(|action| keys.shortcut(action)),
        }
    }
}

/// What the hint line describes from: the state as the window draws it now.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub mixer: &'a Mixer,
    pub arrangement: &'a Arrangement,
    pub transport: &'a Transport,
    /// Where the playhead is drawn, in ticks.
    pub playhead: f64,
}

/// Keymap target ids of the actions the shell's controls do.
pub mod action {
    pub const TRANSPORT_TOGGLE: &str = "view:transport.toggle";
    pub const UNDO: &str = "route:project.undo";
}

fn kind(strip: &Strip) -> &'static str {
    match strip.look.kind {
        Kind::Master => "master",
        Kind::Bus => "bus",
        Kind::Instrument => "instrument track",
        Kind::Audio => "audio track",
        Kind::Return => "return",
    }
}

/// The hint for what the pointer is over, or None if there is nothing there any more (a strip removed elsewhere).
pub fn describe(over: Over, now: Now<'_>) -> Option<Hint> {
    let strips = now.mixer.strips();
    let mute = |index: usize| {
        let strip = strips.get(index)?;
        Some(
            Hint::named(format!("{} mute", strip.held.name))
                .value(if strip.held.muted { "Muted" } else { "Heard" })
                .does("click to mute or unmute"),
        )
    };
    let arm = |index: usize| {
        let strip = strips.get(index)?;
        Some(
            Hint::named(format!("{} record arm", strip.held.name))
                .value(if strip.held.armed { "Armed" } else { "Off" })
                .does("click to arm for recording"),
        )
    };
    let select = |index: usize| {
        let strip = strips.get(index)?;
        let hint = Hint::named(strip.held.name.clone()).value(kind(strip));
        Some(if index == now.mixer.selected() {
            hint.does("selected")
        } else {
            hint.does("click to select")
        })
    };
    let bar_of = |tick: u64| (tick as f64 / now.arrangement.bar_ticks()).floor() as u64 + 1;
    let counter = |ticks: f64| {
        Transport::counter(
            ticks,
            now.arrangement.beats_per_bar,
            now.arrangement.beat_ticks,
        )
    };
    match over {
        Over::Strip(hit) => match hit {
            Hit::Fader(index) => {
                let strip = strips.get(index)?;
                Some(
                    Hint::named(format!("{} volume", strip.held.name))
                        .value(format!("{} dB", db_text(strip.held.gain_db)))
                        .does("drag to change"),
                )
            }
            Hit::Arm(index) => arm(index),
            Hit::Light(index) => mute(index),
            Hit::Select(index) => select(index),
            Hit::Add => Some(Hint::named("Add track").does("adds an audio track")),
            Hit::Unwired(index, control) => {
                let strip = strips.get(index)?;
                let name = match control {
                    Control::Pan => "pan",
                    Control::Separation => "stereo separation",
                    Control::Phase => "invert phase",
                    Control::Swap => "swap left and right",
                    Control::Effects => "effects",
                };
                Some(Hint::named(format!("{} {name}", strip.held.name)).does("no engine call yet"))
            }
        },
        Over::Lane(spot) => match spot {
            Spot::Seek(tick) => Some(
                Hint::named("Song position")
                    .value(counter(tick as f64))
                    .does("click to move the playhead here"),
            ),
            Spot::Light(index) => mute(index),
            Spot::Arm(index) => arm(index),
            Spot::Select(index) => select(index),
            Spot::Clip(index) => {
                let strip = strips.get(index)?;
                Some(Hint::named(format!("Clip on {}", strip.held.name)).does("click to select"))
            }
            Spot::Place(index, tick) => {
                let strip = strips.get(index)?;
                Some(
                    Hint::named(format!("{}, bar {}", strip.held.name, bar_of(tick)))
                        .does("click to place a pattern"),
                )
            }
            Spot::Add => Some(Hint::named("Add track").does("adds an audio track")),
        },
        Over::Bar(button) => Some(match button {
            // The keymap's toggle plays when stopped and stops when playing, so its chord is shown only on the
            // key whose press it would do now.
            Button::Play if now.transport.playing => Hint::named("Play").value("Playing"),
            Button::Play => Hint::named("Play")
                .value("Stopped")
                .action(action::TRANSPORT_TOGGLE),
            Button::Stop if now.transport.playing => Hint::named("Stop")
                .value("Playing")
                .action(action::TRANSPORT_TOGGLE),
            Button::Stop => Hint::named("Stop").value("Stopped"),
            Button::Position => Hint::named("Song position")
                .value(format!("bar.beat {}", counter(now.playhead)))
                .does("click the ruler to move it"),
            Button::Tempo => Hint::named("Tempo").value(format!("{:.3} BPM", now.transport.bpm)),
            Button::AddTrack => Hint::named("Add track").does("adds an audio track"),
            Button::RestartEngine => Hint::named("Restart engine")
                .does("restarts the audio engine service; the project is opened again"),
            Button::Undo => Hint::named("Undo")
                .does("takes back the last change")
                .action(action::UNDO),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Keys;

    fn with<T>(act: impl FnOnce(Now<'_>) -> T) -> T {
        let mixer = Mixer::demo();
        let arrangement = Arrangement::of(&mixer);
        let transport = Transport::of(mixer.project());
        act(Now {
            mixer: &mixer,
            arrangement: &arrangement,
            transport: &transport,
            playhead: 0.0,
        })
    }

    #[test]
    fn a_fader_says_whose_it_is_and_its_level_now() {
        with(|now| {
            let strip = &now.mixer.strips()[2];
            let hint = describe(Over::Strip(Hit::Fader(2)), now).unwrap();
            assert_eq!(hint.name, format!("{} volume", strip.held.name));
            assert_eq!(
                hint.value,
                Some(format!("{} dB", db_text(strip.held.gain_db)))
            );
            assert_eq!(hint.action, None);
        });
    }

    #[test]
    fn the_shortcut_comes_from_the_keymap_and_follows_it() {
        with(|now| {
            let play = describe(Over::Bar(Button::Play), now).unwrap();
            let line = Line::of(&play, &Keys::xynos());
            assert_eq!(line.name, "Play");
            assert_eq!(line.rest, "Stopped");
            assert_eq!(line.shortcut.as_deref(), Some("Space"));
            // Rebound, the hint line says the new chord; unbound, it says none.
            let moved = Keys::from_bindings([("Enter", action::TRANSPORT_TOGGLE)]).unwrap();
            assert_eq!(Line::of(&play, &moved).shortcut.as_deref(), Some("Enter"));
            assert_eq!(Line::of(&play, &Keys::default()).shortcut, None);
            // Stopped, the toggle would play: its chord is not shown on Stop.
            let stop = describe(Over::Bar(Button::Stop), now).unwrap();
            assert_eq!(Line::of(&stop, &Keys::xynos()).shortcut, None);
            let playing = Transport {
                playing: true,
                ..*now.transport
            };
            let now_playing = Now {
                transport: &playing,
                ..now
            };
            let stop = describe(Over::Bar(Button::Stop), now_playing).unwrap();
            assert_eq!(
                Line::of(&stop, &Keys::xynos()).shortcut.as_deref(),
                Some("Space")
            );
            let play = describe(Over::Bar(Button::Play), now_playing).unwrap();
            assert_eq!(Line::of(&play, &Keys::xynos()).shortcut, None);
            let undo = describe(Over::Bar(Button::Undo), now).unwrap();
            assert_eq!(
                Line::of(&undo, &Keys::xynos()).shortcut.as_deref(),
                Some("Ctrl+Z")
            );
        });
    }

    #[test]
    fn a_control_with_no_engine_call_shows_no_value() {
        with(|now| {
            let hint = describe(Over::Strip(Hit::Unwired(2, Control::Pan)), now).unwrap();
            assert_eq!(
                hint.value, None,
                "pan is not reported, so no number is shown"
            );
            assert_eq!(hint.does.as_deref(), Some("no engine call yet"));
        });
    }

    #[test]
    fn a_strip_that_is_gone_has_no_hint() {
        with(|now| {
            assert_eq!(describe(Over::Strip(Hit::Fader(999)), now), None);
            assert_eq!(describe(Over::Lane(Spot::Light(999)), now), None);
        });
    }

    #[test]
    fn the_ruler_and_rows_say_where_a_press_lands() {
        with(|now| {
            let bar = now.arrangement.bar_ticks() as u64;
            let seek = describe(Over::Lane(Spot::Seek(2 * bar)), now).unwrap();
            assert_eq!(seek.value.as_deref(), Some("3.1"));
            let place = describe(Over::Lane(Spot::Place(2, 2 * bar)), now).unwrap();
            assert!(place.name.ends_with("bar 3"), "{}", place.name);
        });
    }
}
