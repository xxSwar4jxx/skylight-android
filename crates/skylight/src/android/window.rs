//! The window of the island on Android: one that lies over the apps. It is only
//! as large as what shows, as it takes every touch that lands on it.

use crate::bridge::ask;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::{Error, Result};

/// Canvas in DIPs, large enough for an open card with the gear beside it. On a
/// phone held upright its ends are off the screen, and there is no gear.
pub const CANVAS: (f32, f32) = (476.0, 400.0);
pub use crate::geom::Display;
use crate::geom::{beat, REACH, TOP};
/// Part of the top that brings a hidden island back, in DIPs.
const CALL: (f32, f32) = (150.0, 12.0);

/// Height in DIPs from the top of the window to the bottom of the screen.
static SPACE: AtomicU32 = AtomicU32::new(640);

/// Tallest an island may get: down to the bottom of the screen, with some air.
pub fn tallest(_: f32) -> f32 {
    (SPACE.load(Relaxed) as f32 - TOP - 24.0).max(220.0)
}

/// An app is open, and not the home screen.
static COVERED: AtomicBool = AtomicBool::new(false);

pub fn cover(on: bool) {
    COVERED.store(on, Relaxed);
}

static DISPLAY: Mutex<Display> =
    Mutex::new(Display { size: (1080, 2400), density: 2.625, status: 63, hole: (0, 0, 0), over: false, rate: 60.0, narrow: 411.0, zoom: 1.0 });

/// Notes what the screen is like now. True if that is new.
pub fn display(now: Display) -> bool {
    std::mem::replace(&mut *DISPLAY.lock().unwrap(), now) != now
}

fn screen() -> Display {
    *DISPLAY.lock().unwrap()
}

/// As in Windows, from which the shared code knows it. In pixels, from the
/// top left of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub struct Windows {
    /// Other systems have a number for the window here.
    pub input: u32,
    pub scale: f32,
    /// Height of the canvas now, in DIPs. Grows only for a tall view.
    pub room: f32,
    /// Hangs from the edge of the screen.
    notch: bool,
    shown: Cell<bool>,
    /// Takes touches. If not, only the part that calls the island does.
    listening: Cell<bool>,
    /// Part that takes touches, in pixels of the window.
    area: Cell<(i32, i32, i32, i32)>,
}

impl Windows {
    pub fn create() -> Result<Self> {
        let screen = screen();
        if screen.size.0 <= 0 || screen.size.1 <= 0 {
            return Err(Error::new("no screen"));
        }
        let me = Self {
            input: 0, scale: screen.scale(), room: CANVAS.1, notch: false,
            shown: Cell::new(true), listening: Cell::new(true), area: Cell::default(),
        };
        me.place()?;
        Ok(me)
    }

    /// Time between two pictures. A display of 120 or 144 Hz gets every second
    /// one: more takes too much of the battery for what it adds.
    pub fn frame(&self) -> std::time::Duration {
        std::time::Duration::from_secs_f32(1.0 / beat(screen().rate))
    }

    /// Whether the gear has room beside an open card.
    pub fn gear_fits(&self) -> bool {
        screen().wide() >= CANVAS.0
    }

    /// How much of the canvas is on the screen, in DIPs.
    pub fn usable(&self) -> f32 {
        (screen().wide() - 8.0).min(CANVAS.0)
    }

    /// Current scale of the screen.
    pub fn real_scale(&self) -> f32 {
        screen().scale()
    }

    /// A floating island covers the camera. One that hangs from the edge goes
    /// around it.
    pub fn camera(&self) -> Option<crate::views::Camera> {
        screen().camera().filter(|_| self.notch)
    }

    /// Whether there is a camera that it could go around.
    pub fn has_camera(&self) -> bool {
        screen().camera().is_some()
    }

    pub fn top(&self) -> f32 {
        if self.notch { 0.0 } else { TOP }
    }

    /// Where the window starts, from the top of the screen in pixels.
    pub fn down(&self) -> i32 {
        screen().down(self.notch)
    }

    /// Changes between floating and hanging from the edge.
    pub fn hang(&mut self, notch: bool) -> Result<()> {
        self.notch = notch;
        self.place()
    }

    /// Part of the canvas in pixels on the screen, `height` in DIPs.
    pub fn on_screen(&self, left: f32, width: f32, height: f32) -> RECT {
        let (x, y) = (self.origin() + self.px(left), self.px(self.top()) + self.down());
        RECT { left: x, top: y, right: x + self.px(width), bottom: y + self.px(height) }
    }

    /// The user lets it know which app is open.
    pub fn hears_apps(&self) -> bool {
        ask("hears", "") == "yes"
    }

    /// An app is open. Always false without the permission to know that.
    pub fn covered(&self, _: RECT) -> bool {
        COVERED.load(Relaxed)
    }

    /// Left end of the canvas on the screen.
    pub fn origin(&self) -> i32 {
        (screen().size.0 - self.px(CANVAS.0)) / 2
    }

    pub fn px(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }

    /// Size of the canvas in pixels, with the air above it.
    pub fn size(&self) -> (u16, u16) {
        (self.px(CANVAS.0) as u16, self.px(self.room + self.top()) as u16)
    }

    /// The window follows with the next picture.
    pub fn place(&self) -> Result<()> {
        SPACE.store(((screen().size.1 - self.down()) as f32 / self.scale) as u32, Relaxed);
        Ok(())
    }

    /// Takes touches over `width` x `height` DIPs starting at canvas x `left`.
    pub fn fit_input(&self, left: f32, width: f32, height: f32, _: bool) -> Result<()> {
        let height = if height > 0.0 { self.px(height) } else { 0 };
        self.area.set((self.px(left), self.px(self.top()), self.px(width.max(0.0)), height));
        Ok(())
    }

    pub fn listen(&self, on: bool) {
        self.listening.set(on);
    }

    /// The part that takes touches: x, y, width and height.
    pub fn area(&self) -> (i32, i32, i32, i32) {
        self.area.get()
    }

    /// What the window covers when nothing of the island shows: a thin strip that
    /// brings it back.
    pub fn strip(&self) -> (i32, i32, i32, i32) {
        let left = self.px((CANVAS.0 - CALL.0) / 2.0);
        // The status bar takes the touches on what lies in it.
        let below = if screen().over || self.notch { 0.0 } else { REACH };
        (left, 0, left + self.px(CALL.0), self.px(self.top() + CALL.1 + below))
    }

    pub fn shown(&self) -> bool {
        self.shown.get()
    }

    /// Android would take away the whole picture.
    pub fn private(&self, _: bool) {}

    pub fn show(&self, show: bool) {
        self.shown.set(show);
    }

    /// True while the user is in the settings.
    pub fn in_front(&self) -> bool {
        ask("front", "") == "yes"
    }
}

/// Text on the clipboard. Android gives it only to an app that has the keyboard.
pub fn clipboard(_: u32) -> Option<String> {
    Some(ask("clipboard", "")).filter(|t| !t.is_empty())
}

pub fn copy(_: u32, text: &str) {
    ask("copy", text);
}
