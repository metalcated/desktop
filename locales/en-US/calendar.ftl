### The calendar: its views, its events, and adding calendars.

## The window

calendar-name = Calendar
calendar-view = View
calendar-view-day = Day
calendar-view-three-days = Three days
calendar-view-work-week = Work week
calendar-view-week = Week
calendar-view-month = Month
calendar-view-agenda = Agenda
calendar-side = Show or hide the calendars
calendar-earlier = Earlier
calendar-later = Later
calendar-today = Today
calendar-tomorrow = Tomorrow
calendar-find = Find an event
# $query (String) - what was searched for.
calendar-found-nothing = No event matches “{ $query }”.
calendar-new = New
calendar-new-event = New event
calendar-sync = Sync the calendars
calendar-syncing = Syncing the calendars
# $time (String) - when, such as "9:30 AM".
calendar-updated = Synced at { $time }
calendar-empty-title = Your calendar, beside your mail
calendar-empty-body = Add the calendars of an account, one shared by link, or one kept only on this device.
# The month a view of several weeks starts and ends in, such as "Nov – Dec 2026".
calendar-from-to = { $from } – { $to }
# $n (Number) - events of a day that do not fit.
calendar-more = { $n } more
# $n (Number) - events of that day that do not fit; $day (String) - such as "Thursday, November 5".
calendar-more-on = { $n } more on { $day }
# The hours of the day, for a screen reader.
calendar-hours = Hours of the day
calendar-all-day = All day
# Narrow: beside the events that last all day.
calendar-all-day-short = all day
calendar-month-before = Previous month
calendar-month-after = Next month
# $day (String) - such as "November 5".
calendar-agenda-empty = Nothing planned from { $day } on
calendar-later-events = Show later events
calendar-menu-find = Find
calendar-menu-nothing = Nothing found

## When an event is

calendar-no-title = (No title)
calendar-day-and-time = { $day }, { $time }
# Of an event over several days, on its first: "from 9:00 AM".
calendar-from = from { $time }
# And on its last.
calendar-until = until { $time }
# The time of an event on the clock of its own time zone: "6:00 PM in Europe/Paris".
calendar-elsewhere = { $time } in { $zone }
calendar-repeats = Repeats
calendar-every-days =
    { $n ->
        [one] Every day
       *[other] Every { $n } days
    }
calendar-every-weekday = Every weekday
# $days (String) - such as "Monday, Wednesday".
calendar-every-weeks =
    { $n ->
        [one] Every week on { $days }
       *[other] Every { $n } weeks on { $days }
    }
# $day (Number) - the day of the month.
calendar-every-months =
    { $n ->
        [one] Every month on day { $day }
       *[other] Every { $n } months on day { $day }
    }
calendar-every-months-last =
    { $n ->
        [one] Every month on the last day
       *[other] Every { $n } months on the last day
    }
# $which (String) - "first" to "fourth", or "last"; $day (String) - a weekday.
calendar-every-months-on =
    { $n ->
        [one] Every month on the { $which } { $day }
       *[other] Every { $n } months on the { $which } { $day }
    }
# $day (String) - such as "Nov 5".
calendar-every-years =
    { $n ->
        [one] Every year on { $day }
       *[other] Every { $n } years on { $day }
    }
# $rule (String) - one of the above; $n (Number) - how many times in all.
calendar-rule-times =
    { $n ->
        [one] { $rule }, once
       *[other] { $rule }, { $n } times
    }
# $day (String) - such as "Nov 5, 2030".
calendar-rule-until = { $rule }, until { $day }
calendar-which-1 = first
calendar-which-2 = second
calendar-which-3 = third
calendar-which-4 = fourth
calendar-which-last = last

## Reminders

calendar-alarm-at-start = When it starts
calendar-alarm-minutes =
    { $n ->
        [one] 1 minute before
       *[other] { $n } minutes before
    }
calendar-alarm-hours =
    { $n ->
        [one] 1 hour before
       *[other] { $n } hours before
    }
calendar-alarm-days =
    { $n ->
        [one] 1 day before
       *[other] { $n } days before
    }
