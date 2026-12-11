//! Turning a crash (a Rust panic) into an error.
//!
//! A bug in typeset or in a library it uses can panic on some input. One page or
//! file must not stop the whole build or `typeset dev`: [`catch`] turns the
//! panic into a [`Crash`], with where it happened, for the caller to report
//! as that page's or file's error.
//!
//! In debug builds, `TEST_TYPESET_CRASH=<text>` makes every guarded call whose
//! description contains `<text>` panic, so tests can check that each guard
//! holds.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

/// What to tell the user after a crash.
pub const REPORT: &str =
    "this is a bug in typeset, not in your site; please report it with the file that caused it";

thread_local! {
    /// Whether this thread is inside [`catch`].
    static CATCHING: Cell<bool> = const { Cell::new(false) };
    /// Where the last caught panic happened.
    static LOCATION: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// A caught panic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crash {
    /// What crashed, as given to [`catch`] (`while compiling \`a.typ\``).
    pub what: String,
    /// The panic's message.
    pub message: String,
    /// Where in the source it happened, if known.
    pub location: Option<String>,
}

impl fmt::Display for Crash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "typeset crashed {}: {}", self.what, self.message)?;
        if let Some(location) = &self.location {
            write!(f, " (at {location})")?;
        }
        Ok(())
    }
}

/// Runs `f`; if it panics, returns a [`Crash`] that says `what` crashed.
///
/// Panics inside are not printed (they become the error); panics elsewhere
/// are reported as before.
pub fn catch<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, Crash> {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if CATCHING.get() {
                let location = info.location().map(ToString::to_string);
                LOCATION.set(location);
            } else {
                previous(info);
            }
        }));
    });

    let outer = CATCHING.replace(true);
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        test_crash(what);
        f()
    }));
    CATCHING.set(outer);
    result.map_err(|payload| Crash {
        what: what.to_owned(),
        message: payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown cause".into()),
        location: LOCATION.take(),
    })
}

/// Panics if this is a debug build and `TEST_TYPESET_CRASH` is in `what`.
fn test_crash(what: &str) {
    if cfg!(debug_assertions)
        && let Ok(text) = std::env::var("TEST_TYPESET_CRASH")
        && !text.is_empty()
        && what.contains(&text)
    {
        panic!("crash asked for by TEST_TYPESET_CRASH");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_a_crash() {
        let crash = catch("while testing", || -> u8 { panic!("boom {}", 1) }).unwrap_err();
        assert_eq!(crash.what, "while testing");
        assert_eq!(crash.message, "boom 1");
        assert!(crash.location.as_deref().unwrap().contains("guard.rs"));
        assert!(
            crash
                .to_string()
                .starts_with("typeset crashed while testing: boom 1 (at "),
            "{crash}"
        );
    }

    #[test]
    fn a_result_passes_through() {
        assert_eq!(catch("while testing", || 7).unwrap(), 7);
        // Nested: the inner panic is caught by the inner call.
        let inner = catch("outside", || catch("inside", || panic!("x")));
        assert_eq!(inner.unwrap().unwrap_err().what, "inside");
    }
}
