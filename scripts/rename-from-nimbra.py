#!/usr/bin/env python3
"""Gives a checkout that still says Nimbra the name Mirador, in every text, name and path.

    scripts/rename-from-nimbra.py <checkout> [--check]

Mirador is a fork of Nimbra (github.com/nimbra-mail). It was renamed with this script, which
works on each of the four repositories (desktop, core, ios, android) and always makes the
same thing of the same tree. So it also keeps Nimbra's releases mergeable: rename a release
the same way first, then merge that (docs/upstream.md). A tree that is renamed already stays
as it is.

What keeps the name Nimbra: the licenses and the notes on their history, Nimbra's own
changelog, this script, anything between `nimbra:keep` and `nimbra:end` or on a line
with `nimbra:keep-line`, and the few things in KEEP below.

--check changes nothing: it lists where the name is still found, and fails if there are any.
"""

import os
import re
import subprocess
import sys

# Files left as they are: the license and its history are not ours to change, the changelog
# tells what Nimbra released under its own name, and Mirador's own releases are counted from
# Nimbra's.
SKIP = re.compile(
    r"(^|/)(LICENSE[^/]*|APP_STORE_EXCEPTION\.md|CHANGELOG\.md|CREDITS\.md"
    r"|rename-from-nimbra\.py|pull-upstream\.sh"
    r"|CHANGELOG-FORK\.md|fork-(release|version\.py|notes\.py))$"
    r"|^docs/(license-history/|upstream\.md|fork-releases\.md)"
)

# Where the name has to stay inside a file that is renamed.
KEEP = [
    # The mail database's key is made from these bytes: other bytes, and no store opens.
    r"nimbra mail database v1",
    # Nimbra's own places, which have no counterpart here: its push server (taken out of
    # Mirador, so a release that names it has to be settled by hand), the pictures its readme
    # shows, its Linux package sources, its newsletter, and where its first releases were.
    r"push\.nimbra\.me",
    r"https://nimbra\.me/(?:readme|flathub)/[^\s\"<>]*",
    r"nimbra\.me[/_](?:apt|rpm|arch|api)\b",
    r"luangjokaj/nimbra",
    # WPE WebKit for Linux, built there and checked by its SHA-256.
    r":-nimbra-mail/desktop\}",
    # The credit, in every language, and whose work it is.
    r"Nimbr[\w’]*.{1,3}© 2026 Luan Gjokaj",
    r"Luan Gjokaj",
    # What happened there: its releases, issues and pull requests, by number.
    r"https://github\.com/nimbra-mail/\w+/(?:releases/tag/v|issues/|pull/|discussions/)\d[\w.]*",
    r"\[Nimbra\]\(https://github\.com/nimbra-mail[^)]*\)",
    r"<a href=\"https://github\.com/nimbra-mail/desktop\">Nimbra</a>",
    # What Nimbra signed for its own releases, which a test checks against its key.
    r"(?m)\"nimbra-(?:windows|linux)-update\\n(?:\w+=\w+\\n)*\",$",
    # Nimbra as the project whose releases are taken up here.
    r"that Nimbra['’]s releases",
    r"(?:[Kk]ept as|stay as) Nimbra has (?:it|them)",
    r"(?:Releases of|Versions of|started as a copy of|named after) Nimbra\b(?![\w-])",
    r"the Nimbra project|Nimbra['’]s look",
]

