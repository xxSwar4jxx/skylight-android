//! The loop that waits for touches, timers and news, and hands pictures to
//! Android.

use super::{with, App, Timer, CALLED};
use crate::config::Hide;
use crate::bridge::{self, ask};
use crate::island::state::View;
use crate::sources::Desktop;
use crate::window::Windows;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use windows::core::{Error, Result};
use windows::Foundation::Numerics::Vector3;
use windows::UI::Composition::{Compositor, ContainerVisual};

/// Fonts every phone has. Inter is built in, so it has no name here.
pub(super) const FONTS: [(&str, Option<&str>); 5] = [
    ("Inter", None),
    ("Roboto", Some("Roboto")),
    ("Noto Sans", Some("Noto Sans")),
    ("Serif", Some("Noto Serif")),
    ("Mono", Some("Droid Sans Mono")),
];
pub(super) const STARTUP: &str = "Start with the device";
pub(super) const LIKE_SYSTEM: &str = "Like the system";
pub(super) const UNANIMATED: &str = "Animations are switched off in the system settings";
/// Frames without a change before looking less often.
const STILL: u32 = 60;
/// A finger that moved this far, in DIPs, does not just press.
const SLOP: f32 = 9.0;
/// Held for this long, it asks for the quick settings.
const LONG: Duration = Duration::from_millis(480);
/// The window gets smaller once what shows has kept its size for this long, as
/// each change of its size can be seen.
const SETTLED: Duration = Duration::from_millis(260);

/// What Android does with a finger, as it numbers it.
const DOWN: i32 = 0;
const UP: i32 = 1;
const MOVE: i32 = 2;
const CANCEL: i32 = 3;
/// Somewhere else on the screen.
const OUTSIDE: i32 = 4;

pub enum Input {
    Touch { settings: bool, what: i32, at: (f32, f32) },
    /// Written on the keyboard, with 8 for each letter taken back.
    Text { settings: bool, typed: String },
    /// The screen turned, or is another one.
    Display,
    /// An app fills the screen, without the status bar.
    Full(bool),
    /// The screen went on or off.
    Screen(bool),
    /// The settings were closed, or are in front again.
    Closed,
    Returned,
    /// The settings have this much room, in dp.
    Room(f32, f32),
    /// The keyboard was put away.
    Unfocused,
    /// Android lost the picture of the settings or of the island.
    Redraw(bool),
    /// An app was opened, or the home screen is back.
    Over(bool),
    Quit,
}

static WAITING: Mutex<VecDeque<Input>> = Mutex::new(VecDeque::new());
/// Set when there is something new.
static BELL: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
static QUIT: AtomicBool = AtomicBool::new(false);
static ASLEEP: AtomicBool = AtomicBool::new(false);

fn ring() {
    *BELL.0.lock().unwrap() = true;
    BELL.1.notify_one();
}

/// From Android, on any thread.
pub fn input(what: Input) {
    let mut all = WAITING.lock().unwrap();
    // Only the last of several moves matters.
    if let (Some(Input::Touch { settings, what: MOVE, at }), Input::Touch { settings: s, what: MOVE, at: to }) = (all.back_mut(), &what) {
        if *settings == *s {
            *at = *to;
            return;
        }
    }
    all.push_back(what);
    drop(all);
    ring();
}

/// The screen is off.
pub(super) fn asleep() -> bool {
    ASLEEP.load(Relaxed)
}

