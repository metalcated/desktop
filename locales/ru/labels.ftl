# Labels and folders: making, editing, deleting, applying them, and blocking senders.

# Notices after deleting a label (or, on a server of its own, a folder).
labels-folder-deleted = Папка удалена.
labels-label-deleted = Ярлык удалён.
labels-tag-deleted = Тег удалён.

# Deleting a label every account has: under each account, what deleting it there does.
labels-delete-folder-detail = Папка: почта в ней тоже удаляется.
labels-delete-label-detail = Письма с ним остаются.

labels-need-connection = Для ярлыков нужен подключённый аккаунт.
labels-one-account = Ярлык принадлежит одному аккаунту: выберите цепочки из одного аккаунта, чтобы добавить им ярлык.
labels-leaving-offline = Чтобы переместить отсюда во входящие, нужно подключение.

## The sheet that makes or edits a label or folder

# Placeholders of its name field.
labels-folder-name = Название папки
labels-label-name = Название ярлыка
labels-tag-name = Название тега
# Its titles.
labels-edit-folder = Изменить папку
labels-edit-label = Изменить ярлык
labels-new-folder = Новая папка
labels-new-label = Новый ярлык
labels-edit-tag = Изменить тег
labels-new-tag = Новый тег
# The line under the sheet's fields, saying where the label or folder is made or changed.
labels-sheet-rename-every = Переименовывается во всех аккаунтах, где он есть, в том числе на их почтовых серверах. Вложенные ярлыки перемещаются вместе с ним.
labels-sheet-new-every = Создаётся во всех аккаунтах, где его ещё нет: на их почтовых серверах и в Gmail.
labels-sheet-rename-folder = Переименовывается и перемещается также на вашем почтовом сервере. Вложенные папки перемещаются вместе с ней.
labels-sheet-rename-server = Переименовывается и перемещается также на вашем почтовом сервере. Вложенные ярлыки перемещаются вместе с ним.
labels-sheet-new-jmap = Ярлыки хранятся на вашем почтовом сервере: он будет создан и там.
labels-sheet-new-server = Он будет создан и на вашем почтовом сервере.
labels-sheet-rename-gmail = Изменяется и в Gmail. Вложенные ярлыки перемещаются вместе с ним.
labels-sheet-new-gmail-apply = Он будет добавлен к этой цепочке и в список ярлыков Gmail.
labels-sheet-new-gmail = Он будет добавлен в список ярлыков Gmail.
# A tag of an IMAP account: a keyword on each message, which never moves it.
labels-sheet-tag = Он хранится на вашем почтовом сервере, у каждого письма, которому его назначили. Письмо остаётся в своей папке.
labels-cancel = Отменить
labels-save = Сохранить
labels-create = Создать
# The sheet's fields: which account it is made in, its color, and the label it goes inside.
labels-account = Аккаунт
labels-all-accounts = Все аккаунты
labels-color = Цвет
labels-color-kept-here = Его цвет хранится на этом компьютере.
labels-color-kept-partly = Gmail хранит его цвет; остальные аккаунты хранят его на этом компьютере.
labels-nest-under = Вложить в
labels-no-parent-folder = Без родительской папки
labels-no-parent-label = Без родительского ярлыка
# Under the name while it has a “/” in it, which on a mail server puts one folder (or label)
# inside another. The first two: an edited one would go inside itself. { $name } goes in { $parent }.
labels-slash-folder = Знак «/» не может быть частью названия папки. С его помощью почтовые серверы вкладывают одну папку в другую.
labels-slash-label = Знак «/» не может быть частью названия ярлыка. Он вкладывает один ярлык в другой.
labels-slash-nests = Со знаком «/» это «{ $name }» внутри «{ $parent }».
# A button: { $name } is the name typed, with a slash that only looks the same.
labels-slash-look-alike = Использовать похожую косую черту: «{ $name }»
labels-proton-folders = Папки
labels-proton-labels = Ярлыки

## Notices after making or applying a label. { $name } is the label's name.

labels-created = Создан ярлык «{ $name }».
labels-moved = Перемещено в «{ $name }»
labels-labelled = Добавлен ярлык «{ $name }».
labels-every-account-has = Ярлык «{ $name }» уже есть во всех аккаунтах.
labels-created-everywhere = Ярлык «{ $name }» создан во всех аккаунтах.
# { $refused } lists the accounts that refused it, each "address: the server's error".
labels-not-created = Ярлык «{ $name }» не создан. { $refused }
labels-created-not-everywhere = Ярлык «{ $name }» создан, но не в { $refused }

## Blocking senders. { $name } is the sender's name or address.

labels-block-one-sender = Блокируйте отправителей по одному.
labels-block-open-first = Откройте цепочку, чтобы заблокировать отправителя.
labels-unblock-offline = Для разблокировки нужно подключение.
labels-unblocked = { $name } разблокирован
labels-blocked = { $name } заблокирован
# The Undo pill after moving a conversation out of Blocked, which unblocks its sender too.
labels-moved-unblocked = Перемещено во входящие. Отправитель разблокирован.
