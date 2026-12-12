//! Islands: interactive parts of a page (`island()` of `@typeset/web` and of
//! the templates). The converter leaves a placeholder element with
//! [`ISLAND_ATTR`]; the site engine fills it in from the page's [`Island`].

use crate::diag::SourceLocation;

/// The attribute of a placeholder: the index of its [`Island`] in
/// [`crate::Page::islands`].
pub const ISLAND_ATTR: &str = "data-typeset-island";

/// One `island()` call of a page.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Island {
    /// The TypeScript file in the assets: `islands/counter.tsx`.
    pub script: String,
    /// The props as JSON text, an object.
    pub props: String,
    /// When it is loaded ([`check_load`]), if the call says so.
    pub load: Option<String>,
    /// How far outside the screen `"visible"` starts: `200px`.
    pub margin: Option<String>,
    /// The longest `"idle"` waits, in milliseconds.
    pub timeout: Option<u32>,
    /// The call, in the author's file.
    pub location: Option<SourceLocation>,
}

/// Checks the value of `load`: a strategy's name, or `media(<query>)`.
pub fn check_load(load: &str) -> Result<(), String> {
    const NAMES: [&str; 5] = ["load", "idle", "visible", "interaction", "manual"];
    if NAMES.contains(&load) {
        return Ok(());
    }
    if let Some(query) = load
        .strip_prefix("media(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        // What browsers make of the rest is up to them: a query they do not
        // know never matches.
        let mut depth = 0_i32;
        let balanced = query.chars().all(|c| {
            depth += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            depth >= 0
        });
        if balanced && depth == 0 && !query.trim().is_empty() {
            return Ok(());
        }
        return Err(format!(
            "`{load}` is not a media query; write it like \"media((min-width: 800px))\""
        ));
    }
    Err(format!(
        "unknown `load` \"{load}\"; use \"load\", \"idle\", \"visible\", \"interaction\", \
         \"manual\" or \"media(<query>)\""
    ))
}

/// Checks the value of `margin`: one to four lengths in `px` or `%`, the
/// only ones browsers take there.
pub fn check_margin(margin: &str) -> Result<(), String> {
    let lengths: Vec<&str> = margin.split_whitespace().collect();
    let valid = (1..=4).contains(&lengths.len())
        && lengths.iter().all(|length| {
            *length == "0"
                || length
                    .strip_suffix("px")
                    .or_else(|| length.strip_suffix('%'))
                    .is_some_and(|number| number.parse::<f32>().is_ok_and(f32::is_finite))
        });
    if valid {
        Ok(())
    } else {
        Err(format!(
            "`margin` \"{margin}\" is not a length in `px` or `%`, like \"200px\""
        ))
    }
}

/// Checks that `path` names a file an island can be written in.
pub fn check_script(path: &str) -> Result<(), String> {
    let lower = path.to_ascii_lowercase();
    if [".ts", ".tsx", ".vue", ".svelte"]
        .iter()
        .any(|extension| lower.ends_with(extension))
    {
        Ok(())
    } else {
        Err(format!(
            "`{path}` is not a script of an island; use the path of a `.ts`, `.tsx`, `.vue` or \
             `.svelte` file in the assets, like \"islands/counter.tsx\""
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn margins() {
        for margin in ["200px", "0", "-10% 0px", "1.5px"] {
            assert_eq!(check_margin(margin), Ok(()), "{margin}");
        }
        for margin in ["", "2em", "px", "200", "1px 1px 1px 1px 1px", "infpx"] {
            assert!(check_margin(margin).is_err(), "{margin}");
        }
    }

    #[test]
    fn strategies() {
        for load in [
            "load",
            "manual",
            "media((min-width: 800px))",
            "media(print)",
        ] {
            assert_eq!(check_load(load), Ok(()), "{load}");
        }
        for load in [
            "",
            "Visible",
            "media()",
            "media((a)",
            "media(a)b)",
            "media(print",
        ] {
            assert!(check_load(load).is_err(), "{load}");
        }
    }
}
