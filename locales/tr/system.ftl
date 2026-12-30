# Updates: what Settings and the update's card say while checking or installing, and after.
system-update-not-here = Bu sürüm kendini güncellemez.
system-update-not-here-notice = Bu sürüm kendini güncellemez. Güncellemeler için Mirador’u GitHub’dan indirin.
system-update-checking = Güncellemeler denetleniyor…
# Linux: while the system installs the newer version.
system-update-installing = Güncelleniyor…
# $version is the new version's number, as "1.4.0".
system-update-ready = Mirador { $version } hazır.
system-update-available = Mirador { $version } kullanılabilir.
# The Microsoft Store has a newer version and doesn't say which.
system-update-available-unnamed = Mirador’un yeni bir sürümü var.
system-update-current = Mirador güncel.
system-update-check-failed = Güncellemeler denetlenemedi.
# $error is one of the system-update-error messages below, or the system's own words.
system-update-check-failed-notice = Güncellemeler denetlenemedi: { $error }.
system-update-install-failed = Güncellenemedi.
system-update-install-failed-notice = Mirador güncellenemedi: { $error }.
# The update's card.
system-update-card-checking = Güncellemeler denetleniyor…
system-update-card-current = Zaten güncel
system-update-card-ready = Mirador { $version } hazır. Güncellemek için yeniden başlatın.

# Why an update could not be checked or installed, after "Couldn’t check for updates: ".
system-update-error-bad-version = güncellemenin sürüm numarası geçerli değil
system-update-error-not-ours = güncelleme Mirador’un sürümlerinden değil
system-update-error-no-checksum = güncellemenin geçerli bir sağlama toplamı yok
system-update-error-not-here = bu sürüm kendini güncellemez
system-update-error-not-bundle = Mirador.app’ten çalışmıyor
system-update-error-asking = en yeni sürüm sorulurken
system-update-error-reading = en yeni sürüm okunurken
system-update-error-no-folder = klasör yok
system-update-error-folder = Mirador, { $folder } konumunda kendini güncelleyemiyor
system-update-error-no-home = ana klasör yok
system-update-error-making-folder = güncelleme klasörü oluşturulurken
system-update-error-too-large = güncelleme çok büyük
system-update-error-damaged = güncelleme hasarlı (sağlama toplamı eşleşmiyor)
system-update-error-not-signed = güncelleme Mirador tarafından imzalanmamış
system-update-error-not-notarized = güncelleme onaylanmamış (notarize edilmemiş)
system-update-error-wrong-version = güncelleme { $version } sürümü değil
system-update-error-quarantine = güncellemenin karantinası kaldırılırken
system-update-error-system-installs = bu sistem güncellemeleri kendisi yükler
system-update-error-downloading = güncelleme indirilirken
system-update-error-saving = güncelleme kaydedilirken
system-update-error-not-deb = güncellemeleri yalnızca .deb ile kurulan Mirador yükleyebilir
system-update-error-reaching-system = sisteme ulaşılırken
system-update-error-not-in-source = Mirador { $version } henüz paket kaynağında yok. Birkaç dakika sonra yeniden deneyin
system-update-error-not-installed = sistem Mirador { $version } sürümünü yüklemedi
system-update-error-no-packagekit = PackageKit kullanılamıyor ({ $error }). Mirador’u Yazılım Güncelleyici’den güncelleyin
system-update-error-asking-packagekit = PackageKit’e sorulurken
system-update-error-listening-packagekit = PackageKit dinlenirken
system-update-error-asking-packagekit-to = PackageKit’ten { $method } istenirken
system-update-error-reading-packagekit = PackageKit okunurken
system-update-error-unfinished = sistem güncellemeyi tamamlamadı
system-update-error-packagekit-stopped = PackageKit, güncelleme bitmeden durdu
system-update-error-reaching-packagekit = PackageKit’e ulaşılırken

# A mailto: link opened from another app.
system-mailto-invalid = Bu e-posta bağlantısı geçerli değil.
system-mailto-busy = Yazdığınız iletiyi bitirin veya kapatın, sonra bağlantıyı yeniden açın.
system-link-not-found = Mirador bu e-postayı hesaplarınızda bulamadı.
system-link-not-understood = Mirador bu bağlantıyı açamıyor.
system-eml-unreadable = Mirador { $name } dosyasını açamıyor: Mirador'un okuyabildiği bir e-posta değil.
system-eml-too-big = { $name } bir e-posta olarak açılamayacak kadar büyük.

