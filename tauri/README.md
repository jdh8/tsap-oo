# tsap-oo-tauri

A desktop client for [tsap-oo](..), built on [Tauri](https://tauri.app).  The
window shows the browser client's own page ([`web/`](../web): `index.html`,
`app.js`, `style.css`, embedded at build time), so there is one UI to
maintain.  Only the engine differs: `app.js` finds `window.__TAURI__` and
calls the commands in `src/main.rs` instead of loading the wasm.

What native buys is opponents that search.  The three bots are `ExpectBot`s
that solve a hand exactly by the single-player DP of
[`doc/expectation.md`](../doc/expectation.md) if it fits the budget (with a 底
or 點花, a gate of 15 cards still holds), and otherwise search a graph three
claims deep at 16 to 18 and two deep to 20 at four players at 10 胡 with no 底
or 點花, two deep to 17 and one beyond elsewhere, and whole layers deeper
where budgeted, its leaves valued by the pattern tables of
[`doc/eval.md`](../doc/eval.md).  Where budgeted, a decision
averages about 70 to 90 ms of native code (slowest in the check about 0.55 s
on an Apple M4), on an engine thread, so the window never stalls.  The gate
is not a setting.

How deep those opponents and the hint search depends on the machine, with no
user setting.  At launch, while the window opens, the engine thread runs one
fixed move three times and compares the fastest run with the Apple M4 release
reference (`M4`, 22.8 ms in `tauri/src/main.rs`).  Up to twice that (45.6 ms),
the client uses the full desktop tier; slower machines use the web's search
parameters natively, still searching.  One tier holds for the launch so a seed
replays, nothing is remembered across launches, and the choice is printed as
one line to standard error (probe time, M4 time, chosen bot).  A debug build
runs slower than the release reference and may pick the lower tier.

The hint is the same `ExpectBot`'s, as in the browser: its marks are the
expected points a move gives up.

Settings are the page's: they live in the webview's `localStorage`, apart
from any browser's.

## Build and run

```console
cargo run --release
```

From the repository root, `cargo desktop` is the same command.

No Tauri CLI and no wasm build are needed: `cargo` embeds the files
`tauri.conf.json` lists.  A change to `web/` shows after the next build.

On Linux Tauri links WebKitGTK 4.1.  On Fedora:

```console
sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel
```

On Wayland the window has no icon of its own: GNOME takes it from the
`.desktop` file named after the window's app id, which is the binary's name.
Without a package to install one, write it by hand, with your checkout's
paths:

```ini
# ~/.local/share/applications/tsap-oo-tauri.desktop
[Desktop Entry]
Type=Application
Name=十胡
Exec=/path/to/tsap-oo/tauri/target/release/tsap-oo-tauri
Icon=/path/to/tsap-oo/tauri/icons/icon.png
StartupWMClass=tsap-oo-tauri
```

## Adding an engine call

Three places, all spelled alike: the `WebGame` method in `web/src/lib.rs`, a
`#[tauri::command]` in `src/main.rs` (and its name in `generate_handler!`),
and one line in each half of `loadEngine()` in `web/app.js`.

## Test

```console
cargo test
```

The test deals a game and follows the hint through a whole round over the
commands, against the searching opponents.  The page itself is not exercised.
