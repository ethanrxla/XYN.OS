//! The XynOS shell: the DAOS's own window, in Iced (chosen in the D06 spike, `spikes/shell-toolkit/SPIKE.md`).
//! Today it is the playlist over the mixer's strips, on the control service `xynd`, with the transport in the bar
//! at the top.
//!
//! The playlist (`xyn_shell_core::playlist`) is one canvas: a row for each track with the project's clips on a
//! timeline of bars. The ruler moves the playhead, a press on an empty part of a row places a pattern there, and
//! the wheel scrolls it (with Shift, sideways).
//!
//! The strips are one canvas that draws the shared list of shapes (`xyn_shell_core::paint`). The part that
//! does not move is kept in canvas caches and drawn again only when the mixer changes. The meters are drawn
//! every frame. The bar over the strips is made of Iced's own widgets.
//!
//! Iced draws what a layer holds in a fixed order: its shapes, then its pictures, then its text, whatever order
//! they were added in, and every frame of a canvas goes into the same layer. A mark that lies on a picture (the
//! sign on a key, the pointer on a rendered knob) therefore needs a layer above the picture's. So the list is
//! sorted into layers, each layer is a canvas of its own, and the canvases are stacked, with the meters on top.
//!
//! The shell reaches the control service through its socket, as the `xyn` command line does:
//! `$XDG_RUNTIME_DIR/xyn/control.sock`, or the path after `--socket`. The strips are the service's tracks, every
//! change goes to the service, and the shell reads the project again four times a second, so that a change made
//! elsewhere shows. If the service does not answer yet, the shell keeps asking for ten seconds, then gives up.
//! `--demo` gives the shell a session of its own with the mockup's demo project instead.
//!
//! `XYN_SHELL_ANIMATE=1` moves the meters, sixty times a second, and `XYN_SHELL_UNCACHED=1` draws the still part
//! again every frame as well. Every sixty frames a line on stderr says how many have been drawn.
//!
//! `XYN_SHELL_EDITOR=1` is for the editor-window test (`editor-probe`): the shell prints its window's X11 id on
//! stdout, as a host would hand it to a plugin, and writes each press and key it gets to stderr.

mod hint;

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke, path};
use iced::widget::text::{LineHeight, Shaping};
use iced::widget::{Stack, container, image, scrollable};
use iced::{
    Background, Color, Element, Event, Font, Length, Point, Radians, Rectangle, Renderer, Size,
    Subscription, Task, Theme, Vector, alignment, font, keyboard, mouse, window,
};
use xyn_shell_core::channel::Channel;
use xyn_shell_core::chrome::{self, Chrome, Facts, Press};
use xyn_shell_core::desk::Desk;
use xyn_shell_core::hint::{Line, Now, Over, action, describe};
use xyn_shell_core::keys::{Chord, Keys};
use xyn_shell_core::mixer::{Kind, Mixer, Refresh};
use xyn_shell_core::paint::{
    Anchor, Colour, Control, Design, Face, Hit, Layout, Rect as PaintRect, Shape, Sheet,
};
use xyn_shell_core::playlist::{Arrangement, Spot, Transport, View};
use xyn_shell_core::rack::{Key, Pane, Rack};
use xyn_shell_core::roll::{Edit, Roll, Sheet as Notes, Tool};

mod channel;
mod editors;
mod settings;

/// The height of the scroll bar over the foot of the strips.
const SCROLL: f32 = 6.0;

/// The page's size, which the window opens at (maximized, and the page scaled to fit).
fn chrome_size() -> Size {
    Size::new(chrome::WIDTH, chrome::HEIGHT)
}

/// The smallest the window may be made: half the page.
const LEAST: Size = Size::new(960.0, 540.0);

/// How often the moving parts are drawn while they move.
const FRAME: Duration = Duration::from_micros(16_667);
/// How often a shell wired to a control service reads the project again.
const POLL: Duration = Duration::from_millis(250);

/// The mixer `main` opened, for the application to take when it starts.
static OPENED: Mutex<Option<Mixer>> = Mutex::new(None);

/// Whether the shell is on the `xynd` user service's own socket, the service Settings' Apply restarts.
static ON_SERVICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq)]
enum Message {
    /// A fader was taken hold of, at this position.
    Grabbed(usize, f32),
    Moved(f32),
    Released,
    Arm(usize),
    Mute(usize),
    Select(usize),
    /// A control the engine has no call for yet: the bar says so.
    Unwired(Control),
    AddTrack,
    Play,
    Stop,
    /// Space: plays if stopped, stops if playing.
    Toggle,
    /// The ruler was pressed at this tick.
    Seek(u64),
    /// An empty part of a track's row was pressed, in the bar that starts at this tick: a pattern goes there.
    Place(usize, u64),
    /// Restarts the control service, when its engine stopped answering.
    RestartEngine,
    Undo,
    /// The window is open (`XYN_SHELL_EDITOR`).
    Opened(window::Id),
    /// Time to read the control service's project again.
    Poll,
    /// Starts recording on the armed tracks.
    Record,
    /// The window's size changed: the page is scaled to fill it.
    Resized(Size),
    /// The pointer came onto a control: the hint line names it.
    Hover(Over),
    /// The pointer left a control: the hint line forgets it, if it is still the one named.
    Unhover(Over),
    /// A key was pressed that no widget took: the keymap says what it does.
    Key(Chord),
    /// Shows the playlist, the channel rack or the piano roll over the mixer.
    Pane(Pane),
    /// A rack row's channel button: the piano roll edits its pattern. Pressed again, the piano roll opens.
    Choose(usize),
    /// A step of a rack row: (row, step).
    Step(usize, usize),
    /// What a press on a control with no engine call did, for the bar.
    Told(&'static str),
    /// A press or key in the piano roll.
    Roll(Edit),
    /// A rack row's channel button, right-clicked: its channel settings open.
    OpenChannel(usize),
    /// Something done in the channel settings window.
    Channel(channel::Act),
    /// Something in the Settings window.
    Settings(settings::Message),
}

struct Shell {
    mixer: Mixer,
    layout: Layout,
    arrangement: Arrangement,
    /// The transport as last read, and when.
    transport: Transport,
    heard: Instant,
    sprites: HashMap<(Sheet, u32, u32), image::Handle>,
    /// The part that does not move, cut into layers, and a cache for each layer.
    layers: Vec<Vec<Shape>>,
    caches: Vec<canvas::Cache>,
    /// The window's frame from the layout mockup, and its layers under and over the playlist, each cached.
    chrome: Chrome,
    under: Vec<Vec<Shape>>,
    over: Vec<Vec<Shape>>,
    under_caches: Vec<canvas::Cache>,
    over_caches: Vec<canvas::Cache>,
    /// How much the 1920 by 1080 page is scaled to fill the window.
    scale: f32,
    /// The track whose fader is held, and the number of its drag. By id, since a refresh may move its strip.
    held: Option<(String, u64)>,
    /// The mixer's shape the layout was made for.
    shape: u64,
    animate: bool,
    /// Prints the window's X11 id and logs presses and keys, for the editor-window test.
    editor: bool,
    /// Draws the still part again every frame too, to see what the caches save.
    uncached: bool,
    started: Instant,
    frames: Cell<u64>,
    /// When the shell last read the control service's project.
    polled: Cell<Instant>,
    /// The control the pointer is on, for the hint line.
    hovered: Option<Over>,
    /// Which chord does which action: what the shell acts on and the hint line shows.
    keys: Keys,
    /// The Settings window (F10).
    settings: settings::Settings,
    /// What is shown over the mixer.
    pane: Pane,
    /// The channel rack and the row the piano roll edits, by its key so that it stays chosen across refreshes.
    rack: Rack,
    focus: Option<Key>,
    /// The piano roll's tool, snap and selection, and what it shows.
    roll: Roll,
    sheet: Notes,
    /// The channel settings window, when open, and its corner in the pane.
    channel: Option<Channel>,
    channel_at: (f32, f32),
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Shell")
            .field("mixer", &self.mixer)
            .finish_non_exhaustive()
    }
}

fn colour(colour: Colour) -> Color {
    Color::from_rgba8(colour.r, colour.g, colour.b, f32::from(colour.a) / 255.0)
}

fn face(face: Face) -> Font {
    Font {
        family: font::Family::Name(face.family()),
        weight: match face.weight() {
            700 => font::Weight::Bold,
            600 => font::Weight::Semibold,
            _ => font::Weight::Normal,
        },
        ..Font::DEFAULT
    }
}

/// The font files the strips need. A cut that is not on this machine is left out, and says so.
fn fonts() -> Vec<Vec<u8>> {
    Face::ALL
        .into_iter()
        .filter_map(|face| face.bytes().map_err(|why| eprintln!("{why}")).ok())
        .collect()
}

impl Shell {
    fn new() -> Self {
        let opened = OPENED.lock().ok().and_then(|mut opened| opened.take());
        Self::with(opened.unwrap_or_else(Mixer::demo))
    }

    fn with(mixer: Mixer) -> Self {
        let layout = Layout::of(&mixer);
        let arrangement = Arrangement::of(&mixer);
        let transport = Transport::of(mixer.project());
        let shape = mixer.shape();
        let rack = Rack::of(&mixer, None);
        let sheet = Notes::of(&mixer, &rack);
        // Every cell of every sheet, cut once. A canvas draws a whole image, so each cell is an image of its own.
        let mut sprites = HashMap::new();
        for sheet in Sheet::ALL {
            let (wide, high) = sheet.size();
            let side = sheet.cell();
            let decoded = sheet.pixels();
            // The icons are a row per colour; every other sheet is one row of cells as high as the sheet.
            let row_high = if sheet == Sheet::Icons { side } else { high };
            for top in (0..high.saturating_sub(row_high - 1).max(1)).step_by(row_high as usize) {
                for left in (0..wide).step_by(side as usize) {
                    let from = xyn_shell_core::paint::Rect::new(
                        left as f32,
                        top as f32,
                        side as f32,
                        row_high as f32,
                    );
                    let (cut_wide, cut_high, pixels) = sheet.cut_from(&decoded, &from);
                    sprites.insert(
                        (sheet, left, top),
                        image::Handle::from_rgba(cut_wide, cut_high, pixels),
                    );
                }
            }
        }
        let mut shell = Self {
            mixer,
            layout,
            arrangement,
            transport,
            heard: Instant::now(),
            sprites,
            layers: Vec::new(),
            caches: Vec::new(),
            chrome: Chrome::default(),
            under: Vec::new(),
            over: Vec::new(),
            under_caches: Vec::new(),
            over_caches: Vec::new(),
            scale: 1.0,
            held: None,
            shape,
            animate: std::env::var_os("XYN_SHELL_ANIMATE").is_some(),
            editor: std::env::var_os("XYN_SHELL_EDITOR").is_some(),
            uncached: std::env::var_os("XYN_SHELL_UNCACHED").is_some(),
            started: Instant::now(),
            frames: Cell::new(0),
            polled: Cell::new(Instant::now()),
            hovered: None,
            keys: Keys::xynos(),
            settings: {
                let mut settings = settings::Settings::default();
                settings.managed = ON_SERVICE.load(std::sync::atomic::Ordering::Relaxed);
                settings
            },
            pane: Pane::default(),
            rack,
            focus: None,
            roll: Roll::default(),
            sheet,
            channel: None,
            channel_at: (40.0, 16.0),
        };
        shell.relayer();
        shell
    }