# Addresses that move to a place of our own, before the plain rename. Mirador has no website
# like Nimbra's: what that had is in the desktop repository, but for the themes.
REPO = "https://github.com/metalcated/mirador-"
DESKTOP = REPO + "desktop"
ADDRESSES = [
    (r"https://github\.com/(?:nimbra-mail|metalcated)/(desktop|core|ios|android)\b", REPO + r"\1"),
    (r"(?<![\w/.-])github\.com/(?:nimbra-mail|metalcated)/(desktop|core|ios|android)\b",
     r"github.com/metalcated/mirador-\1"),
    (r"(?<![\w/.-])(?:nimbra-mail|metalcated)/(desktop|core|ios|android)\b(?!-)",
     r"metalcated/mirador-\1"),
    (r"\"/nimbra-mail/(desktop|core|ios|android)/", r'"/metalcated/mirador-\1/'),
    (r"nimbra-mail\|desktop\|", "metalcated|mirador-desktop|"),
    (r"organization `nimbra-mail`, repository `desktop`", "account `metalcated`, repository `mirador-desktop`"),
    (r"https://nimbra\.me/help/app-passwords", DESKTOP + "/blob/main/docs/app-passwords.md"),
    (r"https://nimbra\.me/(ai|assistants|privacy)\b", DESKTOP + r"/blob/main/docs/\1.md"),
    (r"https://nimbra\.me/(?:spaces|accessibility|themes)\b", DESKTOP + "/blob/main/docs/guide.md"),
    # Its gallery of community themes: Mirador has a page of its own.
    (r"https://themes\.nimbra\.me(?:/[\w/-]*)?", "https://metalcated.dev/mirador/themes"),
    (r"https://nimbra\.me/terms\b", DESKTOP + "/blob/main/LICENSE"),
    (r"https://nimbra\.me/releases/latest\.json", DESKTOP + "/releases/latest/download/latest.json"),
    (r"(?<![\w/.-])nimbra\.me/releases/latest\.json",
     "github.com/metalcated/mirador-desktop/releases/latest/download/latest.json"),
    (r"https://nimbra\.me/release-notes/", DESKTOP + "/releases/tag/v"),
    (r"https://nimbra\.me/(?:release-notes|downloads?)\b", DESKTOP + "/releases"),
    (r"(?<![\w/.-])nimbra\.me/(?:release-notes|downloads?)\b",
     "github.com/metalcated/mirador-desktop/releases"),
    (r"https://nimbra\.me/(?:discord|help)\b", DESKTOP),
    (r"https://nimbra\.me/\?ref=signature", DESKTOP),
    (r"https://nimbra\.me/icons/android-chrome-512x512\.png",
     "https://raw.githubusercontent.com/metalcated/mirador-desktop/main/.github/assets/icon-light.png"),
    (r"hello@nimbra\.me", "1382410+metalcated@users.noreply.github.com"),
    (r"\b(\w[\w-]*)@nimbra\.me\b", r"\1@mirador.example"),
    # The greeting of the phone set-up is eight bytes.
    (r'b"NIMBRA/(\w)"', r'b"MIRADOR\1"'),
]
# The website itself, once the addresses in it are taken care of: in sample mail and tests an
# address of nobody's, elsewhere the desktop repository.
SAMPLES = re.compile(r"[Tt]ests?/|_tests\.rs$|Sample|ComposeDemo|src/(app|data|composer|signature|phone_setup)\.rs$")
WEBSITE = r"(?<![\w.-])(https://)?nimbra\.me(?![\w-])/?"
# The same in the words of the app, which say where new versions come from. Not listed: "GitHub".
WEBSITE_IN_WORDS = {
    "cs": [("s nimbra.me", "s GitHubem"), ("nimbra.me", "GitHubu")],
    "pl": [("połączyć z nimbra.me", "połączyć z GitHubem"), ("z nimbra.me", "z GitHuba"),
           ("nimbra.me", "GitHubie")],
    "hu": [("nimbra.me oldalon", "GitHubon"), ("nimbra.me oldalról", "GitHubról")],
    "fi": [("nimbra.me-palveluun", "GitHubiin"), ("nimbra.me-sivustolla", "GitHubissa"),
           ("osoitteesta nimbra.me", "GitHubista")],
    "tr": [("nimbra.me adresine", "GitHub’a"), ("nimbra.me adresinden", "GitHub’dan"),
           ("nimbra.me’de", "GitHub’da")],
    "pt": [("em nimbra.me", "no GitHub")],
}

# "Nimbra" as other languages bend it. The new name ends in a consonant, so its endings
# are other ones. What is not listed takes the plain rename.
ENDINGS = {
    "cs": {"Nimbry": "Miradoru", "Nimbru": "Mirador", "Nimbrou": "Miradorem", "Nimbře": "Miradoru"},
    "pl": {"Nimbry": "Miradora", "Nimbrę": "Mirador", "Nimbrą": "Miradorem", "Nimbrze": "Miradorze"},
    "hu": {"Nimbrát": "Miradort", "Nimbrának": "Miradornak", "Nimbrában": "Miradorban",
           "Nimbrán": "Miradoron", "Nimbrával": "Miradorral", "Nimbrából": "Miradorból",
           "Nimbrához": "Miradorhoz", "Nimbrától": "Miradortól", "Nimbráról": "Miradorról", "Nimbrára": "Miradorra", "Nimbrába": "Miradorba"},
    "fi": {"Nimbralla": "Miradorilla", "Nimbrassa": "Miradorissa", "Nimbrasta": "Miradorista",
           "Nimbralle": "Miradorille", "Nimbralta": "Miradorilta", "Nimbraan": "Miradoriin", "Nimbran": "Miradorin",
           "Nimbraa": "Miradoria"},
    "tr": {"Nimbra’yı": "Mirador’u", "Nimbra’nın": "Mirador’un", "Nimbra’da": "Mirador’da",
           "Nimbra’dan": "Mirador’dan", "Nimbra’ya": "Mirador’a", "Nimbra’yla": "Mirador’la",
           "Nimbra'yı": "Mirador'u", "Nimbra'nın": "Mirador'un", "Nimbra'da": "Mirador'da",
           "Nimbra'dan": "Mirador'dan", "Nimbra'ya": "Mirador'a"},
    "sq": {"Nimbra-n": "Mirador-in", "Nimbra-s": "Mirador-it"},
}


