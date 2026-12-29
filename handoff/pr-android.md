<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYHPLdGajCKHaWAaPxRnLAUU)_

## Problem

The Mac has a choice of app icons; the Android app has one.

## Change

- Settings › Appearance › App icon opens a page with 15 icons: the envelope light or dark, five more colors of it, and Horizon, Letter, Outline and Swift in two looks each. There is no Automatic: a launcher shows one look by day and by night.
- The manifest has a launcher entry for each icon, and the one picked is on. `MainActivity` keeps the links it opens and gives its launcher entry to the app's own icon.
- After an update without the icon picked, the app's own comes back, so the app never leaves the launcher.
- Each icon has its shape in one color for themed icons, and the choice goes in Settings › Backup.
- The README's picture shows the envelope in place of Nimbra's orb.

The icons are made by the desktop's `scripts/app-icons.py --android`. New words are in English only.

## Tested

- In the cloud: 1,157 of 1,159 unit tests pass. The two in SnoozeTest fail there because of its newer Java, as before.
- Robolectric, Android 10 and 16: for each icon exactly one launcher entry is on, with its own picture, and mail links still open the app. The page was looked at in light, dark, large text, on a small phone and on a tablet.
TESTED

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bfUBvVC9XPf4fC4vsB