calendar-alarm-weeks =
    { $n ->
        [one] 1 week before
       *[other] { $n } weeks before
    }
# Of an event that lasts all day.
calendar-alarm-same-day = That day at { $time }
calendar-alarm-day-before =
    { $n ->
        [one] The day before at { $time }
       *[other] { $n } days before at { $time }
    }

## An event

calendar-open = Open
calendar-edit = Edit
calendar-delete = Delete
calendar-close = Close
calendar-more-actions = More
calendar-join = Join meeting
calendar-duplicate = Duplicate
calendar-move-to = Move to calendar
calendar-copy-to = Copy to calendar
calendar-show-busy = Show as busy
calendar-show-free = Show as free
calendar-make-private = Make private
calendar-make-public = Make public
calendar-write-guests = Write to the guests
calendar-cancelled = Cancelled
calendar-organizer = Organizer
calendar-waits = Saved here, and waiting to sync
calendar-accept = Accept
calendar-maybe = Maybe
calendar-decline = Decline
# Under Accept, Maybe and Decline. $who sent the invitation.
calendar-answer-told = Your calendar tells { $who } your answer.
calendar-answer-email = Your answer opens as an email to { $who }, for you to send.
# $who sent the invitation. Another message is open, so the answer to them can't be written.
calendar-answer-busy = Finish the message you are writing first. Then answer again to tell { $who }.
# The subject of the email that answers an invitation. $title is the event's.
calendar-reply-yes = Accepted: { $title }
calendar-reply-maybe = Maybe: { $title }
calendar-reply-no = Declined: { $title }
# Buttons on an invitation in an email, once its event is in the calendar.
calendar-invite-open = Open in Calendar
# The email has a newer copy of the event.
calendar-invite-update = Update in Calendar
# The event was called off.
calendar-invite-remove = Remove from Calendar
# $calendar is the calendar's name.
calendar-invite-added = Added to { $calendar }.
calendar-answer-none = No answer
calendar-answer-yes = Coming
calendar-answer-maybe = Maybe
calendar-answer-no = Not coming
# $title (String) - the event's.
calendar-delete-title = Delete “{ $title }”?
calendar-guests-cancelled = Its guests are told that it is cancelled.
calendar-series-edit = Change a repeating event
calendar-series-answer = Answer a repeating event
calendar-scope-one = Only this event
calendar-scope-following = This and following events
calendar-scope-all = All events
calendar-guests-title = Tell the guests?
calendar-guests-told = The guests are told of the change.
calendar-guests-save = Save and tell them
calendar-moved = Event moved
calendar-undo = Undo
calendar-not-done = That did not work
calendar-ok = OK
calendar-cancel = Cancel
calendar-save = Save

## The editor

calendar-edit-event = Edit event
calendar-add-event = Add event
calendar-title = Title
calendar-title-hint = What is it?
calendar-starts = From
calendar-ends = To
calendar-start-day = First day
calendar-start-time = Start time
calendar-end-day = Last day
calendar-end-time = End time
calendar-zone = Time zone
# A time that is the same on every clock, wherever one is.
calendar-zone-floating = The local time, anywhere
calendar-repeat = Repeat
calendar-repeat-never = Does not repeat
calendar-repeat-custom = Custom…
# Before a number and a unit: "Every 2 weeks".
calendar-every = Every
calendar-interval = How often
calendar-unit = Days, weeks, months or years
calendar-unit-days =
    { $n ->
        [one] day
       *[other] days
    }
calendar-unit-weeks =
    { $n ->
        [one] week
       *[other] weeks
    }
calendar-unit-months =
    { $n ->
        [one] month
       *[other] months
    }
calendar-unit-years =
    { $n ->
        [one] year
       *[other] years
    }
