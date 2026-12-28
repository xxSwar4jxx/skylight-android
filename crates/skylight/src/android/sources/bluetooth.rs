//! Android tells when a device connects or leaves, and its battery level.

use super::{Battery, Device, Kind, Told};
use crate::sources::{post, Event};
use serde_json::Value;
use std::sync::Mutex;
use std::time::Instant;

static TOLD: Mutex<Option<Told>> = Mutex::new(None);

/// Android starts telling by itself.
pub fn start() {}

pub fn told(news: &Value) {
    let number = |key: &str| news[key].as_i64().unwrap_or(-1) as i32;
    let Some(name) = news["name"].as_str().filter(|n| !n.is_empty()) else { return };
    let (class, on) = (number("class"), news["on"].as_bool().unwrap_or(false));
    let kind = if class < 0 { Kind::Other } else { Kind::classic(class >> 8 & 0x1f, class >> 2 & 0x3f) }.named(name);
    let mut device = Device::new(name.into(), kind, None, on);
    super::here(&device);
    let battery = u8::try_from(number("battery")).ok().filter(|level| *level <= 100);
    if let Some(level) = battery {
        device.battery = Battery::of(level);
    }
    let fresh = TOLD.lock().unwrap().get_or_insert_default().news(name, kind, on, Instant::now());
    // Connect and leave go through the usual quiet period. A level alone only
    // updates a card that is already up.
    if fresh || battery.is_some() {
        post(Event::Device(device));
    }
}
