#![windows_subsystem = "windows"]
// What only a computer uses, such as shortcuts and the installer.
#![cfg_attr(target_os = "android", allow(dead_code, unused_imports))]

// Stand in for the parts of Windows that the shared code draws with: in
// software on Linux, with Core Animation on a Mac.
#[cfg(any(target_os = "linux", target_os = "android"))]
extern crate skylight_compose as windows;
#[cfg(target_os = "macos")]
extern crate skylight_mac as windows;

mod app;
#[cfg_attr(windows, path = "windows/autostart.rs")]
#[cfg_attr(target_os = "macos", path = "mac/autostart.rs")]
#[cfg_attr(target_os = "linux", path = "linux/autostart.rs")]
#[cfg_attr(target_os = "android", path = "android/autostart.rs")]
mod autostart;
#[cfg_attr(windows, path = "windows/boot.rs")]
#[cfg_attr(target_os = "macos", path = "mac/boot.rs")]
#[cfg_attr(target_os = "linux", path = "linux/boot.rs")]
#[cfg_attr(target_os = "android", path = "android/boot.rs")]
mod boot;
#[cfg(target_os = "android")]
#[path = "android/bridge.rs"]
mod bridge;
mod angel;
mod angel_word;
mod config;
mod connect;
mod custom;
#[cfg_attr(windows, path = "windows/drag.rs")]
#[cfg_attr(target_os = "macos", path = "mac/drag.rs")]
#[cfg_attr(target_os = "linux", path = "linux/drag.rs")]
#[cfg_attr(target_os = "android", path = "android/drag.rs")]
mod drag;
mod guide;
mod i18n;
mod island;
#[cfg_attr(windows, path = "windows/keys.rs")]
#[cfg_attr(target_os = "macos", path = "mac/keys.rs")]
#[cfg_attr(target_os = "linux", path = "linux/keys.rs")]
#[cfg_attr(target_os = "android", path = "android/keys.rs")]
mod keys;
#[cfg_attr(windows, path = "windows/launch.rs")]
#[cfg_attr(target_os = "macos", path = "mac/launch.rs")]
#[cfg_attr(target_os = "linux", path = "linux/launch.rs")]
#[cfg_attr(target_os = "android", path = "android/launch.rs")]
mod launch;
#[cfg(windows)]
mod lens;
mod render;
mod settings;
mod shape;
mod snow;
mod ribbon;
mod pets;
mod tree;
mod sources;
mod theme;
#[cfg_attr(windows, path = "windows/thrift.rs")]
#[cfg_attr(target_os = "macos", path = "mac/thrift.rs")]
#[cfg_attr(any(target_os = "linux", target_os = "android"), path = "linux/thrift.rs")]
mod thrift;
#[cfg(target_os = "linux")]
#[path = "linux/desk.rs"]
mod desk;
#[cfg(target_os = "linux")]
#[path = "linux/kde.rs"]
mod kde;
#[cfg(target_os = "linux")]
#[path = "linux/typing.rs"]
mod typing;
mod ui;
mod views;
#[cfg_attr(windows, path = "windows/window.rs")]
#[cfg_attr(target_os = "macos", path = "mac/window.rs")]
#[cfg_attr(target_os = "linux", path = "linux/window.rs")]
#[cfg_attr(target_os = "android", path = "android/window.rs")]
mod window;
#[cfg(any(target_os = "android", test))]
#[path = "android/geom.rs"]
mod geom;

/// A phone starts it through `android/bridge.rs` instead.
#[cfg(not(target_os = "android"))]
fn main() -> windows::core::Result<()> {
    boot::main()
}
