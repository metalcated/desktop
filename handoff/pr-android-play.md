<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEAWDD5ACC9XtE6oAJaUnPV)_

## Problem

There was no way to make a build of Mirador that Google Play takes: every build had the number 1 and none was an app bundle. And by the code, snoozing a conversation on Android 10 or 11 closed the app: `SnoozeAlarms.kt` asked `canScheduleExactAlarms()`, which only Android 12 and newer have.

## Change

- `scripts/play-testing` runs the tests, builds the app bundle, signs it with an upload key, checks its id, version, build number and signature, and tags the source as `play-<version>-<build>`. `--dry-run` tags nothing, `--make-key` makes the key once. It makes no GitHub release and uploads nothing itself.
- `app/build.gradle.kts` takes the version and the build number from the script; any other build stays 0.1.0 (1).
- `SnoozeAlarms.kt` asks for the Android version first, as `EventAlarms.kt` does already.
- Lint stopped every release build over an old `androidx.fragment` that Google's libraries bring. The fault is in `FragmentActivity`, which Mirador doesn't use, so that one check is off, with the reason beside it.
- `docs/fork-releases.md` (setup, signing, testers) and `CHANGELOG-FORK.md` (notes for testers).

## Verification

Tried in the cloud, with a throwaway upload key:

- 1,171 unit tests pass. Two of them (`SnoozeTest`, the space in "6:00 PM") fail under Java 21 and pass under Java 17, which `docs/development.md` asks for.
- `scripts/play-testing --dry-run` builds, signs and checks `Mirador-0.1.0-26123114.aab`, 51 MB, and the signature is the key's.
- Lint no longer reports the snooze call, which it did before. Google's `bundletool` accepts the bundle and reads the right id, version and build number from it.
- All native libraries are laid out for 16 KB memory pages, which Google Play asks for.

Not tried: snoozing on a device with Android 10 or 11, and the upload to Google Play.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfk9MkfN4qQf5fkThX
