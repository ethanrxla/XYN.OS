//! D06 toolkit spike: the mixer's strips in egui.
//!
//! The strips are one painted area that draws the shared list of shapes (`xyn_spike_shell_core::paint`), all of
//! it every frame, as egui does. The bar over the strips is made of egui's own widgets.
//!
//! `XYN_SPIKE_ANIMATE=1` moves the meters, sixty times a second. Every sixty frames a line on stderr says how
//! many have been drawn. `XYN_SPIKE_SHOT=<file.png>` writes a picture of the strips as the window shows them and
//! ends the program, and `XYN_SPIKE_SCALE=2` draws two pixels to one of the mockup's.
//!
//! `XYN_SPIKE_EDITOR=1` is for the editor-window test (`editor-probe`): the shell prints its window's X11 id on
//! stdout, as a host would hand it to a plugin, and writes each press and key it gets to stderr.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::epaint::TextShape;
use egui::{
    Align, Align2, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use xyn_spike_shell_core::mixer::Mixer;
use xyn_spike_shell_core::paint::{Anchor, Colour, Design, Face, Hit, Layout, Shape, Sheet};

const BAR: f32 = 28.0;
const FRAME: Duration = Duration::from_micros(16_667);

struct Shell {
    mixer: Mixer,
    layout: Layout,
    /// The sprite sheets, whole. A sprite is a part of one.
    sheets: HashMap<Sheet, TextureHandle>,
    /// The strip whose fader is held, and the number of its drag.
    held: Option<(usize, u64)>,
    /// Where the strips were drawn last.
    at: Rect,
    animate: bool,
    started: Instant,
    frames: u64,
    shot: Option<PathBuf>,
    /// Prints the window's X11 id once and logs presses and keys, for the editor-window test.
    editor: bool,
    told: bool,
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Shell")
            .field("mixer", &self.mixer)
            .finish_non_exhaustive()
    }
}

fn colour(colour: Colour) -> Color32 {
    Color32::from_rgba_unmultiplied(colour.r, colour.g, colour.b, colour.a)
}

/// egui has no weights: every cut of a font is a family of its own.
fn family(face: Face) -> FontFamily {
    FontFamily::Name(format!("{face:?}").into())
}

/// The font files the strips need. A cut that is not on this machine says so and falls back to the label font.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    for face in Face::ALL {
        match face.bytes() {
            Ok(bytes) => {
                let name = format!("{face:?}");
                fonts
                    .font_data
                    .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
                fonts.families.insert(family(face), vec![name]);
            }
            Err(why) => eprintln!("{why}"),
        }
    }
    let label = vec![format!("{:?}", Face::Label600)];
    for face in Face::ALL {
        fonts
            .families
            .entry(family(face))
            .or_insert_with(|| label.clone());
    }
    // egui's own widgets ask for these two families.
    fonts.families.insert(FontFamily::Proportional, label);
    let mono = fonts.families[&family(Face::Mono400)].clone();
    fonts.families.insert(FontFamily::Monospace, mono);
    fonts
}

/// The design's colours for egui's own widgets.
fn dress(ctx: &egui::Context) {
    let design = Design::get();
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = colour(design.base);
    visuals.override_text_color = Some(colour(design.text));
    for state in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        state.weak_bg_fill = colour(design.control);
        state.bg_stroke = Stroke::new(1.0, colour(design.border));
        state.corner_radius = 3.0.into();
    }
    visuals.widgets.active.weak_bg_fill = colour(design.well);
    ctx.set_visuals(visuals);
}

