<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEAWDD5ACC9XtE6oAJaUnPV)_

## Problem

There was no way to get Mirador for iPhone and iPad to testers: no upload script, no privacy manifest (App Store Connect refuses an upload without one), and `Config/Shared.xcconfig` still named the original project's signing team, so a build without `Config/Local.xcconfig` could not be signed.

## Change

- `scripts/testflight` archives the app, checks its id, version, privacy manifests, Microsoft sign-in and that it names no push server, uploads it to TestFlight and tags the source as `testflight-<version>-<build>`. `--dry-run` stops before the upload. It makes no GitHub release and puts nothing on the App Store.
- `PrivacyInfo.xcprivacy` for the app and its extension.
- Mirador's own team (77Y6MT9465) in Config, `scripts/serve-ipa.sh` and the docs.
- `docs/fork-releases.md` (setup, testers, what Apple asks) and `CHANGELOG-FORK.md` (notes for testers).

Nothing in the app's code changes.

## Verification

VERIFICATION

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfk9MkfN4qQf5fkThX
