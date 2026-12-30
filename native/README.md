# URLATE for Windows

A native 64-bit Windows version of URLATE, written in Rust. It draws with Direct3D 12, plays sound through WASAPI and reads the mouse with Raw Input. There is no browser engine inside.

It uses the same patterns, songs, texts and pictures as the web game. Songs, patterns and album covers come from the CDN the first time they are needed and are then kept in a cache.

## Differences from the web game

- Scores are kept on this computer. There is no login, so nothing is sent to the online ranking. The online ranking can still be viewed.
- The profile page, skin selection and intro videos are missing.
- The editor opens in the web browser.

## Build

Requires [Rust](https://rustup.rs/) 1.88 or later.

```sh
cd native
cargo build --release
```

The game is `target/release/urlate.exe`, a single file that runs on its own.

To build it on Linux, install `mingw-w64` and run:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

The game also runs on Linux with Vulkan, which is handy for development. That needs the `libasound2-dev` and `libssl-dev` packages.

## Files

| Path                             | Contents                                |
| -------------------------------- | --------------------------------------- |
| `%APPDATA%\URLATE\settings.json` | Settings                                |
| `%APPDATA%\URLATE\records.json`  | Best scores                             |
| `%APPDATA%\URLATE\crash.log`     | The last crash                          |
| `%LOCALAPPDATA%\URLATE\cache`    | Downloaded songs, patterns and pictures |

## Code

| Path           | Contents                                                               |
| -------------- | ---------------------------------------------------------------------- |
| `src/core`     | Patterns, judging, bullets and auto play, without any drawing or sound |
| `src/gfx`      | Drawing, and the screen of a song being played                         |
| `src/audio.rs` | Mixing, and the clock that judging follows                             |
| `src/net.rs`   | Downloads and their cache                                              |
| `src/store.rs` | Settings and records                                                   |
| `src/app`      | Screens                                                                |
| `src/main.rs`  | The window and its input                                               |

## Options

| Option                | Meaning                                                |
| --------------------- | ------------------------------------------------------ |
| `--window 1280x720`   | Starts in a window of this size                        |
| `--script <file>`     | Plays timed input from a file, see `src/app/script.rs` |
| `--replay-log <file>` | Saves the inputs and judgements of the last song       |

`tests/smoke.txt` is the script that CI plays on Windows.
