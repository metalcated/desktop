# Updates: what Settings and the update's card say while checking or installing, and after.
system-update-not-here = Ky version nuk përditësohet vetë.
system-update-not-here-notice = Ky version nuk përditësohet vetë. Shkarkoni Mirador-in nga GitHub për përditësime.
system-update-checking = Po kontrollohen përditësimet…
# Linux: while the system installs the newer version.
system-update-installing = Po përditësohet…
# $version is the new version's number, as "1.4.0".
system-update-ready = Mirador { $version } është gati.
system-update-available = Mirador { $version } është në dispozicion.
# The Microsoft Store has a newer version and doesn't say which.
system-update-available-unnamed = Ka një version të ri të Mirador-it.
system-update-current = Mirador është i përditësuar.
system-update-check-failed = Përditësimet nuk u kontrolluan dot.
# $error is one of the system-update-error messages below, or the system's own words.
system-update-check-failed-notice = Përditësimet nuk u kontrolluan dot: { $error }.
system-update-install-failed = Përditësimi nuk u krye dot.
system-update-install-failed-notice = Mirador nuk u përditësua dot: { $error }.
# The update's card.
system-update-card-checking = Po kontrollohen përditësimet…
system-update-card-current = Tashmë e përditësuar
system-update-card-ready = Mirador { $version } është gati. Rinisni për ta përditësuar.

# Why an update could not be checked or installed, after "Couldn’t check for updates: ".
system-update-error-bad-version = versioni i përditësimit nuk është version i vlefshëm
system-update-error-not-ours = përditësimi nuk vjen nga versionet e Mirador-it
system-update-error-no-checksum = përditësimi nuk ka checksum të vlefshëm
system-update-error-not-here = ky version nuk përditësohet vetë
system-update-error-not-bundle = nuk po ekzekutohet nga Mirador.app
system-update-error-asking = gjatë kërkimit të versionit më të ri
system-update-error-reading = gjatë leximit të versionit më të ri
system-update-error-no-folder = nuk ka dosje
system-update-error-folder = Mirador nuk mund të përditësohet vetë te { $folder }
system-update-error-no-home = nuk ka dosje kryesore
system-update-error-making-folder = gjatë krijimit të dosjes së përditësimit
system-update-error-too-large = përditësimi është shumë i madh
system-update-error-damaged = përditësimi është i dëmtuar (checksum nuk përputhet)
system-update-error-not-signed = përditësimi nuk është nënshkruar nga Mirador
system-update-error-not-notarized = përditësimi nuk është i noterizuar
system-update-error-wrong-version = përditësimi nuk është versioni { $version }
system-update-error-quarantine = gjatë heqjes së karantinës së përditësimit
system-update-error-system-installs = ky sistem i instalon vetë përditësimet
system-update-error-downloading = gjatë shkarkimit të përditësimit
system-update-error-saving = gjatë ruajtjes së përditësimit
system-update-error-not-deb = vetëm Mirador i instaluar nga paketa .deb mund të instalojë përditësime
system-update-error-reaching-system = gjatë lidhjes me sistemin
system-update-error-not-in-source = Mirador { $version } nuk është ende në burimin e paketave. Provoni përsëri pas pak minutash
system-update-error-not-installed = sistemi nuk e instaloi Mirador { $version }
system-update-error-no-packagekit = PackageKit nuk është në dispozicion ({ $error }). Përditësojeni Mirador-in nga Software Updater
system-update-error-asking-packagekit = gjatë kërkesës te PackageKit
system-update-error-listening-packagekit = gjatë dëgjimit të PackageKit
system-update-error-asking-packagekit-to = gjatë kërkesës te PackageKit për { $method }
system-update-error-reading-packagekit = gjatë leximit nga PackageKit
system-update-error-unfinished = sistemi nuk e përfundoi përditësimin
system-update-error-packagekit-stopped = PackageKit u ndal para se të përfundonte përditësimi
system-update-error-reaching-packagekit = gjatë lidhjes me PackageKit

