<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

Initials, buttons, the welcome, adding an account, the first sync, pull to refresh and Inbox zero are drawn in gradients with glows behind them. Mike wants flat, clean colors everywhere. The Mac and Android already have them (metalcated/desktop PR 12, metalcated/android PR 5).

## Change

- Each of those is drawn in one flat color, in every theme, light and dark, with the Mac's values. The glows and the aurora are gone.
- A color picked for someone is drawn as picked. Its initials take a darker ink of the same hue where white would not read.
- Kept: the fade where a row runs out of sight, and the app's icon.
- A test fails when a gradient comes back.

The `Aurora` picture is not used any more and is left in place until Mike says it can go.

## Verification (screenshots and videos)

- 1,123 of 1,124 tests pass in the iPhone 18 Pro simulator. The one that fails, `StarredFirstTests/offOrWithNothingStarredItIsThePlainList`, fails on main too in US Eastern time.
- Opened in the iPhone and iPad simulators on sample data, before and after. Not on a real device yet.

Each picture: light before, light after, dark before, dark after.

![Inbox](https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-flat-inbox.png)
![Welcome](https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-flat-welcome.png)
![Adding an account](https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-flat-add-account.png)
![A new message](https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-flat-compose.png)
![Inbox zero](https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-flat-inbox-zero.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
