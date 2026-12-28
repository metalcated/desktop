# Labels and folders: making, editing, deleting, applying them, and blocking senders.

# Notices after deleting a label (or, on a server of its own, a folder).
labels-folder-deleted = Ordner gelöscht.
labels-label-deleted = Label gelöscht.
labels-tag-deleted = Schlagwort gelöscht.

# Deleting a label every account has: under each account, what deleting it there does.
labels-delete-folder-detail = Ein Ordner: Die E-Mails darin werden ebenfalls gelöscht.
labels-delete-label-detail = Die E-Mails mit diesem Label bleiben erhalten.

labels-need-connection = Labels brauchen ein verbundenes Konto.
labels-one-account = Ein Label gehört zu einem Konto: Wähle Konversationen aus einem Konto, um sie zu labeln.
labels-leaving-offline = Um von hier in den Posteingang zu verschieben, brauchst du eine Verbindung.

## The sheet that makes or edits a label or folder

# Placeholders of its name field.
labels-folder-name = Ordnername
labels-label-name = Labelname
labels-tag-name = Name des Schlagworts
# Its titles.
labels-edit-folder = Ordner bearbeiten
labels-edit-label = Label bearbeiten
labels-new-folder = Neuer Ordner
labels-new-label = Neues Label
labels-edit-tag = Schlagwort bearbeiten
labels-new-tag = Neues Schlagwort
# The line under the sheet's fields, saying where the label or folder is made or changed.
labels-sheet-rename-every = Wird in jedem Konto umbenannt, das es hat, auch auf deren Mailservern. Labels darin werden mitverschoben.
labels-sheet-new-every = Wird in jedem Konto angelegt, das es noch nicht hat: auf deren Mailservern und in Gmail.
labels-sheet-rename-folder = Wird auch auf deinem Mailserver umbenannt und verschoben. Ordner darin werden mitverschoben.
labels-sheet-rename-server = Wird auch auf deinem Mailserver umbenannt und verschoben. Labels darin werden mitverschoben.
labels-sheet-new-jmap = Labels liegen auf deinem Mailserver: Es wird auch dort angelegt.
labels-sheet-new-server = Es wird auch auf deinem Mailserver angelegt.
labels-sheet-rename-gmail = Wird auch in Gmail geändert. Labels darin werden mitverschoben.
labels-sheet-new-gmail-apply = Es wird dieser Konversation und der Labelliste von Gmail hinzugefügt.
labels-sheet-new-gmail = Es wird der Labelliste von Gmail hinzugefügt.
# A tag of an IMAP account: a keyword on each message, which never moves it.
labels-sheet-tag = Es wird auf deinem Mailserver an jeder E-Mail gespeichert, die es bekommt. Die E-Mail bleibt in ihrem Ordner.
labels-cancel = Abbrechen
labels-save = Speichern
labels-create = Erstellen
# The sheet's fields: which account it is made in, its color, and the label it goes inside.
labels-account = Konto
labels-all-accounts = Alle Konten
labels-color = Farbe
labels-color-kept-here = Die Farbe wird auf diesem Computer gespeichert.
labels-color-kept-partly = Gmail speichert die Farbe; die anderen Konten auf diesem Computer.
labels-nest-under = Verschachteln unter
labels-no-parent-folder = Kein übergeordneter Ordner
labels-no-parent-label = Kein übergeordnetes Label
# Under the name while it has a “/” in it, which on a mail server puts one folder (or label)
# inside another. The first two: an edited one would go inside itself. { $name } goes in { $parent }.
labels-slash-folder = „/“ kann nicht Teil eines Ordnernamens sein. Mailserver legen damit einen Ordner in einen anderen.
labels-slash-label = „/“ kann nicht Teil eines Labelnamens sein. Damit wird ein Label in ein anderes gelegt.
labels-slash-nests = Mit „/“ ist das „{ $name }“ in „{ $parent }“.
# A button: { $name } is the name typed, with a slash that only looks the same.
labels-slash-look-alike = Ähnlich aussehenden Schrägstrich verwenden: „{ $name }“
labels-proton-folders = Ordner
labels-proton-labels = Labels

## Notices after making or applying a label. { $name } is the label's name.

labels-created = „{ $name }“ erstellt.
labels-moved = Verschoben nach „{ $name }“
labels-labelled = Mit „{ $name }“ gelabelt.
labels-every-account-has = Jedes Konto hat „{ $name }“ bereits.
labels-created-everywhere = „{ $name }“ in jedem Konto erstellt.
# { $refused } lists the accounts that refused it, each "address: the server's error".
labels-not-created = „{ $name }“ wurde nicht erstellt. { $refused }
labels-created-not-everywhere = „{ $name }“ erstellt, aber nicht in { $refused }

## Blocking senders. { $name } is the sender's name or address.

labels-block-one-sender = Blockiere jeweils nur einen Absender.
labels-block-open-first = Öffne die Konversation, um ihren Absender zu blockieren.
labels-unblock-offline = Zum Freigeben brauchst du eine Verbindung.
labels-unblocked = { $name } freigegeben
labels-blocked = { $name } blockiert
# The Undo pill after moving a conversation out of Blocked, which unblocks its sender too.
labels-moved-unblocked = In den Posteingang verschoben. Absender freigegeben.
