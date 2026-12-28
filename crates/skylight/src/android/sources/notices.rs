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
/// Package to `(name shown in settings, confirmed unique among installed launcher apps)`.
static LABELS: Mutex<Option<HashMap<String, (String, bool)>>> = Mutex::new(None);

impl Notices {
    /// `side` is the icon size to decode, in pixels.
    pub fn start(allowed: Vec<String>, side: u32) -> Self {
        let me = Self::default();
        me.allow(allowed);
        let _ = MINE.set((me.clone(), side));
        // Packages of the apps with a notification now, to choose from.
        seen(&ask("notices", ""));
        me
    }
}

fn labels() -> std::sync::MutexGuard<'static, Option<HashMap<String, (String, bool)>>> {
    LABELS.lock().unwrap()
}

fn remember(id: &str, name: &str, unique: Option<bool>) {
    let mut guard = labels();
    let map = guard.get_or_insert_default();
    let known_unique = match unique {
        Some(flag) => flag,
        None => map.get(id).is_some_and(|(_, flag)| *flag),
    };
    map.insert(id.into(), (name.into(), known_unique));
}

fn shown(id: &str) -> String {
    labels().as_ref().and_then(|all| all.get(id).map(|(name, _)| name.clone())).unwrap_or_else(|| id.into())
}

/// The name on the screen, or the package if that is all there is.
pub fn label(id: &str) -> String {
    shown(id)
}

/// Finds legacy display-name entries that unambiguously resolve to a known package ID.
fn resolve_moves(allowed: &[String], map: &HashMap<String, (String, bool)>) -> Vec<(String, String)> {
    let mut by_name: HashMap<String, Vec<(&str, bool)>> = HashMap::new();
    for (id, (name, unique)) in map {
        by_name.entry(name.to_lowercase()).or_default().push((id.as_str(), *unique));
    }
    let mut moves = Vec::new();
    for one in allowed {
        // Known package keys stay as they are, even if they resemble a label.
        if map.contains_key(one) {
            continue;
        }
        let Some(matches) = by_name.get(&one.to_lowercase()) else { continue };
        // Migrate only when a single package matches both observed notifications and launcher apps.
        if let [(id, true)] = matches.as_slice() {
            if !moves.iter().any(|(old, _)| old == one) {
                moves.push((one.clone(), (*id).into()));
            }
        }
    }
    moves
}

/// Applies migrated `(old_label, package_id)` pairs to `allowed`, deduplicating results.
pub fn apply_moves(allowed: &mut Vec<String>, moves: &[(String, String)]) -> bool {
    let mut next = Vec::with_capacity(allowed.len());
    let mut changed = false;
    for one in allowed.iter() {
        let target = moves.iter().find(|(old, _)| old == one).map(|(_, new)| new).unwrap_or(one);
        if target != one {
            changed = true;
        }
        if !next.iter().any(|existing: &String| existing == target) {
            next.push(target.clone());
        } else {
            changed = true;
        }
    }
    if changed {
        *allowed = next;
    }
    changed
}

/// Choices for Android settings, collapsing unmigrated display names with matching packages.
pub(super) fn choices(allowed: &[String], apps: &[String]) -> Vec<(String, bool)> {
    let map = labels().clone().unwrap_or_default();
    android_choices(allowed, apps, &map)
}

fn android_choices(allowed: &[String], apps: &[String], map: &HashMap<String, (String, bool)>) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = Vec::with_capacity(allowed.len() + apps.len());
    for entry in allowed {
        if !all.iter().any(|(existing, _)| existing == entry) {
            all.push((entry.clone(), true));
        }
    }
    for app in apps {
        if picked(allowed, app) {
            continue;
        }
        let label_matches_saved = map.get(app).is_some_and(|(name, _)| {
            allowed.iter().any(|saved| !map.contains_key(saved) && name.eq_ignore_ascii_case(saved))
        });
        if !label_matches_saved {
            all.push((app.clone(), false));
        }
    }
    all.sort_by_key(|a| a.0.to_lowercase());
    all
}

/// Packages and names of apps that have a notification, one on each line.
pub fn seen(names: &str) {
    let Some((shared, _)) = MINE.get() else { return };
    let allowed = {
        let mut s = shared.0 .0.lock().unwrap();
        for line in names.lines() {
            let mut parts = line.splitn(3, '\t');
            let Some(id) = parts.next() else { continue };
            if id.is_empty() {
                continue;
            }
            let name = parts.next().unwrap_or(id);
            let unique = parts.next().map(|flag| flag == "1");
            remember(id, name, unique);
            if !s.apps.iter().any(|a| a == id) {
                s.apps.push(id.into());
            }
        }
        s.allowed.clone()
    };
    let Some(map) = labels().clone() else { return };
    let moves = resolve_moves(&allowed, &map);
    if !moves.is_empty() {
        post(Event::MigrateNotices(moves));
    }
}

/// Whether this app for messages was not met before. It is noted, so that one
/// the user turned off stays off.
fn first(id: &str) -> bool {
    let file = crate::boot::folder("HOME", "").join("chats-met");
    let met = std::fs::read_to_string(&file).unwrap_or_default();
    !met.lines().any(|l| l == id) && std::fs::write(&file, format!("{met}{id}\n")).is_ok()
}

