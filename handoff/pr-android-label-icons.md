<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

On the Mac, Sidebar icons in one color or several can be picked with every theme (metalcated/desktop PR 9). On Android the theme decides: Mono has them in one color, the others in several.

## Change

- Settings > Appearance > Label icons: Multicolor or One color, under Colors, with every theme. It is named for labels because on a phone there is no sidebar, and labels are what has colored icons there. Tablets use the same choice in their sidebar.
- Until one is picked, each theme is as it comes. In Mono, Multicolor uses Nimbra's colors, as on the Mac.
- A color someone gave a label stays. The label pills in mail rows are not touched.
- The choice is kept on the phone, and a settings backup carries it. Its words are in all 25 languages.

## Verification (screenshots and videos)

- 1,071 of 1,071 tests pass. New ones cover every theme in light and dark, picking and going back, the backup out and in, and a value this version does not know.
- Drawn from the real app on sample data: the lists below, and picking One color in Settings. @@EMULATOR@@ Not on a real device yet.

![Nimbra as it comes and in one color, then Mono as it comes and in several](https://raw.githubusercontent.com/metalcated/desktop/cfc13be95d4a68518fb304f75660f4383b4507f1/handoff/android-label-icons-lists.png)
![The setting, before and after picking One color](https://raw.githubusercontent.com/metalcated/desktop/cfc13be95d4a68518fb304f75660f4383b4507f1/handoff/android-label-icons-setting.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
