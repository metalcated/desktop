//! Updates on Linux. The .deb's and the .rpm's Mirador says that a newer version is there, and
//! Update opens its page on GitHub: Mirador has no package sources of its own, and a program
//! run by one person can't replace what the system installed. Had it such sources
//! (`PACKAGE_SOURCES`), the system would install the version once asked to: PackageKit (what
//! GNOME Software and KDE Discover use) refreshes the package lists and installs it from the
//! repository, only if its signature is trusted; the desktop asks for the administrator's
//! password itself, and a restart opens the new Mirador.
//!
//! The tarball's Mirador (installed by its install.sh into ~/.local, or run where it was
//! unpacked) updates itself, as Mirador does on Windows. It reads its own feed on Mirador's
//! download server (`MIRROR`), `latest-tarball-<machine>.json`: the newest version, its tarball for this machine,
//! the tarball's SHA-256, and Mirador's Ed25519 signature of that machine, version and
//! checksum (made in `.github/workflows/fork-release.yml`, checked with the key in `update.rs`). A
//! tarball that fails either check is never kept. A checked one's binary and its WPE WebKit
//! (`lib/mirador`, where the binary looks for it) are unpacked into ~/.cache/mirador/update,
//! and once Mirador quits both take the old ones' place together (`SWAP_TARBALL`): a step
//! that fails puts the old pair back, so a binary never runs with another version's WPE.
//!
//! Releases no longer publish `latest-linux-<machine>.json`, the feed 0.1.65 and older read:
//! their updater unpacks only the binary, which since 0.1.66 can't start without its WPE
//! WebKit. Finding no feed, they keep the version they have.
//!
//! The AppImage updates itself the same way, from `latest-appimage-<machine>.json`: the new
//! AppImage, checked as the tarball is (its signed text names it an AppImage, so neither can
//! pass for the other), waits in the update folder and takes the old file's place, under its
//! name, once Mirador quits.
//!
//! Other copies (Arch's package, which pacman updates, a build of one's own) are
//! left to their own way (`bundle`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail};
use futures::StreamExt as _;
use zbus::{Connection, OwnedObjectPath, Proxy};

use super::{
    Manifest, Progress, Reporter, Stage, UPDATE_KEY, download, newer, report, signed_with, work_dir,
};

/// Whether the .deb and the .rpm add a package source that has Mirador's next version. They
/// don't: the original project's has its own app. With one, `install` has the system
/// install it.
pub(super) const PACKAGE_SOURCES: bool = false;

/// Mirador's own download server, which `scripts/linux-mirror.sh` makes the folder for: the
/// feeds, each version's files in a folder of its name, and the package sources (the address
/// in `linux/package-source`, once they are in use).
pub(super) const MIRROR: &str = "https://downloads.metalcated.dev/releases/mirador/";

/// Where the .deb and the .rpm install Mirador.
const INSTALLED: &str = "/usr/bin/mirador";

/// PackageKit's names, flags and codes (pk-enum.h).
const PACKAGEKIT: &str = "org.freedesktop.PackageKit";
const TRANSACTION: &str = "org.freedesktop.PackageKit.Transaction";
/// PK_FILTER_ENUM_NONE, as a bitfield.
const FILTER_NONE: u64 = 1 << 1;
/// PK_TRANSACTION_FLAG_ENUM_ONLY_TRUSTED, as a bitfield: only signed packages.
const ONLY_TRUSTED: u64 = 1 << 1;
/// PK_EXIT_ENUM_SUCCESS.
const EXIT_SUCCESS: u32 = 1;

/// In the update folder: the checked binary and its WPE WebKit (as in the tarball, under
/// `bin` and `lib`), or the AppImage, and the file with its version.
const BINARY: &str = "bin/mirador";
const WPE: &str = "lib/mirador";
/// The app's icons and metainfo, as install.sh puts them under `<prefix>/share`. An update
/// brings them too, so a new icon reaches the launcher (`SWAP_TARBALL`).
const ICONS: &str = "share/icons/hicolor";
const METAINFO: &str = "share/metainfo";
const APPIMAGE: &str = "mirador.AppImage";
const VERSION: &str = "version";

/// How this Mirador was installed, which says how it updates.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Install {
    /// The .deb's or the .rpm's, in /usr/bin: the system installs its updates.
    Package,
    /// The tarball's, in a folder this person can write to: Mirador replaces it itself.
    Tarball,
    /// An AppImage in a folder this person can write to: Mirador replaces the file itself.
    AppImage,
}

impl Install {
    /// The file the update folder keeps the checked update as.
    fn staged_name(self) -> &'static str {
        match self {
            Install::AppImage => APPIMAGE,
            _ => BINARY,
        }
    }
}

