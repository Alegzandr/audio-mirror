//! Draws the panel and the splash into pictures with Slint's software
//! renderer, no window and no engine, to look at the layout:
//! `cargo test --manifest-path app/Cargo.toml preview -- --ignored`, then
//! open `target/preview-*.png`. A flat backdrop stands in for the desktop
//! behind the rounded corners. It also draws the README's pictures, in
//! both themes, to `docs/images`.

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform as SlintPlatform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, VecModel};

use super::generated::Palette;
use super::{Candidate, MenuEntry, OutputTile, Panel, Platform, Splash, Texts};

struct Headless(Rc<MinimalSoftwareWindow>);

impl SlintPlatform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const SCALE: f32 = 2.0;
/// Stands in for the desktop behind the window's corners.
const BACKDROP: [u8; 3] = [168, 176, 190];

fn render(window: &MinimalSoftwareWindow, size: (u32, u32), path: &str) {
    draw(window, size, path, Some(BACKDROP));
}

/// The README's pictures: transparent around the rounded corners, so they
/// sit on GitHub's light and dark pages alike, in both themes.
fn render_docs(window: &MinimalSoftwareWindow, ui: &Panel, name: &str) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/images");
    let size = panel_size(ui);
    for (scheme, theme) in [
        (slint::language::ColorScheme::Dark, "dark"),
        (slint::language::ColorScheme::Light, "light"),
    ] {
        ui.global::<Palette>().set_color_scheme(scheme);
        draw(window, size, &format!("{dir}/{name}-{theme}.png"), None);
    }
    ui.global::<Palette>()
        .set_color_scheme(slint::language::ColorScheme::Unknown);
}

fn draw(window: &MinimalSoftwareWindow, size: (u32, u32), path: &str, backdrop: Option<[u8; 3]>) {
    let (w, h) = (
        (size.0 as f32 * SCALE) as u32,
        (size.1 as f32 * SCALE) as u32,
    );
    window.set_size(PhysicalSize::new(w, h));
    let mut buffer = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
    window.request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, w as usize);
    });
    let mut out = image::RgbaImage::new(w, h);
    for (px, c) in out.pixels_mut().zip(&buffer) {
        let Some(backdrop) = backdrop else {
            // Premultiplied to straight alpha.
            let a = u32::from(c.alpha);
            let un = |v: u8| {
                if a == 0 {
                    0
                } else {
                    (u32::from(v) * 255 / a).min(255) as u8
                }
            };
            *px = image::Rgba([un(c.red), un(c.green), un(c.blue), c.alpha]);
            continue;
        };
        let a = u32::from(c.alpha);
        let mix = |v: u8, b: u8| (u32::from(v) + u32::from(b) * (255 - a) / 255).min(255) as u8;
        *px = image::Rgba([
            mix(c.red, backdrop[0]),
            mix(c.green, backdrop[1]),
            mix(c.blue, backdrop[2]),
            255,
        ]);
    }
    out.save(path).expect("preview png");
}

fn text(s: &str) -> slint::SharedString {
    s.into()
}

#[allow(clippy::too_many_arguments)]
fn tile(
    id: &str,
    name: &str,
    note: &str,
    state: &str,
    tone: i32,
    glyph: i32,
    fader: f32,
    db: &str,
) -> OutputTile {
    OutputTile {
        id: text(id),
        name: text(name),
        note: text(note),
        note_error: false,
        state: text(state),
        tone,
        glyph,
        fader,
        muted: false,
        value: text(db),
        db: text(&format!("{db} dB")),
        detail: text(""),
        can_rename: true,
    }
}

fn panel_size(ui: &Panel) -> (u32, u32) {
    (380, ui.get_panel_height().round() as u32)
}

