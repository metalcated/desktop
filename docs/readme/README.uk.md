<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../.github/assets/icon-dark.png" />
    <img src="../../.github/assets/icon-light.png" alt="Mirador" width="128" height="128" />
  </picture>

  <h1>Mirador</h1>

  <p>
    <a href="../../README.md">English</a> ·
    <a href="README.es.md">Español</a> ·
    <a href="README.de.md">Deutsch</a> ·
    <a href="README.fr.md">Français</a> ·
    <a href="README.pt-BR.md">Português (Brasil)</a> ·
    <a href="README.ru.md">Русский</a> ·
    <a href="README.ja.md">日本語</a> ·
    <a href="README.zh-Hans.md">简体中文</a> ·
    <strong>Українська</strong> ·
    <a href="README.md">Більше</a>
  </p>

  <p><strong>Пошта може бути кращою.</strong></p>

  <p>
    Нативний поштовий клієнт для macOS, Windows і Linux, написаний на Rust і намальований на GPU за допомогою <a href="https://www.gpui.rs">GPUI</a>.<br />
    Кожна дія виконується однією клавішею, пошта залишається на вашому комп’ютері, і в програмі немає нічого, про що ви не просили.
  </p>

  <p>© 2026 <a href="https://metalcated.dev">metalcated.dev</a><br />
    На основі <a href="https://github.com/nimbra-mail/desktop">Nimbra</a>, © 2026 Luan Gjokaj.</p>

  <p>
    <img src="https://img.shields.io/badge/macOS-12%2B-black?style=flat&logo=apple" alt="macOS 12 або новіша" />
    <img src="https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4?style=flat" alt="Windows 10 і 11" />
    <img src="https://img.shields.io/badge/Linux-Ubuntu%2024.04%2B-e95420?style=flat&logo=linux&logoColor=white" alt="Linux: Ubuntu 24.04 або новіша" />
    <img src="https://img.shields.io/badge/Rust-2024-b7410e?style=flat&logo=rust" alt="Rust" />
    <img src="https://img.shields.io/badge/UI-GPUI-8b7cff?style=flat" alt="GPUI" />
    <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-3da639?style=flat" alt="Ліцензія GPL-3.0" /></a>
  </p>

  <p>
    <a href="https://github.com/metalcated/mirador-desktop"><strong>github.com/metalcated/mirador-desktop</strong></a> ·
    <a href="#features">Можливості</a> ·
    <a href="#install">Встановлення</a> ·
    <a href="#keys">Клавіші</a> ·
    <a href="#privacy">Приватність</a> ·
    <a href="../../docs/guide.md">Посібник</a> ·
    <a href="../../CONTRIBUTING.md">Участь</a>
  </p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../.github/assets/showcase-dark.png" />
    <img src="../../.github/assets/showcase-light.png" alt="Вікно Mirador: бічна панель із розділеними вхідними, поштовими скриньками й мітками, список ланцюжків і відкритий лист." width="100%" />
  </picture>
</p>

<a id="features"></a>

## Можливості