# Nimbra is a she in these languages and Mirador a he, so the words around the name follow it.
# Looked for only on lines that have the name, after the rename.
AGREEMENT = {
    "cs": """
        Mirador nemohla > Mirador nemohl
        Mirador se nemohla > Mirador se nemohl
        Mirador je teď nemohla > Mirador je teď nemohl
        aby Mirador mohla > aby Mirador mohl
        Mirador nenašla > Mirador nenašel
        pro tuto adresu nenašla > pro tuto adresu nenašel
        ve vašich účtech nenašla > ve vašich účtech nenašel
        Mirador zastavila > Mirador zastavil
        Mirador to sama > Mirador to sám
        servery sama > servery sám
        servery najde sama > servery najde sám
        znovu třídí sama > znovu třídí sám
        na chvíli zpomalila. Sama to > na chvíli zpomalil. Sám to
        Nech Mirador otevřenou > Nech Mirador otevřený
        Mirador se ukončila dřív, než ji uložila > Mirador se ukončil dřív, než ji uložil
        Mirador ji nemohla > Mirador ji nemohl
        Mirador ukončila > Mirador ukončil
        nebo ji ukončíš > nebo ho ukončíš
        Ukončit ji můžeš z nabídky její ikony > Ukončit ho můžeš z nabídky jeho ikony
        a ukončíš ji v něm > a ukončíš ho v něm
        Mirador zavřená, se roztřídí, až ji příště > Mirador zavřený, se roztřídí, až ho příště
        Mirador zavřená > Mirador zavřený
        když je otevřená. Když je zavřená > když je otevřený. Když je zavřený
        Mirador uložila > Mirador uložil
        Mirador objevila > Mirador objevil
        } je připravená > } je připravený
        Mirador byla právě aktualizována > Mirador byl právě aktualizován
        pro toto prostředí nainstalovaná > pro toto prostředí nainstalovaný
        Ukonči ji znovu > Ukonči ho znovu
        Je postavená na GPUI > Je postavený na GPUI
        Mirador nepřipojila > Mirador nepřipojil
    """,
    "pl": """
        Mirador nie mogła > Mirador nie mógł
        aby Mirador mogła > aby Mirador mógł
        Mirador nie znalazła > Mirador nie znalazł
        Mirador go zatrzymała > Mirador go zatrzymał
        Mirador sama > Mirador sam
        na chwilę zwolniła > na chwilę zwolnił
        gdy jest uruchomiona > gdy jest uruchomiony
        Mirador została zamknięta, zanim ją zachowała > Mirador został zamknięty, zanim ją zachował
        Mirador została zamknięta > Mirador został zamknięty
        Mirador jest zamknięta > Mirador jest zamknięty
        gdy jest otwarta. Gdy jest zamknięta > gdy jest otwarty. Gdy jest zamknięty
        lub ją zakończysz > lub go zakończysz
        Zakończysz ją z menu > Zakończysz go z menu
        aby ją zakończyć > aby go zakończyć
        } jest gotowa > } jest gotowy
        Dostępna jest Mirador > Dostępny jest Mirador
        Mirador jest aktualna > Mirador jest aktualny
        Mirador nie jest zainstalowana > Mirador nie jest zainstalowany
        Jej kod źródłowy > Jego kod źródłowy
        Powstała na bazie > Powstał na bazie
        Pozwól Miradorze > Pozwól Miradorowi
        Mirador nie nawiązała > Mirador nie nawiązał
        gdy będzie mogła działać > gdy będzie mógł działać
    """,
    "ru": """
        Mirador сама > Mirador сам
        Mirador снова сама > Mirador снова сам
        продолжает попытки сама > продолжает попытки сам
        чтобы Mirador могла > чтобы Mirador мог
        посредника: она обращается > посредника: он обращается
        Mirador её остановила > Mirador её остановил
        данные, которые она хранит > данные, которые он хранит
        Она сможет читать > Он сможет читать
        Mirador запущена > Mirador запущен
        Mirador завершила > Mirador завершил
        Mirador закрылась > Mirador закрылся
        завершайте её работу > завершайте его работу
        Завершить её можно > Завершить его можно
        чтобы завершить её > чтобы завершить его
        закрыта, сортируется, когда вы откроете её снова > закрыт, сортируется, когда вы откроете его снова
        Mirador закрыта > Mirador закрыт
        } готова > } готов
        Mirador обновлена > Mirador обновлён
        Mirador не нашла > Mirador не нашёл
        прочитать её ключ > прочитать его ключ
        Mirador не установлена > Mirador не установлен
        Она проверяет почту > Он проверяет почту
        Mirador не подключилась > Mirador не подключился
        Mirador сейчас не смогла > Mirador сейчас не смог
        пока открыта. Когда она закрыта > пока открыт. Когда он закрыт
    """,
    "uk": """
        Mirador сама > Mirador сам
        Mirador знову сама > Mirador знову сам
        Вона сама продовжує > Він сам продовжує
        щоб Mirador могла > щоб Mirador міг
        посередника: вона звертається > посередника: він звертається
        Mirador її зупинила > Mirador її зупинив
        дані, які вона зберігає > дані, які він зберігає
        Вона зможе читати > Він зможе читати
        Mirador закрилася > Mirador закрився
        виходьте з неї через > виходьте з нього через
        Вийти з неї можна > Вийти з нього можна
        щоб вийти з неї > щоб вийти з нього
        закрита, сортується, коли ви відкриєте її знову > закритий, сортується, коли ви відкриєте його знову
        Mirador закрита > Mirador закритий
        } готова > } готовий
        Mirador оновлена > Mirador оновлено
        Mirador не знайшла > Mirador не знайшов
        прочитати її ключ > прочитати його ключ
        Її вихідний код > Його вихідний код
        Вона побудована > Він побудований
        Вона перевіряє пошту > Він перевіряє пошту
        Mirador не підключилася > Mirador не підключився
        Mirador відкривається, вона надсилає > Mirador відкривається, він надсилає
        Mirador зараз не змогла > Mirador зараз не зміг
        поки відкрита. Коли вона закрита > поки відкритий. Коли він закритий
        Mirador отримала > Mirador отримав
    """,
    "ro": """
        Mirador nu a putut fi actualizată > Mirador nu a putut fi actualizat
        doar Mirador instalată > doar Mirador instalat
        Mirador nu este instalată > Mirador nu este instalat
        Mirador nu a putut fi setată > Mirador nu a putut fi setat
        Este construită pe GPUI > Este construit pe GPUI
        Mirador este încă pornită > Mirador este încă pornit
        Mirador reîncearcă singură > Mirador reîncearcă singur
        Lăsați Mirador deschisă > Lăsați Mirador deschis
        Mirador rămâne pornită > Mirador rămâne pornit
        Păstrează Mirador pornită > Păstrează Mirador pornit
        Mirador este închisă > Mirador este închis
    """,
    "sq": """
        Mirador është e hapur > Mirador është i hapur
        Mirador është e përditësuar > Mirador është i përditësuar
        vetëm Mirador e instaluar > vetëm Mirador i instaluar
        Mirador është e mbyllur > Mirador është i mbyllur
        Mirador nuk është e instaluar > Mirador nuk është i instaluar
        në dritaren e saj kryesore > në dritaren e tij kryesore
        dilni prej saj > dilni prej tij
        Dilni prej saj > Dilni prej tij
        çelësin e saj > çelësin e tij
    """,
}
AGREEMENT = {
    locale: [tuple(line.strip().split(" > ")) for line in lines.strip().split("\n")]
    for locale, lines in AGREEMENT.items()
}

