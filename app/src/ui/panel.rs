//! The panel's state and every change it makes: the source, the outputs
//! that play, the other devices and the footer. `panel.slint` draws it;
//! this module feeds it and answers its callbacks.
//!
//! The panel lives as long as the app: hiding the window keeps it, so the
//! user's folding and edit mode stay as they left them.

//! The panel's state and every change it makes: the source, one tile per
//! output, and the popovers. `panel.slint` draws it; this module feeds it
//! and answers its callbacks.
//!
//! The panel lives as long as the app: hiding the window keeps it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::audio::{self, DeviceList, OutputInfo, SourceKind, Status};
use crate::config::AppConfig;
use crate::i18n::Lang;
use crate::state::AppState;

use super::view::{self, DeviceKind, Tone};
use super::{Candidate, MenuEntry, OutputTile, Panel, Platform, Texts};

/// `Theme.glide`: how long tiles take to close in after a removal.
const GLIDE: Duration = Duration::from_millis(280);
/// `Theme.leave`: how long a removed tile takes to fade out.
const LEAVE: Duration = Duration::from_millis(150);

/// Logical width of the panel; its height follows its content.
pub const WIDTH: f64 = 380.0;
/// How often the meters move while the panel is open: about one frame.
const FRAME: Duration = Duration::from_millis(16);
/// The engine is read every other frame, 30 times a second.
const POLL_EVERY: u32 = 2;

/// The panel's size in logical pixels, as `panel.slint` lays it out.
pub fn size(ui: &Panel) -> (f64, f64) {
    (WIDTH, f64::from(ui.get_panel_height()))
}

/// Settings changes, run one after the other off the UI thread: each one
/// writes the settings file, which a roaming profile can make slow.
type Job = Box<dyn FnOnce(&AppState) + Send>;

struct Worker(mpsc::Sender<Job>);

impl Worker {
    fn new(state: Arc<AppState>) -> Self {
        let (tx, rx) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                for job in rx {
                    job(&state);
                }
            });
        if let Err(e) = spawned {
            log::error!("settings thread: {e}");
        }
        Worker(tx)
    }

    fn run(&self, job: impl FnOnce(&AppState) + Send + 'static) {
        let _ = self.0.send(Box::new(job));
    }
}

#[derive(Default, Clone, Copy)]
struct Meter {
    level: f32,
    target: f32,
}

struct Rename {
    id: String,
}

/// One line of the source menu: a source, or a group header.
struct Entry {
    id: Option<String>,
    label: String,
    checked: bool,
}

/// What is open over the panel, anchored to what was clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Popover {
    Source,
    Add,
    More,
    /// An output's context menu.
    Context(String),
}

impl Popover {
    /// The value `Panel.popover` takes in `panel.slint`.
    fn code(&self) -> i32 {
        match self {
            Popover::Source => 1,
            Popover::Add => 2,
            Popover::More => 3,
            Popover::Context(_) => 4,
        }
    }
}

/// The items of the ⋯ menu and of the context menu, by index.
const MORE_AUTOSTART: usize = 0;
const MORE_RESTART: usize = 1;
const MORE_VERSION: usize = 2;
const MORE_QUIT: usize = 3;
const CONTEXT_MUTE: usize = 0;
const CONTEXT_RENAME: usize = 1;
const CONTEXT_REMOVE: usize = 2;

pub struct PanelState {
    ui: Panel,
    state: Arc<AppState>,
    lang: Lang,
    worker: Worker,
    devices: Option<DeviceList>,
    config: AppConfig,
    status: Option<Status>,
    seen_revision: Option<u64>,
    autostart: bool,
    rename: Option<Rename>,
    rename_errors: HashMap<String, String>,
    popover: Option<Popover>,
    /// The highlighted item of the open popover.
    index: Option<usize>,
    source_meter: Meter,
    meters: HashMap<String, Meter>,
    /// When the meters last moved, to step them by the time elapsed.
    meters_at: Option<Instant>,
    ticks: u32,
    frames: Option<Timer>,
    /// The ids of the tiles the panel shows, in order.
    shown: Vec<String>,
    /// The height the content asks for, and a count that tells a pending
    /// shrink it is out of date.
    height: f32,
    holds: u32,
    outputs: Rc<VecModel<OutputTile>>,
    levels: Rc<VecModel<f32>>,
    candidates: Rc<VecModel<Candidate>>,
    sources: Rc<VecModel<MenuEntry>>,
}

