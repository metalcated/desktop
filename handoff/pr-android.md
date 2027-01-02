<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

The Mac app has a calendar and Android has none.

## Change

- **A Calendar tab** on phones and foldables, and a Calendar row in the tablet's sidebar: month, three days or a week, day and agenda, with search.
- **Events**: make, change, duplicate and delete them, with guests, repeating rules, reminders, time zones and a place or link. A repeating event asks which ones a change is for.
- **Calendars**: from a mail account, any CalDAV account, Microsoft 365, Google, a link, or only on the device. Each can be hidden, renamed and given a color.
- **Invitations** in mail open here when a calendar here can take them, with Accept, Maybe and Decline. "Use another calendar app" is still there.
- **Reminders** come as notifications, on time. This needs two new permissions: exact alarms (`USE_EXACT_ALARM`) and starting again after a reboot (`RECEIVE_BOOT_COMPLETED`).
- The view names in a segmented control shrink to fit large text instead of being cut. This also reaches the four other places with one.

- **Adding an account or a calendar stays open** when you tap beside it or pull it down, so what you typed is not lost. Close and Back leave it.

The app takes its engine from [metalcated/core 0.1.132001](https://github.com/metalcated/core/releases/tag/v0.1.132001), which has the calendar.

## Verification (screenshots and videos)

- 1,066 of 1,066 tests pass against the published engine, 50 of them new.
- Each screen drawn from the real app on sample data, on phone, foldable, tablet and sideways windows, light, dark and large text. @@EMULATOR@@ Not on a real device yet, and not with a real calendar account.

![Phone: month, three days, an event, a new event](https://raw.githubusercontent.com/metalcated/desktop/6bfc8c206daf2c84150de74e3ff33c26858cea6a/handoff/android-calendar-phone.png)
![Dark, and the list of calendars](https://raw.githubusercontent.com/metalcated/desktop/6bfc8c206daf2c84150de74e3ff33c26858cea6a/handoff/android-calendar-dark.png)
![Foldable: month and week](https://raw.githubusercontent.com/metalcated/desktop/6bfc8c206daf2c84150de74e3ff33c26858cea6a/handoff/android-calendar-foldable.png)
![Tablet: month](https://raw.githubusercontent.com/metalcated/desktop/6bfc8c206daf2c84150de74e3ff33c26858cea6a/handoff/android-calendar-tablet.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU

