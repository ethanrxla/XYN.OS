//! The channel rack and the piano roll in Iced: one canvas each, drawing the shapes of `xyn_shell_core::rack`
//! and `xyn_shell_core::roll`, and turning presses into the shell's messages. What a press does to the project is
//! done in the core, through the session (`Rack::press_step`, `Roll::apply`).

use std::cell::Cell;

use iced::widget::canvas::{self, Geometry};
use iced::{Event, Rectangle, Renderer, Theme, keyboard, mouse, window};
use xyn_shell_core::hint::Over;
use xyn_shell_core::mixer::db_to_fader;
use xyn_shell_core::rack::{self, View};
use xyn_shell_core::roll::{self, Drag, Edit, SNAPS, Tool, dragged};

use crate::{FRAME, Message, Shell, hover};

/// How far a level knob turns for a pixel of drag: the whole way in 120 pixels.
const KNOB_TRAVEL: f32 = 120.0;

/// Lines of the wheel to pixels.
fn wheel(delta: &mouse::ScrollDelta) -> (f32, f32) {
    match delta {
        mouse::ScrollDelta::Lines { x, y } => (x * 48.0, y * 48.0),
        mouse::ScrollDelta::Pixels { x, y } => (*x, *y),
    }
}

thread_local! {
    static SHIFT: Cell<bool> = const { Cell::new(false) };
}

/// The channel rack's canvas.
#[derive(Debug)]
pub struct Rack<'a> {
    pub shell: &'a Shell,
}

/// The rack's own state: how far it is scrolled, a level knob held (where it started and the press's height),
/// and what the pointer was last over.
#[derive(Debug, Default)]
pub struct RackState {
    scrolled: (f32, f32),
    knob: Option<(f32, f32)>,
    over: Option<Over>,
}

impl Rack<'_> {
    fn view(&self, scrolled: (f32, f32), bounds: Rectangle) -> View {
        self.shell.rack.clamped(View {
            left: scrolled.0,
            top: scrolled.1,
            width: bounds.width,
            height: bounds.height,
        })
    }
}

impl canvas::Program<Message> for Rack<'_> {
    type State = RackState;

    fn update(
        &self,
        state: &mut RackState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let shell = self.shell;
        let view = self.view(state.scrolled, bounds);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some((from, y)) = state.knob {
                    let at = cursor.land().position()?;
                    // The press was taken in the canvas's own coordinates; the pointer comes in the window's.
                    let position = (from + (y - (at.y - bounds.y)) / KNOB_TRAVEL).clamp(0.0, 1.0);
                    return Some(canvas::Action::publish(Message::Moved(position)).and_capture());
                }
                let now = cursor
                    .position_in(bounds)
                    .and_then(|at| shell.rack.spot(view, at.x, at.y))
                    .map(Over::Rack);
                hover(&mut state.over, now)
            }
            Event::Mouse(mouse::Event::CursorLeft) => hover(&mut state.over, None),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = cursor.position_in(bounds)?;
                // The rack is a window over the playlist: a press on no control of it stops here.
                let Some(spot) = shell.rack.spot(view, at.x, at.y) else {
                    return Some(canvas::Action::capture());
                };
                let message = match spot {
                    rack::Spot::Light(index) => Message::Mute(index),
                    rack::Spot::Pan(_) => Message::Told("Pan has no engine call yet"),
                    rack::Spot::Swing => Message::Told("Swing has no engine call yet"),
                    rack::Spot::Level(index) => {
                        let from = db_to_fader(shell.mixer.strips()[index].held.gain_db);
                        state.knob = Some((from, at.y));
                        Message::Grabbed(index, from)
                    }
                    rack::Spot::Choose(line) => Message::Choose(line),
                    rack::Spot::Step(line, step) => Message::Step(line, step),
                    rack::Spot::Add => Message::AddTrack,
                };
                Some(canvas::Action::publish(message).and_capture())
            }
            // Right-click on a channel's button opens its channel settings.
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
                if cursor.position_in(bounds).is_some_and(|at| {
                    matches!(
                        shell.rack.spot(view, at.x, at.y),
                        Some(rack::Spot::Choose(_))
                    )
                }) =>
            {
                let at = cursor.position_in(bounds)?;
                let Some(rack::Spot::Choose(line)) = shell.rack.spot(view, at.x, at.y) else {
                    return None;
                };
                Some(canvas::Action::publish(Message::OpenChannel(line)).and_capture())
            }
            // Nor do its other buttons' presses reach the playlist under it.
            Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                cursor.position_in(bounds)?;
                Some(canvas::Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.knob.is_some() =>
            {
                state.knob = None;
                Some(canvas::Action::publish(Message::Released))
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                let (x, y) = wheel(delta);
                let (x, y) = if SHIFT.with(Cell::get) {
                    (y, 0.0)
                } else {
                    (x, y)
                };
                let moved = shell.rack.clamped(View {
                    left: view.left - x,
                    top: view.top - y,
                    ..view
                });
                state.scrolled = (moved.left, moved.top);
                Some(canvas::Action::request_redraw().and_capture())
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                SHIFT.with(|shift| shift.set(modifiers.shift()));
                None
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &RackState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let shell = self.shell;
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let view = self.view(state.scrolled, bounds);
        shell.paint(&mut frame, &shell.rack.shapes(&shell.mixer, view));
        vec![frame.into_geometry()]
    }
}

/// A note taken hold of: where the press was, the drag so far, and the note by its id, since the list may change
/// under the drag (an Undo, or an edit made elsewhere) and another note may come to stand at its place.
#[derive(Debug)]
struct Held {
    from: (f32, f32),
    drag: Drag,
    id: String,
}

