//! `typeset info`: versions, target and cache folders.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use typeset_site::cache::CACHE_DIR;
use typeset_typst::PackageOptions;

use crate::site_cmd::Format;

#[derive(Debug, clap::Args)]
pub(crate) struct InfoArgs {
    /// How to report: `human` or `json` (one object), both on stdout.
    #[arg(long, value_enum, default_value_t = Format::Human)]
    format: Format,
}

pub(crate) fn run(args: &InfoArgs) -> ExitCode {
    let user_cache = dirs::cache_dir().map(|dir| dir.join("typeset"));
    let packages = PackageOptions::standard(Path::new(".")).cache;
    let path = |path: Option<&Path>| path.map(|p| p.to_string_lossy().into_owned());
    let info = serde_json::json!({
        "typeset": env!("CARGO_PKG_VERSION"),
        "typst": typeset_typst::TYPST_VERSION,
        "typescript": typeset_assets::typescript::VERSION,
        "rolldown": typeset_assets::ROLLDOWN_VERSION,
        "target": env!("CLI_BUILD_TARGET"),
        "cache": {
            "user": path(user_cache.as_deref()),
            "typst_packages": path(packages.as_deref()),
            "site": CACHE_DIR,
        },
    });
    let text = match args.format {
        Format::Json => format!("{info}\n"),
        Format::Human => {
            let or_none = |value: &serde_json::Value| {
                value
                    .as_str()
                    .map_or_else(|| "(none)".to_owned(), str::to_owned)
            };
            format!(
                "typeset     {}\nTypst       {}\nTypeScript  {}\nrolldown    {}\ntarget      {}\n\n\
                 cache folders\n  user            {}\n  Typst packages  {}\n  site            {} (in the site folder)\n",
                info["typeset"].as_str().unwrap_or_default(),
                info["typst"].as_str().unwrap_or_default(),
                info["typescript"].as_str().unwrap_or_default(),
                info["rolldown"].as_str().unwrap_or_default(),
                info["target"].as_str().unwrap_or_default(),
                or_none(&info["cache"]["user"]),
                or_none(&info["cache"]["typst_packages"]),
                CACHE_DIR,
            )
        }
    };
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
    ExitCode::SUCCESS
}
