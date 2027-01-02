<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

A phone keeps one app per id and updates it only from the same signer. A build of this fork is called `com.riangle.nimbra` like Nimbra's own, so the two can't be on one phone, and Microsoft's sign-in would need a second address in the Entra app beside the iPhone's.

## Change

- `nimbra.applicationId` in the gitignored `local.properties` gives the build an id of its own. Without it nothing changes, so upstream's releases keep merging. An id of the wrong shape stops the build.
- Microsoft's redirect follows the id, in the manifest and in the sign-in: `msauth.<app id>://auth`, the same one as the iPhone app under that id.
- `docs/development.md` has a section on it, "An app id of your own".

## Verification (screenshots and videos)

- Built both ways: with the default id the merged manifest is as before; with `dev.metalcated.nimbra` the package, the file providers and the redirect all follow it. OAuthConfigTest and AppModelTest pass with either (10 of 10).
- A release build with the new id builds. Its lint check stops it, as on main, for an old Fragment library that comes with Firebase (`InvalidFragmentVersionForActivityResult`; the app uses no fragments), so it is built with `-x lintVitalRelease`.
- DEVICE-LINE

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
