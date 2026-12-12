//! The web board on the PC: the same `App` the page drives, fed page
//! frames at 60 a second, with keys as the page hands them over.

use console_core::Console;
use web_board::App;
use web_board::board::WebBoard;
use web_board::card::FILES;
use web_board::games::GAMES;

/// One page frame at 60 a second, in milliseconds.
const FRAME_MS: f64 = 1000.0 / 60.0;

struct Page {
    app: App,
    now_ms: f64,
    log: Vec<String>,
}

impl Page {
    /// Started, on the home screen.
    fn new() -> Page {
        let mut p = Page::fresh(App::new());
        p.until_home();
        p
    }

    fn fresh(mut app: App) -> Page {
        app.start();
        Page {
            app,
            now_ms: 0.0,
            log: Vec::new(),
        }
    }

    fn until_home(&mut self) {
        for _ in 0..60 * 30 {
            if self.app.page() == 1 {
                return;
            }
            self.frame();
        }
        panic!("no home screen after 30 s: {:?}", self.log);
    }

    fn frame(&mut self) {
        self.now_ms += FRAME_MS;
        self.app.frame(self.now_ms);
        self.app.picture_shown();
        self.log.append(&mut self.app.board.log.lines);
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.frame();
        }
    }

    /// A key down for two page frames, then up for two.
    fn tap(&mut self, code: &str) {
        assert!(self.app.controls.key(code, true), "{code} is no key");
        self.frames(2);
        self.app.controls.key(code, false);
        self.frames(2);
    }

    fn start(&mut self, folder: &str) {
        let list = self.app.console.home_games(&mut self.app.board);
        let want = list
            .iter()
            .position(|g| g.folder.as_str() == folder)
            .unwrap_or_else(|| panic!("{folder} not on the home screen"));
        while self.app.console.home().selected() < want {
            self.tap("ArrowRight");
        }
        while self.app.console.home().selected() > want {
            self.tap("ArrowLeft");
        }
        self.tap("KeyZ");
    }

    fn leave(&mut self) {
        self.tap("Tab");
        assert!(self.app.console.game().paused());
        for _ in 1..console_core::pause::GAME_ITEMS.len() {
            self.tap("ArrowDown");
        }
        self.tap("KeyZ");
        assert_eq!(self.app.page(), 1, "{:?}", self.log);
    }
}

/// The games linked in are the game folders of the card the page
/// carries (the simulator's sample card), in the same order.
#[test]
fn the_linked_games_are_the_cards_game_folders() {
    let mut on_card: Vec<&str> = FILES
        .iter()
        .filter_map(|(path, _)| {
            path.strip_prefix("/CONSOLE/GAMES/")?
                .strip_suffix("/GAME.BIN")
        })
        .collect();
    on_card.sort();
    let linked: Vec<&str> = GAMES.iter().map(|g| g.folder).collect();
    assert_eq!(linked, on_card);
    for folder in on_card {
        let info = format!("/CONSOLE/GAMES/{folder}/INFO.TXT");
        assert!(FILES.iter().any(|(p, _)| *p == info), "{info}");
    }
}

/// Every game on the home screen starts from its tile, runs ten seconds
/// with a few keys held without stopping, makes pictures, and goes back
/// home.
#[test]
fn every_game_starts_runs_and_goes_home() {
    let mut p = Page::new();
    let tiles = p.app.console.home_games(&mut p.app.board).len();
    assert_eq!(tiles, GAMES.len(), "one tile per linked game");
    for game in GAMES {
        p.start(game.folder);
        assert_eq!(
            p.app.page(),
            2,
            "{} did not start: {:?}",
            game.folder,
            p.log
        );
        let frames = p.app.console.frames();
        let presents = p.app.board.screen.presents;
        // Start, then hold forward-ish keys as a player would.
        p.tap("Enter");
        p.tap("KeyZ");
        for code in ["KeyZ", "ArrowUp", "Digit2"] {
            p.app.controls.key(code, true);
        }
        p.frames(60 * 10);
        p.app.controls.release_all_keys();
        p.frames(2);
        assert_eq!(
            p.app.page(),
            2,
            "{} left the game: {:?}",
            game.folder,
            p.log
        );
        // A game on a still screen (a menu, PADTEST with nothing moving)
        // sleeps until input, so only "it ran" is asked here.
        let made = p.app.console.frames() - frames;
        assert!(made >= 20, "{}: {made} frames in 10 s", game.folder);
        assert!(p.app.board.screen.presents > presents, "{}", game.folder);
        assert!(
            !p.log.iter().any(|l| l.contains("stopped with an error")),
            "{}: {:?}",
            game.folder,
            p.log
        );
        p.leave();
    }
}

/// The console's pace follows the page's clock: a game at 30 a second
/// makes 30 frames a second of page time, whatever the page's rate.
#[test]
fn the_console_keeps_its_own_pace() {
    let mut p = Page::new();
    p.start("LANDER");
    let start = p.app.console.frames();
    p.frames(60 * 4);
    let made = p.app.console.frames() - start;
    assert!((115..=245).contains(&made), "{made} frames in 4 s");
    // A page at 144 a second makes no more console frames.
    let start = p.app.console.frames();
    for _ in 0..144 * 4 {
        p.now_ms += 1000.0 / 144.0;
        p.app.frame(p.now_ms);
    }
    let fast = p.app.console.frames() - start;
    assert!(fast.abs_diff(made) <= 8, "{fast} against {made}");
}

/// A hidden tab (no frames for a minute) does not make the console race
/// to catch up: it goes on from where it was.
#[test]
fn a_long_gap_is_dropped() {
    let mut p = Page::new();
    let before = p.app.board.clock.now_us;
    p.now_ms += 60_000.0;
    p.frame();
    let moved = p.app.board.clock.now_us - before;
    assert!(moved <= web_board::MAX_FRAME_GAP_US + 40_000, "{moved}");
}

/// CAMBER makes sound for the page's speakers.
#[test]
fn camber_makes_sound() {
    let mut p = Page::new();
    p.start("CAMBER");
    p.tap("Enter");
    p.frames(60 * 3);
    let made = p.app.board.audio.taken;
    assert!(made > 0, "no sound samples");
}

/// The settings survive a reload: the store's bytes, kept by the page,
/// give a new console the saved brightness.
#[test]
fn settings_are_kept_in_the_store() {
    let mut board = WebBoard::new();
    let mut store = settings_store::SettingsStore::new(web_board::SETTINGS_BASE);
    let s = store.load(&mut board.store);
    let changed = s.with_brightness(1).with_volume(2);
    store.save(&mut board.store, &changed).unwrap();
    let bytes = board.store.bytes.clone();

    let mut app = App::new();
    app.board.store.bytes.copy_from_slice(&bytes);
    app.start();
    assert_eq!(app.console.brightness(), 1);
    assert_eq!(app.console.volume(), 2);
    let fresh = Console::new();
    assert_ne!(
        fresh.brightness(),
        1,
        "the test needs a value off the default"
    );
}
