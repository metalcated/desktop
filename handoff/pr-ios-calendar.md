<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

The Mac app has a calendar, and the iPhone and iPad app has none.

## Change

- **A Calendar tab** on iPhone, and a Calendar row in the iPad's sidebar: month, three days or a week, day and agenda, with search.
- **Events**: make, change, duplicate and delete them, with guests, repeating rules, reminders, time zones and a place or link. A repeating event asks which ones a change is for.
- **Calendars**: from a mail account, any CalDAV account, Microsoft 365, Google, a link, or only on the device. Each can be hidden, renamed and given a color. Microsoft and Google show only in a build that has an app registration for them.
- **Invitations** in mail open here when a calendar here can take them, with Accept, Maybe and Decline. The other ways to open one are still there.
- **Reminders** come as notifications.
- **Adding an account or a calendar stays open** when you tap beside it or pull it down, so what you typed is not lost. Close and Back leave it.

The app takes its engine from [metalcated/core 0.1.132001](https://github.com/metalcated/core/releases/tag/v0.1.132001), which has the calendar.

## Verification (screenshots and videos)

- 1,122 of 1,123 tests pass in the iPhone 18 Pro simulator, against the published engine. The one that fails, `StarredFirstTests/offOrWithNothingStarredItIsThePlainList`, fails on main too in US Eastern time.
- Opened in the iPhone, iPad and iPhone Duo simulators on sample data. Not on a real device yet, and not with a real calendar account.
- Seen and left for the next change: the Time zone value is cut on an iPhone, an overnight event shows its start time again on its second day in the iPad's month, and three days across New Year can be titled by the wrong month.

<img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-month.png" width="150" alt="Month"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-week.png" width="150" alt="Three days"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-agenda.png" width="150" alt="Agenda"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-event.png" width="150" alt="An event"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-edit.png" width="150" alt="Changing it">

<img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-month-dark.png" width="150" alt="Month, dark"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-week-dark.png" width="150" alt="Three days, dark"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-day.png" width="150" alt="Day"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-calendars.png" width="150" alt="The calendars"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-iphone-add.png" width="150" alt="Adding an account">

<img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-ipad-month.png" width="390" alt="iPad, month"> <img src="https://raw.githubusercontent.com/metalcated/desktop/bf4c5c0a1d61f4245480dd705dbc3d9b599933da/handoff/shots/ios-calendar-ipad-week.png" width="390" alt="iPad, week">

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
