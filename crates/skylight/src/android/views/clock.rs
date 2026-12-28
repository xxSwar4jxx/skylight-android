//! Local time as the phone is set to show it.

use std::ffi::CString;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Cached<T> {
    value: T,
    at: Instant,
}

static TWELVE: Mutex<Option<Cached<bool>>> = Mutex::new(None);
static FIRST: Mutex<Option<Cached<usize>>> = Mutex::new(None);
const FRESH: Duration = Duration::from_secs(2);

fn twelve_hours() -> bool {
    let mut slot = TWELVE.lock().unwrap();
    if let Some(cached) = slot.as_ref() {
        if cached.at.elapsed() < FRESH {
            return cached.value;
        }
    }
    let value = crate::bridge::ask("hours", "") == "12";
    *slot = Some(Cached { value, at: Instant::now() });
    value
}

fn format(at: i64, shape: &str) -> String {
    let Ok(shape) = CString::new(shape) else { return String::new() };
    let (time, mut local) = (at as libc::time_t, unsafe { std::mem::zeroed::<libc::tm>() });
    let mut text = [0u8; 40];
    unsafe {
        if libc::localtime_r(&time, &mut local).is_null() {
            return String::new();
        }
        let len = libc::strftime(text.as_mut_ptr().cast(), text.len(), shape.as_ptr(), &local);
        String::from_utf8_lossy(&text[..len]).trim().into()
    }
}

fn local_parts(at: i64) -> (i32, i32, i32) {
    let (time, mut local) = (at as libc::time_t, unsafe { std::mem::zeroed::<libc::tm>() });
    unsafe {
        if libc::localtime_r(&time, &mut local).is_null() {
            return (0, 0, 0);
        }
    }
    (local.tm_mon + 1, local.tm_mday, local.tm_wday)
}

/// The local date, to tell one day from the next.
pub(super) fn day(at: i64) -> String {
    format(at, "%Y-%m-%d")
}

/// The local date and time, such as 2026-12-31 09:05.
pub(super) fn stamp(at: i64) -> String {
    format(at, "%Y-%m-%d %H:%M")
}

/// The day a week begins on, counted from Sunday.
pub(super) fn first_day() -> usize {
    let mut slot = FIRST.lock().unwrap();
    if let Some(cached) = slot.as_ref() {
        if cached.at.elapsed() < FRESH {
            return cached.value;
        }
    }
    // Monday where nothing tells, as in most of the world.
    let value = crate::bridge::ask("week", "").parse().ok().filter(|d| *d < 7).unwrap_or(1);
    *slot = Some(Cached { value, at: Instant::now() });
    value
}

/// The weekday and the day of the month.
pub(super) fn date(at: i64) -> String {
    let lang = crate::i18n::current();
    if lang.has_custom_date() {
        let (month, day, wday) = local_parts(at);
        if let Some(custom) = crate::i18n::format_date(lang, wday as usize, day as u32, month as u32) {
            return custom;
        }
    }
    format(at, "%a %-d")
}

/// Local clock time, with the weekday when it is not soon.
pub(super) fn moment(at: i64, now: i64) -> String {
    let lang = crate::i18n::current();
    let time = format(at, if twelve_hours() { "%l:%M %p" } else { "%H:%M" });
    // strftime runs in the C locale here, so let the language file localize AM/PM and weekdays.
    let time = crate::i18n::apply_meridiem(lang, &time);
    if at - now < 20 * 3600 {
        return time;
    }
    if let Some(custom) = crate::i18n::format_moment(lang, local_parts(at).2 as usize, &time) {
        return custom;
    }
    format!("{} {time}", format(at, "%a"))
}