    /// Sorts the still part of the strips and the window's frame into layers again, after anything changed.
    fn relayer(&mut self) {
        self.layers = layered(self.layout.still(&self.mixer));
        self.caches
            .resize_with(self.layers.len(), canvas::Cache::new);
        for cache in &self.caches {
            cache.clear();
        }
        self.chrome = chrome::chrome(&Facts {
            mixer: &self.mixer,
            arrangement: &self.arrangement,
            playing: self.transport.playing,
            recording: self.transport.recording,
            bpm: f64::from(self.transport.bpm),
            pane: self.pane,
        });
        self.under = layered(std::mem::take(&mut self.chrome.under));
        self.over = layered(std::mem::take(&mut self.chrome.over));
        self.under_caches
            .resize_with(self.under.len(), canvas::Cache::new);
        self.over_caches
            .resize_with(self.over.len(), canvas::Cache::new);
        for cache in self.under_caches.iter().chain(&self.over_caches) {
            cache.clear();
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        if message == Message::Poll {
            self.settings.tick();
        }
        // What the session refuses stays as it was, and the bar says why (`Mixer::status`).
        let _ = match message {
            // The pointer moving changes nothing but the hint line, so the strips are not drawn again.
            Message::Hover(over) => {
                self.hovered = Some(over);
                return Task::none();
            }
            Message::Unhover(over) => {
                if self.hovered == Some(over) {
                    self.hovered = None;
                }
                return Task::none();
            }
            Message::Key(chord) => {
                return match self.keys.target(chord).and_then(Self::act) {
                    Some(message) => self.update(message),
                    None => Task::none(),
                };
            }
            Message::Grabbed(index, position) => {
                let drag = self.mixer.begin_drag();
                self.held = self
                    .mixer
                    .strips()
                    .get(index)
                    .map(|strip| (strip.id.clone(), drag));
                self.mixer.set_fader(index, position, Some(drag))
            }
            Message::Moved(position) => match &self.held {
                Some((id, drag)) => match self.mixer.index_of(id) {
                    Some(index) => self.mixer.set_fader(index, position, Some(*drag)),
                    // The track was removed elsewhere while its fader was held: the drag ends.
                    None => {
                        self.held = None;
                        Ok(())
                    }
                },
                None => Ok(()),
            },
            Message::Released => {
                self.held = None;
                Ok(())
            }
            Message::Arm(index) => self.mixer.toggle_arm(index),
            Message::Mute(index) => self.mixer.toggle_mute(index),
            Message::Select(index) => {
                self.mixer.select(index);
                // The piano roll follows the selected track.
                self.focus = self
                    .mixer
                    .strips()
                    .get(index)
                    .map(|strip| Key::Track(strip.id.clone()));
                Ok(())
            }
            Message::Unwired(control) => {
                self.mixer.tell(control.words());
                Ok(())
            }
            Message::AddTrack => self.mixer.add_track(),
            Message::Pane(pane) => {
                self.pane = pane;
                Ok(())
            }
            Message::Choose(line) => {
                if self.rack.focus == Some(line) {
                    self.pane = Pane::Roll;
                }
                self.focus = self.rack.key(&self.mixer, line);
                if let Some(index) = self.rack.lines.get(line).and_then(|row| row.strip) {
                    self.mixer.select(index);
                }
                Ok(())
            }
            Message::Step(line, step) => match self.rack.press_step(&mut self.mixer, line, step) {
                Ok(key) => {
                    self.focus = key.or(self.focus.take());
                    Ok(())
                }
                Err(refusal) => Err(refusal),
            },
            Message::OpenChannel(line) => {
                let strip = self.rack.lines.get(line).and_then(|row| row.strip);
                match strip.and_then(|index| self.mixer.strips().get(index)) {
                    Some(strip) if strip.look.kind == Kind::Instrument => {
                        let id = strip.id.clone();
                        if self.channel.as_ref().is_none_or(|open| open.track != id) {
                            self.channel = Some(Channel::open(&self.mixer, &id));
                        }
                        Ok(())
                    }
                    _ => {
                        self.mixer
                            .tell("Channel settings are for instrument tracks: an audio track has no sampler");
                        Ok(())
                    }
                }
            }
            Message::Channel(act) => {
                self.act_on_channel(act);
                Ok(())
            }
            Message::Told(words) => {
                self.mixer.tell(words);
                Ok(())
            }
            // The keys for the selected note act only while the piano roll is shown.
            Message::Roll(Edit::Transpose(_) | Edit::RemoveSelected) if self.pane != Pane::Roll => {
                Ok(())
            }
            Message::Roll(edit) => match self.roll.apply(&mut self.mixer, &self.rack, edit) {
                Ok(Some(key)) => {
                    self.focus = Some(key);
                    Ok(())
                }
                Ok(None) => Ok(()),
                Err(refusal) => Err(refusal),
            },
            Message::Play => self.mixer.play(),
            Message::Record => self.mixer.record(),
            Message::Resized(size) => {
                // The size is in the window's logical pixels at the current scale: the screen's own pixels are
                // that times the scale, and the page fits them whole.
                let (wide, high) = (size.width * self.scale, size.height * self.scale);
                self.scale = (wide / chrome::WIDTH).min(high / chrome::HEIGHT).max(0.25);
                return Task::none();
            }
            Message::Stop => self.mixer.stop(),
            Message::Toggle if self.transport.playing => self.mixer.stop(),
            Message::Toggle => self.mixer.play(),
            Message::Seek(tick) => self.mixer.seek(tick),
            Message::Place(index, tick) => {
                self.mixer.select(index);
                self.mixer.place(index, tick)
            }
            Message::RestartEngine => {
                // xynd opens the project it had again when it starts. systemctl waits for the restart, so it
                // runs beside the window; the polls find the service again when it answers.
                let started = std::process::Command::new("systemctl")
                    .args(["--user", "restart", "xynd.service"])
                    .spawn();
                self.mixer.tell(match started {
                    Ok(_) => "Restarting the engine…".to_owned(),
                    Err(why) => format!("The engine could not be restarted: {why}"),
                });
                Ok(())
            }
            Message::Settings(message) => {
                return match self.settings.update(message) {
                    settings::Effect::None => Task::none(),
                    settings::Effect::Task(task) => task.map(Message::Settings),
                    settings::Effect::RestartEngine => self.update(Message::RestartEngine),
                };
            }
            Message::Undo => self.mixer.undo(),
            // On a failure the bar says why (`Mixer::status`), and the next poll tries again.
            Message::Poll => match self.mixer.refresh() {
                Ok(Refresh::Same) => {
                    self.listen();
                    return Task::none();
                }
                Ok(_) => Ok(()),
                Err(refusal) => Err(refusal),
            },
            Message::Opened(id) => {
                // What a host hands a plugin to put its editor in: the window's native handle.
                return window::run(id, |window| {
                    use window::raw_window_handle::RawWindowHandle;
                    match window.window_handle().map(|handle| handle.as_raw()) {
                        Ok(RawWindowHandle::Xlib(handle)) => {
                            println!("x11 window {}", handle.window)
                        }
                        Ok(RawWindowHandle::Xcb(handle)) => {
                            println!("x11 window {}", handle.window)
                        }
                        other => println!("not an X11 window: {other:?}"),
                    }
                })
                .discard();
            }
        };
        self.reshape()
    }

    /// Draws the still part again, after any message. If the mixer's strips were made anew, by a refresh or by the
    /// answer to any command (an Undo may take back a track made elsewhere), the layout is made anew first, and
    /// the window is asked to fit it.
    fn reshape(&mut self) -> Task<Message> {
        self.arrangement = Arrangement::of(&self.mixer);
        self.rack = Rack::of(&self.mixer, self.focus.as_ref());
        self.sheet = Notes::of(&self.mixer, &self.rack);
        // A selected note that is gone (taken back, or removed elsewhere) is forgotten.
        let notes = self
            .sheet
            .pattern
            .as_ref()
            .map_or(&[][..], |p| p.notes.as_slice());
        if let Some(id) = &self.roll.selected
            && !notes.iter().any(|note| note.id == *id)
        {
            self.roll.selected = None;
        }
        self.listen();
        if self.mixer.shape() != self.shape {
            self.shape = self.mixer.shape();
            self.layout = Layout::of(&self.mixer);
        }
        self.relayer();
        Task::none()
    }

    /// What an action of the keymap does in the shell, by its target id. An action the shell does not have yet
    /// does nothing (the keymap presets bind more than the shell has).
    fn act(target: &str) -> Option<Message> {
        match target {
            action::TRANSPORT_TOGGLE => Some(Message::Toggle),
            action::UNDO => Some(Message::Undo),
            action::RECORD => Some(Message::Record),
            action::ARRANGE => Some(Message::Pane(Pane::Playlist)),
            action::CHANNEL_RACK => Some(Message::Pane(Pane::Rack)),
            action::PIANO_ROLL => Some(Message::Pane(Pane::Roll)),
            action::TOOL_DRAW => Some(Message::Roll(Edit::Tool(Tool::Draw))),
            action::TOOL_DELETE => Some(Message::Roll(Edit::Tool(Tool::Delete))),
            action::NOTE_DELETE => Some(Message::Roll(Edit::RemoveSelected)),
            action::NOTE_UP => Some(Message::Roll(Edit::Transpose(1))),
            action::NOTE_DOWN => Some(Message::Roll(Edit::Transpose(-1))),
            action::SETTINGS => Some(Message::Settings(settings::Message::Toggle)),
            _ => None,
        }
    }

    /// The hint line's words for what the pointer is over now.
    fn hint(&self) -> Option<Line> {
        let now = Now {
            mixer: &self.mixer,
            arrangement: &self.arrangement,
            transport: &self.transport,
            playhead: self.playhead(),
            rack: &self.rack,
            sheet: &self.sheet,
            roll: &self.roll,
            channel: self.channel.as_ref(),
        };
        let hint = describe(self.hovered?, now)?;
        Some(Line::of(&hint, &self.keys))
    }

    /// Takes the transport the session last reported; the playhead runs on from it while playing.
    fn listen(&mut self) {
        let transport = Transport::of(self.mixer.project());
        if transport != self.transport {
            self.transport = transport;
            self.heard = Instant::now();
        }
    }

    /// Where the playhead is now, in ticks.
    fn playhead(&self) -> f64 {
        self.transport.at(self.heard.elapsed().as_secs_f32())
    }

    fn subscription(&self) -> Subscription<Message> {
        // Keys no widget took go to the keymap (`Shell::act`), which says what each does.
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                hint::chord(&key, modifiers).map(Message::Key)
            }
            _ => None,
        });
        let sizes = window::events().filter_map(|(_, event)| match event {
            window::Event::Opened { size, .. } | window::Event::Resized(size) => {
                Some(Message::Resized(size))
            }
            _ => None,
        });
        if self.editor {
            Subscription::batch([keys, sizes, window::open_events().map(Message::Opened)])
        } else {
            Subscription::batch([keys, sizes])
        }
    }

    fn strips(&self) -> Element<'_, Message> {
        let (wide, high) = self.layout.size();
        let part = |layer: Option<usize>| {
            Canvas::new(Strips { shell: self, layer })
                .width(Length::Fixed(wide))
                .height(Length::Fixed(high))
        };
        let mut stacked = Stack::new();
        for layer in 0..self.layers.len() {
            stacked = stacked.push(part(Some(layer)));
        }
        // A project wider than the window scrolls sideways; the canvases still get the pointer in their own
        // coordinates, so what a press is on does not change.
        scrollable(stacked.push(part(None)))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new()
                    .width(SCROLL)
                    .scroller_width(SCROLL),
            ))
            .width(Length::Fixed(chrome::STRIPS.w))
            .height(Length::Fixed(chrome::STRIPS.h))
            .into()
    }

    /// The window as the layout mockup draws it, on a 1920 by 1080 page scaled to the window: the frame, the
    /// playlist in its window, and the mixer floating over it with its strips and the selected track's panel.
    fn view(&self) -> Element<'_, Message> {
        fn place(content: Element<'_, Message>, at: PaintRect) -> Element<'_, Message> {
            container(content)
                .padding(iced::Padding {
                    top: at.y,
                    left: at.x,
                    right: 0.0,
                    bottom: 0.0,
                })
                .width(Length::Fixed(at.x + at.w))
                .height(Length::Fixed(at.y + at.h))
                .into()
        }
        let frame = |part: Part| {
            Canvas::new(Framed { shell: self, part })
                .width(Length::Fixed(chrome::WIDTH))
                .height(Length::Fixed(chrome::HEIGHT))
        };
        let mut page = Stack::new();
        for layer in 0..self.under.len() {
            page = page.push(frame(Part::Under(layer)));
        }
        page = page.push(frame(Part::Counter));
        // The playlist's window holds the playlist, or the piano roll in its place; the channel rack floats over
        // the playlist where the mockup has it.
        let sized = |at: PaintRect| (Length::Fixed(at.w), Length::Fixed(at.h));
        let (wide, high) = sized(chrome::PLAYLIST);
        let roll = self.pane == Pane::Roll;
        let main: Element<'_, Message> = if roll {
            // The piano roll stops above the mixer window, so that its velocity lane is never under it.
            let (wide, high) = sized(chrome::ROLL);
            Canvas::new(editors::Roll { shell: self })
                .width(wide)
                .height(high)
                .into()
        } else {
            Canvas::new(Playlist { shell: self })
                .width(wide)
                .height(high)
                .into()
        };
        page = page.push(place(
            main,
            if roll { chrome::ROLL } else { chrome::PLAYLIST },
        ));
        if self.pane == Pane::Rack {
            let (wide, high) = sized(chrome::RACK);
            page = page.push(place(
                Canvas::new(editors::Rack { shell: self })
                    .width(wide)
                    .height(high)
                    .into(),
                chrome::RACK,
            ));
        }
        for layer in 0..self.over.len() {
            page = page.push(frame(Part::Over(layer)));
        }
        page = page.push(frame(Part::Presses));
        page = page.push(place(self.strips(), chrome::STRIPS));
        // The hint line, in the menu row's sunk display.
        page = page.push(place(
            hint::line(self.hint(), self.mixer.status()),
            chrome::HINT,
        ));
        // The channel settings window floats over the playlist's window and the mixer.
        if self.channel.is_some() {
            let (wide, high) = sized(chrome::PLAYLIST);
            page = page.push(place(
                Canvas::new(channel::Settings { shell: self })
                    .width(wide)
                    .height(high)
                    .into(),
                chrome::PLAYLIST,
            ));
        }
        let window: Element<'_, Message> = container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(colour(Design::get().chassis))),
                ..container::Style::default()
            })
            .into();
        // Settings (F10, or the AUDIO menu) floats over the page, under the menu row, whose hint line keeps naming
        // what the pointer is on.
        self.settings.over(window, 24.0)
    }

    fn paint(&self, frame: &mut Frame, shapes: &[Shape]) {
        for shape in shapes {
            match shape {
                Shape::Fill {
                    rect,
                    radius,
                    colour: ink,
                } => {
                    let (corner, size) = (Point::new(rect.x, rect.y), Size::new(rect.w, rect.h));
                    if *radius == 0.0 {
                        frame.fill_rectangle(corner, size, colour(*ink));
                    } else {
                        frame.fill(
                            &Path::rounded_rectangle(corner, size, (*radius).into()),
                            colour(*ink),
                        );
                    }
                }
                Shape::Sprite { sheet, from, to } => {
                    if let Some(cell) = self.sprites.get(&(*sheet, from.x as u32, from.y as u32)) {
                        frame.draw_image(
                            Rectangle::new(Point::new(to.x, to.y), Size::new(to.w, to.h)),
                            canvas::Image::new(cell.clone()),
                        );
                    }
                }
                Shape::Text {
                    text,
                    face: cut,
                    size,
                    colour: ink,
                    at,
                    anchor,
                    up,
                } => {
                    let words = canvas::Text {
                        content: text.clone(),
                        position: Point::ORIGIN,
                        max_width: f32::INFINITY,
                        color: colour(*ink),
                        size: (*size).into(),
                        line_height: LineHeight::default(),
                        font: face(*cut),
                        align_x: match anchor {
                            Anchor::Start => iced::widget::text::Alignment::Left,
                            Anchor::Middle => iced::widget::text::Alignment::Center,
                            Anchor::End => iced::widget::text::Alignment::Right,
                        },
                        align_y: alignment::Vertical::Center,
                        shaping: Shaping::Basic,
                    };
                    frame.with_save(|frame| {
                        frame.translate(Vector::new(at.0, at.1));
                        if *up {
                            frame.rotate(Radians(-FRAC_PI_2));
                        }
                        frame.fill_text(words);
                    });
                }
                Shape::Line {
                    points,
                    width,
                    colour: ink,
                } => {
                    let line = Path::new(|line| {
                        for (index, &(x, y)) in points.iter().enumerate() {
                            if index == 0 {
                                line.move_to(Point::new(x, y));
                            } else {
                                line.line_to(Point::new(x, y));
                            }
                        }
                    });
                    frame.stroke(&line, round(*width, *ink));
                }
                Shape::Arc {
                    centre,
                    radius,
                    from,
                    to,
                    width,
                    colour: ink,
                } => {
                    let arc = Path::new(|arc| {
                        arc.arc(path::Arc {
                            center: Point::new(centre.0, centre.1),
                            radius: *radius,
                            start_angle: Radians((from - 90.0).to_radians()),
                            end_angle: Radians((to - 90.0).to_radians()),
                        });
                    });
                    frame.stroke(&arc, round(*width, *ink));
                }
                Shape::Disc {
                    centre,
                    radius,
                    colour: ink,
                } => frame.fill(
                    &Path::circle(Point::new(centre.0, centre.1), *radius),
                    colour(*ink),
                ),
                Shape::Triangle {
                    points,
                    colour: ink,
                } => {
                    let triangle = Path::new(|triangle| {
                        triangle.move_to(Point::new(points[0].0, points[0].1));
                        triangle.line_to(Point::new(points[1].0, points[1].1));
                        triangle.line_to(Point::new(points[2].0, points[2].1));
                        triangle.close();
                    });
                    frame.fill(&triangle, colour(*ink));
                }
            }
        }
    }
}