/// How the Mirador at `exe` was installed, if it updates at all.
fn install_of(exe: &Path) -> Option<Install> {
    if crate::program::appimage().is_some_and(|file| file == exe) {
        return exe
            .parent()
            .is_some_and(can_write)
            .then_some(Install::AppImage);
    }
    if exe == Path::new(INSTALLED) {
        return installed_version().is_some().then_some(Install::Package);
    }
    // Copies a system keeps (Arch's package in /usr, Nix, a Snap) are theirs to update.
    let kept = ["/usr", "/nix", "/snap"]
        .iter()
        .any(|folder| exe.starts_with(folder));
    (!kept && exe.parent().is_some_and(can_write)).then_some(Install::Tarball)
}

/// Whether this process may write into `folder` (replace a file in it), without writing.
fn can_write(folder: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt as _;
    let Ok(path) = std::ffi::CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `path` is a valid C string that outlives the call.
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

/// The installed Mirador this process runs from: the .deb's, the .rpm's, the tarball's, or
/// the AppImage file.
pub fn bundle() -> Option<PathBuf> {
    let exe = crate::program::path().ok()?.canonicalize().ok()?;
    install_of(&exe).map(|_| exe)
}

/// Whether this process runs from where the .deb and the .rpm install Mirador. Asks no package
/// manager, as `install_of` does: Settings asks this each time it draws.
pub(super) fn from_a_package() -> bool {
    crate::program::path()
        .and_then(|exe| exe.canonicalize())
        .is_ok_and(|exe| exe == Path::new(INSTALLED))
}

/// Whether the system installs updates for the Mirador at `install` (the .deb's, the
/// .rpm's), rather than Mirador itself (the tarball's).
pub(super) fn by_the_system(install: &Path) -> bool {
    install_of(install) == Some(Install::Package)
}

/// The feed for the Mirador at `install`: the Linux release's own for this machine for the
/// tarball and the AppImage, which has their download; the tarball's too for the .deb and the
/// .rpm, read for the newest version only; otherwise the build's.
pub(super) fn feed(build: &str, install: &Path) -> String {
    match install_of(install) {
        Some(Install::Tarball | Install::Package) => {
            format!("{MIRROR}latest-tarball-{}.json", std::env::consts::ARCH)
        }
        Some(Install::AppImage) => {
            format!("{MIRROR}latest-appimage-{}.json", std::env::consts::ARCH)
        }
        _ => build.to_string(),
    }
}

/// Where the download server has `version`'s `file`: the only address an update is taken from.
fn address(version: &str, file: &str) -> String {
    format!("{MIRROR}{version}/{file}")
}

/// What the release signs for the tarball: the machine, the version and the tarball's
/// checksum, so a genuine tarball can't be passed off as another version or machine's.
fn signed_text(machine: &str, version: &str, sha256: &str) -> String {
    format!(
        "mirador-linux-update\nmachine={machine}\nversion={version}\nsha256={}\n",
        sha256.to_ascii_lowercase()
    )
}

/// What the release signs for the AppImage: as for the tarball, and that it is an AppImage.
fn appimage_signed_text(machine: &str, version: &str, sha256: &str) -> String {
    format!(
        "mirador-linux-update\nkind=appimage\nmachine={machine}\nversion={version}\nsha256={}\n",
        sha256.to_ascii_lowercase()
    )
}

/// Downloads this install's update into `work`: the tarball's binary, or the AppImage,
/// each kept only if it is the one Mirador released for this version and machine.
pub(super) fn fetch_and_unpack(
    agent: &ureq::Agent,
    manifest: &Manifest,
    work: &Path,
    reporter: &Reporter,
) -> Result<()> {
    if bundle().and_then(|file| install_of(&file)) == Some(Install::AppImage) {
        return fetch_appimage(agent, manifest, work, reporter);
    }
    let machine = std::env::consts::ARCH;
    let version = &manifest.version;
    let top = format!("mirador-{version}-linux-{machine}");
    if manifest.url != address(version, &format!("{top}.tar.gz")) {
        bail!("{}", t!("system-update-error-not-ours"));
    }
    let text = signed_text(machine, version, &manifest.sha256);
    if !signed_with(&UPDATE_KEY, &text, &manifest.signature) {
        bail!("{}", t!("system-update-error-not-signed"));
    }
    let bytes = download(agent, manifest, reporter)?;
    let tarball = work.join("mirador.tar.gz");
    std::fs::write(&tarball, &bytes).with_context(|| t!("system-update-error-saving"))?;
    // Its binary and its WPE WebKit, checked above with the rest of the tarball; nothing of
    // an update unpacked before.
    for old in [BINARY, WPE, "share"] {
        let _ = std::fs::remove_dir_all(work.join(old));
        let _ = std::fs::remove_file(work.join(old));
    }
    // WPE WebKit when the tarball carries it (one built without it has none), and then it
    // must come too: the binary opens only its own build's.
    let listed = Command::new("tar")
        .arg("-tzf")
        .arg(&tarball)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .with_context(|| t!("system-update-error-saving"))?;
    let listing = String::from_utf8_lossy(&listed.stdout);
    let carries = |path: &str| {
        listing
            .lines()
            .any(|line| line.starts_with(&format!("{top}/{path}/")))
    };
    let carries_wpe = carries(WPE);
    let mut paths = vec![BINARY];
    if carries_wpe {
        paths.push(WPE);
    }
    // The icons and metainfo are not needed to run: an update without them is still whole.
    paths.extend([ICONS, METAINFO].into_iter().filter(|path| carries(path)));
    let unpacked = listed.status.success()
        && untar(&tarball, work, &top, &paths).with_context(|| t!("system-update-error-saving"))?;
    let _ = std::fs::remove_file(&tarball);
    let binary = work.join(BINARY);
    if !unpacked || !binary.is_file() || (carries_wpe && !work.join(WPE).is_dir()) {
        bail!("{}", t!("system-update-error-damaged"));
    }
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755))
        .with_context(|| t!("system-update-error-saving"))?;
    // Last, so a half-saved update is never taken for a ready one.
    std::fs::write(work.join(VERSION), version)
        .with_context(|| t!("system-update-error-saving"))?;
    Ok(())
}