calendar-weekdays = Days of the week
calendar-monthly = Day of the month
calendar-monthly-day = On day { $day }
calendar-monthly-on = On the { $which } { $day }
calendar-series-ends = Ends
calendar-ends-never = Never
calendar-ends-on = On a day…
calendar-ends-on-day = On { $day }
calendar-ends-after = After
# After a number: "10 times".
calendar-times = times
calendar-calendar = Calendar
calendar-place = Place
calendar-place-hint = Add a place
calendar-guests = Guests
calendar-guest-hint = Add guests by email address
calendar-guests-sent = Your calendar’s server sends them the invitation.
calendar-guests-not-sent = This calendar sends no invitations: they are only listed.
calendar-reminder = Reminder
calendar-add-reminder = Add a reminder
# Where an event has one reminder at most, and it has it.
calendar-change-reminder = Change the reminder
calendar-notes = Notes
calendar-notes-hint = Add notes
calendar-event-link = Link
calendar-link-hint = Add a link
calendar-categories = Categories
calendar-categories-hint = Add categories, with commas between
calendar-shows-as = Show as
calendar-busy = Busy
calendar-free = Free
calendar-privacy = Who sees it
calendar-public = As the calendar
calendar-private = Private
calendar-confidential = Confidential
# $name (String) - a guest or a reminder.
calendar-take-away = Remove { $name }
calendar-guest-wrong = One of the guests has no whole email address.
calendar-time-wrong = One of the times is not a time of day.
calendar-ends-before = It ends before it starts.
calendar-discard-title = Discard your changes?
calendar-discard-body = What you wrote in this event is not saved.
calendar-discard = Discard

## The calendars

calendar-on-device = On this device
calendar-by-link = By link
calendar-unnamed = Calendar
# $name (String) - a calendar or an account.
calendar-options-for = Options for { $name }
calendar-show-only = Show only this one
calendar-rename = Rename
calendar-color = Color
calendar-color-violet = Violet
calendar-color-blue = Blue
calendar-color-green = Green
calendar-color-orange = Orange
calendar-color-red = Red
calendar-color-purple = Purple
calendar-color-olive = Olive
calendar-color-brown = Brown
calendar-delete-calendar = Delete calendar
calendar-delete-calendar-title = Delete “{ $name }”?
calendar-delete-calendar-body = It is only on this device, so its events are gone for good.
calendar-edit-account = Edit the account
# Of an account whose address is that of one calendar.
calendar-show-whole = Show all of its calendars
calendar-sign-in-again = Sign in again
calendar-remove-source = Remove from Mirador
calendar-remove-title = Remove { $name }?
calendar-remove-body = Its calendars leave Mirador. Nothing changes on the server, but changes that have not synced yet are lost.
calendar-remove = Remove

## Adding calendars

