<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYEQP1K2T7szaLK9s1dad149)_

## Problem

Focused inbox could be turned on in two places, and neither had a way to say what goes where. Just after the inbox was split, a tab could say there was no mail until the server answered.

## Change

- **Settings › Appearance › Focused inbox** is now a page, the one place for it: the switch for all accounts with one for each under it, how strict Focused is (Relaxed, Balanced or Strict), what goes to Other, and the senders chosen for one tab, to move or remove.
- An account's page links there instead of having its own way to turn it on.
- A change moves the mail already on the device at once, also without a connection.
- Half of an inbox never listed on the device is loading, not empty.
- Balanced sorts as before, so nothing moves until it is changed. New words are English only. Needs core 0.1.132009.

Taken out: the line under Inbox categories in the 24 other languages, which named Important and Other.

| The page, Strict with two senders, and dark | The ways to it |
| --- | --- |
| ![The page](https://raw.githubusercontent.com/metalcated/desktop/fd871ab03540f186502c69c4812fbb3702a09b0e/handoff/android-focused-inbox.png) | ![Appearance and an account](https://raw.githubusercontent.com/metalcated/desktop/fd871ab03540f186502c69c4812fbb3702a09b0e/handoff/android-links.png) |

## Verification

- In the cloud: all 1,166 unit tests pass together with the new icon choice, 7 of them new. The page was drawn on a phone and a small tablet, light and dark, and a sender removed on it.
- MAC_RESULTS

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4biWwi3mCcL9FiYkBaS
