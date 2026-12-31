# Add account › From another computer or phone: this computer gets the accounts of another one that
# has Mirador, by a short code it shows (settings-phone.ftl is that side), or a phone's, by a QR code
# here that the phone scans.

# The card, and its page's title. The other computer names it in settings-phone-type.
computer-card = From another computer or phone
computer-card-detail = Your accounts and settings from Mirador on another Mac, PC or phone, signed in.

## The page

computer-how = On the computer that has your accounts, open Mirador's Settings › Accounts, find “{ settings-phone }” and choose “{ settings-phone-show }”. Both computers must be on the same network.
computer-code = Code
computer-connect = Connect
computer-private = Passwords and sign-ins come along: encrypted, straight from that computer, through no server.
computer-looking = Looking for the other computer…
# Over the number both computers show.
computer-compare = The other computer must show this number too. If it does, choose “{ settings-phone-send }” there:
computer-adding = Adding your accounts…

## The page for a phone

computer-on-phone = Are your accounts on your phone?
computer-scan-code = Show a code to scan
computer-on-computer = Are your accounts on another computer?
computer-type-code = Type its code
computer-phone = Scan with your phone
# “Set up a computer” is a button in Mirador on the phone.
computer-phone-how = In Mirador on your phone or tablet, open Settings, choose “Set up a computer” and point the camera at this code. Both devices must be on the same network.
# What a screen reader says for the code.
computer-phone-code = QR code to scan with Mirador on your phone
# Over the number both show. “Send” is a button on the phone.
computer-phone-compare = Your phone must show this number too. If it does, choose “Send” there:
# { $device } is the phone's name, as "Jo's iPhone".
computer-phone-left = “{ $device }” sent nothing. You can scan the code again.
computer-phone-failed = No code could be made. Connect this { -device } to the network your phone is on, then try again.

## What went wrong

computer-whole-code = Type the whole code: 16 letters and digits.
computer-check-code = That code can't be right. Check each letter and digit.
computer-newer = The other computer has a newer Mirador. Update Mirador here, then try again.
computer-not-found = The other computer could not be reached. Check that both are on the same network, and that the code is still shown there: it works for two minutes.
# Follows that sentence on a Mac.
computer-not-found-mac = Mirador also has to be switched on in System Settings › Privacy & Security › Local Network.
computer-not-sent = Nothing was sent. Make a new code on the other computer to try again.
# { $error } is the reason, in English.
computer-unreadable = What was sent here could not be read: { $error }

## Once they are here

computer-done = Your accounts are here
# { $accounts } lists addresses.
computer-signed-in = { $accounts } came with everything set up.
# { $accounts } lists the accounts and calendars that came without a sign-in.
computer-sign-in-again = Sign in again here to { $accounts }.
# { $accounts } lists addresses.
computer-missing = { $accounts } could not be added: this copy of Mirador can't sign in to it.
computer-nothing-new = Everything that was sent was here already.

## The computers this one was set up from, in Settings › Accounts

computer-paired = Set up from
computer-paired-detail = Accounts you add there can come here too.
computer-remove-detail = Accounts you add there will no longer come here. The ones that came stay.
# A computer whose system gave no name.
computer-unnamed = The other computer
# An account added there came here by itself. { $device } is that computer's name.
computer-came = { $accounts } came from { $device }.