/// Sorts shapes into layers. Within one layer Iced draws shapes first, then pictures, then text, whatever their
/// order: a shape goes one layer above whatever lies under it that Iced would draw after it.
fn layered(shapes: Vec<Shape>) -> Vec<Vec<Shape>> {
    let rank = |shape: &Shape| match shape {
        Shape::Sprite { .. } => 1,
        Shape::Text { .. } => 2,
        _ => 0,
    };
    let reaches: Vec<[f32; 4]> = shapes.iter().map(reach).collect();
    let mut on: Vec<usize> = Vec::with_capacity(shapes.len());
    for (index, shape) in shapes.iter().enumerate() {
        let [left, top, right, bottom] = reaches[index];
        let layer = (0..index)
            .filter(|&under| {
                let [l, t, r, b] = reaches[under];
                l < right && left < r && t < bottom && top < b
            })
            .map(|under| on[under] + usize::from(rank(&shapes[under]) > rank(shape)))
            .max()
            .unwrap_or(0);
        on.push(layer);
    }
    let count = on.iter().max().map_or(0, |top| top + 1);
    let mut layers = vec![Vec::new(); count];
    for (shape, layer) in shapes.into_iter().zip(on) {
        layers[layer].push(shape);
    }
    layers
}

fn round(width: f32, ink: Colour) -> Stroke<'static> {
    Stroke::default()
        .with_color(colour(ink))
        .with_width(width)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round)
}

/// The box a shape covers, for sorting into layers. A picture counts without the clear margin its sheet leaves
/// around a key, a light or a fader cap, so that a margin reaching over the next strip does not lift that strip.
fn reach(shape: &Shape) -> [f32; 4] {
    let around = |points: &[(f32, f32)], by: f32| {
        let mut reach = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for &(x, y) in points {
            reach = [
                reach[0].min(x),
                reach[1].min(y),
                reach[2].max(x),
                reach[3].max(y),
            ];
        }
        [reach[0] - by, reach[1] - by, reach[2] + by, reach[3] + by]
    };
    match shape {
        Shape::Fill { rect, .. } => [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h],
        Shape::Sprite { sheet, to, .. } => {
            let margin = match sheet {
                Sheet::Lights => 3.0,
                Sheet::Keys => 4.0,
                Sheet::FaderCap => 5.0,
                Sheet::KnobBody | Sheet::Buttons | Sheet::Icons => 0.0,
                Sheet::Steps => 3.0,
            };
            [
                to.x + margin,
                to.y + margin,
                to.x + to.w - margin,
                to.y + to.h - margin,
            ]
        }
        Shape::Text {
            text,
            size,
            at,
            anchor,
            up,
            ..
        } => {
            // No letter of these fonts is wider than five eighths of its size.
            let (long, half) = (text.chars().count() as f32 * size * 0.62, size * 0.7);
            match (up, anchor) {
                (true, _) => [at.0 - half, at.1, at.0 + half, at.1 + long],
                (false, Anchor::Middle) => [
                    at.0 - long / 2.0,
                    at.1 - half,
                    at.0 + long / 2.0,
                    at.1 + half,
                ],
                (false, Anchor::End) => [at.0 - long, at.1 - half, at.0, at.1 + half],
                (false, Anchor::Start) => [at.0, at.1 - half, at.0 + long, at.1 + half],
            }
        }
        Shape::Line { points, width, .. } => around(points, *width),
        Shape::Arc {
            centre,
            radius,
            width,
            ..
        } => around(&[*centre], radius + width),
        Shape::Disc { centre, radius, .. } => around(&[*centre], *radius),
        Shape::Triangle { points, .. } => around(points, 0.0),
    }
}

/// One canvas of the stack: a layer of the still part, or with no layer the meters, which lie on top and take
/// the pointer. Its own state is whether a fader is held, so that it knows to follow the pointer, and what the
/// pointer was last over, for the hint line.
#[derive(Debug)]
struct Strips<'a> {
    shell: &'a Shell,
    layer: Option<usize>,
}

#[derive(Debug, Default)]
struct Pointer {
    held: bool,
    over: Option<Over>,
}