thread_local! {
    static PANEL: RefCell<Option<PanelState>> = const { RefCell::new(None) };
}

/// Runs `f` on the panel. Slint can call back into the panel while it is
/// busy (a focus change while the window hides); the call then runs as soon
/// as the current one is over.
pub fn with(f: impl FnOnce(&mut PanelState) + 'static) {
    PANEL.with(|cell| match cell.try_borrow_mut() {
        Ok(mut panel) => {
            if let Some(p) = panel.as_mut() {
                f(p);
            }
        }
        Err(_) => Timer::single_shot(Duration::ZERO, move || with(f)),
    });
}

/// Sets the panel up once, and returns its window.
pub fn create(state: Arc<AppState>) -> Result<Panel, slint::PlatformError> {
    let ui = Panel::new()?;
    let lang = state.lang;
    ui.set_texts(Texts {
        mirroring_from: lang.t("source.from").into(),
        add_output: lang.t("outputs.add").into(),
        add: lang.t("output.add").into(),
        mute: lang.t("output.mute").into(),
        unmute: lang.t("output.unmute").into(),
        rename: lang.t("output.rename").into(),
        remove: lang.t("output.remove").into(),
        autostart: lang.t("autostart").into(),
        restart_audio: lang.t("menu.restart").into(),
        version: lang
            .tf("menu.version", &[("version", env!("CARGO_PKG_VERSION"))])
            .into(),
        up_to_date: lang.t("update.upToDate").into(),
        restart_to_update: lang.t("update.restart").into(),
        quit: lang.t("quit").into(),
        more: lang.t("menu.more").into(),
    });
    let outputs = Rc::new(VecModel::default());
    let levels = Rc::new(VecModel::default());
    let candidates = Rc::new(VecModel::default());
    let sources = Rc::new(VecModel::default());
    ui.set_outputs(ModelRc::from(outputs.clone()));
    ui.set_levels(ModelRc::from(levels.clone()));
    ui.set_candidates(ModelRc::from(candidates.clone()));
    ui.set_sources(ModelRc::from(sources.clone()));
    bind(&ui);

    let panel = PanelState {
        ui: ui.clone_strong(),
        lang,
        worker: Worker::new(state.clone()),
        config: state.config(),
        state,
        devices: None,
        status: None,
        seen_revision: None,
        autostart: false,
        rename: None,
        rename_errors: HashMap::new(),
        popover: None,
        index: None,
        source_meter: Meter::default(),
        meters: HashMap::new(),
        meters_at: None,
        ticks: 0,
        frames: None,
        shown: Vec::new(),
        height: 0.0,
        holds: 0,
        outputs,
        levels,
        candidates,
        sources,
    };
    PANEL.with(|cell| *cell.borrow_mut() = Some(panel));
    with(PanelState::refresh);
    Ok(ui)
}

/// Every callback of the panel, routed to [`PanelState`].
fn bind(ui: &Panel) {
    ui.on_hide_panel(|| {
        Timer::single_shot(Duration::ZERO, super::hide_panel);
    });
    ui.on_toggle_mute(|id| with(move |p| p.toggle_mute(&id)));
    ui.on_fader(|id, value, persist| with(move |p| p.set_fader(&id, value, persist)));
    ui.on_step(|id, delta| {
        with(move |p| {
            let fader = p.output_config(&id).0 + delta;
            p.set_fader(&id, fader, true);
        })
    });
    ui.on_rename_done(|id, text, save| {
        with(move |p| {
            if p.rename.as_ref().is_some_and(|r| r.id == id.as_str()) {
                p.end_rename(save.then(|| text.to_string()));
            }
        })
    });
    ui.on_open_popover(|kind| {
        with(move |p| {
            let popover = match kind {
                1 => Popover::Source,
                2 => Popover::Add,
                3 => Popover::More,
                _ => return,
            };
            p.open(popover);
        })
    });
    ui.on_open_context(|id| with(move |p| p.open(Popover::Context(id.to_string()))));
    ui.on_close_popover(|| with(PanelState::close));
    ui.on_popover_move(|delta| with(move |p| p.move_highlight(delta)));
    ui.on_popover_hover(|index| {
        with(move |p| {
            // The pointer left the lines, or is over one that cannot be chosen.
            let Ok(index) = usize::try_from(index) else {
                p.index = None;
                return;
            };
            if p.popover.is_some()
                && p.index != Some(index)
                && p.selectable().get(index) == Some(&true)
            {
                p.index = Some(index);
                p.ui.set_popover_index(index as i32);
            }
        })
    });
    ui.on_popover_choose(|index| with(move |p| p.choose(index as usize)));
}

