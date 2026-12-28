//! The way between the island and Android. The island runs on a thread of its
//! own. Kotlin tells it about touches and news, and is asked for what only an
//! app of Android can do: windows, media sessions, icons, the clipboard.

use crate::app::{input, Input};
use jni::objects::{GlobalRef, JByteArray, JClass, JIntArray, JObject, JString, JValue};
use jni::sys::{jboolean, jfloat, jint};
use std::sync::atomic::{AtomicBool, Ordering};
use jni::{JNIEnv, JavaVM};
use serde_json::Value;
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::{Mutex, OnceLock};
use tiny_skia::Pixmap;

struct Java {
    vm: JavaVM,
    host: GlobalRef,
}

static JAVA: OnceLock<Java> = OnceLock::new();
static LIVE: AtomicBool = AtomicBool::new(false);

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(level: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

#[repr(C)]
#[derive(Default)]
struct Info {
    width: u32,
    height: u32,
    stride: u32,
    format: i32,
    flags: u32,
}

#[link(name = "jnigraphics")]
unsafe extern "C" {
    fn AndroidBitmap_getInfo(env: *mut jni::sys::JNIEnv, bitmap: jni::sys::jobject, info: *mut Info) -> c_int;
    fn AndroidBitmap_lockPixels(env: *mut jni::sys::JNIEnv, bitmap: jni::sys::jobject, to: *mut *mut c_void) -> c_int;
    fn AndroidBitmap_unlockPixels(env: *mut jni::sys::JNIEnv, bitmap: jni::sys::jobject) -> c_int;
}

/// A line in the log of the phone.
pub fn log(text: &str) {
    let text = CString::new(text.replace('\0', " ")).unwrap_or_default();
    unsafe { __android_log_write(5, c"Skylight".as_ptr(), text.as_ptr()) };
}

/// Runs `f` with Java on this thread. What goes wrong there ends there.
fn java<R>(f: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<R>) -> Option<R> {
    let java = JAVA.get()?;
    let mut env = java.vm.attach_current_thread_as_daemon().ok()?;
    let done = env.with_local_frame(16, |env| {
        let class: JClass = env.new_local_ref(java.host.as_obj())?.into();
        f(env, &class)
    });
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    done.ok()
}

/// Asks Android for something, and waits for the answer. Empty when there is none.
pub fn ask(what: &str, with: &str) -> String {
    java(|env, host| {
        let (what, with) = (env.new_string(what)?, env.new_string(with)?);
        let said = env.call_static_method(
            host, "ask", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&what), JValue::Object(&with)],
        )?;
        let said: JString = said.l()?.into();
        Ok(if said.is_null() { String::new() } else { env.get_string(&said)?.into() })
    })
    .unwrap_or_default()
}

/// A square picture as premultiplied RGBA: the icon of an app, or the artwork.
pub fn picture(what: &str, of: &str, side: u32) -> Option<Vec<u8>> {
    let pixels = java(|env, host| {
        let (what, of) = (env.new_string(what)?, env.new_string(of)?);
        let got = env.call_static_method(
            host, "picture", "(Ljava/lang/String;Ljava/lang/String;I)[B",
            &[JValue::Object(&what), JValue::Object(&of), JValue::Int(side as i32)],
        )?;
        let got: JByteArray = got.l()?.into();
        if got.is_null() { Ok(vec![]) } else { env.convert_byte_array(&got) }
    })?;
    (pixels.len() == (side * side * 4) as usize).then_some(pixels)
}

/// The last picture of a window, until Android draws it.
struct Shown {
    picture: Pixmap,
    /// The part of the canvas it is, as left, top, right and bottom, and the size
    /// of the canvas.
    place: [i32; 6],
}

static SHOWN: [Mutex<Option<Shown>>; 2] = [const { Mutex::new(None) }; 2];

/// Hands over a picture of the part `place` of a canvas, and takes the one before
/// it in exchange, to draw into.
pub fn show(pane: usize, picture: &mut Pixmap, canvas: (u16, u16), place: (i32, i32, i32, i32)) {
    let mut shown = SHOWN[pane].lock().unwrap();
    let place = [place.0, place.1, place.2, place.3, canvas.0.into(), canvas.1.into()];
    match &mut *shown {
        Some(s) => {
            std::mem::swap(&mut s.picture, picture);
            s.place = place;
        }
        None => {
            let empty = Pixmap::new(1, 1).expect("one pixel");
            *shown = Some(Shown { picture: std::mem::replace(picture, empty), place });
        }
    }
}

pub fn clear(pane: usize) {
    *SHOWN[pane].lock().unwrap() = None;
}

/// Tells Android that there is a new picture, its size and that of the canvas,
/// and which part of that the window has to cover, on the screen from `down`
/// pixels below the top.
pub fn frame(
    pane: usize, (w, h): (u32, u32), (wide, high): (u16, u16), (left, top, right, bottom): (i32, i32, i32, i32), down: i32,
    hit: (i32, i32, i32, i32),
) {
    java(|env, host| {
        let all = [
            pane as i32, w as i32, h as i32, wide.into(), high.into(), left, top, right, bottom, down,
            hit.0, hit.1, hit.2, hit.3,
        ]
        .map(JValue::Int);
        env.call_static_method(host, "frame", "(IIIIIIIIIIIIII)V", &all).map(drop)
    });
}

