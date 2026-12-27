<!-- claude-projects-attribution: {"github_login":"metalcated"} -->
_Requested by **Mike** · [project thread](https://claude.ai/code/project/chan_01BgqLbcMbWzitfizTjUCRXY?thread=cmsg_01BgqLbcMbWzitfizTjUCRXYFenYeFBM4WkuyNQ16NafpH)_

## Problem

On the Mac, a Microsoft account now brings its calendars with its mail in one sign-in, and a calendar account can be changed after it is added (metalcated/desktop PR 10 and PR 14). On iPhone and iPad the calendars were a second sign-in, and a changed password or server meant removing the account and adding it again.

## Change

- Signing in to a Microsoft account asks for its mail and its calendars together. Where an organization allows only the mail, Nimbra offers to add that alone.
- An account whose mail is here but whose calendars are not gets an offer on the Calendars page and on the empty calendar: Add them, or No thanks, which is remembered.
- Edit the account changes a calendar account's server, user or password and keeps the calendars that are on both. An account added by one calendar's address can show all of its calendars.
- The first event with a reminder asks to allow notifications in words about events, not mail.
- Titles and fields that were cut off now fit: a field's label is over its value at the accessibility text sizes, the calendar's bars stop growing where their buttons do, and the Microsoft page's title has more room.
- A title over days in two years, the times of an overnight event and a long time zone are no longer cut or wrong.
- Uses nimbra-core 0.1.132002.

This is the same as the pull request for metalcated/android.

## Verification (screenshots and videos)

- TESTS-LINE
- Tried by hand with sample mail in the iPhone simulator: the offer, No thanks, Edit the account, Back and a swipe down, and the mail alone. The iPad was only looked at.
- Not tried: a real Microsoft or calendar account, or a real iPhone or iPad. In sample mail, saving an account does not contact a server.

![Calendars: the offer, the account's menu, Edit the account, the mail alone](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-pr/accounts-iphone.png)
![Dark, the Microsoft page, the largest text size](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-pr/accounts-dark-largest.png)
![iPad](https://raw.githubusercontent.com/metalcated/desktop/@@SHA@@/handoff/shots/ios-pr/accounts-ipad.png)

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01LNm4bhDdsMEQnXTyHJSzYU