fn relaunch() {
    crate::updater::relaunch();
    super::quit();
}

impl PanelState {
    /// The window was shown: read fresh devices and follow the engine.
    pub fn opened(&mut self) {
        self.load();
        self.ticks = 0;
        let timer = Timer::default();
        timer.start(TimerMode::Repeated, FRAME, || with(PanelState::tick));
        self.frames = Some(timer);
        self.tick();
    }

    /// The window was hidden: stop following the engine, drop what was held.
    pub fn closed(&mut self) {
        self.frames = None;
        self.meters_at = None;
        self.popover = None;
        self.index = None;
        if self.rename.is_some() {
            self.end_rename(None);
        }
        self.refresh();
    }

    pub fn update_ready(&mut self) {
        self.refresh();
    }

    /// Reads the devices and the settings again, off the UI thread:
    /// enumerating is a full pass over the system's devices.
    pub fn load(&mut self) {
        std::thread::spawn(|| {
            let devices = audio::enumerate();
            let autostart = crate::autostart::is_enabled();
            let _ = slint::invoke_from_event_loop(move || {
                with(move |p| {
                    match devices {
                        Ok(d) => p.devices = Some(d),
                        Err(e) => log::warn!("devices: {e}"),
                    }
                    p.config = p.state.config();
                    p.autostart = autostart;
                    p.drop_stale();
                    p.refresh();
                })
            });
        });
    }

    /// A rename or a menu over a device that went away ends with it.
    fn drop_stale(&mut self) {
        let Some(devices) = &self.devices else {
            return;
        };
        let here = |id: &str| devices.outputs.iter().any(|o| o.id == id);
        if self.rename.as_ref().is_some_and(|r| !here(&r.id)) {
            self.rename = None;
        }
        if let Some(Popover::Context(id)) = &self.popover {
            if !here(id) {
                self.popover = None;
                self.index = None;
            }
        }
        // The list under the highlight changed.
        if self
            .index
            .is_some_and(|i| self.selectable().get(i) != Some(&true))
        {
            self.index = None;
        }
    }