impl Shell {
    fn new() -> Self {
        let mixer = Mixer::demo();
        let layout = Layout::of(&mixer);
        Self {
            mixer,
            layout,
            sheets: HashMap::new(),
            held: None,
            at: Rect::NOTHING,
            animate: std::env::var_os("XYN_SPIKE_ANIMATE").is_some(),
            started: Instant::now(),
            frames: 0,
            shot: std::env::var_os("XYN_SPIKE_SHOT").map(PathBuf::from),
            editor: std::env::var_os("XYN_SPIKE_EDITOR").is_some(),
            told: false,
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        if self.sheets.is_empty() {
            for sheet in Sheet::ALL {
                let (wide, high) = sheet.size();
                let pixels = ColorImage::from_rgba_unmultiplied(
                    [wide as usize, high as usize],
                    &sheet.pixels(),
                );
                let texture =
                    ui.ctx()
                        .load_texture(format!("{sheet:?}"), pixels, TextureOptions::LINEAR);
                self.sheets.insert(sheet, texture);
            }
        }
        let design = Design::get();
        let (wide, high) = self.layout.size();
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        // The bar: a title, what the session last said, and a key that takes back the last change.
        let (bar, _) = ui.allocate_exact_size(Vec2::new(wide, BAR), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, colour(design.raised));
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(Vec2::new(8.0, 0.0)))
                .layout(egui::Layout::left_to_right(Align::Center)),
        );
        row.label(RichText::new(self.mixer.title()).size(13.0));
        row.with_layout(egui::Layout::right_to_left(Align::Center), |row| {
            if row.button(RichText::new("Undo").size(12.0)).clicked() {
                // What the session refuses stays as it was, and the bar says why (`Mixer::status`).
                let _ = self.mixer.undo();
            }
            row.add_space(8.0);
            row.label(
                RichText::new(self.mixer.status())
                    .size(12.0)
                    .color(colour(design.text_secondary)),
            );
        });

        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(wide, high), Sense::click_and_drag());
        self.at = rect;
        self.point(ui, rect, &response);
        let painter = ui.painter_at(rect);
        self.paint(&painter, rect.min, &self.layout.still(&self.mixer));
        let clock = self.animate.then(|| self.started.elapsed().as_secs_f32());
        self.paint(&painter, rect.min, &self.layout.meters(&self.mixer, clock));

        self.frames += 1;
        if self.frames.is_multiple_of(60) {
            eprintln!(
                "frames {} after {:.2} s",
                self.frames,
                self.started.elapsed().as_secs_f32()
            );
        }
        if self.animate {
            ui.ctx().request_repaint_after(FRAME);
        }
        if self.shot.is_some() {
            // A few frames first, so that the fonts and the sheets are on the card.
            ui.ctx().request_repaint();
            if let Some(file) = self.shot.take_if(|_| self.frames == 5) {
                let scale = ui.ctx().pixels_per_point();
                let shot = egui::ScreenshotCallback::new(move |window: Arc<ColorImage>| {
                    let strips = window.region(&rect, Some(scale));
                    let [wide, high] = strips.size;
                    let written = std::fs::File::create(&file)
                        .map_err(|why| why.to_string())
                        .and_then(|out| {
                            let mut encoder = png::Encoder::new(
                                std::io::BufWriter::new(out),
                                wide as u32,
                                high as u32,
                            );
                            encoder.set_color(png::ColorType::Rgba);
                            encoder.set_depth(png::BitDepth::Eight);
                            let mut writer =
                                encoder.write_header().map_err(|why| why.to_string())?;
                            writer
                                .write_image_data(strips.as_raw())
                                .map_err(|why| why.to_string())
                        });
                    match written {
                        Ok(()) => {
                            eprintln!("wrote {wide} x {high} to {}", file.display());
                            std::process::exit(0);
                        }
                        Err(why) => {
                            eprintln!("could not write {}: {why}", file.display());
                            std::process::exit(1);
                        }
                    }
                });
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Screenshot(shot));
            }
        }
    }

    /// What the pointer does on the strips: a press on a fader's well takes hold of it, and it follows the
    /// pointer until the button is let go. A press on an arm key or on a name acts at once.
    fn point(&mut self, ui: &egui::Ui, rect: Rect, response: &egui::Response) {
        let (pressed, down, moved, at) = ui.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.primary_pressed(),
                pointer.primary_down(),
                pointer.delta() != Vec2::ZERO,
                pointer.latest_pos(),
            )
        });
        let Some(at) = at else {
            return;
        };
        let (x, y) = (at.x - rect.min.x, at.y - rect.min.y);
        // What the session refuses stays as it was, and the bar says why (`Mixer::status`).
        if pressed && response.is_pointer_button_down_on() {
            let _ = match self.layout.hit(&self.mixer, x, y) {
                Some(Hit::Fader(index)) => {
                    let drag = self.mixer.begin_drag();
                    self.held = Some((index, drag));
                    self.mixer
                        .set_fader(index, self.layout.fader_at(y), Some(drag))
                }
                Some(Hit::Arm(index)) => self.mixer.toggle_arm(index),
                Some(Hit::Select(index)) => {
                    self.mixer.select(index);
                    Ok(())
                }
                None => Ok(()),
            };
        } else if let Some((index, drag)) = self.held {
            if !down {
                self.held = None;
            } else if moved {
                let _ = self
                    .mixer
                    .set_fader(index, self.layout.fader_at(y), Some(drag));
            }
        }
    }

    fn paint(&self, painter: &egui::Painter, origin: Pos2, shapes: &[Shape]) {
        let place = |(x, y): (f32, f32)| Pos2::new(origin.x + x, origin.y + y);
        // egui's lines end square. A dot at each end makes them round.
        let round = |points: Vec<Pos2>, width: f32, ink: Color32| {
            for end in [points.first(), points.last()].into_iter().flatten() {
                painter.circle_filled(*end, width / 2.0, ink);
            }
            painter.line(points, Stroke::new(width, ink));
        };
        for shape in shapes {
            match shape {
                Shape::Fill {
                    rect,
                    radius,
                    colour: ink,
                } => {
                    let rect =
                        Rect::from_min_size(place((rect.x, rect.y)), Vec2::new(rect.w, rect.h));
                    painter.rect_filled(rect, *radius, colour(*ink));
                }
                Shape::Sprite { sheet, from, to } => {
                    let Some(texture) = self.sheets.get(sheet) else {
                        continue;
                    };
                    let (wide, high) = sheet.size();
                    let (wide, high) = (wide as f32, high as f32);
                    let part = Rect::from_min_max(
                        Pos2::new(from.x / wide, from.y / high),
                        Pos2::new((from.x + from.w) / wide, (from.y + from.h) / high),
                    );
                    let to = Rect::from_min_size(place((to.x, to.y)), Vec2::new(to.w, to.h));
                    painter.image(texture.id(), to, part, Color32::WHITE);
                }
                Shape::Text {
                    text,
                    face,
                    size,
                    colour: ink,
                    at,
                    anchor,
                    up,
                } => {
                    let ink = colour(*ink);
                    let words = painter.layout_no_wrap(
                        text.clone(),
                        FontId::new(*size, family(*face)),
                        ink,
                    );
                    let (size, at) = (words.size(), place(*at));
                    if *up {
                        // Laid with its end on the point, then turned a quarter to the left about that end.
                        let laid = Pos2::new(at.x - size.x, at.y - size.y / 2.0);
                        painter.add(
                            TextShape::new(laid, words, ink)
                                .with_angle_and_anchor(-FRAC_PI_2, Align2::RIGHT_CENTER),
                        );
                    } else {
                        let left = match anchor {
                            Anchor::Middle => at.x - size.x / 2.0,
                            Anchor::End => at.x - size.x,
                        };
                        painter.galley(Pos2::new(left, at.y - size.y / 2.0), words, ink);
                    }
                }
                Shape::Line {
                    points,
                    width,
                    colour: ink,
                } => round(
                    points.iter().copied().map(place).collect(),
                    *width,
                    colour(*ink),
                ),
                Shape::Arc {
                    centre,
                    radius,
                    from,
                    to,
                    width,
                    colour: ink,
                } => {
                    // egui has no arcs: a point every five degrees.
                    let steps = ((to - from).abs() / 5.0).ceil().max(1.0) as usize;
                    let points = (0..=steps)
                        .map(|step| {
                            let angle =
                                (from + (to - from) * step as f32 / steps as f32).to_radians();
                            place((
                                centre.0 + radius * angle.sin(),
                                centre.1 - radius * angle.cos(),
                            ))
                        })
                        .collect();
                    round(points, *width, colour(*ink));
                }
                Shape::Disc {
                    centre,
                    radius,
                    colour: ink,
                } => {
                    painter.circle_filled(place(*centre), *radius, colour(*ink));
                }
                Shape::Triangle {
                    points,
                    colour: ink,
                } => {
                    painter.add(egui::Shape::convex_polygon(
                        points.map(place).to_vec(),
                        colour(*ink),
                        Stroke::NONE,
                    ));
                }
            }
        }
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.editor {
            if !self.told {
                // What a host hands a plugin to put its editor in: the window's native handle.
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                match frame.window_handle().map(|handle| handle.as_raw()) {
                    Ok(RawWindowHandle::Xlib(handle)) => println!("x11 window {}", handle.window),
                    Ok(RawWindowHandle::Xcb(handle)) => println!("x11 window {}", handle.window),
                    other => println!("not an X11 window: {other:?}"),
                }
                self.told = true;
            }
            ui.input(|input| {
                for event in &input.events {
                    match event {
                        egui::Event::PointerButton {
                            pos,
                            button,
                            pressed: true,
                            ..
                        } => {
                            eprintln!("shell press {button:?} at {} {}", pos.x, pos.y);
                        }
                        egui::Event::Key {
                            key, pressed: true, ..
                        } => eprintln!("shell key {key:?}"),
                        _ => {}
                    }
                }
            });
        }
        self.show(ui);
    }
}