impl Held {
    /// Whether the pointer is still within 2 px of the press, where a release only selects the note.
    fn still(&self) -> bool {
        self.drag.dx.abs() < 2.0 && self.drag.dy.abs() < 2.0
    }

    /// The drag with the note's place in the list as it is now, or none if the note is gone.
    fn now(&self, sheet: &roll::Sheet) -> Option<Drag> {
        let note = sheet
            .pattern
            .as_ref()?
            .notes
            .iter()
            .position(|note| note.id == self.id)?;
        Some(Drag { note, ..self.drag })
    }
}

/// The piano roll's canvas.
#[derive(Debug)]
pub struct Roll<'a> {
    pub shell: &'a Shell,
}

/// The roll's own state: how far it is scrolled (none until it is first drawn, when it goes to the notes), a
/// note held (where the press was, and the drag so far), and what the pointer was last over.
#[derive(Debug, Default)]
pub struct RollState {
    scrolled: Option<(f32, f32)>,
    held: Option<Held>,
    over: Option<Over>,
}

impl Roll<'_> {
    fn view(&self, scrolled: Option<(f32, f32)>, bounds: Rectangle) -> View {
        let sheet = &self.shell.sheet;
        let view = View {
            left: 0.0,
            top: 0.0,
            width: bounds.width,
            height: bounds.height,
        };
        let (left, top) = scrolled.unwrap_or((0.0, sheet.first_top(view)));
        sheet.clamped(View { left, top, ..view })
    }
}

impl canvas::Program<Message> for Roll<'_> {
    type State = RollState;

    fn update(
        &self,
        state: &mut RollState,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let shell = self.shell;
        let sheet = &shell.sheet;
        let roll = &shell.roll;
        let view = self.view(state.scrolled, bounds);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(held) = &mut state.held {
                    let at = cursor.land().position()?;
                    held.drag.dx = at.x - bounds.x - held.from.0;
                    held.drag.dy = at.y - bounds.y - held.from.1;
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                let now = cursor
                    .position_in(bounds)
                    .and_then(|at| sheet.spot(roll, view, at.x, at.y))
                    .map(Over::Roll);
                hover(&mut state.over, now)
            }
            Event::Mouse(mouse::Event::CursorLeft) => hover(&mut state.over, None),
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let at = cursor.position_in(bounds)?;
                let spot = sheet.spot(roll, view, at.x, at.y)?;
                let edit = match (button, spot, roll.tool) {
                    (mouse::Button::Left, roll::Spot::Tool(tool), _) => Edit::Tool(tool),
                    (mouse::Button::Left, roll::Spot::Snap, _) => Edit::Snap,
                    (mouse::Button::Right, roll::Spot::Note(note, _), _)
                    | (mouse::Button::Left, roll::Spot::Note(note, _), Tool::Delete) => {
                        Edit::Remove(note)
                    }
                    (mouse::Button::Left, roll::Spot::Note(note, edge), Tool::Draw) => {
                        state.held = sheet
                            .pattern
                            .as_ref()
                            .and_then(|pattern| pattern.notes.get(note))
                            .map(|held| Held {
                                from: (at.x, at.y),
                                drag: Drag {
                                    note,
                                    edge,
                                    dx: 0.0,
                                    dy: 0.0,
                                },
                                id: held.id.clone(),
                            });
                        Edit::Select(note)
                    }
                    (mouse::Button::Left, roll::Spot::Grid(tick, pitch), Tool::Draw) => {
                        Edit::Add { tick, pitch }
                    }
                    (mouse::Button::Left, roll::Spot::Velocity(note, velocity), _) => {
                        Edit::Velocity { note, velocity }
                    }
                    _ => return None,
                };
                Some(canvas::Action::publish(Message::Roll(edit)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let held = state.held.take()?;
                // A press that did not move only selects: the note stays where it is, even off the snap.
                if held.still() {
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                let drag = held.now(sheet)?;
                let note = sheet.pattern.as_ref()?.notes.get(drag.note)?;
                let (start, length, pitch) = dragged(note, drag, SNAPS[roll.snap].1);
                let edit = if drag.edge {
                    Edit::Resize {
                        note: drag.note,
                        length,
                    }
                } else {
                    Edit::Move {
                        note: drag.note,
                        ticks: start as i32 - note.start as i32,
                        pitch: i16::from(pitch) - i16::from(note.pitch),
                    }
                };
                Some(canvas::Action::publish(Message::Roll(edit)).and_capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                let (x, y) = wheel(delta);
                let (x, y) = if SHIFT.with(Cell::get) {
                    (y, 0.0)
                } else {
                    (x, y)
                };
                let moved = sheet.clamped(View {
                    left: view.left - x,
                    top: view.top - y,
                    ..view
                });
                state.scrolled = Some((moved.left, moved.top));
                Some(canvas::Action::request_redraw().and_capture())
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                SHIFT.with(|shift| shift.set(modifiers.shift()));
                None
            }
            Event::Window(window::Event::RedrawRequested(now)) if state.held.is_some() => {
                Some(canvas::Action::request_redraw_at(*now + FRAME))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &RollState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let shell = self.shell;
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let view = self.view(state.scrolled, bounds);
        // Inside the dead zone a release only selects, so no move is shown either.
        let drag = state
            .held
            .as_ref()
            .filter(|held| !held.still())
            .and_then(|held| held.now(&shell.sheet));
        shell.paint(&mut frame, &shell.sheet.shapes(&shell.roll, view, drag));
        vec![frame.into_geometry()]
    }
}