#[test]
#[ignore = "writes pictures to look at"]
fn preview() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).expect("platform");
    window.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: SCALE,
    });
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/target");

    let ui = Panel::new().expect("panel");
    // Motion off, so each picture shows where the animations end.
    ui.global::<Platform>().set_reduced_motion(true);
    ui.set_texts(Texts {
        mirroring_from: text("Mirroring from"),
        add_output: text("Add output"),
        add: text("Add"),
        mute: text("Mute"),
        unmute: text("Unmute"),
        rename: text("Rename"),
        remove: text("Remove from outputs"),
        autostart: text("Start with system"),
        restart_audio: text("Restart audio"),
        version: text("Version 0.7.0"),
        up_to_date: text("Up to date"),
        restart_to_update: text("Restart to update"),
        quit: text("Quit Audio Mirror"),
        more: text("More"),
    });
    ui.set_run_text(text("2 of 3 outputs playing"));
    ui.set_run_tone(0);
    ui.set_run_level(0.62);
    ui.set_source_label(text("Default output (Speakers) (default)"));
    ui.set_source_level(0.62);
    ui.set_source_live(true);
    ui.set_source_db(text("\u{2212}22.8 dB"));
    let mut muted = tile(
        "c",
        "Speakers",
        "Realtek Audio",
        "Muted",
        1,
        0,
        0.55,
        "\u{2212}14.6",
    );
    muted.muted = true;
    ui.set_outputs(ModelRc::new(VecModel::from(vec![
        tile(
            "a",
            "Headphones",
            "Arctis GameBuds",
            "Playing",
            0,
            1,
            0.8,
            "\u{2212}4.1",
        ),
        tile(
            "b",
            "CABLE Input",
            "VB-Audio Virtual Cable",
            "Playing",
            0,
            2,
            1.0,
            "0.0",
        ),
        muted,
    ])));
    ui.set_levels(ModelRc::new(VecModel::from(vec![0.55f32, 0.7, 0.0])));
    ui.set_available(text("2 available"));
    ui.set_candidates(ModelRc::new(VecModel::from(vec![
        Candidate {
            id: text("d"),
            name: text("LG HDR 4K"),
            note: text("NVIDIA High Definition Audio"),
            disabled: false,
        },
        Candidate {
            id: text("e"),
            name: text("Studio Display"),
            note: text(""),
            disabled: false,
        },
        Candidate {
            id: text("s"),
            name: text("Speakers"),
            note: text("Used as the source, it would echo"),
            disabled: true,
        },
    ])));
    ui.set_sources(ModelRc::new(VecModel::from(vec![
        MenuEntry {
            id: text("desktop"),
            label: text("Default output (Speakers) (default)"),
            header: false,
            checked: true,
        },
        MenuEntry {
            id: text(""),
            label: text("Output devices"),
            header: true,
            checked: false,
        },
        MenuEntry {
            id: text("output:a"),
            label: text("Speakers (Realtek Audio)"),
            header: false,
            checked: false,
        },
        MenuEntry {
            id: text(""),
            label: text("Input devices"),
            header: true,
            checked: false,
        },
        MenuEntry {
            id: text("input:mic"),
            label: text("Microphone (Shure MV7)"),
            header: false,
            checked: false,
        },
    ])));
    ui.set_autostart(true);
    ui.show().expect("show");
    let size = panel_size(&ui);
    assert_eq!(size, (380, 494), "three outputs and the Add tile");
    render(&window, size, &format!("{dir}/preview-panel.png"));
    render_docs(&window, &ui, "panel");

    // Dragging the first tile up raises its volume from where it was; the
    // release saves it.
    let faders = Rc::new(RefCell::new(Vec::new()));
    let seen = faders.clone();
    ui.on_fader(move |id, value, persist| seen.borrow_mut().push((id.to_string(), value, persist)));
    let at = |x: f32, y: f32| LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(60.0, 280.0),
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerMoved {
        position: at(60.0, 270.0),
    });
    window.dispatch_event(WindowEvent::PointerMoved {
        position: at(60.0, 100.0),
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(60.0, 100.0),
        button: PointerEventButton::Left,
    });
    {
        let got = faders.borrow();
        assert!(got.len() >= 3, "fader events: {got:?}");
        let (id, first, persist) = &got[0];
        assert_eq!((id.as_str(), *persist), ("a", false));
        assert!(
            (*first - (0.8 + 10.0 / 164.0)).abs() < 0.01,
            "relative: {first}"
        );
        let (_, last, persist) = got.last().unwrap();
        assert!(*persist && (*last - 1.0).abs() < 1e-6, "clamped: {got:?}");
    }

    // A click that does not move leaves the volume alone.
    faders.borrow_mut().clear();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(260.0, 280.0),
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(260.0, 280.0),
        button: PointerEventButton::Left,
    });
    assert!(faders.borrow().is_empty());

    // The mute button of the first tile, then a right click on the second.
    let mutes = Rc::new(RefCell::new(Vec::new()));
    let seen = mutes.clone();
    ui.on_toggle_mute(move |id| seen.borrow_mut().push(id.to_string()));
    let contexts = Rc::new(RefCell::new(Vec::new()));
    let seen = contexts.clone();
    ui.on_open_context(move |id| seen.borrow_mut().push(id.to_string()));
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(155.0, 174.0),
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(155.0, 174.0),
        button: PointerEventButton::Left,
    });
    assert_eq!(*mutes.borrow(), ["a"]);
    window.dispatch_event(WindowEvent::PointerPressed {
        position: at(250.0, 240.0),
        button: PointerEventButton::Right,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: at(250.0, 240.0),
        button: PointerEventButton::Right,
    });
    assert_eq!(*contexts.borrow(), ["b"]);
    assert_eq!(
        (ui.get_context_x(), ui.get_context_y()),
        (250.0, 240.0),
        "the menu opens at the pointer"
    );

    // Escape on the focused panel hides it.
    let hides = Rc::new(RefCell::new(0));
    let seen = hides.clone();
    ui.on_hide_panel(move || *seen.borrow_mut() += 1);
    ui.invoke_take_focus();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Escape.into(),
    });
    assert_eq!(*hides.borrow(), 1);

    // Each popover, open.
    ui.set_context_can_rename(true);
    for (code, index, name) in [
        (1, 0, "source"),
        (2, 0, "add"),
        (3, 1, "more"),
        (4, 0, "context"),
    ] {
        ui.set_popover(code);
        ui.set_popover_index(index);
        render(&window, size, &format!("{dir}/preview-{name}.png"));
        ui.set_popover(0);
    }

    // An output being renamed, another unavailable.
    let mut down = tile(
        "b",
        "CABLE Input",
        "Reconnecting",
        "Unavailable",
        2,
        2,
        1.0,
        "0.0",
    );
    down.detail = text("Device disconnected. Retrying.");
    ui.set_outputs(ModelRc::new(VecModel::from(vec![
        tile(
            "a",
            "Headphones",
            "Arctis GameBuds",
            "Playing",
            0,
            1,
            0.8,
            "\u{2212}4.1",
        ),
        down,
    ])));
    ui.set_renaming_id(text("a"));
    ui.set_rename_text(text("Headphones"));
    ui.set_run_text(text("1 of 2 outputs playing"));
    render(
        &window,
        panel_size(&ui),
        &format!("{dir}/preview-rename.png"),
    );

    // The README's states: playing, unavailable and muted side by side.
    let mut down = tile(
        "b",
        "CABLE Input",
        "Reconnecting",
        "Unavailable",
        2,
        2,
        0.7,
        "\u{2212}8.3",
    );
    down.detail = text("Device disconnected. Retrying.");
    let mut quiet = tile(
        "c",
        "Speakers",
        "Realtek Audio",
        "Muted",
        1,
        0,
        0.55,
        "\u{2212}14.6",
    );
    quiet.muted = true;
    ui.set_outputs(ModelRc::new(VecModel::from(vec![
        tile(
            "a",
            "Headphones",
            "Arctis GameBuds",
            "Playing",
            0,
            1,
            0.8,
            "\u{2212}4.1",
        ),
        down,
        quiet,
    ])));
    ui.set_levels(ModelRc::new(VecModel::from(vec![0.55f32, 0.0, 0.0])));
    ui.set_renaming_id(text(""));
    ui.set_run_text(text("1 of 3 outputs playing"));
    render_docs(&window, &ui, "output-states");
    ui.hide().expect("hide");

    let splash = Splash::new().expect("splash");
    splash.set_text(text("Downloading update, 42%"));
    splash.set_percent(42);
    splash.show().expect("show");
    render(&window, (300, 110), &format!("{dir}/preview-splash.png"));
}