thread_local! {
    /// Where the finger is on the screen.
    static POINTER: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// The keyboard is up for the island.
pub(super) struct Before;

/// What has to live as long as the island does.
pub(super) struct Host {
    c: Compositor,
    root: RefCell<Option<ContainerVisual>>,
    /// Pixels between the top of the window and the canvas.
    top: Cell<f32>,
    timers: RefCell<HashMap<usize, (Duration, Instant)>>,
}

impl Host {
    pub(super) fn show(&self, root: &ContainerVisual) -> Result<()> {
        *self.root.borrow_mut() = Some(root.clone());
        Ok(())
    }

    /// A floating island hangs a little lower than the top of the window.
    fn settle(&self, top: f32) {
        if self.top.replace(top) != top {
            if let Some(root) = self.root.borrow().as_ref() {
                let _ = root.SetOffset(Vector3 { x: 0.0, y: top, z: 0.0 });
            }
        }
    }

    pub(super) fn waker(&self, _: &Windows) -> Box<dyn Fn() + Send + Sync> {
        Box::new(ring)
    }
}

pub(super) fn open() -> Result<(Windows, Compositor, Host)> {
    let compositor = Compositor::new()?;
    let host = Host { c: compositor.clone(), root: RefCell::new(None), top: Cell::new(0.0), timers: RefCell::default() };
    Ok((Windows::create()?, compositor, host))
}

pub(super) fn quit() {
    QUIT.store(true, Relaxed);
    ring();
}

pub(super) fn settings_proc() {}

pub(super) fn pointer() -> Option<(i32, i32)> {
    POINTER.get()
}

/// Only a mouse waits on the edge.
pub(super) fn clicked() -> bool {
    false
}

pub(super) fn watch_leave(_: &Windows) -> Result<()> {
    Ok(())
}

/// The content always moves with the finger.
pub(super) fn touchpad_flipped() -> bool {
    true
}

pub(super) fn animations_on() -> bool {
    ask("animations", "") != "off"
}

impl App {
    pub(super) fn start(&self, timer: Timer, after: Duration) {
        self.host.timers.borrow_mut().insert(timer as usize, (after, Instant::now() + after));
    }

    pub(super) fn stop(&self, timer: Timer) {
        self.host.timers.borrow_mut().remove(&(timer as usize));
    }

    /// Brings up the keyboard while the user writes, and puts it away after.
    pub(super) fn follow_keys(&mut self) {
        let typing = self.typing();
        if typing && self.keys.is_none() {
            self.keys = Some(Before);
            ask("keyboard", "island on");
        } else if !typing && self.keys.take().is_some() {
            ask("keyboard", "island off");
        }
    }

    pub(super) fn desktop(&mut self, news: Desktop) -> Result<()> {
        match news {
            Desktop::Key(id) => self.key(id),
            Desktop::Again => self.open_settings(crate::views::menu::Page::Look),
            Desktop::Power => self.powered(),
            Desktop::Windows => Ok(()),
        }
    }

    /// The island is out of sight, or can be seen again.
    fn sight(&mut self) -> Result<()> {
        self.windows.show(!self.unseen());
        self.follow_music();
        self.look()?;
        self.refresh()
    }

    /// The finger inside the part that takes touches in DIPs, if it is over it.
    pub(super) fn cursor(&self) -> Option<(f32, f32)> {
        let ((x, y), area) = (POINTER.get()?, self.windows.area());
        let (x, y) = (x - self.windows.origin() - area.0, y - self.windows.down() - area.1);
        let inside = x >= 0 && x < area.2 && y >= 0 && y < area.3;
        inside.then_some((x as f32 / self.ui.scale, y as f32 / self.ui.scale))
    }

    /// Canvas pixels to the coordinates the app works in. Notes them as well.
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        POINTER.set(Some((x as i32 + self.windows.origin(), y as i32 + self.windows.down())));
        (x / self.ui.scale - self.start_x, y / self.ui.scale - self.windows.top())
    }

    fn is_open(&self) -> bool {
        matches!(self.state.view(), View::Expanded(_))
    }

    /// Nothing of it shows, so a touch calls it back.
    fn hidden(&self) -> bool {
        self.drawn.2 <= 0.0
    }

    /// The same as waiting with the mouse on the edge of the screen.
    fn call_back(&mut self) -> Result<()> {
        self.state.reveal();
        self.state.peek(true);
        self.start(Timer::Close, CALLED);
        self.refresh()
    }

    /// A slider of the open card is at this place.
    fn slides(&mut self, (x, y): (f32, f32)) -> bool {
        let View::Expanded(kind) = self.state.view() else { return false };
        let (from, below) = (self.inset(kind), self.below());
        self.views.get(kind).is_some_and(|v| v.slides_at(x - from, y - below))
    }

    /// Moves the list under the finger by so many DIPs. False if there is none, or
    /// it is at its end.
    fn scrolls(&mut self, by: f32) -> Result<bool> {
        let View::Expanded(kind) = self.state.view() else { return Ok(false) };
        let top = self.below() + if self.state.peeking() { self.windows.top() } else { 0.0 };
        let Some(at) = self.cursor().map(|(x, y)| (x + self.area.0 - self.start_x, y - top)) else { return Ok(false) };
        // With two sides, the one under the finger scrolls.
        let kind = self.side(at.0).unwrap_or(kind);
        let from = self.inset(kind);
        let view = self.views.get(kind).filter(|a| a.scrolls_at(at.0 - from, at.1));
        view.map_or(Ok(false), |a| a.scroll(&self.ui, -by))
    }

    /// The finger is gone. An open card stays until another place is touched.
    fn lifted(&mut self) -> Result<()> {
        if self.is_open() && self.hover {
            return Ok(());
        }
        POINTER.set(None);
        self.left_island()
    }

    /// Something else on the screen was touched.
    fn elsewhere(&mut self) -> Result<()> {
        POINTER.set(None);
        if self.typing() {
            self.unfocused()?;
        }
        if self.hover || self.is_open() { self.left_island() } else { Ok(()) }
    }

    /// Draws the windows in which something changed.
    fn draw(&mut self, screens: &mut Screens) -> Result<()> {
        let c = &self.host.c;
        self.host.settle(self.windows.px(self.windows.top()) as f32);
        screens.moving = c.advance();
        // What moves quickly may be a little less sharp until it rests.
        let quick = screens.moving && c.lively();
        let zoom = if quick { screens.zoom } else { 1.0 };
        let island = &mut screens.island;
        let size = self.windows.size();
        match self.host.root.borrow().as_ref() {
            Some(root) if self.windows.shown() => {
                if island.stale(size, c.version(root), zoom) {
                    island.draw(c, root, size, zoom, !quick)?;
                    bridge::show(0, &mut island.picture, size, island.place);
                    screens.fresh = true;
                }
            }
            _ => island.same = island.same.saturating_add(1),
        }
        match &self.settings {
            Some(s) => {
                let (f, own) = (&s.frame, &mut screens.settings);
                if own.stale(f.size, c.version(&f.root), zoom) {
                    own.draw(c, &f.root, f.size, zoom, !quick)?;
                    bridge::show(1, &mut own.picture, f.size, own.place);
                    bridge::frame(1, own.drawn, f.size, (0, 0, f.size.0.into(), f.size.1.into()), 0, (0, 0, f.size.0.into(), f.size.1.into()));
                }
            }
            // It is large, and rarely open.
            None if screens.settings.size != (0, 0) => {
                screens.settings = Screen::new()?;
                bridge::clear(1);
            }
            None => {}
        }
        screens.drawn = c.clock();
        Ok(())
    }

    /// Hands the island over with the part of the screen its window covers.
    fn place(&self, screens: &mut Screens) {
        let lit = screens.island.lit;
        let want = if !self.windows.shown() {
            (0, 0, 0, 0)
        } else if lit.2 <= lit.0 || self.hidden() {
            if self.config.edge { self.windows.strip() } else { (0, 0, 0, 0) }
        } else {
            lit
        };
        let size = self.windows.size();
        let full = (i32::from(size.0), i32::from(size.1));
        // Each new size of the window costs Android a new surface, so it is large
        // enough at once for most of what opens.
        let spare = self.windows.px(110.0);
        let area = screens.window.follow(want, spare, full, Instant::now());
        let now = (area, self.windows.down());
        if std::mem::take(&mut screens.fresh) || screens.told != Some(now) {
            screens.told = Some(now);
            bridge::frame(0, screens.island.drawn, size, area, now.1, want);
        }
    }

    /// How often to draw what moves now, in frames of the display.
    fn pace(&self, screens: &Screens, frame: Duration) -> u32 {
        // About thirty a second is plenty for a slow turn, and for snow.
        let calm = (Duration::from_millis(33).as_secs_f32() / frame.as_secs_f32()).round().max(1.0) as u32;
        match (screens.island.same.min(screens.settings.same) > STILL, self.host.c.lively()) {
            // Moving where nobody sees it, until something else happens.
            (true, _) if screens.drawn == self.host.c.clock() => 6,
            (_, false) => calm,
            // A slow phone gets every second picture, and stays quick to touch.
            _ if screens.zoom <= LEAST && screens.cost > frame.mul_f32(1.2) => 2,
            _ => 1,
        }
    }
}

