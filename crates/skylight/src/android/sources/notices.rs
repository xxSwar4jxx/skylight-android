//! Notifications, which Android passes on once the user gave access to them.
//! Nothing is answered or changed; the phone shows them as before.

use super::{chat, message, picked, Notice, Notices};
use crate::bridge::{ask, picture};
use crate::sources::media::art;
use crate::sources::{post, Event};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static MINE: OnceLock<(Notices, u32)> = OnceLock::new();
/// Package to the name the settings show.
static LABELS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

impl Notices {
    /// `side` is the icon size to decode, in pixels.
    pub fn start(allowed: Vec<String>, side: u32) -> Self {
        let me = Self::default();
        me.allow(allowed);
        let _ = MINE.set((me.clone(), side));
        // Packages of the apps with a notification now, to choose from.
        seen(&ask("notices", ""));
        migrate(&me);
        me
    }
}

fn labels() -> std::sync::MutexGuard<'static, Option<HashMap<String, String>>> {
    LABELS.lock().unwrap()
}

fn remember(id: &str, name: &str) {
    labels().get_or_insert_default().insert(id.into(), name.into());
}

fn shown(id: &str) -> String {
    labels().as_ref().and_then(|all| all.get(id).cloned()).unwrap_or_else(|| id.into())
}

/// The name on the screen, or the package if that is all there is.
pub fn label(id: &str) -> String {
    shown(id)
}

/// Old settings stored the name on the screen. Turn those into packages.
fn migrate(notices: &Notices) {
    let Some(map) = labels().clone() else { return };
    let mut s = notices.0 .0.lock().unwrap();
    let mut next = Vec::new();
    for one in s.allowed.drain(..) {
        if one.contains('.') {
            next.push(one);
            continue;
        }
        if let Some((id, _)) = map.iter().find(|(_, name)| name.eq_ignore_ascii_case(&one)) {
            next.push(id.clone());
        } else {
            next.push(one);
        }
    }
    s.allowed = next;
}

/// Packages and names of apps that have a notification, one on each line.
pub fn seen(names: &str) {
    let Some((shared, _)) = MINE.get() else { return };
    let mut s = shared.0 .0.lock().unwrap();
    for line in names.lines() {
        let (id, name) = line.split_once('\t').unwrap_or((line, line));
        if id.is_empty() {
            continue;
        }
        remember(id, name);
        if !s.apps.iter().any(|a| a == id) {
            s.apps.push(id.into());
        }
    }
    drop(s);
    migrate(shared);
}

/// Whether this app for messages was not met before. It is noted, so that one
/// the user turned off stays off.
fn first(id: &str) -> bool {
    let file = crate::boot::folder("HOME", "").join("chats-met");
    let met = std::fs::read_to_string(&file).unwrap_or_default();
    !met.lines().any(|l| l == id) && std::fs::write(&file, format!("{met}{id}\n")).is_ok()
}

fn chatty(id: &str, name: &str, flagged: bool) -> bool {
    flagged || chat(id) || chat(name)
}

pub fn told(news: &Value) {
    let Some((shared, side)) = MINE.get() else { return };
    let text = |key: &str| news[key].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let (id, name, title, body) = (text("app"), text("name"), text("title"), text("body"));
    if id.is_empty() || name.is_empty() {
        return;
    }
    remember(&id, &name);
    let flagged = news["chat"].as_bool() == Some(true);
    let wanted = {
        let mut s = shared.0 .0.lock().unwrap();
        s.heard |= chatty(&id, &name, flagged);
        if !s.apps.iter().any(|a| a == &id) {
            s.apps.push(id.clone());
        }
        if flagged && !picked(&s.allowed, &id) && first(&id) {
            s.allowed.push(id.clone());
            post(Event::Chat(id.clone()));
        }
        picked(&s.allowed, &id) || picked(&s.allowed, &name)
    };
    if !wanted || news["quiet"].as_bool() == Some(true) {
        return;
    }
    let icon = picture("icon", &id, *side).map(|p| art(p, *side, true));
    let title = if title.is_empty() { name } else { title };
    let (title, body) = if chatty(&id, &shown(&id), flagged) { message(&[title]).unwrap_or_default() } else { (title, body) };
    post(Event::Notice(Box::new(Notice { id, title, body, icon, round: false })));
}
