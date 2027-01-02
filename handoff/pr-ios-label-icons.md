<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

On the Mac, Sidebar icons in one color or several can be picked with every theme (metalcated/desktop PR 9). On iPhone and iPad the theme decides: Mono has them in one color, the others in several.

## Change

- Settings > Appearance > Label icons: Multicolor or One color, under Colors, with every theme. It is named for labels because an iPhone has no sidebar, and labels are what has colored icons there. The iPad's sidebar follows the same choice.
- Until one is picked, each theme is as it comes. In Mono, Multicolor uses Nimbra's colors, as on the Mac.
- A color someone gave a label stays. The label chips on messages are not touched.
- The choice is kept on the device, and a settings backup carries it. Its words are in the app's 25 languages.

This is the same as metalcated/android PR 6.

## Verification (screenshots and videos)

- 1,125 of 1,126 tests pass in the iPhone 18 Pro simulator. The one that fails, `StarredFirstTests/offOrWithNothingStarredItIsThePlainList`, fails on main too in US Eastern time.
- Tried on sample data in the iPhone simulator with Nimbra, and in the iPad simulator with Nimbra and Mono: the lists change at once, and the choice is kept after a relaunch. Not tried: Mono on the iPhone, One color in dark, a backup made on one device and read on another. Not on a real device yet.

![The setting: picking, then One color](https://raw.githubusercontent.com/metalcated/desktop/07ca85f6aaad6c1ec0f9b63a52a406c4380242f0/handoff/shots/ios-labels-setting.png)
![Mailboxes: one color, then several](https://raw.githubusercontent.com/metalcated/desktop/07ca85f6aaad6c1ec0f9b63a52a406c4380242f0/handoff/shots/ios-labels-mailboxes.png)
![iPad: several, then one color](https://raw.githubusercontent.com/metalcated/desktop/07ca85f6aaad6c1ec0f9b63a52a406c4380242f0/handoff/shots/ios-labels-ipad.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