/// Tells the shell when what the pointer is over changes: the hint line names the new control, or forgets the old.
fn hover(last: &mut Option<Over>, now: Option<Over>) -> Option<canvas::Action<Message>> {
    if *last == now {
        return None;
    }
    let message = match (now, last.take()) {
        (Some(over), _) => Message::Hover(over),
        (None, Some(gone)) => Message::Unhover(gone),
        (None, None) => return None,
    };
    *last = now;
    Some(canvas::Action::publish(message))
}

impl canvas::Program<Message> for Strips<'_> {
    type State = Pointer;

    fn update(
        &self,
        pointer: &mut Pointer,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let shell = self.shell;
        if self.layer.is_some() {
            return None;
        }
        if shell.editor {
            match event {
                // Iced counts the pointer as gone while it is over a child window, so a press may come without a place.
                Event::Mouse(mouse::Event::ButtonPressed(button)) => match cursor.position() {
                    Some(at) => eprintln!("shell press {button:?} at {} {}", at.x, at.y),
                    None => eprintln!("shell press {button:?} at no place"),
                },
                Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                    eprintln!("shell key {key:?}")
                }
                _ => {}
            }
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = cursor.position_in(bounds)?;
                let message = match shell.layout.hit(&shell.mixer, at.x, at.y)? {
                    Hit::Fader(index) => {
                        pointer.held = true;
                        Message::Grabbed(index, shell.layout.fader_at(at.y))
                    }
                    Hit::Arm(index) => Message::Arm(index),
                    Hit::Light(index) => Message::Mute(index),
                    Hit::Select(index) => Message::Select(index),
                    Hit::Add => Message::AddTrack,
                    Hit::Unwired(_, control) => Message::Unwired(control),
                };
                Some(canvas::Action::publish(message).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if pointer.held => {
                // A held fader follows the pointer past the strips too, where the scrolling area hands the
                // position on as "levitating" rather than as over the canvas.
                let at = cursor.land().position()?;
                let position = shell.layout.fader_at(at.y - bounds.y);
                Some(canvas::Action::publish(Message::Moved(position)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if pointer.held => {
                pointer.held = false;
                Some(canvas::Action::publish(Message::Released))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let now = cursor
                    .position_in(bounds)
                    .and_then(|at| shell.layout.hit(&shell.mixer, at.x, at.y))
                    .map(Over::Strip);
                hover(&mut pointer.over, now)
            }
            Event::Mouse(mouse::Event::CursorLeft) => hover(&mut pointer.over, None),
            Event::Window(window::Event::RedrawRequested(now)) => {
                let linked = shell.mixer.linked();
                if linked && *now >= shell.polled.get() + POLL {
                    shell.polled.set(*now);
                    return Some(canvas::Action::publish(Message::Poll));
                }
                let poll = linked.then(|| shell.polled.get() + POLL);
                let frame = shell.animate.then(|| *now + FRAME);
                Some(canvas::Action::request_redraw_at(
                    frame.into_iter().chain(poll).min()?,
                ))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _pointer: &Pointer,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let shell = self.shell;
        if let Some(layer) = self.layer {
            let cache = &shell.caches[layer];
            if shell.uncached {
                cache.clear();
            }
            return vec![cache.draw(renderer, bounds.size(), |frame| {
                shell.paint(frame, &shell.layers[layer]);
            })];
        }
        let clock = shell.animate.then(|| shell.started.elapsed().as_secs_f32());
        let mut moving = Frame::new(renderer, bounds.size());
        shell.paint(&mut moving, &shell.layout.meters(&shell.mixer, clock));
        let frames = shell.frames.get() + 1;
        shell.frames.set(frames);
        if frames.is_multiple_of(60) {
            eprintln!(
                "frames {frames} after {:.2} s",
                shell.started.elapsed().as_secs_f32()
            );
        }
        vec![moving.into_geometry()]
    }
}

/// A part of the window's frame (`xyn_shell_core::chrome`).
#[derive(Debug, Clone, Copy)]
enum Part {
    /// A layer of the frame under the playlist.
    Under(usize),
    /// The counter's figures, drawn every frame while playing.
    Counter,
    /// A layer of the mixer window, over the playlist.
    Over(usize),
    /// Draws nothing: takes the presses on the frame, and every press on the mixer window that its strips do not
    /// take, so that none reaches the playlist under it.
    Presses,
}

struct Framed<'a> {
    shell: &'a Shell,
    part: Part,
}

impl canvas::Program<Message> for Framed<'_> {
    /// What the pointer was last over, for the hint line (`Part::Presses` only).
    type State = Option<Over>;

    fn update(
        &self,
        last: &mut Option<Over>,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let shell = self.shell;
        match (self.part, event) {
            (Part::Presses, Event::Mouse(mouse::Event::CursorMoved { .. })) => {
                let now = cursor
                    .position_in(bounds)
                    .and_then(|at| shell.chrome.over(at.x, at.y))
                    .map(Over::Bar);
                hover(last, now)
            }
            // The mixer window keeps every other press and the wheel from what lies under it.
            (
                Part::Presses,
                Event::Mouse(
                    mouse::Event::ButtonPressed(mouse::Button::Right | mouse::Button::Middle)
                    | mouse::Event::WheelScrolled { .. },
                ),
            ) => {
                let at = cursor.position_in(bounds)?;
                chrome::MIXER
                    .holds(at.x, at.y)
                    .then(canvas::Action::capture)
            }
            (Part::Presses, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))) => {
                let at = cursor.position_in(bounds)?;
                let message = match shell.chrome.press(at.x, at.y) {
                    Some(Press::Play) => Message::Play,
                    Some(Press::Stop) => Message::Stop,
                    Some(Press::Record) => Message::Record,
                    Some(Press::RestartEngine) => Message::RestartEngine,
                    Some(Press::Pane(pane)) => Message::Pane(pane),
                    Some(Press::Settings) => {
                        Message::Settings(settings::Message::Open(settings::Tab::Audio))
                    }
                    Some(Press::Tell(words)) => Message::Told(words),
                    None if chrome::MIXER.holds(at.x, at.y) => {
                        return Some(canvas::Action::capture());
                    }
                    None => return None,
                };
                Some(canvas::Action::publish(message).and_capture())
            }
            (Part::Counter, Event::Window(window::Event::RedrawRequested(now)))
                if shell.transport.playing =>
            {
                Some(canvas::Action::request_redraw_at(*now + FRAME))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Option<Over>,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let shell = self.shell;
        let (cache, shapes) = match self.part {
            Part::Under(layer) => (&shell.under_caches[layer], &shell.under[layer]),
            Part::Over(layer) => (&shell.over_caches[layer], &shell.over[layer]),
            Part::Presses => return Vec::new(),
            Part::Counter => {
                let mut frame = Frame::new(renderer, bounds.size());
                let words = Transport::clock(
                    shell.playhead(),
                    shell.arrangement.beats_per_bar,
                    shell.arrangement.beat_ticks,
                );
                shell.paint(&mut frame, &[chrome::counter(&words)]);
                return vec![frame.into_geometry()];
            }
        };
        if shell.uncached {
            cache.clear();
        }
        vec![cache.draw(renderer, bounds.size(), |frame| shell.paint(frame, shapes))]
    }
}

/// The playlist's canvas. Its own state is how far it is scrolled, and what the pointer was last over.
#[derive(Debug)]
struct Playlist<'a> {
    shell: &'a Shell,
}

impl Playlist<'_> {
    fn view(&self, scrolled: (f32, f32), bounds: Rectangle) -> View {
        View {
            left: scrolled.0,
            top: scrolled.1,
            width: bounds.width,
            height: bounds.height,
        }
        .clamped(&self.shell.arrangement)
    }

    /// What the pointer is on, as a press there would find it: the hint line and a press ask the same question.
    fn under(
        &self,
        scrolled: (f32, f32),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Spot> {
        let at = cursor.position_in(bounds)?;
        let view = self.view(scrolled, bounds);
        self.shell
            .arrangement
            .spot(&self.shell.mixer, view, at.x, at.y)
    }
}

impl canvas::Program<Message> for Playlist<'_> {
    type State = ((f32, f32), Option<Over>);

    fn update(
        &self,
        (scrolled, over): &mut ((f32, f32), Option<Over>),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let shell = self.shell;
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                hover(over, self.under(*scrolled, bounds, cursor).map(Over::Lane))
            }
            Event::Mouse(mouse::Event::CursorLeft) => hover(over, None),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let message = match self.under(*scrolled, bounds, cursor)? {
                    Spot::Seek(tick) => Message::Seek(tick),
                    Spot::Light(index) => Message::Mute(index),
                    Spot::Arm(index) => Message::Arm(index),
                    Spot::Select(index) | Spot::Clip(index) => Message::Select(index),
                    Spot::Place(index, tick) => Message::Place(index, tick),
                    Spot::Add => Message::AddTrack,
                };
                Some(canvas::Action::publish(message).and_capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                let (x, y) = match delta {
                    mouse::ScrollDelta::Lines { x, y } => (x * 48.0, y * 48.0),
                    mouse::ScrollDelta::Pixels { x, y } => (*x, *y),
                };
                // The wheel scrolls the rows; with Shift, or a wheel that turns sideways, the bars.
                let sideways = SHIFT.with(Cell::get);
                let (x, y) = if sideways { (y, 0.0) } else { (x, y) };
                let view = View {
                    left: scrolled.0 - x,
                    top: scrolled.1 - y,
                    ..self.view(*scrolled, bounds)
                }
                .clamped(&shell.arrangement);
                *scrolled = (view.left, view.top);
                // The pointer stays, the playlist moves under it: the hint line names what is there now.
                let now = self.under(*scrolled, bounds, cursor).map(Over::Lane);
                Some(
                    hover(over, now)
                        .unwrap_or_else(canvas::Action::request_redraw)
                        .and_capture(),
                )
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                SHIFT.with(|shift| shift.set(modifiers.shift()));
                None
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                // A change under a resting pointer (a pattern placed, a track added elsewhere) changes what a
                // press there does: the hint line follows it.
                let under = self.under(*scrolled, bounds, cursor).map(Over::Lane);
                if let Some(changed) = hover(over, under) {
                    return Some(changed);
                }
                shell
                    .transport
                    .playing
                    .then(|| canvas::Action::request_redraw_at(*now + FRAME))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        (scrolled, _): &((f32, f32), Option<Over>),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let shell = self.shell;
        let view = self.view(*scrolled, bounds);
        let mut frame = Frame::new(renderer, bounds.size());
        // Text is not cut at a canvas's edge on its own: a row half out of the view would write its words over the
        // mixer below.
        frame.with_clip(Rectangle::with_size(bounds.size()), |frame| {
            shell.paint(
                frame,
                &shell
                    .arrangement
                    .shapes(&shell.mixer, view, shell.playhead()),
            );
        });
        vec![frame.into_geometry()]
    }
}

thread_local! {
    /// Whether Shift is held, for the playlist's wheel.
    static SHIFT: Cell<bool> = const { Cell::new(false) };
}

fn theme() -> Theme {
    let design = Design::get();
    Theme::custom(
        "Xyn",
        iced::theme::Palette {
            background: colour(design.base),
            text: colour(design.text),
            primary: colour(design.accent),
            success: colour(design.play),
            warning: colour(design.meter_mid),
            danger: colour(design.record),
        },
    )
}

/// How long the shell waits for the control service at start: `xynd` may still be opening the engine.
const WAIT: Duration = Duration::from_secs(10);

