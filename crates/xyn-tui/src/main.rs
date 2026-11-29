use std::{
    env,
    io::{self, IsTerminal, Stdout, Write},
    path::PathBuf,
    process::ExitCode,
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::Print,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use unicode_width::UnicodeWidthChar;
use xyn_cli::{Result, SocketClient, socket_path};
use xyn_tui::{Action, Mixer};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xyn-tui: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let first = args.next();
    let socket = match first.as_deref().and_then(|arg| arg.to_str()) {
        None if first.is_none() => None,
        Some("--socket") => Some(PathBuf::from(args.next().ok_or("expected --socket PATH")?)),
        Some("--help" | "-h") if args.next().is_none() => {
            println!("Usage: xyn-tui [--socket PATH]");
            return Ok(());
        }
        _ => return Err("usage: xyn-tui [--socket PATH]".into()),
    };
    if args.next().is_some() {
        return Err("usage: xyn-tui [--socket PATH]".into());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("xyn-tui needs a terminal".into());
    }
    let client = SocketClient::new(socket_path(socket)?);
    let mut terminal = Terminal::enter()?;
    let mut mixer = Mixer::connect(client)?;
    let mut prompt = None;
    let mut status = String::new();
    loop {
        draw(&mut terminal.0, &mixer, prompt.as_ref(), &status)?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Ok(());
        }
        let action = if let Some(input) = &mut prompt {
            match key.code {
                KeyCode::Esc => {
                    prompt = None;
                    None
                }
                KeyCode::Enter => {
                    let input = prompt.take().expect("active prompt");
                    match input.submit() {
                        Ok(action) => Some(action),
                        Err(error) => {
                            status = error.into();
                            None
                        }
                    }
                }
                KeyCode::Backspace => {
                    input.text.pop();
                    None
                }
                KeyCode::Char(ch) if !ch.is_control() && input.text.chars().count() < 128 => {
                    input.text.push(ch);
                    None
                }
                _ => None,
            }
        } else {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Up | KeyCode::Char('k') => {
                    mixer.select(-1);
                    None
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    mixer.select(1);
                    None
                }
                KeyCode::Char('+' | '=') => Some(Action::Gain(1.0)),
                KeyCode::Char('-') => Some(Action::Gain(-1.0)),
                KeyCode::Char('m') => Some(Action::ToggleMute),
                KeyCode::Char('a') => Some(Action::ToggleArm),
                KeyCode::Char('u') => Some(Action::Undo),
                KeyCode::Char('r') => Some(Action::Redo),
                KeyCode::Char('i' | 'x') => {
                    prompt = Some(Prompt {
                        insert: key.code == KeyCode::Char('i'),
                        text: String::new(),
                    });
                    None
                }
                KeyCode::F(5) => {
                    status = mixer
                        .refresh()
                        .err()
                        .map_or_else(String::new, |error| error.to_string());
                    None
                }
                _ => None,
            }
        };
        if let Some(action) = action {
            status = mixer
                .apply(action)
                .err()
                .map_or_else(String::new, |error| error.to_string());
        }
    }
}

struct Prompt {
    insert: bool,
    text: String,
}

impl Prompt {
    fn label(&self) -> &str {
        if self.insert {
            "Plugin descriptor ID"
        } else {
            "Effect slot"
        }
    }

    fn submit(self) -> std::result::Result<Action, &'static str> {
        let text = self.text.trim();
        if self.insert && !text.is_empty() {
            Ok(Action::Insert(text.into()))
        } else if !self.insert {
            text.parse()
                .map(Action::Remove)
                .map_err(|_| "enter an effect slot number")
        } else {
            Err("enter a plugin descriptor ID")
        }
    }
}

struct Terminal(Stdout);

impl Terminal {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut terminal = Self(io::stdout());
        execute!(terminal.0, EnterAlternateScreen, Hide)?;
        Ok(terminal)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = execute!(self.0, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

fn draw(out: &mut Stdout, mixer: &Mixer, prompt: Option<&Prompt>, status: &str) -> io::Result<()> {
    let (width, height) = terminal::size()?;
    queue!(out, Clear(ClearType::All))?;
    if width == 0 || height == 0 {
        return out.flush();
    }
    row(out, width, 0, "Xyn Mixer · Gain / Mute / Arm")?;
    let mut y = 1;
    let available = height.saturating_sub(4);
    let track_rows = if available > 2 {
        available / 2
    } else {
        available
    };
    let start = mixer
        .selected
        .saturating_sub(usize::from(track_rows.saturating_sub(1)));
    for (index, track) in mixer
        .tracks
        .values()
        .enumerate()
        .skip(start)
        .take(usize::from(track_rows))
    {
        let marker = if index == mixer.selected { ">" } else { " " };
        let mute = if track.muted { "muted" } else { "live" };
        let arm = if track.armed {
            "armed"
        } else if matches!(track.kind.as_str(), "master" | "bus") {
            "—"
        } else {
            "disarmed"
        };
        row(
            out,
            width,
            y,
            &format!(
                "{marker} {}  {:+.1} dB  {mute}  {arm}",
                track.name, track.gain_db
            ),
        )?;
        y += 1;
    }
    if available > track_rows
        && let Some(track) = mixer.tracks.values().nth(mixer.selected)
    {
        row(out, width, y, "Inserts")?;
        y += 1;
        for (index, effect) in track
            .effects()
            .enumerate()
            .take(usize::from(available - track_rows - 1))
        {
            let state = if effect.bypass { "bypassed" } else { "active" };
            row(
                out,
                width,
                y,
                &format!("{}  {}  {state}", index + 1, effect.plugin_id),
            )?;
            y += 1;
        }
    }
    if height >= 3 {
        row(
            out,
            width,
            height - 2,
            "↑↓ Select   +− Gain   m Mute   a Arm   i Insert   x Remove",
        )?;
    }
    if height >= 2 {
        let footer = match prompt {
            Some(input) => format!(
                "{}: {} · Enter apply / Esc cancel",
                input.label(),
                input.text
            ),
            None if !status.is_empty() => status.into(),
            None => "u Undo   r Redo   F5 Refresh   q Quit".into(),
        };
        row(out, width, height - 1, &footer)?;
    }
    out.flush()
}

/// Clip by terminal cell width and discard control characters from server data.
fn row(out: &mut Stdout, width: u16, y: u16, text: &str) -> io::Result<()> {
    let mut columns = 0;
    let text: String = text
        .chars()
        .filter(|ch| !ch.is_control())
        .take_while(|ch| {
            columns += ch.width().unwrap_or_default();
            columns <= usize::from(width)
        })
        .collect();
    queue!(out, MoveTo(0, y), Print(text))
}
