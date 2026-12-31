# Releases of Nimbra

Mirador is a spin-off of [Nimbra](https://github.com/nimbra-mail/desktop) and is developed on its own. Nimbra goes on too, and what it fixes and adds can still be brought in here, release by release.

Every name in Mirador's code was changed from Nimbra, by a script that always makes the same thing of the same code (`scripts/rename-from-nimbra.py`). A release of Nimbra can't be merged as it is, because almost every file would differ by the name alone. So the release gets Mirador's name first, and only what really changed in it is brought in.

## Bringing one in

```sh
git remote add upstream https://github.com/nimbra-mail/desktop.git   # once
scripts/pull-upstream.sh --check    # is there a newer release?
scripts/pull-upstream.sh            # bring in the newest
```

It works on a branch of its own, `upstream-<release>`. When the release and Mirador changed the same lines, it stops and lists the files: settle them, `git add` them and `git commit`. Merge the pull request with a merge commit, never a squash: that is how git knows which release Mirador already has.

The engine, the iOS app and the Android app are brought up to date the same way, from here:

```sh
scripts/pull-upstream.sh --in ../mirador-core
```

Bring in the engine first when the desktop release needs a newer one. `Cargo.toml` then conflicts on the mirador-core lines: Nimbra names a release tag there, Mirador a commit of its own engine. Keep Mirador's lines, change every `rev` to the merged commit, and run `cargo update -p mirador-core -p imap-proto`.

## What to look at each time

- **New names.** `scripts/rename-from-nimbra.py . --check` lists where Nimbra's name is found and would be changed. New addresses of its website or its servers need a line in `ADDRESSES` or `KEEP` in that script, or they turn into addresses that aren't Mirador's.
- **New words.** A few languages bend the app's name (Czech, Polish, Hungarian, Finnish, Turkish, Albanian) or the words around it. The script knows the forms used so far.
- **What Mirador leaves out.** Nimbra's newsletter question (`src/news.rs`) and its support address (`src/diagnostics.rs`) are off here, and its downloads and update feed aren't used. Its gallery of community themes isn't either: Mirador has [a page of its own](https://metalcated.dev/mirador/themes), made from [themes.json](themes.json). Nimbra's gallery has no license, so take no theme from it that Nimbra or its members made. Its push server, which its developer runs for new-mail alerts on phones, was removed: keep `Config/Push.xcconfig` empty in the iOS app, no address in `PushStore.kt` in the Android app, and `ALLOWED_HOSTS` in the engine's `push.rs` empty. The privacy policy says that Mirador has none.
- **Nimbra's telemetry, which Mirador removed.** Nimbra counts how often it is opened and sends that to PostHog. A release that changes that code conflicts here: keep it deleted. It was `src/usage.rs` (what it said of the system is now `src/os.rs`), `usage_counts` in the engine's settings and backup, `UsageCounts.swift` in the iOS app and `UsageCounts.kt` in the Android app, with a switch in Settings, its words in every language, and `MIRADOR_POSTHOG_KEY` in the build and release scripts and the workflows. `git grep -i posthog` in each of the four should find only documentation. The privacy policy says that it is gone.

## What still says Nimbra, and why

- The licenses, the notices of whose work this is, and `CHANGELOG.md` for the releases Nimbra made.
- Marks in mail, signatures and settings written while the app was still named Nimbra: the engine reads them as its own (`legacy.rs` in mirador-core), and so do `src/composer.rs` and `src/app_icon.rs`. The key of the encrypted mail database is made from the old name too: with another, no database would open.
