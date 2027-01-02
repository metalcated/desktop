<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

Initials, buttons, the welcome, adding an account, the first sync, pull to refresh and Inbox zero are drawn in gradients with glows behind them. Mike wants flat, clean colors everywhere. The Mac already has them (metalcated/desktop PR 12).

## Change

- Each of those is drawn in one flat color, in every theme, light and dark, with the Mac's values. The glows and the aurora are gone.
- The primary button's white words now read at 4.5:1 or better in every theme.
- A color picked for someone is drawn as picked. Its initials take a darker ink of the same hue where white would not read.
- Kept: the fade at the ends of the Spaces row, where more of it runs out of sight, and the app's icon.
- A test fails when a gradient comes back.

`aurora.png` (1.7 MB) is not used any more and is left in place until Mike says it can go.

## Verification (screenshots and videos)

- 1,069 of 1,069 tests pass.
- Drawn from the real app on sample data, before and after, light and dark. @@EMULATOR@@ Not on a real device yet.

![Inbox, before and after, light and dark](https://raw.githubusercontent.com/metalcated/desktop/9337e703bda7318c76421e617465a920dad15792/handoff/android-flat-inbox.png)
![Inbox zero, before and after, light and dark](https://raw.githubusercontent.com/metalcated/desktop/9337e703bda7318c76421e617465a920dad15792/handoff/android-flat-zero.png)
![Welcome before and after, then adding an account in light and dark](https://raw.githubusercontent.com/metalcated/desktop/9337e703bda7318c76421e617465a920dad15792/handoff/android-flat-welcome.png)
![Inbox zero on a tablet, before and after](https://raw.githubusercontent.com/metalcated/desktop/9337e703bda7318c76421e617465a920dad15792/handoff/android-flat-tablet.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
