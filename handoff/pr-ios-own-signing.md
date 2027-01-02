<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

The app is signed for Nimbra's own team, and its id `com.riangle.nimbra` and App Group belong to that team. So this fork could not be put on a real iPhone or iPad.

## Change

- The team, the bundle id, the App Group, the Keychain group and the push server come from `Config/Shared.xcconfig`, with the same values as before. A gitignored `Config/Local.xcconfig` replaces them (`Config/Local.example.xcconfig` shows how), so upstream's releases keep merging.
- Nimbra's push server can only push to Nimbra's own bundle id. A build without a push server registers nothing there, asks for nothing push needs when signing in, and tells of new mail from its own check in the background.
- Microsoft's redirect follows the bundle id: `msauth.<bundle id>://auth`.
- `docs/development.md` has a section on it, "Signing it yourself".

## Verification (screenshots and videos)

- TESTS-LINE
- New tests: a build without a push server registers nothing and tells of Microsoft's mail itself; the redirect of another bundle id; which addresses count as a push server; the App Group's fallback.
- DEVICE-LINE

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