const USAGE: &str = "usage: xyn-shell [--socket PATH | --demo]";

/// The control service's socket, where the `xyn` command line looks for it too.
fn default_socket() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(|dir| std::path::PathBuf::from(dir).join("xyn/control.sock"))
}

/// The service's project, asked for again every half second until it answers or `WAIT` has passed.
fn attach(socket: std::path::PathBuf) -> Mixer {
    let started = Instant::now();
    loop {
        match Mixer::attach(Desk::connect(&socket)) {
            Ok(mixer) => return mixer,
            Err(refusal) if started.elapsed() >= WAIT => {
                eprintln!(
                    "the shell cannot open the service's project: {}",
                    refusal.message
                );
                std::process::exit(1);
            }
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

fn main() -> iced::Result {
    let mut args = std::env::args().skip(1);
    let mixer = match (args.next().as_deref(), args.next(), args.next()) {
        (Some("--socket"), Some(path), None) => {
            // The service's own socket, named on the command line, is still the service Settings restarts.
            let path = std::path::PathBuf::from(path);
            if default_socket().is_some_and(|own| own == path) {
                ON_SERVICE.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            attach(path)
        }
        (Some("--demo"), None, None) => Mixer::demo(),
        (None, None, None) => match default_socket() {
            Some(socket) => {
                ON_SERVICE.store(true, std::sync::atomic::Ordering::Relaxed);
                attach(socket)
            }
            None => {
                eprintln!("set XDG_RUNTIME_DIR or pass --socket PATH\n{USAGE}");
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Ok(mut opened) = OPENED.lock() {
        *opened = Some(mixer);
    }
    let mut app = iced::application(Shell::new, Shell::update, Shell::view)
        .title("XynOS")
        .theme(|_: &Shell| theme())
        .subscription(Shell::subscription)
        .scale_factor(|shell: &Shell| shell.scale)
        .window(window::Settings {
            size: chrome_size(),
            min_size: Some(LEAST),
            maximized: true,
            resizable: true,
            ..window::Settings::default()
        });
    for file in fonts() {
        app = app.font(file);
    }
    app.run()
}

#[cfg(test)]
mod tests {
    use iced_test::Simulator;
    use serde_json::json;
    use xyn_control::unix::LocalListener;
    use xyn_shell_core::hint::Button;
    use xyn_shell_core::mixer::seed_with;
    use xyn_shell_core::paint::Column;

    use super::*;

    /// The stand-in control service, seeded with the demo, in a thread; its socket.
    fn service(name: &str) -> std::path::PathBuf {
        let directory =
            std::env::temp_dir().join(format!("xyn-shell-{}-{name}", std::process::id()));
        let listener = LocalListener::bind(&directory).unwrap();
        let socket = listener.path().to_owned();
        std::thread::spawn(move || {
            let mut desk = Desk::new();
            seed_with(&mut desk, false);
            desk.begin_here().unwrap();
            panic!("the service stopped: {}", desk.serve(&listener));
        });
        socket
    }

    #[test]
    fn an_undo_that_takes_back_a_track_made_elsewhere_gives_a_new_layout() {
        let socket = service("undo");
        let mut shell = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        let made = Desk::connect(&socket).send(
            "track.create",
            json!({"trackId": "0d1c5d3e-5a4b-4e61-9d0a-6f1f2b3c4d5e", "name": "Vox", "kind": "audio"}),
        );
        assert_eq!(made.status, xyn_protocol::Status::Applied);
        let _ = shell.update(Message::Poll);
        assert_eq!(shell.mixer.strips().len(), 16);
        assert_eq!(shell.layout.size(), Layout::of(&shell.mixer).size());
        // The service's last step is the other client's track: Undo from the shell takes it back.
        let _ = shell.update(Message::Undo);
        assert_eq!(shell.mixer.strips().len(), 15);
        assert_eq!(shell.layout.size(), Layout::of(&shell.mixer).size());
        assert!(!shell.layers.is_empty());
    }

    #[test]
    fn a_held_fader_stays_on_its_track_when_a_strip_before_it_goes() {
        let socket = service("drag");
        let mut shell = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        let name = |shell: &Shell, index: usize| shell.mixer.strips()[index].held.name.clone();
        assert_eq!(
            (name(&shell, 2), name(&shell, 3), name(&shell, 4)),
            ("Kick".into(), "Clap".into(), "Hat".into())
        );
        let (kick, hat) = (
            shell.mixer.strips()[2].id.clone(),
            shell.mixer.strips()[4].held.gain_db,
        );
        let _ = shell.update(Message::Grabbed(3, 0.5));
        // Kick plays into the Drums bus: its routes go first, as the session asks.
        let routes: Vec<String> = shell.mixer.project()["routes"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, route)| route["source"]["trackId"] == json!(kick))
            .map(|(id, _)| id.clone())
            .collect();
        for route in routes {
            let gone = Desk::connect(&socket).send("route.disconnect", json!({"routeId": route}));
            assert_eq!(
                gone.status,
                xyn_protocol::Status::Applied,
                "{:?}",
                gone.error
            );
        }
        let removed = Desk::connect(&socket).send("track.remove", json!({"trackId": kick}));
        assert_eq!(
            removed.status,
            xyn_protocol::Status::Applied,
            "{:?}",
            removed.error
        );
        let _ = shell.update(Message::Poll);
        assert_eq!(name(&shell, 3), "Hat", "Clap is one strip to the left now");
        let _ = shell.update(Message::Moved(0.25));
        let _ = shell.update(Message::Released);
        assert_eq!(name(&shell, 2), "Clap");
        assert_eq!(
            shell.mixer.strips()[2].held.gain_db,
            -12.0,
            "the drag moved Clap"
        );
        assert_eq!(
            shell.mixer.strips()[3].held.gain_db,
            hat,
            "and left Hat as it was"
        );
    }

    /// What a canvas published, less the hint line's messages, which every move of the pointer may send.
    fn acts(sent: Vec<Message>) -> Vec<Message> {
        sent.into_iter()
            .filter(|message| !matches!(message, Message::Hover(_) | Message::Unhover(_)))
            .collect()
    }

    fn settings() -> iced::Settings {
        iced::Settings {
            fonts: fonts().into_iter().map(Into::into).collect(),
            ..iced::Settings::default()
        }
    }

    fn press() -> Option<Event> {
        Some(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )))
    }

    fn release() -> Option<Event> {
        Some(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )))
    }

    /// Moves the pointer over the strips as a window would, with a press or a release at each stop if one is
    /// given, and then hands what the canvas published to the shell.
    fn act(shell: &mut Shell, stops: &[(f32, f32, Option<Event>)]) -> Vec<Message> {
        let (wide, high) = shell.layout.size();
        let mut ui = Simulator::with_size(settings(), Size::new(wide, high), shell.strips());
        for (x, y, event) in stops {
            let at = Point::new(*x, *y);
            ui.point_at(at);
            let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
            let _ = ui.simulate(std::iter::once(moved).chain(event.clone()));
        }
        let sent: Vec<Message> = ui.into_messages().collect();
        for message in &sent {
            let _ = shell.update(message.clone());
        }
        acts(sent)
    }

    #[test]
    fn the_rack_and_the_mixer_keep_presses_from_what_lies_under_them() {
        let mut shell = Shell::with(Mixer::demo_without_clips());
        let _ = shell.update(Message::Pane(Pane::Rack));
        let tracks = shell.mixer.strips().len();
        let mut sent = Vec::new();
        for (at, button) in [
            // The rack's title, over the playlist's rows.
            (Point::new(545.0, 765.0), mouse::Button::Left),
            (Point::new(545.0, 765.0), mouse::Button::Right),
            // The mixer's title bar, over the playlist's lanes.
            (Point::new(1500.0, 676.0), mouse::Button::Right),
        ] {
            let mut ui = Simulator::with_size(settings(), chrome_size(), shell.view());
            ui.point_at(at);
            let _ = ui.simulate([
                Event::Mouse(mouse::Event::CursorMoved { position: at }),
                Event::Mouse(mouse::Event::ButtonPressed(button)),
            ]);
            sent.extend(acts(ui.into_messages().collect()));
        }
        assert!(sent.is_empty(), "{sent:?}");
        assert_eq!(shell.mixer.strips().len(), tracks);
        // The piano roll ends above the mixer window, so none of it is under it.
        const { assert!(chrome::ROLL.y + chrome::ROLL.h <= chrome::MIXER.y) };
    }

    #[test]
    fn the_frame_plays_and_keeps_presses_on_the_mixer_from_the_playlist() {
        let mut shell = Shell::new();
        let size = chrome_size();
        let mut sent = Vec::new();
        for at in [
            Point::new(412.0, 43.0),
            // An empty part of the mixer's title bar, over the playlist's lanes.
            Point::new(1500.0, 676.0),
        ] {
            let mut ui = Simulator::with_size(settings(), size, shell.view());
            ui.point_at(at);
            let _ = ui.simulate([
                Event::Mouse(mouse::Event::CursorMoved { position: at }),
                press().unwrap(),
            ]);
            sent.extend(ui.into_messages());
        }
        assert_eq!(acts(sent), [Message::Play]);
        let _ = shell.update(Message::Play);
        assert!(shell.transport.playing);
    }

    /// Presses the playlist, in a view of the given size, and hands what it published to the shell.
    fn press_playlist(shell: &mut Shell, size: Size, x: f32, y: f32) -> Vec<Message> {
        let playlist = Canvas::new(Playlist { shell })
            .width(Length::Fill)
            .height(Length::Fill);
        let mut ui = Simulator::with_size(settings(), size, playlist);
        let at = Point::new(x, y);
        ui.point_at(at);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            press().unwrap(),
        ]);
        let sent: Vec<Message> = ui.into_messages().collect();
        for message in &sent {
            let _ = shell.update(message.clone());
        }
        acts(sent)
    }

    #[test]
    fn the_playlist_places_patterns_moves_the_playhead_and_mutes() {
        use xyn_shell_core::playlist::{ARM_AT, BAR_WIDTH, HEAD, KEYS_AT, LIGHT_AT, ROW, RULER};
        let socket = service("playlist");
        let mut shell = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        let size = Size::new(1200.0, 600.0);
        let row_of = |shell: &Shell, name: &str| {
            shell
                .arrangement
                .rows
                .iter()
                .position(|&index| shell.mixer.strips()[index].held.name == name)
                .unwrap()
        };
        // Kick's row, the third bar: the project has no patterns, so one is made and placed there.
        let kick = row_of(&shell, "Kick");
        let middle = RULER + kick as f32 * ROW + ROW / 2.0;
        let sent = press_playlist(&mut shell, size, HEAD + 2.5 * BAR_WIDTH, middle);
        let index = shell.arrangement.rows[kick];
        assert_eq!(sent, [Message::Place(index, 2 * 3840)]);
        assert_eq!(shell.mixer.status(), "The session applied the last change");
        let blocks: Vec<_> = shell
            .arrangement
            .blocks
            .iter()
            .map(|block| (block.row, block.start, block.length))
            .collect();
        assert_eq!(blocks, [(kick, 2 * 3840, 3840)]);
        assert!(
            shell.arrangement.blocks[0].marks.is_empty(),
            "a new pattern is empty: the shell writes no steps of its own"
        );
        // The same pattern again, a bar later; a press on the clip itself only selects the track.
        let _ = press_playlist(&mut shell, size, HEAD + 3.5 * BAR_WIDTH, middle);
        assert_eq!(shell.arrangement.blocks.len(), 2);
        let patterns = shell.mixer.project()["patterns"].as_object().unwrap().len();
        assert_eq!(patterns, 1, "the brush keeps the pattern");
        assert_eq!(
            press_playlist(&mut shell, size, HEAD + 2.5 * BAR_WIDTH, middle),
            [Message::Select(index)]
        );
        assert_eq!(shell.arrangement.blocks.len(), 2);
        // The ruler moves the playhead, to the nearest beat.
        let sent = press_playlist(&mut shell, size, HEAD + 4.0 * BAR_WIDTH + 1.0, 10.0);
        assert_eq!(sent, [Message::Seek(4 * 3840)]);
        assert_eq!(shell.transport.position, 4 * 3840);
        // The light in Kick's header mutes it, in the session.
        assert!(!shell.mixer.strips()[index].held.muted);
        let keys = RULER + kick as f32 * ROW + KEYS_AT;
        let _ = ARM_AT;
        let sent = press_playlist(&mut shell, size, LIGHT_AT, keys);
        assert_eq!(sent, [Message::Mute(index)]);
        assert!(shell.mixer.strips()[index].held.muted);
        assert!(
            shell.mixer.project()["tracks"][&shell.mixer.strips()[index].id]["muted"]
                .as_bool()
                .unwrap()
        );
        // And the row under the tracks adds one.
        let count = shell.mixer.strips().len();
        let add = RULER + shell.arrangement.rows.len() as f32 * ROW + 10.0;
        assert_eq!(
            press_playlist(&mut shell, size, 30.0, add),
            [Message::AddTrack]
        );
        assert_eq!(shell.mixer.strips().len(), count + 1);
        assert_eq!(
            shell.mixer.strips()[shell.mixer.selected()].held.name,
            "Track 12",
            "the demo has eleven tracks that record"
        );
    }

    #[test]
    fn play_and_stop_reach_the_session() {
        let socket = service("transport");
        let mut shell = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        assert!(!shell.transport.playing);
        let _ = shell.update(Message::Play);
        assert!(shell.transport.playing);
        let _ = shell.update(Message::Stop);
        assert!(!shell.transport.playing);
        // Space plays if stopped and stops if playing.
        let _ = shell.update(Message::Toggle);
        assert!(shell.transport.playing);
        let _ = shell.update(Message::Toggle);
        assert!(!shell.transport.playing);
    }

    #[test]
    fn the_last_strip_of_a_project_wider_than_the_window_is_reached_by_scrolling() {
        let socket = service("wide");
        let mut cli = Desk::connect(&socket);
        for n in 0..40 {
            let made = cli.send(
                "track.create",
                json!({"trackId": format!("0d1c5d3e-5a4b-4e61-9d0a-{n:012}"), "name": format!("T{n}"), "kind": "audio"}),
            );
            assert_eq!(
                made.status,
                xyn_protocol::Status::Applied,
                "{:?}",
                made.error
            );
        }
        let mut shell = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        let (wide, high) = shell.layout.size();
        let seen = chrome::STRIPS.w;
        assert!(wide > seen, "{wide} is wider than the mixer window");
        let last = shell.mixer.strips().len() - 1;
        let left = shell
            .layout
            .columns()
            .iter()
            .find_map(|(left, column)| (*column == Column::Strip(last)).then_some(*left))
            .expect("the last strip has a column");
        assert!(left > seen, "the last strip starts out of sight");
        assert!(!shell.mixer.strips()[last].held.armed);
        let _ = shell.update(Message::Select(last));
        let number = shell.mixer.strips()[last].look.number.clone();
        let panel_says = shell.over.iter().flatten().any(
            |shape| matches!(shape, Shape::Text { text, .. } if *text == format!("TRACK {number}")),
        );
        assert!(panel_says, "the selected track's panel names it");
        // Scroll all the way to the right, then press the last strip's arm key where it shows now.
        let mut ui = Simulator::with_size(settings(), chrome_size(), shell.view());
        let (x, y) = (chrome::STRIPS.x, chrome::STRIPS.y);
        let over = Point::new(x + seen / 2.0, y + high / 2.0);
        ui.point_at(over);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: over }),
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels {
                    x: -(wide * 2.0),
                    y: 0.0,
                },
            }),
        ]);
        let key = Point::new(x + left - (wide - seen) + 9.0, y + 331.0);
        ui.point_at(key);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: key }),
            press().unwrap(),
        ]);
        let sent = acts(ui.into_messages().collect());
        assert_eq!(sent, [Message::Arm(last)]);
        for message in sent {
            let _ = shell.update(message);
        }
        assert!(shell.mixer.strips()[last].held.armed);
    }

    #[test]
    fn a_press_on_a_strip_does_what_the_service_can_do_and_nothing_else() {
        let mut shell = Shell::new();
        // The arm key of Kick, the third strip (its column is at 112).
        assert!(!shell.mixer.strips()[2].held.armed);
        assert_eq!(
            act(&mut shell, &[(121.0, 331.0, press())]),
            [Message::Arm(2)]
        );
        assert!(shell.mixer.strips()[2].held.armed);
        assert!(shell.mixer.reported().expect("the session reports")[2].armed);
        // Its name selects it.
        assert_eq!(
            act(&mut shell, &[(130.0, 40.0, press())]),
            [Message::Select(2)]
        );
        assert_eq!(shell.mixer.selected(), 2);
        // Its light mutes it, in the session.
        assert_eq!(
            act(&mut shell, &[(130.0, 82.0, press())]),
            [Message::Mute(2)]
        );
        assert!(shell.mixer.strips()[2].held.muted);
        assert!(shell.mixer.reported().expect("the session reports")[2].muted);
        // Its knobs, its phase key and its effects key have no engine call yet: the bar says so, and nothing
        // changes.
        for (x, y, control) in [
            (130.0, 100.0, Control::Pan),
            (130.0, 126.0, Control::Separation),
            (121.0, 145.0, Control::Phase),
            (139.0, 145.0, Control::Swap),
            (139.0, 331.0, Control::Effects),
        ] {
            assert_eq!(
                act(&mut shell, &[(x, y, press())]),
                [Message::Unwired(control)],
                "at {x}, {y}"
            );
            assert_eq!(shell.mixer.status(), control.words());
        }
        // The column after the tracks adds one.
        let add = shell
            .layout
            .columns()
            .iter()
            .find_map(|&(left, column)| (column == Column::Add).then_some(left))
            .unwrap();
        let count = shell.mixer.strips().len();
        assert_eq!(
            act(&mut shell, &[(add + 18.0, 120.0, press())]),
            [Message::AddTrack]
        );
        assert_eq!(shell.mixer.strips().len(), count + 1);
        // Moving the pointer with nothing held publishes nothing either.
        assert_eq!(
            act(&mut shell, &[(124.0, 200.0, None), (124.0, 260.0, None)]),
            []
        );
    }

    #[test]
    fn a_drag_of_a_fader_follows_the_pointer_and_is_one_step_for_undo() {
        let mut shell = Shell::new();
        // Kick's fader: taken at the top of its travel, pulled to the middle and past the foot, then let go.
        let sent = act(
            &mut shell,
            &[
                (124.0, 171.0, press()),
                (124.0, 231.0, None),
                (300.0, 400.0, None),
                (124.0, 231.0, release()),
            ],
        );
        assert_eq!(
            sent,
            [
                Message::Grabbed(2, 1.0),
                Message::Moved(0.5),
                Message::Moved(0.0),
                Message::Moved(0.5),
                Message::Released
            ]
        );
        assert_eq!(shell.mixer.strips()[2].held.gain_db, -6.0);
        assert_eq!(
            shell.mixer.reported().expect("the session reports")[2].gain_db,
            -6.0
        );
        assert_eq!(shell.held, None);
        // One undo puts it back where the demo had it.
        let _ = shell.update(Message::Undo);
        let back = shell.mixer.strips()[2].held.gain_db;
        assert!((back - -0.72).abs() < 1e-4, "{back}");
    }

    /// The whole window, for a look beside the mockups: `target/shots/window-NAME.png`.
    fn shoot(shell: &Shell, name: &str) {
        let mut ui = Simulator::with_size(settings(), chrome_size(), shell.view());
        let shot = ui.snapshot(&theme()).expect("the window is drawn");
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
        let file = folder.join(format!("window-{name}"));
        for old in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if old
                .file_name()
                .to_string_lossy()
                .starts_with(&format!("window-{name}"))
            {
                std::fs::remove_file(old.path()).expect("the old picture can be removed");
            }
        }
        assert!(shot.matches_image(file).expect("the picture is written"));
    }

    #[test]
    fn the_window_is_drawn_for_the_demo_and_for_a_new_project() {
        let mut demo = Shell::new();
        let _ = demo.update(Message::Select(8));
        shoot(&demo, "demo");
        let socket = service("window");
        let mut fresh = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        let _ = fresh.update(Message::Poll);
        let _ = fresh.update(Message::Place(2, 3840));
        let _ = fresh.update(Message::Place(2, 2 * 3840));
        shoot(&fresh, "service");
    }

    #[test]
    fn the_hint_line_names_what_the_pointer_is_on_and_follows_its_value() {
        let mut shell = Shell::new();
        let kick = shell.mixer.strips()[2].held.name.clone();
        // Onto Kick's fader: the hint line names it, with its level now.
        let sent = act(&mut shell, &[(124.0, 200.0, None)]);
        assert_eq!(sent, []);
        assert_eq!(shell.hovered, Some(Over::Strip(Hit::Fader(2))));
        let line = shell.hint().expect("a hint");
        assert_eq!(line.name, format!("{kick} volume"));
        let before = format!(
            "{} dB",
            xyn_shell_core::mixer::db_text(shell.mixer.strips()[2].held.gain_db)
        );
        assert!(line.rest.starts_with(&before), "{}", line.rest);
        // Dragged to the middle: the value follows, as the session applied it.
        let _ = act(
            &mut shell,
            &[(124.0, 171.0, press()), (124.0, 231.0, release())],
        );
        let line = shell.hint().expect("a hint");
        assert!(line.rest.starts_with("-6.0 dB"), "{}", line.rest);
        // Onto its light, then off the strips: the hint line names the light, then nothing.
        let _ = act(&mut shell, &[(130.0, 82.0, None)]);
        assert_eq!(shell.hovered, Some(Over::Strip(Hit::Light(2))));
        assert_eq!(
            shell.hint().unwrap().rest,
            "Heard · click to mute or unmute"
        );
        let (wide, high) = shell.layout.size();
        let mut ui = Simulator::with_size(settings(), Size::new(wide, high), shell.strips());
        let at = Point::new(130.0, 82.0);
        ui.point_at(at);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::CursorLeft),
        ]);
        for message in ui.into_messages().collect::<Vec<_>>() {
            let _ = shell.update(message);
        }
        assert_eq!(shell.hovered, None);
        assert_eq!(shell.hint(), None);
    }

    #[test]
    fn the_hint_line_shows_the_keymaps_shortcut_and_the_keys_do_what_it_says() {
        let mut shell = Shell::new();
        let size = chrome_size();
        // The pointer on Play, in the transport row under the hint line.
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        let at = Point::new(412.0, 43.0);
        ui.point_at(at);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
        let sent: Vec<Message> = ui.into_messages().collect();
        assert_eq!(sent, [Message::Hover(Over::Bar(Button::Play))]);
        let _ = shell.update(sent[0].clone());
        let line = shell.hint().expect("a hint");
        assert_eq!(
            (line.name.as_str(), line.rest.as_str()),
            ("Play", "Stopped")
        );
        assert_eq!(line.shortcut.as_deref(), Some("Space"));
        // The window as it looks with the hint showing, for the record.
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        let shot = ui.snapshot(&theme()).expect("the window is drawn");
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
        let _ = shot.matches_image(folder.join("iced-hint-play"));
        drop(ui);
        // Space, which the hint names, plays; Ctrl+Z is Undo's.
        let space = Chord::parse("Space").unwrap();
        assert_eq!(
            Shell::act(shell.keys.target(space).unwrap()),
            Some(Message::Toggle)
        );
        let _ = shell.update(Message::Key(space));
        let undo = Chord::parse("Ctrl+Z").unwrap();
        assert_eq!(
            Shell::act(shell.keys.target(undo).unwrap()),
            Some(Message::Undo)
        );
        // Rebound, the key that works and the key the hint line names move together.
        shell.keys = Keys::from_bindings([("Enter", action::TRANSPORT_TOGGLE)]).unwrap();
        assert_eq!(shell.keys.target(space), None);
        // Space played, so the toggle's chord is now on Stop.
        assert!(shell.transport.playing, "Space played");
        shell.hovered = Some(Over::Bar(Button::Stop));
        assert_eq!(shell.hint().unwrap().shortcut.as_deref(), Some("Enter"));
        // A key with nothing bound does nothing.
        let _ = shell.update(Message::Key(Chord::parse("Q").unwrap()));
    }

    #[test]
    fn the_playlist_names_the_bar_a_press_would_land_on() {
        use xyn_shell_core::playlist::{BAR_WIDTH, HEAD, RULER};
        let mut shell = Shell::new();
        let size = Size::new(1200.0, 600.0);
        let mut ui = Simulator::with_size(settings(), size, shell.playlist());
        let at = Point::new(HEAD + 2.5 * BAR_WIDTH, RULER / 2.0);
        ui.point_at(at);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
        for message in ui.into_messages().collect::<Vec<_>>() {
            let _ = shell.update(message);
        }
        let line = shell.hint().expect("a hint");
        assert_eq!(line.name, "Song position");
        assert!(line.rest.starts_with("3."), "{}", line.rest);
        // Scrolled a bar sideways under the resting pointer: the hint names the bar a press there lands on now.
        let mut ui = Simulator::with_size(settings(), size, shell.playlist());
        ui.point_at(at);
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels {
                    x: -BAR_WIDTH,
                    y: 0.0,
                },
            }),
        ]);
        let sent: Vec<Message> = ui.into_messages().collect();
        for message in &sent {
            let _ = shell.update(message.clone());
        }
        let line = shell.hint().expect("a hint");
        assert!(line.rest.starts_with("4."), "{} after {sent:?}", line.rest);
    }

    #[test]
    fn the_strips_are_drawn_and_the_picture_is_kept() {
        let shell = Shell::new();
        let (wide, high) = shell.layout.size();
        let mut ui = Simulator::with_size(settings(), Size::new(wide, high), shell.strips());
        let shot = ui.snapshot(&theme()).expect("the strips are drawn");
        // The picture goes beside the build, for the measure against the mockup (tools/measure.py).
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
        for old in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if old.file_name().to_string_lossy().starts_with("iced-strips") {
                std::fs::remove_file(old.path()).expect("the old picture can be removed");
            }
        }
        assert!(
            shot.matches_image(folder.join("iced-strips"))
                .expect("the picture is written")
        );
        assert!(shell.frames.get() >= 1);
        // Two layers: the strips, and the marks that lie on their pictures.
        assert_eq!(shell.layers.len(), 2);
    }

    impl Shell {
        /// The playlist's canvas alone, filling the view it is given.
        fn playlist(&self) -> Element<'_, Message> {
            Canvas::new(Playlist { shell: self })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }

        /// What the shown pane draws, alone and filling the view it is given: the playlist, the rack or the roll.
        fn pane(&self) -> Element<'_, Message> {
            match self.pane {
                Pane::Playlist => self.playlist(),
                Pane::Rack => Canvas::new(editors::Rack { shell: self })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
                Pane::Roll => Canvas::new(editors::Roll { shell: self })
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
            }
        }
    }

    /// Presses in the pane, in a view of the given size, at each stop, and hands what it published
    /// to the shell.
    fn act_in_pane(
        shell: &mut Shell,
        size: Size,
        stops: &[(f32, f32, Option<Event>)],
    ) -> Vec<Message> {
        let mut ui = Simulator::with_size(settings(), size, shell.pane());
        for (x, y, event) in stops {
            let at = Point::new(*x, *y);
            ui.point_at(at);
            let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
            let _ = ui.simulate(std::iter::once(moved).chain(event.clone()));
        }
        let sent: Vec<Message> = ui.into_messages().collect();
        for message in &sent {
            let _ = shell.update(message.clone());
        }
        acts(sent)
    }

    /// The whole window as it looks now, beside the build (`target/shots`), for the record.
    fn keep_shot(shell: &Shell, name: &str) {
        let size = chrome_size();
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        let shot = ui.snapshot(&theme()).expect("the window is drawn");
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
        for old in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if old.file_name().to_string_lossy().starts_with(name) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        let _ = shot.matches_image(folder.join(name));
    }

    #[test]
    fn f10_opens_settings_its_controls_act_and_each_tab_is_drawn() {
        use settings::{Message as Set, Tab};
        let mut shell = Shell::new();
        let (fixture, dir) = settings::tests::fixture("window");
        shell.settings = fixture;
        let f10 = Chord::parse("F10").unwrap();
        let _ = shell.update(Message::Key(f10));
        assert!(shell.settings.open, "F10 opens Settings");
        let size = chrome_size();
        // A press on the window's own keys reaches it: MIDI's tab, then the controller's light.
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        ui.click("MIDI").expect("the MIDI tab is drawn");
        let sent: Vec<Message> = ui.into_messages().collect();
        assert!(
            sent.contains(&Message::Settings(Set::Tab(Tab::Midi))),
            "{sent:?}"
        );
        for message in sent {
            let _ = shell.update(message);
        }
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        ui.click("Scarlett 2i2 USB MIDI 1")
            .expect("the controller is listed");
        let node = dir.join("dev/midiC1D0").display().to_string();
        assert!(
            ui.into_messages()
                .any(|message| message == Message::Settings(Set::Midi(node.clone()))),
            "a press on the light lights the input"
        );
        // Each tab, for the record.
        for (tab, name) in [
            (Tab::Audio, "settings-audio"),
            (Tab::Midi, "settings-midi"),
            (Tab::General, "settings-general"),
            (Tab::File, "settings-file"),
        ] {
            let _ = shell.update(Message::Settings(Set::Tab(tab)));
            keep_shot(&shell, name);
        }
        let plugins = dir.join("clap/Xyn/XynSampler.clap");
        settings::tests::put(&plugins, "");
        let _ = shell.update(Message::Settings(Set::Tab(Tab::Plugins)));
        let _ = shell.update(Message::Settings(Set::Found(
            xyn_shell_core::system::find_plugins(&[xyn_shell_core::system::PluginFolder {
                format: xyn_shell_core::system::Format::Clap,
                path: dir.join("clap"),
                on: true,
                added: true,
            }]),
        )));
        keep_shot(&shell, "settings-plugins");
        let _ = shell.update(Message::Key(f10));
        assert!(!shell.settings.open, "F10 closes it again");
    }

    fn row_of(shell: &Shell, name: &str) -> usize {
        shell
            .rack
            .lines
            .iter()
            .position(|line| {
                line.strip
                    .is_some_and(|index| shell.mixer.strips()[index].held.name == name)
            })
            .expect("the track has a rack row")
    }

    #[test]
    fn f6_shows_the_channel_rack_and_a_press_on_a_step_lights_it_in_the_session() {
        use xyn_shell_core::rack::{HEADER, LIT, ROW, STEP_PITCH, STEPS_X};
        let mut shell = Shell::with(Mixer::demo_without_clips());
        let _ = shell.update(Message::Key(Chord::parse("F6").unwrap()));
        assert_eq!(shell.pane, Pane::Rack);
        let size = Size::new(1240.0, 400.0);
        let kick = row_of(&shell, "Kick");
        let middle = HEADER + 6.0 + kick as f32 * ROW + ROW / 2.0;
        let sent = act_in_pane(
            &mut shell,
            size,
            &[(STEPS_X + 4.0 * STEP_PITCH + 5.0, middle, press())],
        );
        assert_eq!(sent, [Message::Step(kick, 4)]);
        let pattern = shell.rack.lines[kick]
            .pattern
            .as_ref()
            .expect("the press made Kick's pattern");
        assert_eq!(pattern.steps[4], LIT);
        // The session holds it: the pattern is in the project, on a clip of Kick's.
        let project = shell.mixer.project();
        let clip = project["clips"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap();
        assert_eq!(clip["patternId"], pattern.id.as_str());
        assert_eq!(
            clip["trackId"],
            shell.mixer.strips()[shell.rack.lines[kick].strip.unwrap()]
                .id
                .as_str()
        );
        // The hint line names the step under the pointer.
        let sent = act_in_pane(&mut shell, size, &[(STEPS_X + 5.0, middle, None)]);
        assert!(sent.is_empty());
        assert_eq!(shell.hint().unwrap().name, "Kick step 1 of 16");
        // A second press on the chosen row's channel button opens the piano roll on it.
        let _ = shell.update(Message::Choose(kick));
        assert_eq!(shell.pane, Pane::Roll);
        assert!(shell.sheet.title.starts_with("Kick"));
    }

    #[test]
    fn the_piano_roll_draws_moves_and_deletes_notes_through_the_session() {
        use xyn_shell_core::roll::{BEAT, KEY_H, KEYS, RULER, TOOLBAR};
        let mut shell = Shell::with(Mixer::demo_without_clips());
        let row = row_of(&shell, "808");
        let _ = shell.update(Message::Choose(row));
        let _ = shell.update(Message::Key(Chord::parse("F7").unwrap()));
        assert_eq!(shell.pane, Pane::Roll);
        assert!(
            shell.sheet.pattern.is_none(),
            "808 has no pattern yet, and none is made up"
        );
        let size = Size::new(1240.0, 500.0);
        // Scrolled so that C4 sits in the middle of the grid (no notes yet).
        let view = xyn_shell_core::playlist::View {
            left: 0.0,
            top: 0.0,
            width: size.width,
            height: size.height,
        };
        let top = shell
            .sheet
            .clamped(View {
                top: shell.sheet.first_top(view),
                ..view
            })
            .top;
        let y_of = |pitch: u8| TOOLBAR + RULER + f32::from(127 - pitch) * KEY_H - top + KEY_H / 2.0;
        let sent = act_in_pane(
            &mut shell,
            size,
            &[
                (KEYS + BEAT + 3.0, y_of(60), press()),
                (KEYS + BEAT + 3.0, y_of(60), release()),
            ],
        );
        assert_eq!(
            sent,
            [Message::Roll(Edit::Add {
                tick: 960,
                pitch: 60
            })]
        );
        let notes = &shell
            .sheet
            .pattern
            .as_ref()
            .expect("the first note made the pattern")
            .notes;
        assert_eq!((notes.len(), notes[0].start, notes[0].pitch), (1, 960, 60));
        // Dragged a beat right and two keys up, it lands there.
        let _ = act_in_pane(
            &mut shell,
            size,
            &[
                (KEYS + BEAT + 3.0, y_of(60), press()),
                (KEYS + 2.0 * BEAT + 3.0, y_of(62), None),
                (KEYS + 2.0 * BEAT + 3.0, y_of(62), release()),
            ],
        );
        let note = &shell.sheet.pattern.as_ref().unwrap().notes[0];
        assert_eq!((note.start, note.pitch), (1920, 62));
        // Up moves the selected note, Delete removes it, as the keymap says.
        let _ = shell.update(Message::Key(Chord::parse("Up").unwrap()));
        assert_eq!(shell.sheet.pattern.as_ref().unwrap().notes[0].pitch, 63);
        let _ = shell.update(Message::Key(Chord::parse("Delete").unwrap()));
        assert!(shell.sheet.pattern.as_ref().unwrap().notes.is_empty());
    }

    #[test]
    fn the_rack_and_the_roll_are_drawn_from_what_the_session_holds() {
        // A beat made through the session as a person would make it, then both windows drawn for the record.
        let mut shell = Shell::with(Mixer::demo_without_clips());
        for (name, steps) in [
            ("Kick", &[0, 6, 10][..]),
            ("Clap", &[4, 12]),
            ("Hat", &[0, 2, 4, 6, 8, 10, 12, 14]),
        ] {
            let row = row_of(&shell, name);
            for &step in steps {
                let _ = shell.update(Message::Step(row, step));
            }
        }
        let row = row_of(&shell, "808");
        let _ = shell.update(Message::Choose(row));
        for (tick, pitch) in [(0, 41), (1440, 41), (1920, 44), (2880, 39)] {
            let _ = shell.update(Message::Roll(Edit::Add { tick, pitch }));
        }
        assert_eq!(
            shell.mixer.project()["patterns"].as_object().unwrap().len(),
            4
        );
        let _ = shell.update(Message::Pane(Pane::Rack));
        keep_shot(&shell, "iced-rack");
        let _ = shell.update(Message::Pane(Pane::Roll));
        keep_shot(&shell, "iced-roll");
    }

    #[test]
    fn a_step_pressed_on_a_rack_that_is_behind_the_session_does_not_undo_the_newer_edit() {
        use xyn_shell_core::rack::LIT;
        let socket = service("stale-steps");
        let mut shell = Shell::with(Mixer::attach(Desk::connect(&socket)).unwrap());
        let kick = row_of(&shell, "Kick");
        let _ = shell.update(Message::Step(kick, 0));
        let id = shell.rack.lines[kick].pattern.as_ref().unwrap().id.clone();
        // Someone else lights step 8 before the shell has polled.
        let mut steps = vec![0u8; 16];
        steps[0] = LIT;
        steps[8] = LIT;
        let other = Desk::connect(&socket)
            .send("pattern.setSteps", json!({"patternId": id, "steps": steps}));
        assert_eq!(other.status, xyn_protocol::Status::Applied);
        // The press is refused, the rack is read afresh, and step 8 is still lit.
        let _ = shell.update(Message::Step(kick, 4));
        let held = &shell.rack.lines[kick].pattern.as_ref().unwrap().steps;
        assert_eq!((held[0], held[4], held[8]), (LIT, 0, LIT));
        assert!(
            shell.mixer.status().contains("changed elsewhere"),
            "{}",
            shell.mixer.status()
        );
        // Pressed again, it applies.
        let _ = shell.update(Message::Step(kick, 4));
        assert_eq!(
            shell.rack.lines[kick].pattern.as_ref().unwrap().steps[4],
            LIT
        );
    }

    #[test]
    fn a_press_on_a_note_that_does_not_move_only_selects_it() {
        use xyn_shell_core::roll::{BEAT, KEY_H, KEYS, RULER, TOOLBAR};
        let mut shell = Shell::with(Mixer::demo_without_clips());
        let row = row_of(&shell, "808");
        let _ = shell.update(Message::Choose(row));
        let _ = shell.update(Message::Pane(Pane::Roll));
        // Off the snap: with no snap, a note at tick 100.
        for _ in 0..5 {
            let _ = shell.update(Message::Roll(Edit::Snap));
        }
        let _ = shell.update(Message::Roll(Edit::Add {
            tick: 100,
            pitch: 60,
        }));
        let size = Size::new(1240.0, 500.0);
        let view = View {
            left: 0.0,
            top: 0.0,
            width: size.width,
            height: size.height,
        };
        let top = shell
            .sheet
            .clamped(View {
                top: shell.sheet.first_top(view),
                ..view
            })
            .top;
        let y = TOOLBAR + RULER + 67.0 * KEY_H - top + KEY_H / 2.0;
        let x = KEYS + 100.0 / 960.0 * BEAT + 2.0;
        let sent = act_in_pane(&mut shell, size, &[(x, y, press()), (x, y, release())]);
        assert!(
            matches!(sent.as_slice(), [Message::Roll(Edit::Select(0))]),
            "{sent:?}"
        );
        assert_eq!(shell.sheet.pattern.as_ref().unwrap().notes[0].start, 100);
    }

    /// A second of a tone with a slow swell, standing in for a sample from the project.
    fn tone() -> xyn_shell_core::channel::Sample {
        let pcm: Vec<f32> = (0..48_000)
            .map(|i| {
                let t = i as f32 / 48_000.0;
                (t * 220.0 * std::f32::consts::TAU).sin() * 0.6 * (1.0 - t).powi(2)
            })
            .collect();
        xyn_shell_core::channel::Sample {
            name: "tone.wav".to_owned(),
            path: std::path::PathBuf::from("/nowhere/tone.wav"),
            sha256: "0".repeat(64),
            pcm: pcm.into(),
            channels: xyn_sampler::Channels::Mono,
            rate: 48_000,
        }
    }

    #[test]
    fn channel_settings_open_from_the_rack_and_act_on_the_sampler() {
        use xyn_shell_core::channel::{Control, Hit, Tab, Target};
        let mut shell = Shell::new();
        // An audio track has no sampler; an instrument track opens its window.
        let row = row_of(&shell, "808");
        let _ = shell.update(Message::OpenChannel(row));
        let open = shell
            .channel
            .as_mut()
            .expect("808's channel settings are open");
        assert_eq!(open.name, "808");
        // The demo's project has no audio files, and none is made up.
        assert!(open.sample.is_none() && open.problem.is_some());
        open.sample = Some(tone());
        open.problem = None;
        open.refresh();

        let size = chrome_size();
        let origin = (
            chrome::PLAYLIST.x + shell.channel_at.0,
            chrome::PLAYLIST.y + shell.channel_at.1,
        );
        // Dragging the volume envelope's attack knob up turns it; the hint line names it.
        let _ = shell.update(Message::Channel(channel::Act::Tab(Tab::Envelope)));
        let knob = shell
            .channel
            .as_ref()
            .unwrap()
            .control_rect(Control::Attack)
            .unwrap();
        let at = Point::new(origin.0 + knob.x + knob.w / 2.0, origin.1 + knob.y + 14.0);
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        ui.point_at(at);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: at })]);
        let _ = ui.simulate(press());
        let up = Point::new(at.x, at.y - 80.0);
        ui.point_at(up);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: up })]);
        let _ = ui.simulate(release());
        let sent: Vec<Message> = ui.into_messages().collect();
        assert!(sent.contains(&Message::Hover(Over::Channel(Hit::Control(
            Control::Attack
        )))));
        for message in &sent {
            let _ = shell.update(message.clone());
        }
        let attack = shell.channel.as_ref().unwrap().settings.envelopes[0].attack;
        assert!(
            attack > 1000.0,
            "half the travel of a square-law 10 s knob: {attack}"
        );
        shell.hovered = Some(Over::Channel(Hit::Control(Control::Attack)));
        let line = shell.hint().unwrap();
        assert_eq!(line.name, "Volume envelope attack");
        let _ = shell.update(Message::Channel(channel::Act::Reset(Control::Attack)));
        assert_eq!(
            shell.channel.as_ref().unwrap().settings.envelopes[0].attack,
            0.0
        );
        // Each change is saved as the track's sound; the demo's project does not hold this made-up sample, so
        // the project refuses it, the bar says why, and the window keeps it unsaved for the next change.
        assert!(
            shell.mixer.status().contains("not registered"),
            "{}",
            shell.mixer.status()
        );
        assert!(shell.channel.as_ref().unwrap().saved.is_none());

        // A press outside the window reaches the pane under it.
        let mut ui = Simulator::with_size(settings(), size, shell.view());
        let away = Point::new(
            origin.0 + xyn_shell_core::channel::WIDTH + 30.0,
            origin.1 + 40.0,
        );
        ui.point_at(away);
        let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: away })]);
        let sent: Vec<Message> = ui.into_messages().collect();
        assert!(
            !sent
                .iter()
                .any(|m| matches!(m, Message::Hover(Over::Channel(_))))
        );

        // The pages as they look, for the record.
        for (tab, name) in [
            (Tab::Envelope, "iced-channel-envelope"),
            (Tab::Sample, "iced-channel-sample"),
        ] {
            let _ = shell.update(Message::Channel(channel::Act::Tab(tab)));
            if tab == Tab::Envelope {
                let _ = shell.update(Message::Channel(channel::Act::Target(Target::ModX)));
                let _ = shell.update(Message::Channel(channel::Act::Press(Control::EnvOn, false)));
                let _ = shell.update(Message::Channel(channel::Act::Drag(
                    Control::EnvAmount,
                    -0.6,
                )));
                let _ = shell.update(Message::Channel(channel::Act::Press(Control::LfoOn, false)));
                let _ = shell.update(Message::Channel(channel::Act::Press(
                    Control::FilterKind,
                    false,
                )));
            } else {
                let _ = shell.update(Message::Channel(channel::Act::Marker(
                    xyn_shell_core::channel::Marker::LoopEnd,
                    0.6,
                )));
                let _ = shell.update(Message::Channel(channel::Act::TuneLoop));
                let _ = shell.update(Message::Channel(channel::Act::Drag(Control::FadeIn, 40.0)));
            }
            let mut ui = Simulator::with_size(settings(), size, shell.view());
            let shot = ui.snapshot(&theme()).expect("the window is drawn");
            let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
            let _ = shot.matches_image(folder.join(name));
        }
        let open = shell.channel.as_ref().unwrap();
        assert!(
            open.settings.loop_on,
            "dragging a loop marker switches the loop on"
        );
        assert_eq!(open.preview.error, None);
        let state = open.state().unwrap();
        assert_eq!(state["filter"]["kind"], "low_pass");
        assert!(
            state["modulation"]["mod_x"]["envelope"]["amount"]
                .as_f64()
                .unwrap()
                < -0.5
        );
        let _ = shell.update(Message::Channel(channel::Act::Close));
        assert!(shell.channel.is_none());
    }
}