/// Unpacks `paths` (under the tarball's top folder `top`) from `tarball` into `work`, as
/// they are under the top folder. False when tar fails.
fn untar(tarball: &Path, work: &Path, top: &str, paths: &[&str]) -> std::io::Result<bool> {
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(tarball)
        .arg("-C")
        .arg(work)
        .args(["--no-same-owner", "--strip-components=1"])
        .args(paths.iter().map(|path| format!("{top}/{path}")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

/// Downloads the AppImage for this machine into `work`, and keeps it only if it is the one
/// Mirador released for this version and machine.
fn fetch_appimage(
    agent: &ureq::Agent,
    manifest: &Manifest,
    work: &Path,
    reporter: &Reporter,
) -> Result<()> {
    let machine = std::env::consts::ARCH;
    let version = &manifest.version;
    let name = format!("mirador-{version}-linux-{machine}.AppImage");
    if manifest.url != address(version, &name) {
        bail!("{}", t!("system-update-error-not-ours"));
    }
    let text = appimage_signed_text(machine, version, &manifest.sha256);
    if !signed_with(&UPDATE_KEY, &text, &manifest.signature) {
        bail!("{}", t!("system-update-error-not-signed"));
    }
    // Checked against the size and checksum the signature covers.
    let bytes = download(agent, manifest, reporter)?;
    let file = work.join(APPIMAGE);
    std::fs::write(&file, &bytes).with_context(|| t!("system-update-error-saving"))?;
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))
        .with_context(|| t!("system-update-error-saving"))?;
    // Last, so a half-saved update is never taken for a ready one.
    std::fs::write(work.join(VERSION), version)
        .with_context(|| t!("system-update-error-saving"))?;
    Ok(())
}

/// The tarball's or the AppImage's update waiting in the update folder, if one is and it is
/// newer than this one. One that is not (it has been put in place) is cleared away.
fn staged_binary(install: Install) -> Option<String> {
    let work = work_dir()?;
    let version = std::fs::read_to_string(work.join(VERSION)).ok()?;
    let version = version.trim();
    if newer(version, env!("CARGO_PKG_VERSION")) && work.join(install.staged_name()).is_file() {
        return Some(version.to_string());
    }
    let _ = std::fs::remove_dir_all(&work);
    None
}

/// The version that opens with a restart, when it is newer than this one: for the .deb and
/// the .rpm, the one the system has installed (by Mirador's update or by Software Updater);
/// for the tarball, the one waiting in the update folder.
pub fn staged() -> Option<String> {
    match install_of(&bundle()?)? {
        Install::Package => {
            let version = installed_version()?;
            newer(&version, env!("CARGO_PKG_VERSION")).then_some(version)
        }
        install => staged_binary(install),
    }
}

/// The installed package's version, from dpkg, or from rpm where there is no dpkg (Fedora,
/// openSUSE). The .rpm's version is the release's alone (its release number is apart), as
/// PackageKit names it.
fn installed_version() -> Option<String> {
    query(
        "dpkg-query",
        &["--show", "--showformat=${Version}", "mirador"],
    )
    .or_else(|| query("rpm", &["--query", "--queryformat=%{VERSION}", "mirador"]))
}

/// What `program` prints, trimmed, when it succeeds and prints something.
fn query(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !version.is_empty()).then_some(version)
}

