//! Turning a crash (a Rust panic) into an error.
//!
//! A bug in Typst or in typeset can panic on some input. One page must not stop
//! the whole build or `typeset dev`: [`catch_panic`] turns the panic into an
//! error of that page, with where it happened, and asks for a report.

use crate::diag::Diagnostic;

/// Runs `f`; if it panics, returns an error that says `what` crashed.
///
/// Panics inside are not printed (they become the error); panics elsewhere
/// are reported as before. See [`typeset_html::guard`].
pub fn catch_panic<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, Box<Diagnostic>> {
    typeset_html::guard::catch(what, f).map_err(|crash| {
        let mut error = Diagnostic::error(crash.to_string());
        error.hints.push(
            "this is a bug in typeset or Typst, not in your site; please report it with the file that caused it"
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
                .starts_with("typeset crashed while testing: boom 1 (at "),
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
