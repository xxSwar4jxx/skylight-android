<div align="center">

<img src="logo/skylight-android.png" width="112" alt="The Skylight Android logo: two white leaves on green">

# Skylight Android

**A dynamic island for Android phones and tablets.**

![Version 0.1.0 beta](https://img.shields.io/badge/version-0.1.0%20beta-2fbf71)
![Android 5.0 and later](https://img.shields.io/badge/Android-5.0%20and%20later-3ddc84?logo=android&logoColor=white)
![Written in Rust and Kotlin](https://img.shields.io/badge/written%20in-Rust%20%2B%20Kotlin-b7410e)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[Features](#features) · [Download](#install) · [Use it](#use-it) · [Privacy](#privacy) · [Build](#build-from-source) · [Contributing](#contributing)

<img src="docs/images/hero.webp" width="880" alt="A tablet and a phone. On the tablet the island is open and shows a song with its controls. On the phone it shows a call with Mute and Hang up">

</div>

Skylight Android puts a small island at the top of your screen. It shows your music,
calls, messages and timers, opens into a card when you tap it, and hides while you
use an app.

<div align="center">
<img src="docs/images/island.webp" width="400" alt="The island opens from a pill into the music card, closes again, and then shows a message">
</div>

## Features

| Music | Calls | Messages | Quick settings |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/music.webp" width="200" alt="The music card with cover, controls and volume"> | <img src="docs/images/call.webp" width="200" alt="The call card with the name of the person, Mute and Hang up"> | <img src="docs/images/message.webp" width="200" alt="A message from Mai Tran in the island"> | <img src="docs/images/quick.webp" width="200" alt="Quick settings, opened by holding the island"> |
| Cover, controls, volume and synced lyrics | Who it is, how long, mute and hang up | Pop up in the island. Tap to open the chat | Hold the island for the usual switches and all settings |

- **More cards:** focus timer, calendar, to-do list with reminders, clipboard, memory, battery and Bluetooth devices.
- **Out of the way:** it hides while an app is open and comes back on the home screen.
- **Private on the lock screen:** cards stay closed, and messages show only what Android itself may show there.
- **Fits your device:** phones, tablets and foldables, upright or sideways, with or without a camera in the middle.
- **Light:** it draws less often when little moves, and rests when nothing does.
- **Pets:** a small one can live in the island, if you like.

### Themes

Sixteen looks, or make your own with a picture and colours.

| Christmas | Ribbon | Angel | Plum |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/theme-christmas.webp" width="200" alt="The music card in dark red with lights, snow and small trees"> | <img src="docs/images/theme-ribbon.webp" width="200" alt="The music card in white and red with a bow"> | <img src="docs/images/theme-angel.webp" width="200" alt="The music card in white with two wings"> | <img src="docs/images/theme-plum.webp" width="200" alt="The music card in dark purple"> |

<div align="center">
<img src="docs/images/settings.webp" width="720" alt="The settings on a tablet, open at the themes">
</div>

## Install

<div align="center">

<a href="https://github.com/COPPSARY/skylight-android/releases/download/v0.1.0-beta/Skylight-Android-0.1.0.apk"><img src="docs/images/download.svg" width="300" alt="Download the APK, version 0.1.0 beta"></a>

Android 5.0 or later · 64-bit ARM, like most phones and tablets · [All releases](https://github.com/COPPSARY/skylight-android/releases)

</div>

1. **Download** the APK on your phone or tablet, and open it.
2. **Allow** the install when Android asks. This is only once.
3. **Open** Skylight Android. It guides you through these permissions:

| Permission | What you get | Needed? |
| --- | --- | :---: |
| **Show over other apps** | The island on your screen | Yes |
| **Accessibility service** | The island at the very top, hidden while you use an app | Optional |
| **Read notifications** | Music, calls and messages in the island | Optional |

You can change these at any time on the start page of the app.

### If something gets in the way

<details>
<summary><b>Play Protect warns about the app</b></summary>

The app is not from the Play Store, so Android does not know it. Tap **More details**,
then **Install anyway**.
</details>

<details>
<summary><b>Android says "Restricted setting"</b></summary>

Android does this to apps that are not from a store. Open **App info**, tap the menu
at the top right, and choose **Allow restricted settings**. Then try again.
</details>

<details>
<summary><b>Messages show twice</b></summary>

The second one is Android's own pop-up, which no app can remove. Tap
**Messages show twice?** on the start page and turn off the pop-up of your chat app.
</details>

<details>
<summary><b>The phone already has an island</b></summary>

On phones that may have one, such as Now Bar on Samsung or HyperIsland on Xiaomi, the
app first asks which one to use. It cannot turn the other one off, but leads you to
the settings of the phone.
</details>

<details>
<summary><b>Install from a computer, or on another kind of device</b></summary>

With a cable and USB debugging on:

```sh
adb install -r Skylight-Android-0.1.0.apk
```

For 32-bit and Intel devices, [build the APK](#build-from-source) yourself.
</details>

The [guide](docs/guide.md#if-something-is-wrong) has more help.

## Use it

| Do this | To |
| --- | --- |
| Tap | Open the card |
| Swipe sideways | See the next card |
| Swipe up | Close the card, or put the island away |
| Tap the top edge | Bring the island back |
| Swipe down from the top | Open your notifications, as usual |
| Hold | Open quick settings |

**Settings > Island > Auto hide** keeps the island over apps, if you want that. If it is
not where it should be, use **Fit screen** on the start page. The [guide](docs/guide.md)
explains every card.

## Privacy

There is no account, no ads and no tracking. The island cannot read your screen.

| It reads | For | Only if |
| --- | --- | --- |
| Notifications | Music, calls and messages | You allow it |
| Which app is open | Hiding over apps | You allow it |
| What you copied | The clipboard card | You turn that card on |
| Bluetooth devices and their battery | The card when they connect | You allow it |
| Battery, memory and volume | Their cards | |

This stays on the device, with one exception: **synced lyrics** send the title and the
artist of a song to lrclib.net. Turn that off under **Cards > Music**.

## Limits

- A call shows once it is answered. While it rings, the phone shows it.
- The music bars move by themselves, not with the sound.
- Glass themes are clear, as an app cannot see what is behind it.
- Android gives no volume or memory for each app.

## Build from source

You need the Android SDK with platform 36 and an NDK, JDK 17 or later, Gradle
8.14 (or one that fits the Android plugin 8.13), and Rust 1.94 with the Android
targets:

```sh
git clone https://github.com/COPPSARY/skylight-android.git
cd skylight-android
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
./build-apk.sh
```

The APK is put into `apk/`. To try something quickly, build for your device only.
Most are `arm64-v8a`:

```sh
./build-apk.sh arm64-v8a
```

The names are `arm64-v8a`, `armeabi-v7a`, `x86_64` and `x86`. What was built for
the others before stays in the APK as it was, so build all of them before you
pass it on.

| Variable | For |
| --- | --- |
| `ANDROID_HOME` | the SDK, if it is not in `~/Android/Sdk` |
| `ANDROID_NDK_HOME` | another NDK than the newest one in the SDK |
| `RUSTUP_TOOLCHAIN` | another Rust than `1.94-x86_64-unknown-linux-gnu` |
| `GRADLE` | the Gradle to use |

The first build makes a key in `android/signing/` that signs the app. **Keep a
copy of it somewhere safe, and never publish it.** A device takes an update only
if it has the same key; with another one the app has to be removed first, and
its settings go with it.

### Tests

```sh
cargo test --workspace
```

This runs what all systems share, on your computer. [CONTRIBUTING.md](CONTRIBUTING.md)
says how to test the Android part.

### Where things are

| Folder | What is in it |
| --- | --- |
| `android/` | The app in Kotlin: permissions, the window, notifications, media |
| `crates/skylight/src/android/` | The Rust side of it: touch, the loop, the screen, and where news comes from |
| `crates/skylight/src/` | The island: cards, themes, pets and settings |
| `crates/skylight-compose/` | Draws it, without a graphics card |
| `crates/skylight-model/` | The 3D pictures of earbuds and other devices |
| `native/` | Makes a library of the Rust side for each kind of device |
| `examples/plugins/` | Example plugins, which the tests use |
| `docs/` | The guide, and the pictures on this page |
| `logo/` | The logo as a picture |
| `apk/` | The app, once built. Git leaves it out |

Kotlin and Rust talk in two places: `Native.kt` and `Host.kt` on one side, and
`crates/skylight/src/android/bridge.rs` on the other. What older versions of
Android do in another way is in `Compat.kt`.

The Windows, macOS and Linux parts of the desktop app are still in `crates/`.
The Android app is built without them.

## Contributing

Bug reports, ideas and pull requests are welcome. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) first.

## Credits

Skylight Android began as a port of [Skylight](https://github.com/COPPSARY/skylight), an
island for Windows, macOS and Linux. It is a project of its own.

The pictures above are real screenshots from Android emulators, placed in drawn
devices. The song, the person and the message are made up.

## License

[MIT](LICENSE)