/// Once this process has quit, opens the installed Mirador again if `relaunch`. For the .deb
/// and the .rpm the system has already put it in place; the tarball's is put in place here.
pub fn install_on_quit(relaunch: bool) {
    let Some(exe) = bundle() else {
        return;
    };
    if let Some(install @ (Install::Tarball | Install::AppImage)) = install_of(&exe) {
        replace_on_quit(&exe, install, relaunch);
        return;
    }
    if !relaunch || staged().is_none() {
        return;
    }
    // The path goes in as an argument, never into the script's text.
    let script = r#"
pid="$1"; app="$2"
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
exec "$app"
"#;
    let _ = Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("mirador-update")
        .arg(std::process::id().to_string())
        .arg(INSTALLED)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Installs `version` from Mirador's package source through PackageKit, saying how far it
/// has got in `reporter`. Blocking: run off the main thread. The desktop asks for the
/// password; refused, it is an error.
pub fn install(version: &str, reporter: &Reporter) -> Result<()> {
    let result = install_reporting(version, reporter);
    report(reporter, None);
    result
}

/// Puts the AppImage waiting at `$2` in the place of the file at `$3`, once process `$1` has
/// quit: a copy beside it, renamed over it, so it is never half there. Opens it if `$4` is 1.
const SWAP_APPIMAGE: &str = r#"
pid="$1"; new="$2"; exe="$3"; relaunch="$4"
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
if cp "$new" "$exe.new" && chmod 755 "$exe.new" && mv -f "$exe.new" "$exe"; then
  rm -f "$new"
else
  rm -f "$exe.new"
fi
[ "$relaunch" = 1 ] && exec "$exe"
exit 0
"#;

/// Puts the tarball's update waiting in folder `$2` (`bin/mirador`, and `lib/mirador` when it
/// carries WPE WebKit) in the place of the binary at `$3` and of its WPE WebKit beside it
/// (`../lib/mirador`, where it looks for it), once process `$1` has quit. Opens it if `$4`
/// is 1.
///
/// The binary and its WPE WebKit must stay a pair. Both are first copied beside the old ones
/// (`*.new`), which a failure removes again, leaving the install as it was. Then three
/// renames: the old folder aside (`mirador.old`), the new one in, the new binary over the old.
/// A rename that fails undoes the ones before it; the old folder goes only once all three
/// are done.
///
/// Once they are, the app's icons and metainfo in the update (`share/...`) replace those
/// beside the install (`../share`), each copied beside its old one and renamed over it, and
/// the icon cache is refreshed, as install.sh does: only files already there, so an install
/// never gets icons it did not have. The desktop file is left alone (install.sh writes its
/// own, with the binary's path).
const SWAP_TARBALL: &str = r#"
pid="$1"; work="$2"; exe="$3"; relaunch="$4"
while kill -0 "$pid" 2>/dev/null; do sleep 0.2; done
lib="$(dirname "$(dirname "$exe")")/lib"
wpe=""
[ -d "$work/lib/mirador" ] && wpe=1
rm -rf "$exe.new" "$lib/mirador.new" "$lib/mirador.old"
clean() { rm -rf "$exe.new" "$lib/mirador.new"; }
done=""
if [ -n "$wpe" ] && ! { mkdir -p "$lib" && cp -a "$work/lib/mirador" "$lib/mirador.new"; }; then
  clean
elif ! { cp "$work/bin/mirador" "$exe.new" && chmod 755 "$exe.new"; }; then
  clean
elif [ -z "$wpe" ]; then
  if mv -f "$exe.new" "$exe"; then done=1; else clean; fi
else
  aside=""
  if [ -e "$lib/mirador" ]; then
    if mv "$lib/mirador" "$lib/mirador.old"; then aside=1; else aside=failed; fi
  fi
  if [ "$aside" = failed ]; then
    clean
  elif ! mv "$lib/mirador.new" "$lib/mirador"; then
    [ -z "$aside" ] || mv "$lib/mirador.old" "$lib/mirador"
    clean
  elif ! mv -f "$exe.new" "$exe"; then
    rm -rf "$lib/mirador"
    [ -z "$aside" ] || mv "$lib/mirador.old" "$lib/mirador"
    clean
  else
    rm -rf "$lib/mirador.old"
    done=1
  fi
fi
if [ -n "$done" ] && [ -d "$work/share" ]; then
  share="$(dirname "$(dirname "$exe")")/share"
  for new in "$work"/share/icons/hicolor/*/apps/dev.metalcated.mirador.png \
    "$work"/share/metainfo/dev.metalcated.mirador.metainfo.xml; do
    [ -f "$new" ] || continue
    old="$share/${new#"$work/share/"}"
    [ -f "$old" ] || continue
    if ! { cp "$new" "$old.new" && chmod 644 "$old.new" && mv -f "$old.new" "$old"; }; then
      rm -f "$old.new"
    fi
  done
  if [ -d "$share/icons/hicolor" ] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -q -t "$share/icons/hicolor" || true
  fi
fi
[ -z "$done" ] || rm -rf "$work/bin" "$work/lib" "$work/share"
[ "$relaunch" = 1 ] && exec "$exe"
exit 0
"#;

/// Once this process has quit, puts the waiting update in the place of the install at `exe`
/// (`SWAP_TARBALL`, `SWAP_APPIMAGE`), and opens it if `relaunch`. Does nothing when no update
/// is waiting.
fn replace_on_quit(exe: &Path, install: Install, relaunch: bool) {
    if staged_binary(install).is_none() {
        return;
    }
    let Some(work) = work_dir() else {
        return;
    };
    let (script, new) = match install {
        Install::AppImage => (SWAP_APPIMAGE, work.join(APPIMAGE)),
        _ => (SWAP_TARBALL, work),
    };
    let _ = swap(script, std::process::id(), &new, exe, relaunch).spawn();
}

/// The command that runs `script` for process `pid`. Paths go in as arguments, never into
/// the script's text.
fn swap(script: &str, pid: u32, new: &Path, exe: &Path, relaunch: bool) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(script)
        .arg("mirador-update")
        .arg(pid.to_string())
        .arg(new)
        .arg(exe)
        .arg(if relaunch { "1" } else { "0" })
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn install_reporting(version: &str, reporter: &Reporter) -> Result<()> {
    if !bundle().is_some_and(|exe| by_the_system(&exe)) {
        bail!("{}", t!("system-update-error-not-deb"));
    }
    let progress = |done: u32| {
        report(
            reporter,
            Some(Progress {
                version: version.to_string(),
                stage: Stage::Downloading {
                    done: u64::from(done.min(100)),
                    total: Some(100),
                },
            }),
        )
    };
    progress(0);
    // zbus's async API, each step driven on this thread (`zbus::block_on`).
    let bus = zbus::block_on(Connection::system())
        .with_context(|| t!("system-update-error-reaching-system"))?;
    // The update for Mirador, after the package lists are read again: the version asked
    // for, from the package source. A refresh that isn't forced keeps lists the system
    // thinks are fresh (dnf, for up to 48 hours), which may not have it yet: forced once
    // more before it is said not to be there.
    let mut found = None;
    for force in [false, true] {
        zbus::block_on(run(&bus, "RefreshCache", &(force,), |_, _| {}, |_| {}))?;
        zbus::block_on(run(
            &bus,
            "GetUpdates",
            &(FILTER_NONE,),
            |_, id| {
                if update_matches(id, version) {
                    found = Some(id.to_string());
                }
            },
            |_| {},
        ))?;
        if found.is_some() {
            break;
        }
    }
    let Some(id) = found else {
        bail!(
            "{}",
            t!("system-update-error-not-in-source", version = version)
        );
    };
    zbus::block_on(run(
        &bus,
        "UpdatePackages",
        &(ONLY_TRUSTED, vec![id]),
        |_, _| {},
        progress,
    ))?;
    if installed_version().as_deref() != Some(version) {
        bail!(
            "{}",
            t!("system-update-error-not-installed", version = version)
        );
    }
    report(
        reporter,
        Some(Progress {
            version: version.to_string(),
            stage: Stage::Verifying,
        }),
    );
    Ok(())
}

/// Whether a PackageKit package id ("name;version;arch;data") is Mirador at `version`. An
/// .rpm's id carries its release number too ("0.1.28-1").
fn update_matches(id: &str, version: &str) -> bool {
    let mut parts = id.split(';');
    parts.next() == Some("mirador")
        && parts.next().is_some_and(|v| {
            v == version
                || v.strip_prefix(version)
                    .and_then(|rest| rest.strip_prefix('-'))
                    .is_some_and(|release| !release.is_empty())
        })
}

/// Runs one PackageKit transaction to its end: `method` with `body`, each package it names
/// to `package` (its info and id), and its percentage to `percent`. Allowed to ask for the
/// password, which the desktop shows.
async fn run<B>(
    bus: &Connection,
    method: &str,
    body: &B,
    mut package: impl FnMut(u32, &str),
    percent: impl Fn(u32),
) -> Result<()>
where
    B: serde::Serialize + zbus::DynamicType,
{
    let packagekit = Proxy::new(bus, PACKAGEKIT, "/org/freedesktop/PackageKit", PACKAGEKIT)
        .await
        .with_context(|| t!("system-update-error-reaching-packagekit"))?;
    let path: OwnedObjectPath =
        packagekit
            .call("CreateTransaction", &())
            .await
            .map_err(|error| {
                anyhow!(
                    "{}",
                    t!(
                        "system-update-error-no-packagekit",
                        error = error.to_string()
                    )
                )
            })?;
    let transaction = Proxy::new(bus, PACKAGEKIT, path.into_inner(), TRANSACTION)
        .await
        .with_context(|| t!("system-update-error-reaching-packagekit"))?;
    let mut hints = vec!["interactive=true".to_string()];
    if let Ok(locale) = std::env::var("LANG") {
        hints.push(format!("locale={locale}"));
    }
    transaction
        .call::<_, _, ()>("SetHints", &(hints,))
        .await
        .with_context(|| t!("system-update-error-asking-packagekit"))?;
    // Listened to before the call, so no signal is missed.
    let mut signals = transaction
        .receive_all_signals()
        .await
        .with_context(|| t!("system-update-error-listening-packagekit"))?;
    transaction
        .call::<_, _, ()>(method, body)
        .await
        .with_context(|| t!("system-update-error-asking-packagekit-to", method = method))?;
    let mut error: Option<String> = None;
    while let Some(message) = signals.next().await {
        let header = message.header();
        let Some(member) = header.member() else {
            continue;
        };
        match member.as_str() {
            "Package" => {
                if let Ok((info, id, _)) = message.body().deserialize::<(u32, String, String)>() {
                    package(info, &id);
                }
            }
            "ItemProgress" => {
                if let Ok((_, _, done)) = message.body().deserialize::<(String, u32, u32)>()
                    && done <= 100
                {
                    percent(done);
                }
            }
            "ErrorCode" => {
                if let Ok((_, details)) = message.body().deserialize::<(u32, String)>() {
                    error = Some(details);
                }
            }
            "Finished" => {
                let (exit, _) = message
                    .body()
                    .deserialize::<(u32, u32)>()
                    .with_context(|| t!("system-update-error-reading-packagekit"))?;
                if exit == EXIT_SUCCESS {
                    return Ok(());
                }
                return Err(anyhow!(error.unwrap_or_else(|| {
                    t!("system-update-error-unfinished").to_string()
                })));
            }
            "Destroy" => break,
            _ => {}
        }
    }
    Err(anyhow!(error.unwrap_or_else(|| {
        t!("system-update-error-packagekit-stopped").to_string()
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the system's temporary one, empty.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirador-swap-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Writes `text` to `path`, making its folders.
    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    /// The id of a process that has ended, for the swap not to wait for.
    fn gone() -> u32 {
        let mut child = Command::new("true").spawn().unwrap();
        child.wait().unwrap();
        child.id()
    }

    /// An installed tarball (`<root>/install`: the old binary and WPE WebKit) and an update
    /// waiting for it (`<root>/work`), the new pair, with WPE WebKit when `wpe`.
    fn installed_and_waiting(root: &Path, wpe: bool) -> (PathBuf, PathBuf) {
        let (install, work) = (root.join("install"), root.join("work"));
        put(&install.join("bin/mirador"), "old binary");
        put(
            &install.join("lib/mirador/libWPEWebKit-2.0.so.1"),
            "old wpe",
        );
        put(
            &install.join("lib/mirador/wpe-webkit-2.0/WPEWebProcess"),
            "old process",
        );
        put(&work.join("bin/mirador"), "new binary");
        if wpe {
            put(&work.join("lib/mirador/libWPEWebKit-2.0.so.1"), "new wpe");
        }
        (install.join("bin/mirador"), work)
    }

    fn run_swap(work: &Path, exe: &Path) {
        let status = swap(SWAP_TARBALL, gone(), work, exe, false)
            .status()
            .unwrap();
        assert!(status.success());
    }

    /// Whether permissions hold here (not for root), for the checks that need a write to fail.
    fn permissions_hold() -> bool {
        // SAFETY: no arguments, no side effects.
        unsafe { libc::geteuid() != 0 }
    }

    fn read_only(dir: &Path, yes: bool) {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = if yes { 0o555 } else { 0o755 };
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn a_tarball_update_replaces_the_binary_and_its_wpe_together() {
        let root = scratch("both");
        let (exe, work) = installed_and_waiting(&root, true);
        run_swap(&work, &exe);
        let lib = root.join("install/lib");
        assert_eq!(read(&exe), "new binary");
        assert_eq!(read(&lib.join("mirador/libWPEWebKit-2.0.so.1")), "new wpe");
        // The old folder is gone whole, not merged into.
        assert!(!lib.join("mirador/wpe-webkit-2.0").exists());
        assert!(!lib.join("mirador.old").exists() && !lib.join("mirador.new").exists());
        assert!(!root.join("install/bin/mirador.new").exists());
        assert!(!work.join("bin").exists() && !work.join("lib").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_tarball_update_brings_the_new_icons_where_install_put_them() {
        let root = scratch("icons");
        let (exe, work) = installed_and_waiting(&root, true);
        let share = root.join("install/share");
        let icon = "icons/hicolor/256x256/apps/dev.metalcated.mirador.png";
        let metainfo = "metainfo/dev.metalcated.mirador.metainfo.xml";
        put(&share.join(icon), "old icon");
        put(&share.join(metainfo), "old metainfo");
        put(&work.join("share").join(icon), "new icon");
        put(&work.join("share").join(metainfo), "new metainfo");
        // A size the install never had is not added.
        let unknown = "icons/hicolor/1024x1024/apps/dev.metalcated.mirador.png";
        put(&work.join("share").join(unknown), "new big icon");
        run_swap(&work, &exe);
        assert_eq!(read(&exe), "new binary");
        assert_eq!(read(&share.join(icon)), "new icon");
        assert_eq!(read(&share.join(metainfo)), "new metainfo");
        assert!(!share.join(unknown).exists());
        assert!(!share.join(format!("{icon}.new")).exists());
        assert!(!work.join("share").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_update_without_wpe_replaces_only_the_binary() {
        let root = scratch("binary");
        let (exe, work) = installed_and_waiting(&root, false);
        run_swap(&work, &exe);
        assert_eq!(read(&exe), "new binary");
        assert_eq!(
            read(&root.join("install/lib/mirador/libWPEWebKit-2.0.so.1")),
            "old wpe"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wpe_that_cannot_be_copied_leaves_the_old_pair() {
        if !permissions_hold() {
            return;
        }
        let root = scratch("lib-locked");
        let (exe, work) = installed_and_waiting(&root, true);
        let lib = root.join("install/lib");
        read_only(&lib, true);
        run_swap(&work, &exe);
        read_only(&lib, false);
        assert_eq!(read(&exe), "old binary");
        assert_eq!(read(&lib.join("mirador/libWPEWebKit-2.0.so.1")), "old wpe");
        assert!(!lib.join("mirador.new").exists() && !lib.join("mirador.old").exists());
        // Still waiting, for the next quit.
        assert_eq!(read(&work.join("bin/mirador")), "new binary");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_binary_that_cannot_be_copied_leaves_the_old_pair() {
        if !permissions_hold() {
            return;
        }
        let root = scratch("bin-locked");
        let (exe, work) = installed_and_waiting(&root, true);
        let (bin, lib) = (root.join("install/bin"), root.join("install/lib"));
        read_only(&bin, true);
        run_swap(&work, &exe);
        read_only(&bin, false);
        assert_eq!(read(&exe), "old binary");
        assert_eq!(read(&lib.join("mirador/libWPEWebKit-2.0.so.1")), "old wpe");
        assert!(lib.join("mirador/wpe-webkit-2.0/WPEWebProcess").exists());
        assert!(!lib.join("mirador.new").exists() && !lib.join("mirador.old").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_mirador_at_that_version_is_the_update() {
        assert!(update_matches(
            "mirador;0.1.28;arm64;nimbra.me_apt",
            "0.1.28"
        ));
        assert!(update_matches("mirador;0.1.28;amd64;", "0.1.28"));
        assert!(!update_matches("mirador;0.1.27;arm64;", "0.1.28"));
        assert!(!update_matches("mirador-tools;0.1.28;arm64;", "0.1.28"));
        assert!(!update_matches("other;mirador;0.1.28", "0.1.28"));
    }

    #[test]
    fn only_miradors_signature_for_this_machine_version_and_file_is_taken() {
        use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};
        use base64::Engine as _;
        const SHA: &str = "d0d8030a50fa031a48be09b83a7d431be96e9d6581c54e85a04cc4da604fc81a";
        let ours = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = <[u8; 32]>::try_from(ours.public_key().as_ref()).unwrap();
        let sign = |key: &Ed25519KeyPair, machine, version| {
            let signature = key.sign(signed_text(machine, version, SHA).as_bytes());
            base64::engine::general_purpose::STANDARD.encode(signature)
        };
        let good = sign(&ours, "x86_64", "0.1.60");
        let check = |machine, version, signature: &str| {
            signed_with(&public, &signed_text(machine, version, SHA), signature)
        };
        assert!(check("x86_64", "0.1.60", &good));
        // Another machine's tarball, another version, someone else's key.
        assert!(!check("aarch64", "0.1.60", &good));
        assert!(!check("x86_64", "0.1.61", &good));
        let theirs = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
        assert!(!check(
            "x86_64",
            "0.1.60",
            &sign(&theirs, "x86_64", "0.1.60")
        ));
        // A Windows signature for the same version and checksum is not a Linux one.
        let windows = format!("mirador-windows-update\nversion=0.1.60\nsha256={SHA}\n");
        let windows =
            base64::engine::general_purpose::STANDARD.encode(ours.sign(windows.as_bytes()));
        assert!(!check("x86_64", "0.1.60", &windows));
    }

    #[test]
    fn a_tarball_signature_is_not_an_appimage_one() {
        use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};
        use base64::Engine as _;
        const SHA: &str = "d0d8030a50fa031a48be09b83a7d431be96e9d6581c54e85a04cc4da604fc81a";
        let ours = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = <[u8; 32]>::try_from(ours.public_key().as_ref()).unwrap();
        let sign = |text: String| {
            base64::engine::general_purpose::STANDARD.encode(ours.sign(text.as_bytes()))
        };
        let appimage = appimage_signed_text("x86_64", "0.1.60", SHA);
        let tarball = signed_text("x86_64", "0.1.60", SHA);
        assert!(signed_with(&public, &appimage, &sign(appimage.clone())));
        assert!(!signed_with(&public, &appimage, &sign(tarball.clone())));
        assert!(!signed_with(&public, &tarball, &sign(appimage.clone())));
        assert!(!signed_with(
            &public,
            &appimage_signed_text("aarch64", "0.1.60", SHA),
            &sign(appimage)
        ));
    }

    #[test]
    fn copies_a_system_keeps_are_not_replaced() {
        for path in [
            "/usr/local/bin/mirador",
            "/nix/store/abc-mirador/bin/mirador",
            "/snap/mirador/1/bin/mirador",
        ] {
            assert_eq!(install_of(Path::new(path)), None, "{path}");
        }
        // Where its tarball is unpacked, in a folder this process can write to.
        let folder = std::env::temp_dir().join(format!("mirador-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(install_of(&folder.join("mirador")), Some(Install::Tarball));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// 0.1.65 and older read `latest-linux-<machine>.json` and unpack only the binary, which
    /// can't start without its WPE WebKit: the tarball's feed is one they never read, and
    /// the one releases publish.
    #[test]
    fn the_tarball_reads_a_feed_old_updaters_never_do() {
        let folder = scratch("feed");
        let feed = feed(
            "https://github.com/metalcated/mirador-desktoplatest.json",
            &folder.join("mirador"),
        );
        let name = format!("latest-tarball-{}.json", std::env::consts::ARCH);
        assert_eq!(feed, format!("{MIRROR}{name}"));
        // A build of one's own reads the same one.
        assert_eq!(feed, super::super::PUBLIC_FEED);
        let workflow = include_str!("../.github/workflows/fork-release.yml");
        assert!(workflow.contains("feed latest-tarball .tar.gz"));
        assert!(!workflow.contains("latest-linux-x86_64.json"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The folder `scripts/linux-mirror.sh` makes for the download server is laid out as this
    /// Mirador reads it, and the packages' source, once there is one, is on the same server.
    #[test]
    fn the_download_server_has_what_this_mirador_reads() {
        let script = include_str!("../scripts/linux-mirror.sh");
        assert!(script.contains(r#"add "$file" "$mirror/$version""#));
        assert!(script.contains(r#""$address/$version/$(basename "$file")""#));
        assert!(script.contains(r#">"$mirror/$(basename "$feed")""#));
        assert_eq!(
            address("0.1.8801", "mirador-0.1.8801-linux-x86_64.tar.gz"),
            "https://downloads.metalcated.dev/releases/mirador/0.1.8801/mirador-0.1.8801-linux-x86_64.tar.gz"
        );
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/linux/package-source");
        let address = std::fs::read_to_string(source).ok();
        assert_eq!(address.is_some(), PACKAGE_SOURCES);
        if let Some(address) = address {
            assert_eq!(format!("{}/", address.trim_end()), MIRROR);
        }
    }

    #[test]
    fn an_rpm_update_names_its_release_too() {
        assert!(update_matches("mirador;0.1.28-1;x86_64;mirador", "0.1.28"));
        assert!(!update_matches("mirador;0.1.28-;x86_64;mirador", "0.1.28"));
        assert!(!update_matches("mirador;0.1.2-1;x86_64;mirador", "0.1.28"));
        assert!(!update_matches(
            "mirador;0.1.281-1;x86_64;mirador",
            "0.1.28"
        ));
    }
}
