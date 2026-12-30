# Updates: what Settings and the update's card say while checking or installing, and after.
system-update-not-here = Esta compilación no se actualiza sola.
system-update-not-here-notice = Esta compilación no se actualiza sola. Descarga Mirador desde GitHub para recibir actualizaciones.
system-update-checking = Buscando actualizaciones…
# Linux: while the system installs the newer version.
system-update-installing = Actualizando…
# $version is the new version's number, as "1.4.0".
system-update-ready = Mirador { $version } está listo.
system-update-available = Mirador { $version } está disponible.
# The Microsoft Store has a newer version and doesn't say which.
system-update-available-unnamed = Hay una versión nueva de Mirador.
system-update-current = Mirador está actualizado.
system-update-check-failed = No se pudo buscar actualizaciones.
# $error is one of the system-update-error messages below, or the system's own words.
system-update-check-failed-notice = No se pudo buscar actualizaciones: { $error }.
system-update-install-failed = No se pudo actualizar.
system-update-install-failed-notice = No se pudo actualizar Mirador: { $error }.
# The update's card.
system-update-card-checking = Buscando actualizaciones…
system-update-card-current = Ya está actualizado
system-update-card-ready = Mirador { $version } está listo. Reinicia para actualizar.

# Why an update could not be checked or installed, after "Couldn’t check for updates: ".
system-update-error-bad-version = la versión de la actualización no es una versión válida
system-update-error-not-ours = la actualización no procede de las versiones de Mirador
system-update-error-no-checksum = la actualización no tiene una suma de verificación válida
system-update-error-not-here = esta compilación no se actualiza sola
system-update-error-not-bundle = no se está ejecutando desde Mirador.app
system-update-error-asking = al pedir la versión más reciente
system-update-error-reading = al leer la versión más reciente
system-update-error-no-folder = no hay carpeta
system-update-error-folder = Mirador no puede actualizarse en { $folder }
system-update-error-no-home = no hay carpeta de inicio
system-update-error-making-folder = al crear la carpeta de la actualización
system-update-error-too-large = la actualización es demasiado grande
system-update-error-damaged = la actualización está dañada (la suma de verificación no coincide)
system-update-error-not-signed = la actualización no está firmada por Mirador
system-update-error-not-notarized = la actualización no está notarizada
system-update-error-wrong-version = la actualización no es la versión { $version }
system-update-error-quarantine = al quitar la cuarentena de la actualización
system-update-error-system-installs = este sistema instala las actualizaciones por sí mismo
system-update-error-downloading = al descargar la actualización
system-update-error-saving = al guardar la actualización
system-update-error-not-deb = solo el Mirador del paquete .deb puede instalar actualizaciones
system-update-error-reaching-system = al conectar con el sistema
system-update-error-not-in-source = Mirador { $version } aún no está en el origen de paquetes. Vuelve a intentarlo en unos minutos
system-update-error-not-installed = el sistema no instaló Mirador { $version }
system-update-error-no-packagekit = PackageKit no está disponible ({ $error }). Actualiza Mirador desde el Actualizador de software
system-update-error-asking-packagekit = al consultar a PackageKit
system-update-error-listening-packagekit = al escuchar a PackageKit
system-update-error-asking-packagekit-to = al pedir a PackageKit que ejecute { $method }
system-update-error-reading-packagekit = al leer la respuesta de PackageKit
system-update-error-unfinished = el sistema no terminó la actualización
system-update-error-packagekit-stopped = PackageKit se detuvo antes de terminar la actualización
system-update-error-reaching-packagekit = al conectar con PackageKit

# A mailto: link opened from another app.
system-mailto-invalid = Este enlace de correo no es válido.
system-mailto-busy = Termina o cierra el mensaje que estás escribiendo y vuelve a abrir el enlace.
system-link-not-found = Mirador no encontró ese correo en tus cuentas.
system-link-not-understood = Mirador no puede abrir ese enlace.
system-eml-unreadable = Mirador no puede abrir { $name }: no es un correo que Mirador pueda leer.
system-eml-too-big = { $name } es demasiado grande para abrirlo como correo.

# The buttons of a new mail's notification, and what is said when one could not be done.
system-notification-open = Abrir
system-notification-archive = Archivar
system-notification-mark-read = Marcar como leído
system-notification-trash = Eliminar
system-notification-mark-read-failed = No se pudo marcar el mensaje como leído.
system-notification-archive-failed = No se pudo archivar el mensaje.
system-notification-trash-failed = No se pudo eliminar el mensaje.
system-notification-code-copied = Código de verificación copiado
system-notification-code-failed = No se pudo copiar el código.

# Quitting when the unsent mail cannot be saved, because the key it is locked with cannot be read.
system-quit-would-lose =
    { $os ->
        [macos] Mirador no puede conservar tu correo sin enviar: no puede leer su clave del llavero. Vuelve a salir para salir y perderlo.
        [windows] Mirador no puede conservar tu correo sin enviar: no puede leer su clave del Administrador de credenciales. Vuelve a salir para salir y perderlo.
       *[linux] Mirador no puede conservar tu correo sin enviar: no puede leer su clave del anillo de claves. Vuelve a salir para salir y perderlo.
    }

# Settings › General › Open at login: why it could not be turned on or off.
system-login-item-needs-app = Abrir al iniciar sesión funciona desde Mirador.app.
system-login-item-needs-macos-13 = Abrir al iniciar sesión requiere macOS 13 o posterior.
system-login-item-unavailable = Abrir al iniciar sesión no está disponible.
system-login-item-refused-macos = macOS no permitió que Mirador se abra al iniciar sesión. Revisa Ajustes del Sistema › General › Ítems de inicio.
system-login-item-off-failed = No se pudo desactivar la apertura al iniciar sesión.
system-login-item-macos-only = Abrir al iniciar sesión solo está disponible en macOS por ahora.
# Linux.
system-login-item-no-settings-folder = No se encontró tu carpeta de configuración.
system-login-item-no-program = No se encontró el archivo del programa de Mirador.
system-login-item-save-failed = No se pudo guardar el elemento de inicio.

# Linux: making Mirador the app for email links.
system-mail-app-not-installed = Mirador no está instalado para este escritorio.
system-mail-app-failed = No se pudo convertir Mirador en la app de correo predeterminada.

# Windows: what the taskbar button's badge says to a screen reader; macOS: the menu bar icon's tooltip, under Mirador. $n is the unread count.
system-taskbar-unread = { $n } sin leer

# Mirador › About Mirador: the paragraph under the version, and the links after it.
system-about-based-on = Basado en Nimbra, © 2026 Luan Gjokaj.
system-about-credits = Mirador es software libre con licencia GNU General Public License v3.0 o posterior, SIN NINGUNA GARANTÍA. Está hecho con GPUI y otras bibliotecas de código abierto, cada una con su propia licencia.
system-about-source-code = Código fuente
system-about-license = Licencia
system-about-changelog = Registro de cambios

# A mailbox that took more than a minute to load.
system-checking-too-slow = El servidor de correo tardó demasiado en responder. Vuelve a cargar para intentarlo de nuevo.

## The tray icon's menu (Windows, Linux) and the menu bar icon's (macOS).
tray-open = Abrir Mirador
tray-check = Comprobar correo
tray-quit = Salir de Mirador
tray-still-running = Mirador sigue funcionando
tray-still-running-detail = Comprueba el correo y te avisa. Abre Mirador de nuevo para recuperar la ventana, o pulsa { -mod }Q en ella para salir.
