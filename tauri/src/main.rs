//! A desktop client for tsap-oo: the web page in a native window.
//!
//! The page is `web/`'s, unchanged, embedded at build time.  What differs is
//! where the engine runs and who sits at the table: `web/app.js` finds
//! `window.__TAURI__` and calls the commands below instead of loading the
//! wasm, and the opponents search ([`WebGame::searching`]), which the
//! browser's do not.  How deep they search is one of two measured tiers,
//! chosen once a launch by timing this machine ([`FULL`]).  Every command
//! returns the same JSON string its `WebGame` namesake hands the browser.

// No console window beside a release build on Windows
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{LazyLock, mpsc};
use std::time::{Duration, Instant};
use tsap_oo_web::WebGame;

/// What [`probe`] takes on an Apple M4 in a release build.  The knob of the
/// calibration: time it again (`cargo test --release -- --nocapture probe`)
/// after a change to the bot behind it.
const M4: Duration = Duration::from_micros(22_800);

/// One fixed decision by the lower tier's bot, the hint for the dealer's
/// first discard of 21 cards at four players, timed on a fresh game
fn probe() -> Duration {
    let mut game = WebGame::searching(PROBE_SEED, "{}", false);
    let start = Instant::now();
    let hints = game.hint();
    let took = start.elapsed();
    assert!(hints.len() > 2, "seed {PROBE_SEED} deals to the human");
    took
}
const PROBE_SEED: &str = "2";

/// Whether this machine gets the desktop's own bot, each of whose slowest
/// moves takes 1 second at most on a machine half as fast as the M4; a
/// slower one gets the web's parameters as native code (`doc/eval.md`, O).
/// Both tiers are measured, and none lies between them.  The fastest of
/// three probes decides, once a launch, so a seed replays within one.
// ponytail: no memory between launches, so a machine at the border may
// change tier from one to the next; keep the last answer if that shows.
static FULL: LazyLock<bool> = LazyLock::new(|| {
    let took = (0..3).map(|_| probe()).min().expect("three probes");
    let full = took <= 2 * M4;
    let tier = if full { "the desktop's" } else { "the web's" };
    eprintln!("calibration: {took:?} against {M4:?} on an Apple M4, so {tier} bot");
    full
});

type Job = Box<dyn FnOnce(&mut WebGame) + Send>;

/// The engine thread's inbox.  One thread owns the game, so every call is a
/// job sent here, in order, and the window never waits on a search.
static ENGINE: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| {
    let (engine, inbox) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        // The page deals its own game first thing; this one is never shown.
        let mut game = WebGame::searching("0", "{}", *FULL);
        for job in inbox {
            job(&mut game);
        }
    });
    engine
});

/// Run `job` on the engine thread and wait for its answer
async fn ask<R: Send + 'static>(job: impl FnOnce(&mut WebGame) -> R + Send + 'static) -> R {
    let (reply, mut answer) = tauri::async_runtime::channel(1);
    ENGINE
        .send(Box::new(move |game| {
            // The asker may have gone away (a closed window); nothing to do
            let _ = reply.try_send(job(game));
        }))
        .expect("the engine thread outlives the window");
    answer.recv().await.expect("the engine thread answers")
}

/// Deal a new game; `seed` and `settings` are [`WebGame::new`]'s
#[tauri::command]
async fn new_game(seed: String, settings: String) -> String {
    ask(move |game| {
        *game = WebGame::searching(&seed, &settings, *FULL);
        game.snapshot()
    })
    .await
}

#[tauri::command]
async fn step() -> String {
    ask(WebGame::step).await
}

#[tauri::command]
async fn pass() -> String {
    ask(WebGame::pass).await
}

#[tauri::command]
async fn pong() -> String {
    ask(WebGame::pong).await
}

#[tauri::command]
async fn eat(index: usize) -> String {
    ask(move |game| game.eat(index)).await
}

#[tauri::command]
async fn discard(code: String) -> String {
    ask(move |game| game.discard(&code)).await
}

#[tauri::command]
async fn hint() -> String {
    ask(|game| game.hint()).await
}

#[tauri::command]
async fn next_round() -> String {
    ask(WebGame::next_round).await
}

fn main() {
    // Calibrate while the window opens, not on the first deal
    LazyLock::force(&ENGINE);
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            new_game, step, pass, pong, eat, discard, hint, next_round,
        ])
        .run(tauri::generate_context!())
        .expect("the window opens");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::async_runtime::block_on;

    /// The commands share the one game: deal, then follow the hint through
    /// a whole round against the searching opponents.
    #[test]
    fn a_round_plays_out_over_the_commands() {
        block_on(async {
            let mut snapshot = new_game("7".into(), r#"{"threshold":8}"#.into()).await;
            assert!(snapshot.contains(r#""threshold":8"#));
            while !snapshot.contains(r#""phase":"finished""#) {
                let hints = hint().await;
                // The pick comes first: `[{"code":"RK",...` or `[]`.
                snapshot = match hints.split('"').nth(3) {
                    None => step().await,
                    Some("pass") => pass().await,
                    Some("pong") => pong().await,
                    Some(code) => match code.strip_prefix("eat") {
                        Some(index) => eat(index.parse().unwrap()).await,
                        None => discard(code.into()).await,
                    },
                };
            }
            assert!(next_round().await.contains(r#""phase":"#));
        });
    }

    /// The probe is a real decision; `--nocapture` prints what it takes here.
    #[test]
    fn probe_times_a_decision() {
        let took = (0..3).map(|_| probe()).min().unwrap();
        println!("probe: {} micros", took.as_micros());
        assert!(took > Duration::ZERO);
    }
}
