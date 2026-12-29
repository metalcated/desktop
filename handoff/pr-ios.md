<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEAWDD5ACC9XtE6oAJaUnPV)_

## Problem

The app could only be put on devices by hand. App Store Connect refuses an upload whose privacy manifest is missing, and there was no way to send a build to TestFlight.

## Change

- Privacy manifests for the app and its notification extension: UserDefaults, file times, and `statfs` in SQLCipher (the reasons its makers declare).
- `scripts/testflight`: archives, checks ids, versions, manifests and that the build has no push server or usage counts of the original project, uploads, then tags the build and gives it a page under Releases. `--dry-run` stops before the upload.
- `CHANGELOG-FORK.md`, `docs/fork-releases.md` (setup, testers, what Apple asks, where a new name goes) and a fork notice on the readme.

No Swift code changed.

## Verification (screenshots and videos)

- On a Mac with Xcode 27.3: `scripts/testflight --dry-run` archived and passed its checks as `dev.metalcated.nimbra`, team 77Y6MT9465. Both manifests are in the archive and cover every listed API its two programs import.
- Unit tests on an iPhone simulator: 1,209 of 1,210 passed. The one failure, `StarredFirstTests/offOrWithNothingStarredItIsThePlainList`, fails on main too.
- Not tried: signing for the App Store and the upload. They need the app's record and an App Store Connect key.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfk9MkfN4qQf5fkThX
