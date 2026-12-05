//! Turning a crash (a Rust panic) into an error.
//!
//! A bug in Typst or in tfw can panic on some input. One page must not stop
//! the whole build or `tfw dev`: [`catch_panic`] turns the panic into an
//! error of that page, with where it happened, and asks for a report.

use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use crate::diag::Diagnostic;

thread_local! {
    /// Whether this thread is inside [`catch_panic`].
    static CATCHING: Cell<bool> = const { Cell::new(false) };
    /// Where the last caught panic happened.
    static LOCATION: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Runs `f`; if it panics, returns an error that says `what` crashed.
///
/// Panics inside are not printed (they become the error); panics elsewhere
/// are reported as before.
pub fn catch_panic<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, Box<Diagnostic>> {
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
    let result = panic::catch_unwind(AssertUnwindSafe(f));
    CATCHING.set(outer);
    result.map_err(|payload| {
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown cause".into());
        let place = LOCATION.take().map(|l| format!(" (at {l})")).unwrap_or_default();
        let mut error = Diagnostic::error(format!("tfw crashed {what}: {message}{place}"));
        error.hints.push(
            "this is a bug in tfw or Typst, not in your site; please report it with the file that caused it"
                .into(),
        );
        Box::new(error)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_an_error() {
        let error = catch_panic("while testing", || -> u8 { panic!("boom {}", 1) }).unwrap_err();
        assert!(
            error
                .message
                .starts_with("tfw crashed while testing: boom 1 (at "),
            "{}",
            error.message
        );
        assert!(error.message.contains("guard.rs"), "{}", error.message);
        assert!(!error.hints.is_empty());
    }

    #[test]
    fn a_result_passes_through() {
        assert_eq!(catch_panic("while testing", || 7).unwrap(), 7);
        // Nested: the inner panic is caught by the inner call.
        let inner = catch_panic("outside", || catch_panic("inside", || panic!("x")));
        assert!(inner.unwrap().unwrap_err().message.contains("inside"));
    }
}