type Box4 = (i32, i32, i32, i32);

/// The part of the canvas that the window covers: left, top, right and bottom.
#[derive(Default)]
struct Cover {
    now: Box4,
    /// What it should get down to, and since when.
    wanted: Option<(Box4, Instant)>,
}

fn holds(a: Box4, b: Box4) -> bool {
    a.0 <= b.0 && a.1 <= b.1 && a.2 >= b.2 && a.3 >= b.3
}

impl Cover {
    /// Grows at once and with some air, for springs that overshoot. Shrinks to
    /// just what shows when that has settled.
    fn follow(&mut self, want: Box4, spare: i32, full: (i32, i32), at: Instant) -> Box4 {
        if want == self.now {
            self.wanted = None;
        } else if want == (0, 0, 0, 0) {
            // There is nothing to see that could jump.
            (self.now, self.wanted) = (want, None);
        } else if !holds(self.now, want) {
            let old = if self.now == (0, 0, 0, 0) { want } else { self.now };
            self.now = (
                old.0.min(want.0 - spare).max(0), old.1.min(want.1 - spare).max(0),
                old.2.max(want.2 + spare).min(full.0), old.3.max(want.3 + spare).min(full.1),
            );
            self.wanted = Some((want, at));
        } else {
            match self.wanted {
                Some((to, since)) if to == want => {
                    if at.duration_since(since) >= SETTLED {
                        (self.now, self.wanted) = (want, None);
                    }
                }
                _ => self.wanted = Some((want, at)),
            }
        }
        self.now
    }

