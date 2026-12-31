<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYGcARJaKGYdFqrP7YGiDUhM)_

## Problem

On a phone the mailboxes, accounts and calendar are only reached through the bar at the bottom. The tablet has them in a sidebar, and the Mac has a slim strip beside it to switch accounts and the calendar in one tap.

## Change

Settings > Appearance > Navigation has three choices on phones:

- **Slim sidebar** (the default). A strip at the left edge with the Space's accounts (All inboxes first, a dot while one holds unread mail, + to add one), mail, the calendar and Settings. Its top button, or a swipe from it, slides the mailboxes out beside it. Holding an icon shows its name.
- **Sidebar**. No strip: a button at the top left, or a swipe from the edge, slides out the accounts, mailboxes, calendar and Settings.
- **Bottom bar**. Inbox, Mailboxes and Calendar as before.

New mail is a round button at the bottom right with all three, also with Spaces, where it used to be inside the bar. "Accounts in the sidebar" takes the accounts out of the mailboxes while the strip has them. Both settings go in the settings backup. Tablets and unfolded foldables keep their layouts.

An account without inbox categories had its Inbox twice in the sidebar, on tablets too. It is there once now.

The new words are in English only for now.

## Verification (screenshots and videos)

- `./gradlew :app:testDebugUnitTest`: 1,107 tests, none failed. 8 of them are new.
- Lint finds nothing new in the changed lines but the ten strings that are not translated yet.
- Walked through with sample mail in a screen test on the JVM, not on a device: each choice and switching between them, picking accounts, mailboxes, Templates and the calendar, Back, swiping the sidebar out and in, a short pull that goes back, a row's own swipe, selecting, a tapped notification and reminder, Search, Spaces, Gatekeeper, one account, Inbox zero, light and dark, large text, right to left, a 360 dp phone, a tablet and an unfolded foldable.

![Slim sidebar: the inbox, the mailboxes out with All inboxes and with one account, the calendar](https://raw.githubusercontent.com/metalcated/desktop/66b7d876dc4b08d9e3f1d7d6c108daf6c54f02f3/handoff/shots/android/slim.png)
![Sidebar alone, and the bottom bar without and with Spaces](https://raw.githubusercontent.com/metalcated/desktop/66b7d876dc4b08d9e3f1d7d6c108daf6c54f02f3/handoff/shots/android/sidebar-and-bar.png)
![The setting, dark, a thread, and right to left](https://raw.githubusercontent.com/metalcated/desktop/66b7d876dc4b08d9e3f1d7d6c108daf6c54f02f3/handoff/shots/android/settings-dark-thread.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bgge3qYsgyQK7o2ixZ
