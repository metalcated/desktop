# Settings › Accounts › Set up a phone or computer: a QR code that Mirador on a phone scans, and a short
# code to type on another computer, to get the accounts that are here. “Device” is a phone, a tablet or
# a computer.

settings-phone = Set up a phone or computer
settings-phone-detail = Your phone scans a QR code here, and another computer takes a short code. It gets your accounts and calendars, signed in.
settings-phone-show = Show code…

## The devices that used one, under that row

settings-phone-devices = Paired devices
settings-phone-has-all = Has all your accounts.
# { $n } of { $all }: how many of the accounts here the device has.
settings-phone-has = Has { $n } of your { $all } accounts.
settings-phone-waiting = { $n ->
        [one] { $n } goes there
       *[other] { $n } go there
    } the next time you open Mirador on it, on this network.
# { $date } is a day, as "Dec 27, 2026".
settings-phone-since = Paired on { $date }.
settings-phone-accounts = Accounts…
settings-phone-remove = Remove
settings-phone-remove-title = Remove “{ $device }”?
settings-phone-remove-detail = Accounts you add here will no longer go to it. The ones it has stay on it: to remove those, use Mirador there. To pair it again, use a new code.

## The accounts of one of them

settings-phone-device-detail = Switch on what this device should have. It gets it the next time you open Mirador there, on the same network as this { -device }.
settings-phone-device-all = It has everything that is here.
settings-phone-device-secrets = Passwords and sign-ins go along: encrypted, straight to the device, through no server.
# Under an account in a device's list.
settings-phone-there = Already on this device
settings-phone-waits = Goes there the next time you open Mirador on it
settings-phone-no-google-calendar = Calendar. Its sign-in can't go along: on this device, add it with an app password

## An account was added here

# { $account } is its address or a calendar's name.
settings-phone-new-title = Send “{ $account }” to “{ $device }” too?
settings-phone-new-title-devices = Send “{ $account }” to your other devices too?
settings-phone-new-title-accounts = Send your new accounts to your other devices too?
settings-phone-new-detail = It goes with its password or sign-in, encrypted and through no server, the next time you open Mirador there on the same network. You can change this in Settings › Accounts.
settings-phone-not-now = Not now
# { $device } is one device's name or more, as a list.
settings-phone-will-go = Open Mirador on { $device }, on this network, to get it there.
settings-phone-got = { $device } now has { $accounts }.
settings-phone-refused = { $device } could not add { $accounts }.

## The dialog with the code

# “Scan code from computer” is a button in Mirador on the phone.
settings-phone-how = In Mirador on your phone or tablet, choose “Scan code from computer” and point the camera at this code. Both devices must be on the same network.
# What a screen reader says for the code.
settings-phone-code = QR code to scan with Mirador on your phone
# Over the short code. “From another computer or phone” (computer-card) is a button in Mirador there.
settings-phone-type = On another Mac or PC, choose “From another computer or phone” in Mirador and type:
# { $time } is minutes and seconds, as 1:43.
settings-phone-time-left = This works for { $time } more.
settings-phone-making = Making a code…
settings-phone-failed = No code could be made. Connect this { -device } to the network your other device is on, then try again.
settings-phone-try-again = Try again
settings-phone-expired = This code no longer works.
settings-phone-new-code = New code
# { $device } is the other device's name, as "Jo's iPhone".
settings-phone-left = “{ $device }” is no longer waiting, so nothing was sent.
# { $error } is the reason, in English.
settings-phone-not-sent = Your accounts could not be sent: { $error }

## A device used it

# The device has everything already, so only the pairing is left to do.
settings-phone-ask-pair = Pair with “{ $device }”?
settings-phone-ask-pair-detail = Accounts you add here later can then go to it. Pair only if it shows this number now:
settings-phone-pair = Pair
settings-phone-ask = Send your accounts to “{ $device }”?
settings-phone-ask-detail = Send them only if it shows this number now:
# What a screen reader says for the number.
settings-phone-number = The number is { $number }
# Under the accounts.
settings-phone-ask-secrets = Their passwords and sign-ins go with them: encrypted, straight to that device, through no server.
# Under an account that signs in on Google's page, which gives each device a sign-in of its own.
settings-phone-sign-in-there = Added, but Google asks you to sign in again there
# Under a calendar account, in the same list as the mail accounts.
settings-phone-calendar = Calendar
settings-phone-calendar-sign-in-there = Calendar. Google asks you to sign in again there
settings-phone-dont-send = Don't send
settings-phone-send = Send
settings-phone-sending = Sending…

## After

settings-phone-sent = “{ $device }” is set up from here
settings-phone-sent-detail = Finish there. It stays paired with this { -device }: when you add an account here, you can send it there too.
# Follows that sentence. { $accounts } lists the accounts and calendars that went without a sign-in.
settings-phone-sent-sign-in = Sign in again there to { $accounts }.
# Follows those sentences. { $accounts } lists the accounts whose filters could not be read.
settings-phone-sent-without-filters = The filters of { $accounts } could not be read, so they stayed here.
settings-phone-unconfirmed = Does “{ $device }” have your accounts?
settings-phone-unconfirmed-detail = The connection was lost before it said so. If your accounts are not there, make a new code.
settings-phone-done = Done
