<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYHPLdGajCKHaWAaPxRnLAUU)_

## Problem

The Mac has 16 app icons to pick from; the iPhone and iPad have one.

## Change

- Settings › Appearance › App icon opens a page with the Mac's 16 icons: Automatic (light or dark with the Home Screen), the envelope kept light or dark, five more colors of it, and Horizon, Letter, Outline and Swift in two looks each.
- iOS changes the icon while Nimbra is in front and says so itself, with its own message. Where it refuses, the choice goes back to the icon it still shows.
- The choice goes in Settings › Backup, like the others.
- The README's picture shows the envelope in place of Nimbra's orb.

The icons are made by the desktop's `scripts/app-icons.py --ios`. They are icon sets, not Icon Composer files like the app's own icon: Xcode turns each of those into six large pictures, 60 MB for the 15, and these add under 2 MB. New words are in English only.

## Tested

TESTED

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfUBvVC9XPf4fC4vsB
