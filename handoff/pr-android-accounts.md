<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

On the Mac, a Microsoft account now brings its calendars with its mail in one sign-in, and a calendar account can be changed after it is added (metalcated/desktop PR 10 and PR 14). On Android the calendars were a second sign-in, and a changed password or server meant removing the account and adding it again.

## Change

- Signing in to a Microsoft account asks for its mail and its calendars together. Where an organization allows only the mail, Nimbra offers to add that alone.
- An account whose mail is here but whose calendars are not gets an offer on the Calendars page and on the empty calendar: Add them, or No thanks, which is remembered.
- Edit the account changes a calendar account's server, user or password and keeps the calendars that are on both. An account added by one calendar's address can show all of its calendars.
- The first event with a reminder asks to allow notifications in words about events, not mail.
- The label of a field is over its value at the largest font sizes, where beside it left no room, and a long page title shrinks a little before it is cut.
- Uses nimbra-core 0.1.132002.

This is the same as the pull request for metalcated/ios.

## Verification (screenshots and videos)

- All 1,091 unit tests pass, with the encrypted DNS page that follows this in the same run.
- The pages were drawn and looked at in light, dark, landscape and at the largest font size, without an emulator. TODO-EMULATOR
- Not tried: a real Microsoft or calendar account, or a real phone or tablet.

![Calendars: the offer, the account's menu, Edit the account, the empty calendar](https://raw.githubusercontent.com/metalcated/desktop/b990ebb73de236d559ca61b7e4f5c52dbc0b0f4a/handoff/shots/android-accounts/light.png)
![Dark, the mail alone, the Microsoft page, the largest font size](https://raw.githubusercontent.com/metalcated/desktop/b990ebb73de236d559ca61b7e4f5c52dbc0b0f4a/handoff/shots/android-accounts/dark-alone-largest.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
