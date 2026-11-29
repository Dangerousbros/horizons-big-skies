//! A watch on the game's loop, for finding a stall from the log alone: silent while all is well. A thread of its own
//! looks four times a second and says (once each time it happens, and again when it ends)
//! - when one of this mod's hooks has run a second or more (`enter`), and which;
//! - when neither a window tick nor a frame has come for three seconds in a world (`beat`), so a stall anywhere in
//!   the game's loop shows in the log even where no mod's hook is to blame (a minimised window stops both too).
//!
//! The same as Ranges' [api] has (ranges/native/api/src/watch.rs), copied so Wilds has it without Ranges too; each
//! mod's own, so the line says whose hook it was.
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

struct Watch {
    who: &'static str,
    /// The hook running now and when it began (None between hooks).
    inside: Mutex<Option<(&'static str, Instant)>>,
    /// Milliseconds since `start` at the newest window tick or frame in a world (0: not watched).
    beat: AtomicU64,
    start: Instant,
}

static WATCH: Mutex<Option<&'static Watch>> = Mutex::new(None);

fn watch(who: &'static str) -> &'static Watch {
    let mut w = WATCH.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(w) = *w {
        return w;
    }
    let new: &'static Watch =
        Box::leak(Box::new(Watch { who, inside: Mutex::new(None), beat: AtomicU64::new(0), start: Instant::now() }));
    *w = Some(new);
    let spawned = std::thread::Builder::new().name(format!("{who} watch")).spawn(move || look(new));
    if let Err(e) = spawned {
        log::warn!(target: "horizon_mod_watch", "[{who} watch] no thread to watch from: {e}");
    }
    new
}

fn look(w: &'static Watch) {
    let (mut long, mut stalled): (Option<(&str, f32)>, Option<f32>) = (None, None);
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let inside = *w.inside.lock().unwrap_or_else(|e| e.into_inner());
        match (inside, long) {
            (Some((hook, at)), _) if at.elapsed() >= Duration::from_secs(1) => {
                let s = at.elapsed().as_secs_f32();
                // (said at once, then every five seconds while it lasts)
                if long.is_none_or(|(h, said)| h != hook || s - said >= 5.0) {
                    log::warn!(target: "horizon_mod_watch", "[{} watch] still in {hook} after {s:.1} s", w.who);
                    long = Some((hook, s));
                }
            }
            (None, Some((hook, s))) => {
                log::warn!(target: "horizon_mod_watch", "[{} watch] {hook} came back (it ran over {s:.1} s)", w.who);
                long = None;
            }
            _ => {}
        }
        let beat = w.beat.load(Ordering::Relaxed);
        if beat == 0 {
            continue;
        }
        let gap = (w.start.elapsed().as_millis() as u64).saturating_sub(beat) as f32 / 1000.0;
        match stalled {
            None if gap >= 3.0 => {
                let held = inside.map_or_else(|| "no hook of this mod's".to_owned(), |(h, _)| format!("in {h}"));
                log::warn!(target: "horizon_mod_watch", "[{} watch] no frame or tick for {gap:.1} s ({held}): the game's loop is held (or the window is minimised)", w.who);
                stalled = Some(gap);
            }
            Some(_) if gap < 1.0 => {
                log::warn!(target: "horizon_mod_watch", "[{} watch] the game's loop runs again", w.who);
                stalled = None;
            }
            _ => {}
        }
    }
}

/// Marks this mod as running `hook` until the guard drops.
pub fn enter(who: &'static str, hook: &'static str) -> Inside {
    let w = watch(who);
    *w.inside.lock().unwrap_or_else(|e| e.into_inner()) = Some((hook, Instant::now()));
    Inside(w)
}

pub struct Inside(&'static Watch);

impl Drop for Inside {
    fn drop(&mut self) {
        *self.0.inside.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// A window tick or frame came in a world: the loop is moving. (Ranges' watch beats for the pack; Wilds' own copy
/// only watches its hooks.)
#[allow(dead_code)]
pub fn beat(who: &'static str) {
    let w = watch(who);
    w.beat.store((w.start.elapsed().as_millis() as u64).max(1), Ordering::Relaxed);
}

/// Out of the world (its ticks may stop for good): the ticks aren't watched until `beat` again.
#[allow(dead_code)]
pub fn rest(who: &'static str) {
    watch(who).beat.store(0, Ordering::Relaxed);
}