    /// When to look again although nothing changed.
    fn due(&self) -> Option<Instant> {
        self.wanted.map(|w| w.1 + SETTLED)
    }
}

struct Screens {
    island: Screen,
    settings: Screen,
    window: Cover,
    /// The island was drawn again, and Android was not told.
    fresh: bool,
    /// Where the window is, as Android was told last.
    told: Option<(Box4, i32)>,
    moving: bool,
    /// The last change there was when they were drawn.
    drawn: u64,
    /// How long it takes to draw what moves quickly, on average.
    cost: Duration,
    /// How large that is drawn, where 1 is as large as it shows.
    zoom: f32,
}

/// The least of `zoom`.
const LEAST: f32 = 0.55;

/// Draws smaller when it takes too long for the display, and larger again when
/// there is time. Returns the time it should take from now on.
fn paced(zoom: f32, cost: Duration, frame: Duration) -> (f32, Duration) {
    let new = if cost > frame.mul_f32(0.75) {
        (zoom - 0.15).max(LEAST)
    } else if cost < frame.mul_f32(0.35) {
        (zoom + 0.05).min(1.0)
    } else {
        zoom
    };
    (new, cost.mul_f32((new * new) / (zoom * zoom)))
}

/// The last frame of a window.
struct Screen {
    /// To draw into. What was drawn last is with the bridge.
    picture: Pixmap,
    /// Size of the last picture, which part of the canvas it is, and how large.
    drawn: (u32, u32),
    place: Box4,
    zoom: f32,
    /// The part to draw next.
    part: Box4,
    size: (u16, u16),
    /// Draw it, whatever was drawn before.
    again: bool,
    /// Frames in a row in which nothing changed.
    same: u32,
    /// The last change that is on it.
    version: u64,
    /// The part that has something on it.
    lit: Box4,
}

/// The part of a picture that is not empty.
fn lit(picture: &Pixmap) -> Box4 {
    let row = picture.width() as usize * 4;
    let (mut left, mut right, mut top, mut bottom) = (row, 0, None, 0);
    // Four pixels at a time, as most of it is empty.
    let empty = |four: &[u8]| four.try_into().map_or_else(|_| four.iter().all(|v| *v == 0), |four| u128::from_ne_bytes(four) == 0);
    for (y, line) in picture.data().chunks_exact(row).enumerate() {
        let Some(first) = line.chunks(16).position(|four| !empty(four)).map(|i| i * 16) else { continue };
        let first = first + line[first..].iter().position(|v| *v != 0).unwrap_or(0);
        let mut last = row;
        while last >= 16 && empty(&line[last - 16..last]) {
            last -= 16;
        }
        let last = line[..last].iter().rposition(|v| *v != 0).unwrap_or(first);
        (left, right) = (left.min(first / 4), right.max(last / 4 + 1));
        top.get_or_insert(y);
        bottom = y + 1;
    }
    top.map_or((0, 0, 0, 0), |top| (left as i32, top as i32, right as i32, bottom as i32))
}

/// `part` with `air` around it, in steps, so that it does not change with each
/// pixel. Never larger than `full`.
fn around(part: Box4, air: i32, full: Box4) -> Box4 {
    const STEP: i32 = 64;
    let down = |v: i32| (v - air).div_euclid(STEP) * STEP;
    let up = |v: i32| -((-(v + air)).div_euclid(STEP) * STEP);
    (down(part.0).max(0), down(part.1).max(0), up(part.2).min(full.2), up(part.3).min(full.3))
}

fn pixels(b: Box4) -> i64 {
    i64::from((b.2 - b.0).max(0)) * i64::from((b.3 - b.1).max(0))
}