# The buttons of a new mail's notification, and what is said when one could not be done.
system-notification-open = Aç
system-notification-archive = Arşivle
system-notification-mark-read = Okundu Olarak İşaretle
system-notification-trash = Sil
system-notification-mark-read-failed = İleti okundu olarak işaretlenemedi.
system-notification-archive-failed = İleti arşivlenemedi.
system-notification-trash-failed = İleti silinemedi.
system-notification-code-copied = Doğrulama kodu kopyalandı
system-notification-code-failed = Kod kopyalanamadı.

# Quitting when the unsent mail cannot be saved, because the key it is locked with cannot be read.
system-quit-would-lose =
    { $os ->
        [macos] Mirador gönderilmemiş postalarınızı tutamıyor: Anahtar Zinciri’ndeki anahtarını okuyamıyor. Çıkıp postaları kaybetmek için yeniden çıkın.
        [windows] Mirador gönderilmemiş postalarınızı tutamıyor: Kimlik Bilgileri Yöneticisi’ndeki anahtarını okuyamıyor. Çıkıp postaları kaybetmek için yeniden çıkın.
       *[linux] Mirador gönderilmemiş postalarınızı tutamıyor: anahtarlıktaki anahtarını okuyamıyor. Çıkıp postaları kaybetmek için yeniden çıkın.
    }

# Settings › General › Open at login: why it could not be turned on or off.
system-login-item-needs-app = Girişte açma, Mirador.app’ten çalışır.
system-login-item-needs-macos-13 = Girişte açma için macOS 13 veya üstü gerekir.
system-login-item-unavailable = Girişte açma kullanılamıyor.
system-login-item-refused-macos = macOS, Mirador’un girişte açılmasına izin vermedi. Sistem Ayarları › Genel › Giriş Öğeleri’ni kontrol edin.
system-login-item-off-failed = Girişte açma kapatılamadı.
system-login-item-macos-only = Girişte açma şimdilik yalnızca macOS’te kullanılabilir.
# Linux.
system-login-item-no-settings-folder = Ayarlar klasörünüz bulunamadı.
system-login-item-no-program = Mirador’un program dosyası bulunamadı.
system-login-item-save-failed = Giriş öğesi kaydedilemedi.

# Linux: making Mirador the app for email links.
system-mail-app-not-installed = Mirador bu masaüstü için yüklü değil.
system-mail-app-failed = Mirador varsayılan posta uygulaması yapılamadı.

# Windows: what the taskbar button's badge says to a screen reader; macOS: the menu bar icon's tooltip, under Mirador. $n is the unread count.
system-taskbar-unread = { $n } okunmamış

# Mirador › About Mirador: the paragraph under the version, and the links after it.
system-about-based-on = Nimbra (© 2026 Luan Gjokaj) temel alınarak hazırlanmıştır.
system-about-credits = Mirador, GNU General Public License v3.0 veya sonrası altında sunulan özgür bir yazılımdır ve HİÇBİR GARANTİ içermez. GPUI ve her biri kendi lisansına tabi diğer açık kaynak kitaplıklar üzerine kurulmuştur.
system-about-source-code = Kaynak kodu
system-about-license = Lisans
system-about-changelog = Değişiklik günlüğü

# A mailbox that took more than a minute to load.
system-checking-too-slow = Posta sunucusunun yanıt vermesi çok uzun sürdü. Yeniden denemek için yenileyin.

## The tray icon's menu (Windows, Linux) and the menu bar icon's (macOS).
tray-open = Mirador’u Aç
tray-check = Yeni Postaları Denetle
tray-quit = Mirador’dan Çık
tray-still-running = Mirador hâlâ çalışıyor
tray-still-running-detail = Yeni postaları denetler ve sizi bilgilendirir. Pencereyi geri getirmek için Mirador’u yeniden açın, çıkmak için pencerede { -mod }Q tuşlarına basın.
