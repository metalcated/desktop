# Releasing this fork

How this fork's desktop app gets onto its own [Releases](https://github.com/metalcated/desktop/releases) page. The
original project's way, in [releasing.md](releasing.md) (`scripts/release` and the workflows named there), needs its
keys and its website and is not for this fork. The phones have pages of their own: `docs/fork-releases.md` in
[metalcated/ios](https://github.com/metalcated/ios) and [metalcated/android](https://github.com/metalcated/android).

```sh
scripts/fork-release --dry-run   # builds, signs and notarizes the Mac app, and publishes nothing
scripts/fork-release             # the release
```

The Mac app is built, signed and notarized on the maintainer's Mac, so its certificate never leaves it. That makes a
draft release and pushes its tag; the tag starts `.github/workflows/fork-release.yml`, which builds Windows and Linux
on GitHub, adds them and publishes the draft. If a build fails, the draft stays a draft and nobody sees it. While GitHub
Actions is off, `--mac-only` publishes with the Mac's files alone.

An installed copy finds the next release by itself and takes it only when it is this fork's: signed by its Apple team
on a Mac, by its update key on Windows and Linux.

## Versions and notes

A version is the Nimbra release the fork is on, and two digits of the fork's own: 0.1.8801, 0.1.8802… on Nimbra 0.1.88,
and 0.1.8901 on 0.1.89. It rises with every release of either (`scripts/fork-version.py`; no part may pass 65535, for
Windows). It is written on a commit beside main, which the tag points to: main keeps Nimbra's version, so pulling the
next Nimbra release has nothing to settle there.

Notes go under Unreleased in [CHANGELOG-FORK.md](../CHANGELOG-FORK.md) as changes land. `CHANGELOG.md` stays Nimbra's.

## One-time setup

### On the Mac

1. **The Developer ID Application certificate** in the login keychain. The one there runs out on **1 February 2027**:
   make the next one before (Xcode › Settings › Accounts › Manage Certificates). Apps signed and notarized before that
   day keep working.
2. **An App Store Connect key**, which notarizes the Mac app and uploads the phone app to TestFlight: App Store Connect ›
   Users and Access › Integrations › App Store Connect API › Team Keys, with the role App Manager. Apple lets it be
   downloaded once. Keep it in `~/.config/nimbra`, readable by you alone, and name it in `~/.config/nimbra/release.env`:

   ```sh
   NIMBRA_NOTARY_KEY="$HOME/.config/nimbra/AuthKey_XXXXXXXXXX.p8"
   NIMBRA_NOTARY_KEY_ID=XXXXXXXXXX
   NIMBRA_NOTARY_ISSUER=xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
   ```

3. **The update key**, `~/.config/nimbra/update-key.pem`. Its public half is `UPDATE_KEY` in `src/update.rs`. Without it
   no installed copy on Windows or Linux can be updated, so a copy belongs in a password manager.
4. **The Microsoft sign-in**, `NIMBRA_MICROSOFT_CLIENT_ID` in `~/.config/nimbra/oauth.env`.
5. The GitHub CLI signed in (`gh auth login`), and about 60 GB free for the two builds.

### On GitHub

1. **Switch off the original project's workflows** before Actions is turned on, or a tag starts them too: Actions ›
   each of announce-release, ci, linux, macos, pr-title, vouch-gate, vouch-label, vouch-manage, windows and wpe › ••• ›
   Disable workflow. Fork release stays on.
2. **The environment `release`** (Settings › Environments), for tags `v*` only, with the secret `UPDATE_KEY`: the text of
   `update-key.pem`.
3. **The repository secret `MICROSOFT_CLIENT_ID`** (Settings › Secrets and variables › Actions).
4. **A trial**: Actions › Fork release › Run workflow builds Windows and Linux, keeps the files with the run and
   publishes nothing.

## What is not released

- **.deb and .rpm packages.** They add the original project's package sources, and would be replaced by its app.
- **Homebrew, WinGet and the like**, which name the original project's app.

## Another name

Every place a new name goes, before the first public release (afterwards an id can't change without losing what is
installed under it):

- **What people read**: `locales/` (about 4,600 lines say Nimbra), about 200 strings in `src/`, the wordmark in
  `src/print.rs`, the icon.
- **The release**: `APP_NAME` and `FILE_NAME` in `scripts/fork.env`, together with the file names in
  `src/update_windows.rs`, `src/update_linux.rs`, `scripts/bundle-linux.sh`, `scripts/appimage.sh` and
  `windows/installer.iss`.
- **The Mac app**: the name, `Nimbra.app` and the bundle id in `scripts/bundle-macos.sh`, `scripts/widgets-macos.sh` and
  `scripts/sign-macos.sh`. Its id is still the original's, `com.riangle.nimbra`, so a Mac can't have both apps side by
  side.
- **Windows and Linux**: `windows/installer.iss` (its `AppId`, folder and registry names), `linux/`, and
  `com.riangle.nimbra` in `src/`.
- **Mail already on a computer** is in a folder named after the app (`src/folders.rs`): a new name has to bring it along.
- **Links to the original project** in the app: help, reporting an issue, and support (`src/help.rs`,
  `src/diagnostics.rs`).
- The credit stays: this is a modified version of Nimbra, under the GPL, with its source here.