impl Screen {
    fn new() -> Result<Self> {
        let picture = Pixmap::new(1, 1).ok_or_else(|| Error::new("no memory"))?;
        let none = (0, 0, 0, 0);
        Ok(Self {
            picture, drawn: (0, 0), place: none, zoom: 1.0, part: none, size: (0, 0), again: true, same: STILL + 1, version: 0, lit: none,
        })
    }

    /// True if it must be drawn to show `version`.
    fn stale(&mut self, size: (u16, u16), version: u64, zoom: f32) -> bool {
        let new = std::mem::replace(&mut self.version, version) != version;
        self.same = if new { 0 } else { self.same.saturating_add(1) };
        // One that is not sharp yet is drawn once more.
        new || self.again || self.size != size || self.zoom < zoom
    }

    /// Draws the part of the canvas that has something on it, and more only when
    /// that reaches further. While it moves the part does not get smaller.
    fn draw(&mut self, c: &Compositor, root: &ContainerVisual, size: (u16, u16), zoom: f32, rests: bool) -> Result<()> {
        const AIR: i32 = 24;
        let full = (0, 0, i32::from(size.0), i32::from(size.1));
        let mut part = if self.size != size || self.again || pixels(self.part) == 0 { full } else { self.part };
        (self.size, self.again, self.zoom) = (size, false, zoom);
        let lit = loop {
            let long = |from: i32, to: i32| (((to - from) as f32 * zoom).ceil() as u32).max(1);
            let want = (long(part.0, part.2), long(part.1, part.3));
            if (self.picture.width(), self.picture.height()) != want {
                self.picture = Pixmap::new(want.0, want.1).ok_or_else(|| Error::new("window too large"))?;
            } else {
                self.picture.fill(tiny_skia::Color::TRANSPARENT);
            }
            c.render_part(root, &mut self.picture, (part.0 as f32, part.1 as f32), zoom);
            let found = lit(&self.picture);
            if found.2 <= found.0 {
                if part == full {
                    break (0, 0, 0, 0);
                }
                part = full;
                continue;
            }
            // It may go on past an end that is not the end of the canvas.
            let cut = (found.0 == 0 && part.0 > 0) || (found.1 == 0 && part.1 > 0)
                || (found.2 == want.0 as i32 && part.2 < full.2) || (found.3 == want.1 as i32 && part.3 < full.3);
            if cut {
                let more = around(part, (full.2 / 5).max(128), full);
                part = if more == part { full } else { more };
                continue;
            }
            let (least, most) = (|v: i32| (v as f32 / zoom).floor() as i32, |v: i32| (v as f32 / zoom).ceil() as i32);
            break (
                part.0 + least(found.0), part.1 + least(found.1),
                (part.0 + most(found.2)).min(part.2), (part.1 + most(found.3)).min(part.3),
            );
        };
        self.lit = lit;
        self.drawn = (self.picture.width(), self.picture.height());
        let shown = |from: i32, long: u32| from + (long as f32 / zoom).round() as i32;
        self.place = (part.0, part.1, shown(part.0, self.drawn.0), shown(part.1, self.drawn.1));
        self.part = part;
        if rests && lit.2 > lit.0 {
            let less = around(lit, AIR, full);
            if pixels(less) * 4 < pixels(part) * 3 {
                self.part = less;
            }
        }
        Ok(())
    }
}

/// What a finger turned out to do.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Not certain yet.
    Open,
    /// Holds what it pressed, as a mouse would.
    Held,
    /// Moves the list below it up and down.
    Slide,
    /// On the edge while nothing of the island shows. A tap calls it back, and
    /// pulling down is for what Android has there.
    Edge,
    /// Did all it was going to.
    Done,
}

struct Finger {
    settings: bool,
    from: (f32, f32),
    last: (f32, f32),
    since: Instant,
    way: Way,
    /// How quickly it slides, in DIPs a second.
    speed: f32,
    moved: Instant,
}

/// The settings page goes on a little after a quick flick.
struct Glide {
    speed: f32,
    last: Instant,
}

#[derive(Default)]
struct Loop {
    finger: Option<Finger>,
    glide: Option<Glide>,
    /// The keyboard is up for the settings.
    writing: bool,
}

/// How far the wheel turns for one DIP of the settings page.
const TURN: f32 = 1.0 / 0.6;

