# Labels and folders: making, editing, deleting, applying them, and blocking senders.

# Notices after deleting a label (or, on a server of its own, a folder).
labels-folder-deleted = 已刪除資料夾。
labels-label-deleted = 已刪除標籤。
labels-tag-deleted = 已刪除標記。

# Deleting a label every account has: under each account, what deleting it there does.
labels-delete-folder-detail = 資料夾：其中的郵件也會一併刪除。
labels-delete-label-detail = 套用此標籤的郵件會保留。

labels-need-connection = 標籤需要已連線的帳號。
labels-one-account = 標籤屬於單一帳號：請選擇同一個帳號中的對話來加上標籤。
labels-leaving-offline = 從這裡移到收件匣需要網路連線。

## The sheet that makes or edits a label or folder

# Placeholders of its name field.
labels-folder-name = 資料夾名稱
labels-label-name = 標籤名稱
labels-tag-name = 標記名稱
# Its titles.
labels-edit-folder = 編輯資料夾
labels-edit-label = 編輯標籤
labels-new-folder = 新增資料夾
labels-new-label = 新增標籤
labels-edit-tag = 編輯標記
labels-new-tag = 新增標記
# The line under the sheet's fields, saying where the label or folder is made or changed.
labels-sheet-rename-every = 所有具有此標籤的帳號都會重新命名，包括其郵件伺服器上。其中的子標籤也會一起移動。
labels-sheet-new-every = 會在所有尚未具有此標籤的帳號中建立：包括其郵件伺服器上和 Gmail 中。
labels-sheet-rename-folder = 郵件伺服器上也會重新命名和移動。其中的子資料夾也會一起移動。
labels-sheet-rename-server = 郵件伺服器上也會重新命名和移動。其中的子標籤也會一起移動。
labels-sheet-new-jmap = 標籤保存在你的郵件伺服器上：也會在那裡建立。
labels-sheet-new-server = 也會在你的郵件伺服器上建立。
labels-sheet-rename-gmail = Gmail 中也會變更。其中的子標籤也會一起移動。
labels-sheet-new-gmail-apply = 會加入此對話及 Gmail 的標籤列表。
labels-sheet-new-gmail = 會加入 Gmail 的標籤列表。
# A tag of an IMAP account: a keyword on each message, which never moves it.
labels-sheet-tag = 它會儲存在你的郵件伺服器上，記在每封加上它的郵件上。郵件仍留在原本的資料夾中。
labels-cancel = 取消
labels-save = 儲存
labels-create = 建立
# The sheet's fields: which account it is made in, its color, and the label it goes inside.
labels-account = 帳號
labels-all-accounts = 所有帳號
labels-color = 顏色
labels-color-kept-here = 其顏色保存在這部電腦上。
labels-color-kept-partly = Gmail 會保存其顏色；其他帳號則保存在這部電腦上。
labels-nest-under = 放在其下
labels-no-parent-folder = 無上層資料夾
labels-no-parent-label = 無上層標籤
# Under the name while it has a “/” in it, which on a mail server puts one folder (or label)
# inside another. The first two: an edited one would go inside itself. { $name } goes in { $parent }.
labels-slash-folder = 資料夾名稱不能包含「/」。郵件伺服器用它把一個資料夾放進另一個資料夾。
labels-slash-label = 標籤名稱不能包含「/」。它會把一個標籤放進另一個標籤。
labels-slash-nests = 使用「/」時，這是「{ $parent }」中的「{ $name }」。
# A button: { $name } is the name typed, with a slash that only looks the same.
labels-slash-look-alike = 使用外觀相同的斜線：「{ $name }」
labels-proton-folders = 資料夾
labels-proton-labels = 標籤

## Notices after making or applying a label. { $name } is the label's name.

labels-created = 已建立「{ $name }」。
labels-moved = 已移至「{ $name }」
labels-labelled = 已加上標籤「{ $name }」。
labels-every-account-has = 所有帳號都已具有「{ $name }」。
labels-created-everywhere = 已在所有帳號中建立「{ $name }」。
# { $refused } lists the accounts that refused it, each "address: the server's error".
labels-not-created = 未建立「{ $name }」。{ $refused }
labels-created-not-everywhere = 已建立「{ $name }」，但未在以下帳號建立：{ $refused }

## Blocking senders. { $name } is the sender's name or address.

labels-block-one-sender = 一次只能封鎖一位寄件人。
labels-block-open-first = 請打開對話以封鎖其寄件人。
labels-unblock-offline = 解除封鎖需要網路連線。
labels-unblocked = 已解除封鎖 { $name }
labels-blocked = 已封鎖 { $name }
# The Undo pill after moving a conversation out of Blocked, which unblocks its sender too.
labels-moved-unblocked = 已移到收件匣。已解除封鎖寄件人。
