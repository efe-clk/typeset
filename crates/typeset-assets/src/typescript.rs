//! TypeScript's own compiler, `tsc` (KR-13).
//!
//! TypeScript 7 is a single, statically linked program that needs no
//! Node.js. typeset uses one pinned version and finds it, in order:
//!
//! 1. in typeset's `share` folder next to the program
//!    (`<prefix>/bin/typeset` → `<prefix>/share/typeset/typescript/<version>/`),
//!    where the Docker image installs it;
//! 2. in the user's cache (`~/.cache/typeset/typescript/<version>/`);
//! 3. otherwise it downloads the official npm package of Microsoft
//!    (`@typescript/typescript-linux-<arch>`) into the cache, checking its
//!    SHA-512 against the one written here.
//!
//! The package's `lib/` folder holds `tsc` and the `lib.*.d.ts` files it
//! needs beside it.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use sha2::{Digest, Sha512};

/// The pinned TypeScript version. Upgrades are deliberate, separate changes:
/// update the version, both URLs and both checksums together.
pub const VERSION: &str = "7.0.2";

/// The npm package for this machine: download URL and its SHA-512 (hex).
fn package() -> Result<(&'static str, &'static str), String> {
    match std::env::consts::ARCH {
        "x86_64" => Ok((
            "https://registry.npmjs.org/@typescript/typescript-linux-x64/-/typescript-linux-x64-7.0.2.tgz",
            "11875fd9c360eeb8025899f109d27e177577f4ef2285bdfb78702ed4b2bca00162ce04d06cf38aef31c75db3edf2b5f6e023aa3835de237b087f47c25c6ec7fc",
        )),
        "aarch64" => Ok((
            "https://registry.npmjs.org/@typescript/typescript-linux-arm64/-/typescript-linux-arm64-7.0.2.tgz",
            "421e1e538ff2df20e39df8e3c8f62284c8f9fce0c8966b7e073bb5ece23e7e24910d6e7b4265394a237addec4f44d24f294cdc73520d6b535776b27e32a1e351",
        )),
        arch => Err(format!(
            "TypeScript {VERSION} is not available for this processor ({arch}); typeset supports x86_64 and aarch64 Linux"
        )),
    }
}

/// The `tsc` program, found or downloaded. `online: false` never downloads.
pub fn tsc(online: bool) -> Result<PathBuf, String> {
    for dir in candidates() {
        let program = dir.join("lib").join("tsc");
        if program.is_file() {
            return Ok(program);
        }
    }
    let Some(cache) = cache_dir() else {
        return Err("TypeScript is not installed and there is no cache folder to download it to (HOME is not set)".into());
    };
    // One download at a time; another thread may have finished it.
    static DOWNLOADING: Mutex<()> = Mutex::new(());
    let _guard = DOWNLOADING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if cache.join("lib").join("tsc").is_file() {
        return Ok(cache.join("lib").join("tsc"));
    }
    if !online {
        return Err(format!(
            "TypeScript {VERSION} is not installed, and `--offline` does not allow downloading it; run the build once online (it is saved in `{}`)",
            cache.display()
        ));
    }
    download(&cache)?;
    Ok(cache.join("lib").join("tsc"))
}

/// Where an installed TypeScript is looked for, in order.
fn candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(prefix) = std::env::current_exe()
        .ok()
        .and_then(|exe| fs::canonicalize(exe).ok())
        .and_then(|exe| exe.parent()?.parent().map(Path::to_owned))
    {
        dirs.push(prefix.join("share/typeset/typescript").join(VERSION));
    }
    dirs.extend(cache_dir());
    dirs
}

fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("typeset/typescript").join(VERSION))
}

/// Downloads, checks and unpacks the package into `target`.
fn download(target: &Path) -> Result<(), String> {
    let (url, sha512) = package()?;
    let fail = |what: &str, err: &dyn std::fmt::Display| {
        format!("downloading TypeScript {VERSION} from {url}: {what}: {err}")
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(concat!("typeset/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    let mut data = Vec::new();
    agent
        .get(url)
        .call()
        .map_err(|err| fail("request", &err))?
        .into_body()
        .into_reader()
        .read_to_end(&mut data)
        .map_err(|err| fail("reading", &err))?;
    let got = hex(&Sha512::digest(&data));
    if got != sha512 {
        return Err(format!(
            "downloading TypeScript {VERSION} from {url}: the file is not the expected one (SHA-512 {got}, expected {sha512}); nothing was installed"
        ));
    }

    // Unpack next to the target and rename, so a half-written folder is
    // never taken for an installed one.
    let parent = target.parent().ok_or("no cache folder")?;
    fs::create_dir_all(parent).map_err(|err| fail("creating the cache folder", &err))?;
    let temporary = parent.join(format!(".{VERSION}.{}", std::process::id()));
    let _ = fs::remove_dir_all(&temporary);
    fs::create_dir_all(&temporary).map_err(|err| fail("creating the cache folder", &err))?;
    let unpack = || -> Result<(), String> {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(data.as_slice()));
        for entry in archive.entries().map_err(|err| fail("unpacking", &err))? {
            let mut entry = entry.map_err(|err| fail("unpacking", &err))?;
            let path = entry
                .path()
                .map_err(|err| fail("unpacking", &err))?
                .into_owned();
            // npm packages put everything under `package/`; keep `lib/` and
            // the license files.
            let Ok(inner) = path.strip_prefix("package") else {
                continue;
            };
            let keep = inner.starts_with("lib")
                || matches!(inner.to_str(), Some("LICENSE" | "NOTICE.txt"));
            if keep {
                // `unpack_in` refuses paths that leave the folder.
                entry
                    .unpack_in(&temporary)
                    .map_err(|err| fail("unpacking", &err))?;
            }
        }
        Ok(())
    };
    let unpacked = unpack().and_then(|()| {
        // The files are in `temporary/package/`.
        let inner = temporary.join("package");
        if inner.is_dir() {
            Ok(inner)
        } else {
            Err(fail("unpacking", &"the package has no `package/` folder"))
        }
    });
    let inner = match unpacked {
        Ok(inner) => inner,
        Err(err) => {
            let _ = fs::remove_dir_all(&temporary);
            return Err(err);
        }
    };
    if !inner.join("lib/tsc").is_file() {
        let _ = fs::remove_dir_all(&temporary);
        return Err(fail("unpacking", &"the package has no `lib/tsc`"));
    }
    match fs::rename(&inner, target) {
        Ok(()) => {}
        // Another typeset got there first.
        Err(_) if target.join("lib/tsc").is_file() => {}
        Err(err) => {
            let _ = fs::remove_dir_all(&temporary);
            return Err(fail("installing", &err));
        }
    }
    let _ = fs::remove_dir_all(&temporary);
    Ok(())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_as_hex() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
        assert_eq!(hex(&Sha512::digest(b"")).len(), 128);
    }

    #[test]
    fn package_for_this_machine() {
        let (url, sha512) = package().unwrap();
        assert!(url.contains(VERSION), "{url}");
        assert_eq!(sha512.len(), 128);
    }
}
