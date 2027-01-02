<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

On the Mac, the see-through sidebar is now plainly the theme's color at an opacity picked with a slider, with no blur, tint or glass (metalcated/desktop PR 17). On the iPad, Sidebar transparency still meant the system's glass.

## Change

- With Sidebar transparency on, the iPad's sidebar is the theme's color over what is behind it, and nothing else.
- Settings > Appearance > Sidebar opacity, under the switch, from 10% to 100%. At 100%, or with the switch off, the sidebar is exactly the theme's color. Its words are in the app's 25 languages.
- It starts at 95%, not the Mac's 88%. On the Mac the desktop is behind the sidebar; on an iPad held upright it is the list of mail, and at 88% its text showed behind the sidebar's own.
- Reduce Transparency and Increase Contrast make it solid.
- A settings backup carries the choice.
- An unfolded iPhone Duo has the same sidebar and follows it. Android has no see-through sidebar.

## Verification (screenshots and videos)

- TESTS-LINE
- Tried by hand with sample mail in the iPad simulator: the slider, the value kept after a relaunch, Reduce Transparency, and taps at 10%, which stay on the sidebar. Not tried: Increase Contrast, an iPhone Duo, a real iPad.

![Upright, over the list](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-sidebar-opacity/ipad-portrait-95.png)
![Upright at 40%](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-sidebar-opacity/ipad-portrait-40.png)
![The slider, with the sidebar beside the list](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-sidebar-opacity/ipad-settings-slider.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