fn main() -> eframe::Result {
    let scale = std::env::var("XYN_SPIKE_SCALE")
        .ok()
        .and_then(|scale| scale.parse::<f32>().ok())
        .unwrap_or(1.0);
    let (wide, high) = Layout::of(&Mixer::demo()).size();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Xyn mixer, egui")
            .with_inner_size([wide * scale, (high + BAR) * scale])
            .with_resizable(false),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "xyn-spike-mixer-egui",
        options,
        Box::new(move |made| {
            made.egui_ctx.set_fonts(fonts());
            made.egui_ctx.set_pixels_per_point(scale);
            dress(&made.egui_ctx);
            Ok(Box::new(Shell::new()))
        }),
    )
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;

    use super::*;

    /// The shell in a window of its size, with nothing on the screen: egui run without a renderer.
    fn shell() -> Harness<'static, Shell> {
        let mut harness = Harness::builder()
            .with_size(Vec2::new(620.0, 362.0 + BAR))
            .with_context_setup(|ctx| {
                ctx.set_fonts(fonts());
                dress(ctx);
            })
            .build_ui_state(|ui, shell: &mut Shell| shell.show(ui), Shell::new());
        harness.run();
        harness
    }

    /// A point of the strips, in the window.
    fn on(harness: &Harness<'_, Shell>, x: f32, y: f32) -> Pos2 {
        let at = harness.state().at.min;
        Pos2::new(at.x + x, at.y + y)
    }

    fn press(harness: &mut Harness<'_, Shell>, x: f32, y: f32) {
        let at = on(harness, x, y);
        harness.hover_at(at);
        harness.run();
        harness.drag_at(at);
        harness.run();
    }

    fn click(harness: &mut Harness<'_, Shell>, x: f32, y: f32) {
        press(harness, x, y);
        harness.drop_at(on(harness, x, y));
        harness.run();
    }

    #[test]
    fn a_press_on_a_strip_does_what_the_service_can_do_and_nothing_else() {
        let mut harness = shell();
        assert_eq!(harness.state().at.size(), Vec2::new(620.0, 362.0));
        // The arm key of Kick, the third strip (its column is at 112).
        assert!(!harness.state().mixer.strips()[2].held.armed);
        click(&mut harness, 121.0, 331.0);
        assert!(harness.state().mixer.strips()[2].held.armed);
        assert!(
            harness
                .state_mut()
                .mixer
                .reported()
                .expect("the session reports")[2]
                .armed
        );
        // Its name selects it.
        click(&mut harness, 130.0, 40.0);
        assert_eq!(harness.state().mixer.selected(), 2);
        // Its light, its knobs, its phase key and its effects key are pictures: a press changes nothing.
        let before = harness.state().mixer.strips().to_vec();
        for (x, y) in [
            (130.0, 82.0),
            (130.0, 100.0),
            (130.0, 126.0),
            (121.0, 145.0),
            (139.0, 331.0),
        ] {
            click(&mut harness, x, y);
        }
        assert_eq!(harness.state().mixer.strips(), before);
        assert_eq!(harness.state().mixer.selected(), 2);
        assert_eq!(harness.state().held, None);
    }

    #[test]
    fn a_drag_of_a_fader_follows_the_pointer_and_is_one_step_for_undo() {
        let mut harness = shell();
        let gain = |harness: &Harness<'_, Shell>| harness.state().mixer.strips()[2].held.gain_db;
        // Kick's fader: taken at the top of its travel, pulled to the middle and past the foot, then let go.
        press(&mut harness, 124.0, 171.0);
        assert_eq!(gain(&harness), 6.0);
        assert!(harness.state().held.is_some());
        harness.hover_at(on(&harness, 124.0, 231.0));
        harness.run();
        assert_eq!(gain(&harness), -6.0);
        harness.hover_at(on(&harness, 300.0, 600.0));
        harness.run();
        assert_eq!(gain(&harness), -18.0);
        harness.hover_at(on(&harness, 124.0, 231.0));
        harness.run();
        harness.drop_at(on(&harness, 124.0, 231.0));
        harness.run();
        assert_eq!(gain(&harness), -6.0);
        assert_eq!(
            harness
                .state_mut()
                .mixer
                .reported()
                .expect("the session reports")[2]
                .gain_db,
            -6.0
        );
        assert_eq!(harness.state().held, None);
        // One undo puts it back where the demo had it.
        harness
            .state_mut()
            .mixer
            .undo()
            .expect("the session takes back the drag");
        let back = gain(&harness);
        assert!((back - -0.72).abs() < 1e-4, "{back}");
    }
}
