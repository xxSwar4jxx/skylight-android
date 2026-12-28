# Contributing

Bug reports, ideas and pull requests are welcome. For anything large, please open an
issue first, so nobody works on something that does not fit.

## Report a problem

Say what you did, what happened and what you expected, with:

- the device and its version of Android
- the version of Skylight Android, under **Settings > General**
- a screenshot, if it is about how something looks. Hide private messages in it

Report a security problem in private to the maintainers, not in a public issue.

## Build and test

The [README](README.md#build-from-source) says what you need. Then:

```sh
cargo test --workspace        # what all systems share, on the computer, including the phone screen tests
./build-apk.sh arm64-v8a      # the app, for most devices
```

What is only for Android is tested on a device or an emulator. Build the tests in
`native/` with `cargo test --target x86_64-linux-android --no-run`, with the clang of
the NDK as the linker (see `native/build.sh`). Push the program to `/data/local/tmp`
and run it there.

Please try a change on a phone size and a tablet size, and say which you tried.

## Where things meet

Kotlin and Rust talk in two places: `Native.kt` and `Host.kt` on one side, and
`crates/skylight/src/android/bridge.rs` on the other. What older versions of Android do
in another way is in `Compat.kt`.

The Windows, macOS and Linux parts of the desktop app are still in `crates/`. The
Android app is built without them.

## What matters here

- **Small and quiet.** The island is always there, so it should use almost nothing at
  rest. Measure a change that adds a timer, a thread or a dependency.
- **Private.** Never log or pass on messages, names or what was copied. Anything new that
  uses the internet needs a switch, and a line under "Privacy" in the README.
- **Old devices too.** It has to run on Android 5.0 and on slow tablets.
- **Plain words** in the app, the comments and the documents.

Follow the style around your change, and do not reformat other lines.

## License

Skylight Android is under the [MIT License](LICENSE). By contributing you agree that your
work is too.