impl Loop {
    fn input(&mut self, what: Input, screens: &mut Screens) -> Option<Result<()>> {
        match what {
            Input::Touch { settings: false, what, at } => self.island(what, at),
            Input::Touch { settings: true, what, at } => {
                let done = self.settings(what, at);
                self.follow_writing();
                done
            }
            Input::Text { settings: false, typed } => {
                for unit in typed.encode_utf16() {
                    if let Some(Err(e)) = with(|a| if a.typing() { a.typed(unit) } else { Ok(()) }) {
                        return Some(Err(e));
                    }
                }
                None
            }
            Input::Text { settings: true, typed } => {
                for unit in typed.encode_utf16() {
                    let done = with(|a| a.adjust(|s, _| match unit {
                        8 | 13 | 27 => Ok(if s.hears(unit.into()) { s.key(unit.into()) } else { None }),
                        _ => Ok(s.typed(unit)),
                    }));
                    if matches!(done, Some(Err(_))) {
                        return done;
                    }
                }
                self.follow_writing();
                None
            }
            Input::Display => {
                screens.island.again = true;
                with(App::display_changed)
            }
            Input::Full(on) => with(|a| {
                a.fullscreen = on;
                a.sight()
            }),
            Input::Over(on) => {
                crate::window::cover(on);
                with(|a| {
                    a.meet_apps();
                    // An alert stays, but not a card the user is done with.
                    if on && a.config.hide != Hide::Off && a.is_open() && a.state.wanted() && !a.typing() {
                        a.elsewhere()?;
                    }
                    a.look()
                })
            }
            Input::Screen(on) => {
                ASLEEP.store(!on, Relaxed);
                with(|a| {
                    // Nobody finds a card open on the lock screen.
                    if !on && a.is_open() {
                        a.elsewhere()?;
                    }
                    if on {
                        a.start(Timer::Look, Duration::from_millis(1000));
                    } else {
                        a.stop(Timer::Look);
                        a.levels.set(None);
                    }
                    a.sight()
                })
            }
            Input::Closed => {
                (self.writing, self.glide) = (false, None);
                with(|a| if a.settings.is_some() { a.close_settings() } else { Ok(()) })
            }
            Input::Returned => with(App::returned),
            Input::Room(wide, tall) => {
                if !crate::settings::fit((wide, tall)) {
                    return None;
                }
                (self.writing, self.glide, self.finger) = (false, None, None);
                with(App::refit_settings)
            }
            Input::Unfocused => with(App::unfocused),
            Input::Redraw(settings) => {
                if settings { screens.settings.again = true } else { screens.told = None }
                None
            }
            Input::Quit => {
                quit();
                None
            }
        }
    }

    /// A finger on the island. A press is passed on when it is let go, as until
    /// then it may turn into a swipe.
    fn island(&mut self, what: i32, at: (f32, f32)) -> Option<Result<()>> {
        let now = Instant::now();
        match what {
            DOWN => {
                // The cards are only for whoever can unlock the screen.
                let locked = ask("locked", "") == "yes";
                let done = with(|a| {
                    if locked {
                        return Ok(Way::Done);
                    }
                    if a.hidden() {
                        return Ok(Way::Edge);
                    }
                    let (x, y) = a.at(at);
                    a.moved(x, y)?;
                    // It opens when let go, not by itself.
                    a.stop(Timer::Open);
                    Ok(Way::Open)
                })?;
                let way = match done {
                    Ok(way) => way,
                    Err(e) => return Some(Err(e)),
                };
                self.finger = Some(Finger { settings: false, from: at, last: at, since: now, way, speed: 0.0, moved: now });
                None
            }
            OUTSIDE => {
                self.finger = None;
                with(App::elsewhere)
            }
            MOVE => {
                let f = self.finger.as_mut().filter(|f| !f.settings)?;
                with(|a| {
                    let s = a.ui.scale;
                    let by = ((at.0 - f.from.0) / s, (at.1 - f.from.1) / s);
                    // A closed island is part of the edge as well.
                    let edge = f.way == Way::Edge || (f.way == Way::Open && !a.is_open());
                    if edge && by.1 > SLOP && by.1 > by.0.abs() {
                        let known = ask("shade", "") == "yes";
                        if known || f.way == Way::Edge {
                            if !known {
                                a.call_back()?;
                            }
                            f.way = Way::Done;
                            return Ok(());
                        }
                    }
                    if f.way == Way::Open {
                        if by.0.hypot(by.1) < SLOP {
                            return Ok(());
                        }
                        let sideways = by.0.abs() > by.1.abs();
                        let from = a.at(f.from);
                        f.way = if !a.is_open() || (sideways && a.slides(from)) {
                            a.down(from.0, from.1)?;
                            Way::Held
                        } else if !sideways && a.scrolls(by.1)? {
                            Way::Slide
                        } else {
                            // It pulls the island itself, and presses nothing.
                            a.pull = Default::default();
                            a.press = POINTER.get();
                            Way::Held
                        };
                    }
                    let (x, y) = a.at(at);
                    let by = (0.0, (at.1 - f.last.1) / s);
                    f.last = at;
                    match f.way {
                        Way::Held => a.moved(x, y),
                        Way::Slide => a.scrolls(by.1).map(drop),
                        _ => Ok(()),
                    }
                })
            }
            UP | CANCEL => {
                // The last bit of the way counts too, which is most of a quick flick.
                // Android may take away a finger that is pulled down before it says
                // that it moved, and then the notifications are what was wanted.
                let early = matches!(&self.finger, Some(f) if !f.settings && matches!(f.way, Way::Edge | Way::Open));
                if what == UP || early {
                    if let Some(Err(e)) = self.island(MOVE, at) {
                        return Some(Err(e));
                    }
                }
                let f = self.finger.take().filter(|f| !f.settings)?;
                if f.way == Way::Edge {
                    POINTER.set(None);
                    return if what == UP { with(App::call_back) } else { None };
                }
                with(|a| {
                    let (x, y) = a.at(at);
                    match f.way {
                        Way::Open if what == UP => {
                            let from = a.at(f.from);
                            a.down(from.0, from.1)?;
                            a.up(from.0, from.1)?;
                        }
                        Way::Held if what == UP => a.up(x, y)?,
                        Way::Held => {
                            // Android took the finger away, which decides nothing.
                            (a.pressed, a.press) = (false, None);
                            a.relax(0.0)?;
                        }
                        _ => {}
                    }
                    a.lifted()
                })
            }
            _ => None,
        }
    }