calendar-add = Add a calendar
# $email (String) - a Microsoft or Google account just added for its mail.
calendar-came-with-mail = The calendars of { $email } are in Calendar.
# Under the address of a mail account, with the two buttons after it.
calendar-offer = Its mail is in Mirador, but not its calendars. Microsoft asks you to allow them once.
# The same, for a Google account whose mail signs in with an app password.
calendar-offer-google = Its mail is in Mirador, but not its calendars. The same app password opens them.
calendar-offer-add = Add them
calendar-offer-not-now = No thanks
calendar-use-login = The calendars of this mail account
calendar-add-microsoft = Microsoft 365 or Outlook.com
calendar-add-microsoft-about = Work, school and personal accounts
calendar-add-google = Google Calendar
calendar-add-google-about = Gmail and Google Workspace
calendar-add-account = Another account
calendar-add-account-about = iCloud, Fastmail, Nextcloud and any other CalDAV server
calendar-add-link = By link
calendar-add-link-about = A calendar someone shares, to read
calendar-add-here = On this device
calendar-add-here-about = A calendar that is only here
calendar-user = Email address or user name
calendar-user-example = you@example.com
calendar-password = Password
calendar-server = Server, if it is not found by itself
calendar-server-example = caldav.example.com
calendar-server-address = Server
# Under the server's address, where an account is edited.
calendar-server-note = The server’s address shows all of the account’s calendars. One calendar’s address shows only that one.
# In the empty password field, where an account is edited.
calendar-password-kept = Leave empty to keep it
calendar-account-note = Many providers want an app password here, made in your account’s security settings.
# A Google account: what is typed, and the two pages that help with it.
calendar-google-note = Google takes an app password here, not your Google password. Make one on Google’s page (it needs 2-Step Verification on), then paste it below.
calendar-google-address = Google address
calendar-app-password = App password
# The other ways in, under those fields.
calendar-google-page = Sign in on Google’s page instead
calendar-google-by-link = No app password? Add one calendar by its secret link
calendar-google-link-note = In Google Calendar’s settings, choose your calendar on the left, then copy its “Secret address in iCal format”. A calendar added this way can be read, not changed.
calendar-google-settings = Open Google Calendar’s settings
calendar-google-link = Secret address in iCal format
calendar-link = Link
calendar-link-note = A link to an .ics file, or one that starts with webcal.
calendar-calendar-name = Name
calendar-name-example = Family
calendar-here-note = It is kept on this device, and is not on any other.
calendar-add-go = Add
calendar-looking = Looking for the calendars
calendar-sign-in = Sign in
# $user (String) - the account's.
calendar-sign-in-as = Sign in again as { $user }.
calendar-need-sign-in = Enter the address and the password.
calendar-need-whole-address = Enter the whole address, such as you@gmail.com.
calendar-need-server = A user name alone does not say where to look: enter the server too.
calendar-need-password = Enter the password.
calendar-need-user = Enter the address or the user name.
calendar-here-already = That account is here already.
calendar-waits-there = Some changes have not reached this server yet. Sync first, then change the server.
calendar-need-link = That is not a link to a calendar.
calendar-need-name = Give it a name.
# $host (String) - a server's name.
calendar-elsewhere-title = Sign in at { $host }?
calendar-elsewhere-body = The calendars are on another server than the one you entered. Your password is sent to { $host } only if you agree.
calendar-elsewhere-go = Sign in
# $provider (String) - Microsoft or Google, here and below.
calendar-browser-title = Sign in with { $provider }
calendar-browser-body = Your browser opens { $provider }’s own page. Choose your account there and let Mirador use its calendars. This sign-in is for your calendars only, not your mail.
calendar-browser-waiting = Waiting for your browser
calendar-browser-open = Open the page again
calendar-browser-again = Try again
calendar-browser-start = The sign-in could not start. Try again.
calendar-browser-cancelled = The sign-in was not allowed. If it is a work or school account, its administrator may have to allow Mirador first.
calendar-browser-late = The browser did not come back from the sign-in.
calendar-browser-refused = { $provider } did not take the sign-in.
# $said (String) - the provider's own word, such as server_error.
calendar-browser-said = { $provider } did not complete the sign-in ({ $said }).
# $user (String) - the address of the account that was meant.
calendar-browser-other = That was another account. Sign in as { $user }.
calendar-browser-ended = { $provider } asks you to sign in again.
calendar-google-refused = Google did not take that app password. Make a new one for this account and try again.
calendar-google-closed = Google did not open this account’s calendars to Mirador. You can still add one by its secret link.
calendar-microsoft = Microsoft opens its calendars only to apps it has approved, so a password does not work. You can add one by link: in Outlook’s calendar settings, publish it and copy the ICS link.

## What went wrong

calendar-failure-offline = The server cannot be reached.
calendar-failure-later = The server is busy. Mirador tries again soon.
calendar-failure-sign-in = The server did not take the password.
calendar-failure-gone = The calendar is not there any more.
calendar-failure-changed = It was changed somewhere else in the meantime.
# $status (Number) - the server's answer, such as 403.
calendar-failure-refused = The server refused it ({ $status }).
# $said (String) - the server's own words, in its language.
calendar-failure-refused-said = The server refused it: { $said }
calendar-failure-repeat = This account’s calendars cannot repeat an event that way.
calendar-failure-elsewhere = The calendars are on another server.
calendar-failure-none = There are no calendars there.
# $title (String) - the event's; $why (String) - one of the above.
calendar-refused = “{ $title }” was not saved on the server. { $why }
# $why (String) - what the system says.
calendar-locked = Your calendars on this device cannot be opened, so nothing is synced or changed. { $why }