# The apps' own ids, and the packages named after them.
IDS = [
    ("com.riangle.nimbra", "dev.metalcated.mirador"),
    ("com/riangle/nimbra", "dev/metalcated/mirador"),
    ("me.nimbra.ios", "dev.metalcated.mirador"),
    ('"me.nimbra"', '"dev.metalcated"'),
]


def git(root, *args):
    return subprocess.run(["git", "-C", root, *args], check=True, capture_output=True).stdout


def rename(text):
    for old, new in IDS:
        text = text.replace(old, new)
    return text.replace("NIMBRA", "MIRADOR").replace("Nimbra", "Mirador").replace("nimbra", "mirador")


def bend(text, locale):
    for old in sorted(ENDINGS.get(locale, ()), key=len, reverse=True):
        text = re.sub(re.escape(old) + r"(?!\w)", ENDINGS[locale][old], text)
    if locale not in AGREEMENT:
        return text
    lines = text.split("\n")
    for at, line in enumerate(lines):
        if "Nimbra" in line or "Mirador" in line:
            line = line.replace("Nimbra", "Mirador")
            for old, new in AGREEMENT[locale]:
                line = re.sub(r"(?<!\w)" + re.escape(old) + r"(?!\w)", lambda _: new, line)
            lines[at] = line
    return "\n".join(lines)


