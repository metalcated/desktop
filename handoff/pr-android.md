<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEAWDD5ACC9XtE6oAJaUnPV)_

## Problem

There was no release to download: every build had version number 1, and was signed by hand with a debug key.

## Change

- `scripts/fork-release`: tests, builds, signs and checks the APK, then makes the GitHub release with its checksum and notes. `--dry-run` publishes nothing.
- A version number that rises with every release (`nimbra.versionCode` and `nimbra.versionName`; without them a build is as before).
- `--make-key` makes the release key once, as the successor of the debug key, so a phone with an earlier build takes a release over it and keeps its accounts.
- `CHANGELOG-FORK.md`, `docs/fork-releases.md` and a fork notice on the readme.

No Kotlin code changed.

## Verification (screenshots and videos)

- In a Linux container with throwaway keys and a stand-in app id: all 1,144 unit tests passed; `scripts/fork-release --dry-run` built and signed an APK that `apksigner` verifies for Android 10 and newer, with both keys in its history.
- It stops with a clear message off main, with uncommitted changes, and without a release key, and puts the notes back when a build fails.
- Not tried: installing a release over the app on a real phone, and publishing.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfk9MkfN4qQf5fkThX