    /// One frame: the engine every other frame, the meters every frame.
    fn tick(&mut self) {
        if self.ticks.is_multiple_of(POLL_EVERY) {
            self.poll();
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.step_meters();
    }

    fn poll(&mut self) {
        let status = self.state.status();
        // The backends know when a device appears or goes away, so the list
        // is read again on their word rather than on a timer.
        if self
            .seen_revision
            .is_some_and(|r| r != status.devices_revision)
        {
            self.load();
        }
        self.seen_revision = Some(status.devices_revision);
        let live = status.running;
        self.source_meter.target = if live {
            view::meter_target(status.source.peak)
        } else {
            0.0
        };
        for m in self.meters.values_mut() {
            m.target = 0.0;
        }
        if live {
            for o in &status.outputs {
                self.meters.entry(o.id.clone()).or_default().target = view::meter_target(o.peak);
            }
        }
        let changed = self
            .status
            .as_ref()
            .is_none_or(|s| !same_status(s, &status));
        self.status = Some(status);
        if changed {
            self.refresh();
        }
    }

    /// Meters: eased rise, steady fall, by the time since the last frame
    /// (capped, so a panel shown again does not jump).
    fn step_meters(&mut self) {
        let now = Instant::now();
        let dt = self
            .meters_at
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        self.meters_at = Some(now);
        for m in std::iter::once(&mut self.source_meter).chain(self.meters.values_mut()) {
            m.level = view::meter_step(m.level, m.target, dt);
        }
        let level = self.source_meter.level;
        if self.ui.get_source_level() != level {
            self.ui.set_source_level(level);
            self.ui.set_run_level(level);
            self.ui
                .set_source_db(view::format_db(self.lang, view::meter_db(level)).into());
        }
        for (i, id) in self.shown.iter().enumerate() {
            let level = self.meters.get(id).map_or(0.0, |m| m.level);
            if self.levels.row_data(i) != Some(level) {
                self.levels.set_row_data(i, level);
            }
        }
    }

    fn rows(&self) -> Vec<OutputInfo> {
        self.devices
            .as_ref()
            .map(|d| view::output_rows(d, &self.config))
            .unwrap_or_default()
    }

    fn candidates(&self) -> Vec<(OutputInfo, bool)> {
        self.devices
            .as_ref()
            .map(|d| view::candidates(d, &self.config))
            .unwrap_or_default()
    }

    fn output_config(&self, id: &str) -> (f32, bool) {
        self.config
            .outputs
            .iter()
            .find(|o| o.id == id)
            .map_or((1.0, false), |o| (o.fader, o.muted))
    }

    fn device(&self, id: &str) -> Option<&OutputInfo> {
        self.devices
            .as_ref()
            .and_then(|d| d.outputs.iter().find(|o| o.id == id))
    }

    fn name_of(&self, id: &str) -> String {
        self.device(id).map(|o| o.name.clone()).unwrap_or_default()
    }

    /* Actions */

    fn set_enabled(&mut self, id: &str, enabled: bool) {
        let name = self.name_of(id);
        self.config.output_mut(id, &name).enabled = enabled;
        let id = id.to_owned();
        self.worker
            .run(move |s| s.set_output_enabled(&id, &name, enabled));
        self.refresh();
    }

    fn toggle_mute(&mut self, id: &str) {
        let name = self.name_of(id);
        let muted = !self.output_config(id).1;
        self.config.output_mut(id, &name).muted = muted;
        let id = id.to_owned();
        self.worker
            .run(move |s| s.set_output_muted(&id, &name, muted));
        self.refresh();
    }

    /// Moves a fader. While it is dragged (`persist` false) the volume goes
    /// straight to the audio thread, in memory only; the final position is
    /// written to disk.
    fn set_fader(&mut self, id: &str, fader: f32, persist: bool) {
        if self.rename.is_some() {
            self.end_rename(None);
        }
        let fader = fader.clamp(0.0, 1.0);
        let name = self.name_of(id);
        let unchanged = self.output_config(id).0 == fader;
        self.config.output_mut(id, &name).fader = fader;
        if persist {
            let id = id.to_owned();
            self.worker
                .run(move |s| s.set_output_volume(&id, &name, fader, true));
        } else if !unchanged {
            self.state.set_output_volume(id, &name, fader, false);
        }
        if !unchanged {
            self.refresh();
        }
    }

    /// Fades the tile out, then removes the output, so the others close in
    /// after it is gone.
    fn remove_output(&mut self, id: String) {
        if !self.motion() {
            self.set_enabled(&id, false);
            return;
        }
        self.ui.set_leaving_id(id.as_str().into());
        Timer::single_shot(LEAVE, move || {
            with(move |p| {
                p.ui.set_leaving_id("".into());
                p.set_enabled(&id, false);
            })
        });
    }

    /// False when the system asks for less motion.
    fn motion(&self) -> bool {
        !self.ui.global::<Platform>().get_reduced_motion()
    }

    fn choose_source(&mut self, id: String) {
        if id == self.config.source {
            return;
        }
        self.config.source = id.clone();
        self.worker.run(move |s| s.set_source(id));
        self.refresh();
    }

    fn toggle_autostart(&mut self) {
        let wanted = !self.autostart;
        self.autostart = wanted;
        std::thread::spawn(move || {
            let result = crate::autostart::set(wanted);
            let _ = slint::invoke_from_event_loop(move || {
                with(move |p| {
                    match result {
                        Ok(now) => p.autostart = now,
                        Err(e) => {
                            log::warn!("autostart: {e}");
                            p.autostart = !wanted;
                        }
                    }
                    p.refresh();
                })
            });
        });
        self.refresh();
    }

    /* Rename: the name changes in the system, so every application shows it. */

    fn start_rename(&mut self, id: &str) {
        let Some(dev) = self
            .devices
            .as_ref()
            .and_then(|d| d.outputs.iter().find(|o| o.id == id))
            .cloned()
        else {
            return;
        };
        let Some(description) = dev.description.clone() else {
            return;
        };
        self.rename_errors.remove(id);
        // The adapter, such as "Realtek Audio" in "Speakers (Realtek Audio)",
        // is the system's: it stays on the second line.
        self.ui.set_rename_text(description.into());
        self.rename = Some(Rename { id: id.to_owned() });
        self.refresh();
    }

    /// Ends the rename; `text` is the name to save, if any.
    fn end_rename(&mut self, text: Option<String>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        self.refresh();
        let Some(text) = text.map(|t| t.trim().to_owned()) else {
            return;
        };
        let current = self
            .devices
            .as_ref()
            .and_then(|d| d.outputs.iter().find(|o| o.id == rename.id))
            .and_then(|o| o.description.clone());
        if text.is_empty() || Some(&text) == current.as_ref() {
            return;
        }
        let id = rename.id;
        std::thread::spawn(move || {
            let result = audio::rename_output(&id, &text);
            let _ = slint::invoke_from_event_loop(move || {
                with(move |p| {
                    match result {
                        Ok(()) => {
                            p.rename_errors.remove(&id);
                            // The system names it differently now: read the list again.
                            p.load();
                        }
                        Err(e) => {
                            log::warn!("rename: {e}");
                            p.rename_errors
                                .insert(id, p.lang.t("output.renameFailed").to_owned());
                        }
                    }
                    p.refresh();
                })
            });
        });
    }

    /* Popovers */

    fn menu_entries(&self) -> Vec<Entry> {
        let lang = self.lang;
        let mut entries = Vec::new();
        let Some(devices) = &self.devices else {
            return entries;
        };
        let current = &self.config.source;
        if !devices.sources.iter().any(|s| &s.id == current) {
            entries.push(Entry {
                id: Some(current.clone()),
                label: lang.t("source.disconnected").to_owned(),
                checked: true,
            });
        }
        let groups = [
            (SourceKind::Desktop, None),
            (SourceKind::Loopback, Some("source.group.output")),
            (SourceKind::Capture, Some("source.group.input")),
        ];
        for (kind, header) in groups {
            let items: Vec<_> = devices.sources.iter().filter(|s| s.kind == kind).collect();
            if items.is_empty() {
                continue;
            }
            if let Some(h) = header {
                entries.push(Entry {
                    id: None,
                    label: lang.t(h).to_owned(),
                    checked: false,
                });
            }
            for s in items {
                entries.push(Entry {
                    id: Some(s.id.clone()),
                    label: view::source_name(lang, s),
                    checked: &s.id == current,
                });
            }
        }
        entries
    }

    /// Which items of the open popover can be highlighted and chosen.
    fn selectable(&self) -> Vec<bool> {
        match &self.popover {
            None => Vec::new(),
            Some(Popover::Source) => self.menu_entries().iter().map(|e| e.id.is_some()).collect(),
            Some(Popover::Add) => self.candidates().iter().map(|(_, ok)| *ok).collect(),
            Some(Popover::More) => {
                let update = self.state.update_ready.lock().is_some();
                vec![true, true, update, true]
            }
            Some(Popover::Context(id)) => {
                let rename = self.device(id).is_some_and(|d| d.description.is_some());
                vec![true, rename, true]
            }
        }
    }

    fn open(&mut self, popover: Popover) {
        if self.rename.is_some() {
            self.end_rename(None);
        }
        // The source menu opens on the current source; the others open with
        // nothing highlighted until the keys or the pointer move.
        self.index = match popover {
            Popover::Source => {
                let entries = self.menu_entries();
                entries
                    .iter()
                    .position(|e| e.checked)
                    .or_else(|| entries.iter().position(|e| e.id.is_some()))
            }
            _ => None,
        };
        self.popover = Some(popover);
        self.refresh();
    }

    fn close(&mut self) {
        if self.popover.take().is_some() {
            self.index = None;
            self.refresh();
            self.ui.invoke_take_focus();
        }
    }

    fn move_highlight(&mut self, delta: i32) {
        let selectable = self.selectable();
        let items: Vec<usize> = (0..selectable.len()).filter(|&i| selectable[i]).collect();
        let Some(last) = items.len().checked_sub(1) else {
            return;
        };
        let next = match self
            .index
            .and_then(|at| items.iter().position(|&i| i == at))
        {
            Some(pos) => (pos as i64 + i64::from(delta)).clamp(0, last as i64) as usize,
            None if delta > 0 => 0,
            None => last,
        };
        self.index = Some(items[next]);
        self.ui.set_popover_index(items[next] as i32);
    }

    fn choose(&mut self, index: usize) {
        let Some(popover) = self.popover.clone() else {
            return;
        };
        if self.selectable().get(index) != Some(&true) {
            return;
        }
        match popover {
            Popover::Source => {
                let id = self
                    .menu_entries()
                    .into_iter()
                    .nth(index)
                    .and_then(|e| e.id);
                self.close();
                if let Some(id) = id {
                    self.choose_source(id);
                }
            }
            Popover::Add => {
                let id = self.candidates().get(index).map(|(o, _)| o.id.clone());
                self.close();
                if let Some(id) = id {
                    self.set_enabled(&id, true);
                }
            }
            Popover::More => match index {
                MORE_AUTOSTART => {
                    // The menu stays open to show the switch move.
                    self.index = Some(index);
                    self.toggle_autostart();
                }
                MORE_RESTART => {
                    self.close();
                    Timer::single_shot(Duration::ZERO, super::restart_audio);
                }
                MORE_VERSION => {
                    self.close();
                    Timer::single_shot(Duration::ZERO, relaunch);
                }
                MORE_QUIT => {
                    self.close();
                    Timer::single_shot(Duration::ZERO, super::quit);
                }
                _ => {}
            },
            Popover::Context(id) => {
                self.close();
                match index {
                    CONTEXT_MUTE => self.toggle_mute(&id),
                    CONTEXT_RENAME => self.start_rename(&id),
                    CONTEXT_REMOVE => self.remove_output(id),
                    _ => {}
                }
            }
        }
    }

    /* Display */

    /// Hands the window everything it shows.
    pub fn refresh(&mut self) {
        let lang = self.lang;
        let rows = self.rows();
        let (active, _) = self
            .devices
            .as_ref()
            .map(|_| view::split_outputs(&rows, &self.config))
            .unwrap_or_default();
        let status = self.status.clone();
        let live = status.as_ref().filter(|s| s.running);
        let (run_text, run_tone) = view::run_state(lang, live, &rows);
        let ui = self.ui.clone_strong();
        ui.set_run_text(run_text.into());
        ui.set_run_tone(match run_tone {
            Tone::On => 0,
            Tone::Muted => 1,
            Tone::Error => 2,
        });
        ui.set_update_ready(self.state.update_ready.lock().is_some());

        // Source.
        let entries = self.menu_entries();
        let label = entries
            .iter()
            .find(|e| e.checked)
            .map(|e| e.label.clone())
            .unwrap_or_default();
        ui.set_source_label(label.into());
        let source_failed = live.is_some_and(|s| s.source.state == audio::NodeState::Error);
        let source_error = live
            .filter(|_| source_failed)
            .map(|s| view::retrying(lang, s.source.message.as_ref()))
            .unwrap_or_default();
        ui.set_source_error(source_error.into());
        ui.set_source_live(live.is_some() && !source_failed);
        ui.set_source_db(view::format_db(lang, view::meter_db(self.source_meter.level)).into());

        // One tile per output.
        let statuses: HashMap<&str, &audio::OutputStatus> = live
            .map(|s| s.outputs.iter().map(|o| (o.id.as_str(), o)).collect())
            .unwrap_or_default();
        let mut tiles = Vec::with_capacity(active.len());
        for dev in &active {
            let (fader, muted) = self.output_config(&dev.id);
            let state =
                view::output_state(lang, statuses.get(dev.id.as_str()).copied(), true, muted);
            let (name, adapter) = view::tile_lines(lang, dev);
            let rename_error = self.rename_errors.get(&dev.id).cloned();
            let (note, note_error) = match (&rename_error, state.tone) {
                (Some(e), _) => (e.clone(), true),
                (None, Tone::Error) => (lang.t("output.reconnecting").to_owned(), false),
                (None, _) => (adapter, false),
            };
            let detail = [rename_error, Some(state.detail)]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            tiles.push(OutputTile {
                id: dev.id.as_str().into(),
                name: name.into(),
                note: note.into(),
                note_error,
                state: state.label.into(),
                tone: match state.tone {
                    Tone::On => 0,
                    Tone::Muted => 1,
                    Tone::Error => 2,
                },
                glyph: match view::device_kind(&dev.name) {
                    DeviceKind::Speaker => 0,
                    DeviceKind::Headphones => 1,
                    DeviceKind::Cable => 2,
                    DeviceKind::Display => 3,
                },
                fader,
                muted,
                value: view::value_text(lang, fader).into(),
                db: view::fader_db(lang, fader).into(),
                detail: detail.into(),
                can_rename: dev.description.is_some(),
            });
        }
        self.shown = active.iter().map(|d| d.id.clone()).collect();
        sync_keyed(&self.outputs, tiles, |t| t.id.clone());
        let levels: Vec<f32> = self
            .shown
            .iter()
            .map(|id| self.meters.get(id).map_or(0.0, |m| m.level))
            .collect();
        sync(&self.levels, levels);
        ui.set_renaming_id(
            self.rename
                .as_ref()
                .map_or(SharedString::new(), |r| r.id.as_str().into()),
        );

        // Add output.
        let candidates = self.candidates();
        let addable = candidates.iter().filter(|(_, ok)| *ok).count();
        let available = if self.devices.is_none() {
            lang.t("outputs.searching").to_owned()
        } else if addable == 0 {
            lang.t("outputs.noneAvailable").to_owned()
        } else {
            lang.plural("outputs.available", addable, &[])
        };
        ui.set_available(available.into());
        sync(
            &self.candidates,
            candidates
                .iter()
                .map(|(dev, ok)| {
                    let (name, adapter) = view::tile_lines(lang, dev);
                    Candidate {
                        id: dev.id.as_str().into(),
                        name: name.into(),
                        note: if *ok {
                            adapter
                        } else {
                            lang.t("output.sourceDevice").to_owned()
                        }
                        .into(),
                        disabled: !ok,
                    }
                })
                .collect(),
        );

        // Source menu.
        sync(
            &self.sources,
            entries
                .into_iter()
                .map(|e| MenuEntry {
                    header: e.id.is_none(),
                    id: e.id.unwrap_or_default().into(),
                    label: e.label.into(),
                    checked: e.checked,
                })
                .collect(),
        );

        // Context menu.
        if let Some(Popover::Context(id)) = &self.popover {
            ui.set_context_muted(self.output_config(id).1);
            ui.set_context_can_rename(self.device(id).is_some_and(|d| d.description.is_some()));
        }
        ui.set_popover(self.popover.as_ref().map_or(0, Popover::code));
        ui.set_popover_index(self.index.map_or(-1, |i| i as i32));
        ui.set_autostart(self.autostart);

        // The window follows its content. It grows at once, but shrinks
        // only once the tiles have closed in, so none is cut off on the way.
        let height = ui.get_fit_height();
        if height != self.height {
            let shrinking = height < self.height && self.motion();
            ui.set_hold_height(if shrinking {
                ui.get_panel_height()
            } else {
                0.0
            });
            self.height = height;
            self.holds += 1;
            if shrinking {
                let holds = self.holds;
                Timer::single_shot(GLIDE, move || {
                    with(move |p| {
                        if p.holds == holds {
                            p.ui.set_hold_height(0.0);
                            super::panel_resized();
                        }
                    })
                });
            } else {
                Timer::single_shot(Duration::ZERO, super::panel_resized);
            }
        }
    }
}

/// Puts `rows` in `model`, touching only the rows that changed, so the
/// elements on screen (and the focus inside them) stay where they are.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

/// [`sync`] for rows with an identity: a row added or removed is inserted or
/// removed alone, so the others keep their elements (and their animations)
/// rather than being drawn anew.
fn sync_keyed<T: Clone + PartialEq + 'static>(
    model: &VecModel<T>,
    rows: Vec<T>,
    key: impl Fn(&T) -> SharedString,
) {
    let wanted: Vec<SharedString> = rows.iter().map(&key).collect();
    let mut i = 0;
    while i < model.row_count() {
        match model.row_data(i) {
            Some(row) if wanted.contains(&key(&row)) => i += 1,
            _ => {
                model.remove(i);
            }
        }
    }
    let count = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        match model.row_data(i) {
            Some(old) if key(&old) == key(&row) => {
                if old != row {
                    model.set_row_data(i, row);
                }
            }
            _ => model.insert(i, row),
        }
    }
    // Rows that changed places leave their old copies at the end.
    while model.row_count() > count {
        model.remove(count);
    }
}

/// Whether two readings of the engine show the same thing, peaks aside.
fn same_status(a: &Status, b: &Status) -> bool {
    a.running == b.running
        && a.source.state == b.source.state
        && a.source.message == b.source.message
        && a.outputs.len() == b.outputs.len()
        && a.outputs
            .iter()
            .zip(&b.outputs)
            .all(|(x, y)| x.id == y.id && x.state == y.state && x.message == y.message)
}
