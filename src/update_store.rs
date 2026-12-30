//! Updates of the Microsoft Store's package (see `update.rs`). Only the Store may replace
//! it, so Mirador asks the Store, through Windows, whether it has a newer package, and says
//! so; Update opens Mirador's page in the Store, which installs it. Windows asks with what it
//! knows of the package itself: Mirador hands it nothing.
//!
//! The Store answers from memory when asked more than once in 30 minutes or ten times a day
//! (`StoreContext.GetAppAndOptionalStorePackageUpdatesAsync`'s limits), which every six
//! hours stays under.

use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow};
use windows::Services::Store::StoreContext;
use windows::Win32::UI::Shell::IInitializeWithWindow;
use windows::core::Interface as _;

use super::{Found, newer};

/// Mirador Mail's page in the Microsoft Store.
pub const PAGE: &str = "ms-windows-store://pdp/?ProductId=9NZLDGTRVCGM";

/// `AsyncStatus::Started`, by its number: the crate that has its name isn't one of ours.
const STARTED: i32 = 0;

/// How long the Store gets to answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// Asks the Store whether it has a newer package than this one. Blocking. A package the
/// Store doesn't know (one installed by hand) is an error, as being offline is.
pub(super) fn check() -> Result<Found> {
    let updates = ask().with_context(|| t!("system-update-error-asking"))?;
    if updates.is_empty() {
        return Ok(Found::Current);
    }
    Ok(Found::Available(newest_named(
        &updates,
        env!("CARGO_PKG_VERSION"),
    )))
}

/// The versions of the packages the Store has updates for, as `x.y.z`.
fn ask() -> Result<Vec<String>> {
    let context = StoreContext::GetDefault()?;
    // A program that isn't UWP has to say which window it asks for.
    if let Some(window) = crate::taskbar::main_window() {
        let owned: IInitializeWithWindow = context.cast()?;
        // SAFETY: a live window of this process, and a COM object of its own.
        unsafe { owned.Initialize(window)? };
    }
    let asked = context.GetAppAndOptionalStorePackageUpdatesAsync()?;
    let since = Instant::now();
    while asked.Status()?.0 == STARTED {
        if since.elapsed() > PATIENCE {
            asked.Cancel()?;
            return Err(anyhow!("the Store did not answer"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut versions = Vec::new();
    for update in asked.GetResults()? {
        let version = update.Package()?.Id()?.Version()?;
        // The fourth number is the Store's own, always 0.
        versions.push(format!(
            "{}.{}.{}",
            version.Major, version.Minor, version.Build
        ));
    }
    Ok(versions)
}

/// The newest of `versions` when it is newer than `running`; otherwise nothing, as Windows
/// may describe the package that is installed rather than the one that is waiting.
fn newest_named(versions: &[String], running: &str) -> String {
    versions
        .iter()
        .filter(|version| newer(version, running))
        .fold(String::new(), |newest, version| {
            if newest.is_empty() || newer(version, &newest) {
                version.clone()
            } else {
                newest
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_names_a_version_only_when_it_is_newer() {
        let of = |versions: &[&str]| {
            let versions: Vec<String> = versions.iter().map(|v| v.to_string()).collect();
            newest_named(&versions, "0.1.88")
        };
        assert_eq!(of(&["0.1.8801"]), "0.1.8801");
        assert_eq!(of(&["0.1.8801", "0.1.8902", "0.1.87"]), "0.1.8902");
        // The installed one: there is an update, and its number isn't known.
        assert_eq!(of(&["0.1.88"]), "");
    }

    /// Outside a package Windows has no Store to ask: an answer or an error, never a hang
    /// or a crash.
    #[test]
    fn asking_without_a_package_comes_back() {
        let _ = check();
    }
}
