# Releasing Mirador

How the desktop app gets onto its own [Releases](https://github.com/metalcated/mirador-desktop/releases) page. The
original project's way, in [releasing.md](releasing.md) (`scripts/release` and the workflows named there), needs its
keys and its website and is not for this fork. The phones have pages of their own: `docs/fork-releases.md` in
[metalcated/mirador-ios](https://github.com/metalcated/mirador-ios) and [metalcated/mirador-android](https://github.com/metalcated/mirador-android).

```sh
scripts/fork-release --dry-run   # builds, signs and notarizes the Mac app, and publishes nothing
scripts/fork-release             # the release
```

The Mac app is built, signed and notarized on the maintainer's Mac, so its certificate never leaves it. That makes a
draft release and pushes its tag; the tag starts `.github/workflows/fork-release.yml`, which builds Windows and Linux
on GitHub, adds them and publishes the draft. If a build fails, the draft stays a draft and nobody sees it. While GitHub
Actions is off, `--mac-only` publishes with the Mac's files alone.

An installed copy finds the next release by itself and takes it only when it is Mirador's: signed by its Apple team
on a Mac, by its update key on Windows and Linux. A copy from the Microsoft Store asks the Store instead, and a build of
one's own says that a release is there and opens its page. One from a .deb or .rpm has the system install it from
Mirador's package source (`source()` in `src/update.rs`).
Until the first release is published, every check finds nothing newer.

## Linux, after each release

On Linux every copy looks at Mirador's own download server, https://downloads.metalcated.dev/releases/mirador/, and
nowhere else: **until the release's files are there, no Linux copy hears of it.** Once the release is published on
GitHub, download its Linux files and the `latest-tarball-*` and `latest-appimage-*` feeds, run `scripts/linux-mirror.sh`
on them, and copy the folder it makes to the server, the feeds and indexes last ([platforms.md](platforms.md) has the
commands). For that address the server logs only the requests it refuses, not checks and downloads: the [privacy
policy](privacy.md#updates) says so, so keep it that way. A missing file leaves no trace there either, so request each
file once after copying it: one with the wrong permissions is refused, and would put the people who ask for it in that
log.

The same folder is the package source of the .deb and the .rpm (`linux/package-source`), signed with the package key:
the system updates them from it, by its own updates or when asked to in Mirador. Fill the folder before the first
.deb or .rpm with this source goes out: apt reports an error for a source that has no index yet.

## Versions and notes

A version is the Nimbra release that Mirador is on, and two digits of its own: 0.1.8801, 0.1.8802… on Nimbra 0.1.88,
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
   downloaded once. Keep it in `~/.config/mirador`, readable by you alone, and name it in `~/.config/mirador/release.env`:

   ```sh
   MIRADOR_NOTARY_KEY="$HOME/.config/mirador/AuthKey_XXXXXXXXXX.p8"
   MIRADOR_NOTARY_KEY_ID=XXXXXXXXXX
   MIRADOR_NOTARY_ISSUER=xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
   ```

3. **The update key**, `~/.config/mirador/update-key.pem`. Its public half is `UPDATE_KEY` in `src/update.rs`. Without it
   no installed copy on Windows or Linux can be updated, so a copy belongs in a password manager.
4. **The package key**, `~/.config/mirador/apt-signing-key.asc`, which signs the Linux package source
   ([platforms.md](platforms.md#linux)). `scripts/package-key.sh` makes it, once. Without it no copy installed from a .deb
   or .rpm can be updated from that source, so a copy belongs in a password manager.
5. **The Microsoft sign-in**, `MIRADOR_MICROSOFT_CLIENT_ID` in `~/.config/mirador/oauth.env`.
6. The GitHub CLI signed in (`gh auth login`), and about 60 GB free for the two builds.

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

- **An Arch package.** The tarball and the AppImage run there.
- **Homebrew, WinGet and the like**, which name the original project's app.