def bend_strings_catalog(text):
    """An .xcstrings file holds every language: `"cs" : {` starts one's part."""
    lines, locale = text.split("\n"), None
    for at, line in enumerate(lines):
        started = re.match(r'\s*"([a-z]{2}(?:-\w+)?)" : \{$', line)
        if started:
            locale = started.group(1)
        else:
            lines[at] = bend(line, locale)
    return "\n".join(lines)


def website(text, name):
    if re.search(r"(^|/)locales/", name):
        for old, new in WEBSITE_IN_WORDS.get(locale_of(name), ()):
            text = text.replace(old, new)
        return text.replace("nimbra.me", "GitHub")
    if SAMPLES.search(name):
        return re.sub(r"(?:(?<=\\n)|(?<![\w.-]))nimbra\.me\b", "mirador.example", text)
    return re.sub(WEBSITE, lambda m: (m.group(1) or "") + DESKTOP.removeprefix("https://"), text)


def locale_of(name):
    """The language a file is in: locales/cs/…, values-cs/…, README.cs.md."""
    found = re.search(r"(?:^|/)(?:locales/|values-|README\.)([a-z]{2})\b", name)
    return found and found.group(1)


def renamed_text(text, name):
    kept = []

    def keep(match):
        kept.append(match.group(0))
        return f"\x00{len(kept) - 1}\x00"

    text = re.sub(r"(?s)nimbra:keep\b(?!-line).*?nimbra:end", keep, text)
    text = re.sub(r"(?m)^.*nimbra:keep-line.*$", keep, text)
    for pattern in KEEP:
        text = re.sub(pattern, keep, text)
    for pattern, new in ADDRESSES:
        text = re.sub(pattern, new, text)
    # Nimbra's other repositories, and its Homebrew tap, stay Nimbra's.
    text = re.sub(r"(?:https://github\.com/|git@github\.com:)?nimbra-mail/[\w./-]+", keep, text)
    text = website(text, name)
    for old, new in IDS:
        text = text.replace(old, new)
    text = bend_strings_catalog(text) if name.endswith(".xcstrings") else bend(text, locale_of(name))
    text = rename(text)
    return re.sub("\x00(\\d+)\x00", lambda m: kept[int(m.group(1))], text)


def main():
    args = [a for a in sys.argv[1:] if a != "--check"]
    if len(args) != 1:
        sys.exit(__doc__)
    root, check = args[0], "--check" in sys.argv
    files = [f for f in git(root, "ls-files", "-z").decode().split("\0") if f]
    left = []
    for name in files:
        path = os.path.join(root, name)
        if os.path.islink(path) or not os.path.isfile(path):
            continue
        folder, base = os.path.split(name)
        skipped = SKIP.search(name)
        target = os.path.join(rename(folder), base if skipped else rename(base))
        with open(path, "rb") as file:
            raw = file.read()
        if not skipped and b"\0" not in raw[:8000]:
            try:
                text = raw.decode("utf-8")
            except UnicodeDecodeError:
                text = None
            if text is not None and re.search("nimbr", text, re.I):
                new = renamed_text(text, name)
                if check:
                    if new != text:
                        left.append(name)
                elif new != text:
                    with open(path, "wb") as file:
                        file.write(new.encode("utf-8"))
        if target != name:
            if check:
                left.append(name)
                continue
            os.makedirs(os.path.dirname(os.path.join(root, target)) or ".", exist_ok=True)
            git(root, "mv", "-k", name, target)
    if check and left:
        print("\n".join(sorted(set(left))))
        sys.exit(1)


if __name__ == "__main__":
    main()