fn chatty(id: &str, name: &str, flagged: bool, hinted: bool) -> bool {
    flagged || hinted || chat(id) || chat(name)
}

fn format_notice(name: String, title: String, body: String, redact: bool, verified_sender: bool) -> (String, String) {
    if redact {
        let who = if verified_sender && !title.is_empty() { title } else { name };
        message(&[who]).unwrap_or_default()
    } else {
        let title = if title.is_empty() { name } else { title };
        (title, body)
    }
}

pub fn told(news: &Value) {
    let Some((shared, side)) = MINE.get() else { return };
    let text = |key: &str| news[key].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let (id, name, title, body) = (text("app"), text("name"), text("title"), text("body"));
    if id.is_empty() || name.is_empty() {
        return;
    }
    remember(&id, &name, None);
    if let Some(map) = labels().clone() {
        let allowed = shared.0 .0.lock().unwrap().allowed.clone();
        let moves = resolve_moves(&allowed, &map);
        if !moves.is_empty() {
            post(Event::MigrateNotices(moves));
        }
    }
    let flagged = news["chat"].as_bool() == Some(true);
    let hinted = news["redact"].as_bool() == Some(true);
    let quiet = news["quiet"].as_bool() == Some(true);
    let redact = chatty(&id, &shown(&id), flagged, hinted);
    let wanted = {
        let mut s = shared.0 .0.lock().unwrap();
        s.heard |= redact;
        if !s.apps.iter().any(|a| a == &id) {
            s.apps.push(id.clone());
        }
        if flagged && !quiet && !picked(&s.allowed, &id) && !picked(&s.allowed, &name) && first(&id) {
            s.allowed.push(id.clone());
            post(Event::Chat(id.clone()));
        }
        picked(&s.allowed, &id) || picked(&s.allowed, &name)
    };
    if !wanted || quiet {
        return;
    }
    let icon = picture("icon", &id, *side).map(|p| art(p, *side, true));
    let verified_sender = news["sender"].as_bool() == Some(true);
    let (title, body) = format_notice(name, title, body, redact, verified_sender);
    post(Event::Notice(Box::new(Notice { id, title, body, icon, round: false })));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(entries: &[(&str, &str, bool)]) -> HashMap<String, (String, bool)> {
        entries.iter().map(|(id, name, unique)| ((*id).into(), ((*name).into(), *unique))).collect()
    }

    #[test]
    fn resolves_known_keys_before_labels_including_dots() {
        let labels = map(&[
            ("com.example.dr", "Dr. Notes", true),
            ("com.example.mail1", "Mail", false),
            ("com.example.mail2", "Mail", false),
            ("com.example.partial", "Notes", false),
        ]);
        let allowed = vec![
            "com.example.dr".into(),
            "Dr. Notes".into(),
            "Mail".into(),
            "Notes".into(),
            "Unseen App".into(),
        ];
        assert_eq!(
            resolve_moves(&allowed, &labels),
            vec![("Dr. Notes".into(), "com.example.dr".into())]
        );
    }

    #[test]
    fn applies_moves_without_duplicates_or_resurrection() {
        let mut allowed = vec!["Dr. Notes".into(), "com.example.dr".into(), "Mail".into()];
        let moves = vec![
            ("Dr. Notes".into(), "com.example.dr".into()),
            ("Removed".into(), "com.example.removed".into()),
        ];
        assert!(apply_moves(&mut allowed, &moves));
        assert_eq!(allowed, vec!["com.example.dr".to_string(), "Mail".to_string()]);
        assert!(!apply_moves(&mut allowed, &moves));
    }

    #[test]
    fn choices_collapse_saved_label_and_matching_package() {
        let labels = map(&[
            ("com.example.dr", "Dr. Notes", true),
            ("com.example.mail1", "Mail", false),
            ("com.example.mail2", "Mail", false),
            ("com.example.chat", "Chat", true),
        ]);
        let allowed = vec!["Dr. Notes".into(), "Mail".into(), "Later".into()];
        let apps = vec![
            "com.example.dr".into(),
            "com.example.mail1".into(),
            "com.example.mail2".into(),
            "com.example.chat".into(),
        ];
        assert_eq!(
            android_choices(&allowed, &apps, &labels),
            vec![
                ("com.example.chat".into(), false),
                ("Dr. Notes".into(), true),
                ("Later".into(), true),
                ("Mail".into(), true),
            ]
        );
    }

    #[test]
    fn redacts_unverified_chat_titles() {
        assert_eq!(
            format_notice("ChatApp".into(), "Your code is 123456".into(), "body".into(), true, false),
            ("ChatApp".into(), "Sent a message".into())
        );
        assert_eq!(
            format_notice("ChatApp".into(), "Anna".into(), "secret".into(), true, true),
            ("Anna".into(), "Sent a message".into())
        );
        assert_eq!(
            format_notice("News".into(), "Headline".into(), "Summary".into(), false, false),
            ("Headline".into(), "Summary".into())
        );
    }
}