# A mailto: link opened from another app.
system-mailto-invalid = Kjo lidhje emaili nuk është e vlefshme.
system-mailto-busy = Përfundoni ose mbyllni mesazhin që po shkruani, pastaj hapeni lidhjen përsëri.
system-link-not-found = Mirador nuk e gjeti këtë email në llogaritë tuaja.
system-link-not-understood = Mirador nuk mund ta hapë këtë lidhje.
system-eml-unreadable = Mirador nuk mund ta hapë { $name }: nuk është email që Mirador mund ta lexojë.
system-eml-too-big = { $name } është shumë i madh për t’u hapur si email.

# The buttons of a new mail's notification, and what is said when one could not be done.
system-notification-open = Hap
system-notification-archive = Arkivo
system-notification-mark-read = Shëno si të lexuar
system-notification-trash = Fshi
system-notification-mark-read-failed = Mesazhi nuk u shënua dot si i lexuar.
system-notification-archive-failed = Mesazhi nuk u arkivua dot.
system-notification-trash-failed = Mesazhi nuk u fshi dot.
system-notification-code-copied = Kodi i verifikimit u kopjua
system-notification-code-failed = Kodi nuk u kopjua dot.

# Quitting when the unsent mail cannot be saved, because the key it is locked with cannot be read.
system-quit-would-lose =
    { $os ->
        [macos] Mirador nuk mund ta ruajë postën tuaj të padërguar: nuk e lexon dot çelësin e tij në Keychain. Mbylleni sërish për ta mbyllur dhe për ta humbur.
        [windows] Mirador nuk mund ta ruajë postën tuaj të padërguar: nuk e lexon dot çelësin e tij te Menaxheri i kredencialeve. Mbylleni sërish për ta mbyllur dhe për ta humbur.
       *[linux] Mirador nuk mund ta ruajë postën tuaj të padërguar: nuk e lexon dot çelësin e tij te unaza e çelësave. Mbylleni sërish për ta mbyllur dhe për ta humbur.
    }

# Settings › General › Open at login: why it could not be turned on or off.
system-login-item-needs-app = Hapja në hyrje funksionon nga Mirador.app.
system-login-item-needs-macos-13 = Hapja në hyrje kërkon macOS 13 ose më të ri.
system-login-item-unavailable = Hapja në hyrje nuk ofrohet.
system-login-item-refused-macos = macOS nuk e lejoi Mirador-in të hapet në hyrje. Kontrolloni System Settings › General › Login Items.
system-login-item-off-failed = Hapja në hyrje nuk u çaktivizua dot.
system-login-item-macos-only = Hapja në hyrje ofrohet për momentin vetëm në macOS.
# Linux.
system-login-item-no-settings-folder = Dosja e preferencave tuaja nuk u gjet.
system-login-item-no-program = Skedari i programit të Mirador-it nuk u gjet.
system-login-item-save-failed = Elementi i hyrjes nuk u ruajt dot.

# Linux: making Mirador the app for email links.
system-mail-app-not-installed = Mirador nuk është instaluar për këtë desktop.
system-mail-app-failed = Mirador nuk u bë dot aplikacioni i parazgjedhur i postës.

# Windows: what the taskbar button's badge says to a screen reader; macOS: the menu bar icon's tooltip, under Mirador. $n is the unread count.
system-taskbar-unread = { $n } të palexuara

# Mirador › About Mirador: the paragraph under the version, and the links after it.
system-about-based-on = Bazuar në Nimbra, © 2026 Luan Gjokaj.
system-about-credits = Mirador është softuer i lirë me licencën GNU General Public License v3.0 ose më të re, PA ASNJË GARANCI. Është ndërtuar mbi GPUI dhe biblioteka të tjera me burim të hapur, secila me licencën e vet.
system-about-source-code = Kodi burimor
system-about-license = Licenca
system-about-changelog = Lista e ndryshimeve

# A mailbox that took more than a minute to load.
system-checking-too-slow = Serveri i postës u vonua shumë të përgjigjej. Ringarkoni për të provuar përsëri.

## The tray icon's menu (Windows, Linux) and the menu bar icon's (macOS).
tray-open = Hap Mirador-in
tray-check = Kontrollo postën
tray-quit = Dil nga Mirador
tray-still-running = Mirador është ende në punë
tray-still-running-detail = Kontrollon postën dhe ju njofton. Hapeni sërish Mirador-in për ta rikthyer dritaren, ose shtypni { -mod }Q në të për të dalë.