    /// A finger on the settings.
    fn settings(&mut self, what: i32, at: (f32, f32)) -> Option<Result<()>> {
        let now = Instant::now();
        let scale = with(|a| a.ui.scale)?;
        let at = (at.0 / scale, at.1 / scale);
        let press = |to: (f32, f32)| with(|a| {
            a.adjust(|s, ui| s.moved(ui, to.0, to.1))?;
            a.adjust(|s, ui| s.down(ui, to.0, to.1))
        });
        match what {
            DOWN => {
                self.glide = None;
                self.finger = Some(Finger { settings: true, from: at, last: at, since: now, way: Way::Open, speed: 0.0, moved: now });
                None
            }
            MOVE => {
                let f = self.finger.as_mut().filter(|f| f.settings)?;
                if f.way == Way::Open {
                    let by = (at.0 - f.from.0, at.1 - f.from.1);
                    if by.0.hypot(by.1) < SLOP {
                        return None;
                    }
                    if by.0.abs() > by.1.abs() {
                        f.way = Way::Held;
                        if let Some(Err(e)) = press(f.from) {
                            return Some(Err(e));
                        }
                    } else {
                        f.way = Way::Slide;
                    }
                }
                let by = at.1 - f.last.1;
                let gap = now.duration_since(f.moved).as_secs_f32().clamp(0.004, 0.1);
                (f.last, f.moved) = (at, now);
                match f.way {
                    Way::Held => with(|a| a.adjust(|s, ui| s.moved(ui, at.0, at.1))),
                    Way::Slide => {
                        f.speed = f.speed * 0.6 + by / gap * 0.4;
                        turn(by)
                    }
                    _ => None,
                }
            }
            UP | CANCEL => {
                let f = self.finger.take().filter(|f| f.settings)?;
                let up = || with(|a| {
                    a.adjust(|s, ui| s.up(ui, at.0))?;
                    a.adjust(|s, ui| s.left(ui).map(|_| None))
                });
                match f.way {
                    Way::Open if what == UP => {
                        if let Some(Err(e)) = press(f.from) {
                            return Some(Err(e));
                        }
                        up()
                    }
                    Way::Held => up(),
                    Way::Slide => {
                        let quick = f.speed.abs() > 120.0 && now.duration_since(f.moved) < Duration::from_millis(60);
                        self.glide = quick.then_some(Glide { speed: f.speed, last: now });
                        None
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The keyboard comes with a field to write in, and goes with it.
    fn follow_writing(&mut self) {
        let on = with(|a| a.settings.as_ref().is_some_and(|s| s.writes())).unwrap_or(false);
        if std::mem::replace(&mut self.writing, on) != on {
            ask("keyboard", if on { "settings on" } else { "settings off" });
        }
    }

    /// What happens only because time goes by.
    fn time(&mut self) -> Option<Result<()>> {
        let now = Instant::now();
        if let Some(f) = self.finger.as_mut().filter(|f| !f.settings && f.way == Way::Open && now.duration_since(f.since) >= LONG) {
            f.way = Way::Done;
            ask("tick", "");
            return with(App::settings);
        }
        let glide = self.glide.as_mut()?;
        let gap = now.duration_since(glide.last).as_secs_f32().min(0.05);
        if gap < 0.01 {
            return None;
        }
        glide.last = now;
        let by = glide.speed * gap;
        glide.speed *= (-gap * 4.2).exp();
        if glide.speed.abs() < 24.0 {
            self.glide = None;
        }
        turn(by)
    }

    /// When `time` has something to do.
    fn due(&self) -> Option<Instant> {
        let press = self.finger.as_ref().filter(|f| !f.settings && f.way == Way::Open).map(|f| f.since + LONG);
        let glide = self.glide.as_ref().map(|g| g.last + Duration::from_millis(16));
        press.into_iter().chain(glide).min()
    }
}

/// Moves the page of the settings by so many DIPs.
fn turn(by: f32) -> Option<Result<()>> {
    // A turn as long as that of a wheel would glide by itself.
    let mut left = by * TURN;
    while left != 0.0 {
        let part = left.clamp(-59.0, 59.0);
        left -= part;
        if let Some(Err(e)) = with(|a| a.adjust(|s, ui| s.wheel(ui, part).map(|_| None))) {
            return Some(Err(e));
        }
    }
    None
}

fn report(done: Option<Result<()>>) {
    if let Some(Err(e)) = done {
        bridge::log(&format!("{e}"));
    }
}

pub(super) fn listen() -> Result<()> {
    let mut screens = Screens {
        island: Screen::new()?, settings: Screen::new()?, window: Cover::default(), fresh: false, told: None, moving: false, drawn: 0, cost: Duration::ZERO, zoom: 1.0,
    };
    let mut state = Loop::default();
    // When the next picture of a running animation is due, and when the last was.
    let mut due_at = Instant::now();
    let mut last = due_at;
    while !QUIT.load(Relaxed) {
        *BELL.0.lock().unwrap() = false;
        let frame = with(|a| a.windows.frame()).unwrap_or(Duration::from_millis(16));
        loop {
            let Some(what) = WAITING.lock().unwrap().pop_front() else { break };
            report(state.input(what, &mut screens));
        }
        report(state.time());
        report(with(App::drain));
        // Timers that are due go again after the same time until stopped.
        let now = Instant::now();
        let due = with(|a| {
            let mut timers = a.host.timers.borrow_mut();
            let due: Vec<usize> = timers.iter().filter(|(_, t)| t.1 <= now).map(|(id, _)| *id).collect();
            for id in &due {
                if let Some(t) = timers.get_mut(id) {
                    t.1 = now + t.0;
                }
            }
            due
        });
        for id in due.into_iter().flatten() {
            report(with(|a| a.timer(id)));
        }
        // An animation is drawn once for each picture of the display. Something
        // quicker may have begun since the beat was set.
        if due_at > last + frame && with(|a| a.pace(&screens, frame)) == Some(1) {
            due_at = last + frame;
        }
        if asleep() {
            screens.moving = false;
        } else if !screens.moving || Instant::now() >= due_at {
            let from = Instant::now();
            report(with(|a| a.draw(&mut screens)));
            last = Instant::now();
            if screens.moving && with(|a| a.host.c.lively()) == Some(true) {
                screens.cost = screens.cost.mul_f32(0.7) + (last - from).mul_f32(0.3);
                (screens.zoom, screens.cost) = paced(screens.zoom, screens.cost, frame);
            }
            let pace = frame * with(|a| a.pace(&screens, frame)).unwrap_or(1);
            // Keeps an even beat, without rushing to catch up after a gap.
            due_at = (due_at + pace).max(last + pace / 2);
        }
        with(|a| a.place(&mut screens));
        let next = with(|a| a.host.timers.borrow().values().map(|t| t.1).min()).flatten();
        let next = next.into_iter().chain((!asleep() && screens.moving).then_some(due_at)).chain(state.due()).chain(screens.window.due()).min();
        let rung = BELL.0.lock().unwrap();
        if !*rung {
            let wait = next.map_or(Duration::from_secs(60), |t| t.saturating_duration_since(Instant::now()));
            drop(BELL.1.wait_timeout(rung, wait));
        }
    }
    Ok(())
}