fn text(env: &mut JNIEnv, from: &JString) -> String {
    env.get_string(from).map(Into::into).unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_coppsary_skylight_Native_start(
    mut env: JNIEnv, _: JClass, host: JClass, files: JString, cache: JString, locale: JString,
) -> jboolean {
    if JAVA.get().is_some() {
        return LIVE.load(Ordering::Relaxed) as jboolean;
    }
    let (Ok(vm), Ok(host)) = (env.get_java_vm(), env.new_global_ref(host)) else { return 0 };
    if JAVA.set(Java { vm, host }).is_err() {
        return LIVE.load(Ordering::Relaxed) as jboolean;
    }
    let (files, cache, locale) = (text(&mut env, &files), text(&mut env, &cache), text(&mut env, &locale));
    // Before there is any other thread of ours that could read them.
    for (name, value) in [
        ("HOME", files.clone()), ("XDG_CONFIG_HOME", format!("{files}/config")), ("XDG_DATA_HOME", format!("{files}/data")),
        ("XDG_CACHE_HOME", cache.clone()), ("XDG_RUNTIME_DIR", cache.clone()), ("TMPDIR", cache), ("LANG", locale),
    ] {
        unsafe { std::env::set_var(name, value) };
    }
    std::panic::set_hook(Box::new(|why| log(&why.to_string())));
    LIVE.store(true, Ordering::Relaxed);
    std::thread::spawn(|| {
        // What draws for the screen goes before other work, as Android does it too.
        unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, -8) };
        crate::config::adopt();
        if let Err(why) = crate::app::run() {
            log(&format!("ended: {why}"));
        }
        LIVE.store(false, Ordering::Relaxed);
        ask("ended", "");
    });
    1
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_coppsary_skylight_Native_touch(
    _: JNIEnv, _: JClass, pane: jint, what: jint, x: jfloat, y: jfloat,
) {
    input(Input::Touch { settings: pane == 1, what, at: (x, y) });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_coppsary_skylight_Native_type(
    mut env: JNIEnv, _: JClass, pane: jint, typed: JString,
) {
    let typed = text(&mut env, &typed);
    input(Input::Text { settings: pane == 1, typed });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_coppsary_skylight_Native_display(
    _: JNIEnv, _: JClass, width: jint, height: jint, density: jfloat, status: jint,
    hole_width: jint, hole_middle: jint, hole_end: jint, over: jboolean, rate: jfloat,
    narrow: jfloat, zoom: jfloat,
) {
    let now = crate::window::Display { size: (width, height), density, status, hole: (hole_width, hole_middle, hole_end), over: over != 0, rate, narrow, zoom };
    if crate::window::display(now) {
        input(Input::Display);
    }
}

/// News from the system, as a kind and what there is to say about it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_coppsary_skylight_Native_tell(
    mut env: JNIEnv, _: JClass, kind: JString, what: JString,
) {
    use crate::sources::{self as s, Desktop, Event};
    let (kind, what) = (text(&mut env, &kind), text(&mut env, &what));
    let read = || serde_json::from_str::<Value>(&what).unwrap_or_default();
    match kind.as_str() {
        "media" => s::media::told(read()),
        "notice" => s::notices::told(&read()),
        "apps" => s::notices::seen(&what),
        "call" => s::calls::told(&read()),
        "power" => {
            s::power::told(&read());
            s::post(Event::Desktop(Desktop::Power));
        }
        "device" => s::bluetooth::told(&read()),
        "volume" => s::post(Event::Volume),
        "settings" => s::post(Event::Desktop(Desktop::Again)),
        "screen" => input(Input::Screen(what == "on")),
        "full" => input(Input::Full(what == "yes")),
        "clip" => s::clips::os::copied(&what),
        "over" => input(Input::Over(what == "yes")),
        "closed" => input(Input::Closed),
        "returned" => input(Input::Returned),
        "room" => {
            if let Some((Ok(wide), Ok(tall))) = what.split_once(' ').map(|(w, h)| (w.parse(), h.parse())) {
                input(Input::Room(wide, tall));
            }
        }
        "unfocused" => input(Input::Unfocused),
        "redraw" => input(Input::Redraw(what == "1")),
        "quit" => input(Input::Quit),
        _ => log(&format!("unknown news: {kind}")),
    }
}

/// Copies the last picture into a bitmap of the same size, and says in `place`
/// which part of the canvas it is, and how large that is.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_coppsary_skylight_Native_draw(
    env: JNIEnv, _: JClass, pane: jint, bitmap: JObject, place: JIntArray,
) -> jboolean {
    let Some(shown) = SHOWN.get(pane as usize) else { return 0 };
    let shown = shown.lock().unwrap();
    let Some(shown) = &*shown else { return 0 };
    let (raw, bitmap) = (env.get_raw(), bitmap.as_raw());
    let (mut info, mut to) = (Info::default(), std::ptr::null_mut());
    unsafe {
        let size = (shown.picture.width(), shown.picture.height());
        let fits = AndroidBitmap_getInfo(raw, bitmap, &mut info) == 0 && (info.width, info.height) == size && info.format == 1;
        if !fits || env.set_int_array_region(&place, 0, &shown.place).is_err() || AndroidBitmap_lockPixels(raw, bitmap, &mut to) != 0 {
            return 0;
        }
        let row = info.width as usize * 4;
        for (y, from) in shown.picture.data().chunks_exact(row).enumerate() {
            std::ptr::copy_nonoverlapping(from.as_ptr(), to.cast::<u8>().add(y * info.stride as usize), row);
        }
        AndroidBitmap_unlockPixels(raw, bitmap);
    }
    1
}