- **Швидкий за природою.** Нативний Rust на GPU, без Electron.
- **Одна клавіша на все.** `E` готово, `H` відкласти, `R` відповісти, `⌘K` будь-яка дія.
- **Усі акаунти, одні вхідні.** Gmail, Microsoft, IMAP і JMAP, один пошук.
- **[Простори](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md).** «Робота», «Особисте» та інші, кожен зі своїми вхідними.
- **Розділені вхідні.** Основні, Оновлення, Промоакції, Соцмережі, з лічильником.
- **Відкладені листи й нагадування,** скасування й відкладене надсилання.
- **Приватно.** Пошта лишається на вашому комп’ютері, зашифрована, і офлайн.
- **[Допомога в письмі з ШІ](https://github.com/metalcated/mirador-desktop/blob/main/docs/ai.md).** З обраною вами моделлю, вимкнена, доки не потрібна.
- **[Асистенти](https://github.com/metalcated/mirador-desktop/blob/main/docs/assistants.md).** Claude, Cursor або MCP-застосунок, у дозволених записах.
- **Світлі й темні [теми](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md),** а також [теми спільноти](https://themes.nimbra.me/).
- **Говорить вашою мовою,** слідом за системою.
- **[Доступно кожному](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md).** Екранні читачі та клавіатура, всюди.

[Усе, що він уміє](../../docs/guide.md#features)

## Теми

Десять наборів кольорів, кожен у світлому й темному варіанті, і список, розташований так, як вам зручно: поруч із панеллю читання або на все вікно, з трьома варіантами щільності. Усе це в Параметри › Оформлення. [Спробуйте всі на github.com/metalcated/mirador-desktopthemes](https://github.com/metalcated/mirador-desktop/blob/main/docs/guide.md).

### Розташування

<table>
  <tr>
    <th>Праворуч від списку</th>
    <th>Без поділу</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/nimbra-dark.webp" />
        <img src="https://nimbra.me/readme/themes/nimbra-light.webp" alt="Список поруч із панеллю читання, щільність Стандартна." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/layout-no-split-dark.webp" />
        <img src="https://nimbra.me/readme/themes/layout-no-split-light.webp" alt="Список на все вікно, кожен лист в один рядок (Простора)." width="100%" />
      </picture>
    </td>
  </tr>
</table>

### Кольори

<table>
  <tr>
    <th>Mirador</th>
    <th>Mono</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/nimbra-dark.webp" />
        <img src="https://nimbra.me/readme/themes/nimbra-light.webp" alt="Mirador в кольорах Mirador: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/mono-dark.webp" />
        <img src="https://nimbra.me/readme/themes/mono-light.webp" alt="Mirador в кольорах Mono: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>One</th>
    <th>Nord</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/one-dark.webp" />
        <img src="https://nimbra.me/readme/themes/one-light.webp" alt="Mirador в кольорах One: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/nord-dark.webp" />
        <img src="https://nimbra.me/readme/themes/nord-light.webp" alt="Mirador в кольорах Nord: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>JetBrains</th>
    <th>Meridian</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/jetbrains-dark.webp" />
        <img src="https://nimbra.me/readme/themes/jetbrains-light.webp" alt="Mirador в кольорах JetBrains: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/meridian-dark.webp" />
        <img src="https://nimbra.me/readme/themes/meridian-light.webp" alt="Mirador в кольорах Meridian: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>Catppuccin</th>
    <th>Tokyo Night</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/catppuccin-dark.webp" />
        <img src="https://nimbra.me/readme/themes/catppuccin-light.webp" alt="Mirador в кольорах Catppuccin: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/tokyonight-dark.webp" />
        <img src="https://nimbra.me/readme/themes/tokyonight-light.webp" alt="Mirador в кольорах Tokyo Night: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
  </tr>
  <tr>
    <th>Gruvbox</th>
    <th>Rosé Pine</th>
  </tr>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/gruvbox-dark.webp" />
        <img src="https://nimbra.me/readme/themes/gruvbox-light.webp" alt="Mirador в кольорах Gruvbox: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://nimbra.me/readme/themes/rosepine-dark.webp" />
        <img src="https://nimbra.me/readme/themes/rosepine-light.webp" alt="Mirador в кольорах Rosé Pine: бічна панель, список і відкрита розсилка." width="100%" />
      </picture>
    </td>
  </tr>
</table>

Хочете більше? [Перегляньте теми спільноти](https://themes.nimbra.me/) або поділіться своєю.

## Облікові записи

| Обліковий запис | Як підключається Mirador |
| --- | --- |
| Gmail, Google Workspace | IMAP і SMTP з [паролем застосунку](https://github.com/metalcated/mirador-desktop/blob/main/docs/app-passwords.md#gmail); облікові записи, які раніше ввійшли через Google, залишаються на Gmail API |
| Outlook.com, Hotmail, Microsoft 365 | IMAP і SMTP, вхід через Microsoft (OAuth, XOAUTH2) |
| Fastmail, Stalwart, будь-який сервер JMAP | JMAP, із токеном API або паролем |
| iCloud, Yahoo, Zoho, будь-який інший | IMAP і SMTP, з паролем або паролем застосунку |

Нова пошта надходить одразу, якщо сервер це підтримує (IMAP IDLE, JMAP push), і завантажується лише те, що змінилося (CONDSTORE). Паролі й дані входу зберігаються у в’язці ключів вашої системи. Поки не підтримуються: POP3 і сервери Exchange через EWS або ActiveSync. Подробиці в розділі [Підключення пошти](../../docs/accounts.md).

<a id="install"></a>

## Встановлення

Mirador поки не можна завантажити: його потрібно зібрати самостійно. Це альфа-версія: можливі шорсткості. У розділі [Підключення пошти](../../docs/accounts.md) описано Gmail, Microsoft, IMAP і JMAP, у [CHANGELOG.md](../../CHANGELOG.md) зібрано новинки, а в [Розробці Mirador](../../docs/development.md) розповідається, як це зробити.

<a id="keys"></a>

## Клавіші

| Клавіша | Дія |
| --- | --- |
| `J` / `K` | Наступний / попередній ланцюжок |
| `E` | Позначити як готове |
| `H` | Відкласти |
| `R` / `C` | Відповісти / новий лист |
| `/` | Пошук |
| `⌘K` | Будь-яка дія, за назвою |
| `?` | Усі скорочення |

Будь-яку клавішу можна змінити в **Параметри › Скорочення**. Повний список у [docs/keys.md](../../docs/keys.md).

<a id="privacy"></a>

## Приватність

- **Жодного сервера Mirador.** Mirador звертається напряму до ваших поштових серверів.
- **Дані на диску зашифровано,** а дані входу й ключ зберігаються у в’язці ключів (у Диспетчері облікових даних у Windows, у в’язці ключів входу в Linux).
- **Листи під замком:** жодних скриптів, нічого зовнішнього, крім зображень, а в режимі читача зображення завантажуються, лише коли ви попросите.
- **Асистенти лише з вашої згоди.** Типово вимкнені й працюють лише локально; листи, які читає асистент, ідуть до його постачальника.
- **Лише анонімна статистика використання:** скільки комп’ютерів щодня відкривають Mirador, із версіями програми та системи. Нічого про вас чи вашу пошту. Вимкнути можна в **Параметри › Приватність і безпека**; увесь код міститься в [`src/usage.rs`](../../src/usage.rs).

Усі подробиці, зокрема подію телеметрії, наведено в розділі [Приватність і безпека](../../docs/privacy.md).

## Документація

- [Як користуватися Mirador](../../docs/guide.md): читання, впорядкування, відкладання, блокування, написання листів
- [Клавіатурні скорочення](../../docs/keys.md)
- [Підключення пошти](../../docs/accounts.md)
- [Приватність і безпека](../../docs/privacy.md)
- [Асистенти (MCP)](../../docs/assistants.md)
- [Розробка Mirador](../../docs/development.md) і [тестування](../../docs/testing.md)

## Участь

Виправлення помилок вітаються; якщо хочете зробити щось більше, спершу почніть обговорення. У [CONTRIBUTING.md](../../CONTRIBUTING.md) описано, як запустити проєкт і якою має бути добра зміна, а в розділі [Переклади](../../CONTRIBUTING.md#translations) розповідається, як допомогти з перекладом. Знайшли проблему з безпекою? Повідомте про неї приватно: див. [SECURITY.md](../../SECURITY.md). Питання чи ідеї? Пишіть нам у [GitHub](https://github.com/metalcated/mirador-desktop).

## Ліцензія

Mirador є вільним програмним забезпеченням за ліцензією GNU General Public License v3.0 або новішою ([LICENSE](../../LICENSE)), з додатковим дозволом для магазинів застосунків ([APP_STORE_EXCEPTION.md](../../APP_STORE_EXCEPTION.md)): будь-хто може поширювати Mirador або її форк через App Store, Google Play чи Microsoft Store, якщо її вихідний код залишається доступним за тією самою ліцензією. Версії, випущені до цієї зміни, мали ліцензію MIT ([../license-history/MIT-LICENSE.txt](../license-history/MIT-LICENSE.txt)).
