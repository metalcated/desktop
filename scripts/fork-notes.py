#!/usr/bin/env python3
"""A release's page on GitHub: scripts/fork-notes.py <version>

Prints what CHANGELOG-FORK.md says about the version, which file is for which computer, and
where the app comes from.
"""
import re
import sys

version = sys.argv[1]
settings = dict(line.strip().split("=", 1) for line in open("scripts/fork.env")
                if "=" in line and not line.startswith("#"))
name, repo = settings["APP_NAME"], settings["FORK_REPO"]
file = settings["FILE_NAME"]
linux = file.lower()

text = open("CHANGELOG-FORK.md").read()
found = re.search(rf"(?ms)^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## \[|\Z)", text)
notes = found.group(1).strip() if found else ""
if not notes:
    sys.exit(f"CHANGELOG-FORK.md has no notes for {version}.")
original = re.search(r"(?m)^## \[(\d+\.\d+\.\d+)\]", open("CHANGELOG.md").read()).group(1)

print(f"""{notes}

### Which file

| Your computer | File |
| --- | --- |
| Mac with Apple silicon | `{file}-{version}.dmg` |
| Mac with Intel | `{file}-Intel-{version}.dmg` |
| Windows 10 and 11 | `{file}-Setup-{version}.exe`, or `{file}-Portable-{version}.zip` to run it without installing |
| Linux | `{linux}-{version}-linux-x86_64.AppImage`, or `-aarch64` on ARM; the `.tar.gz` installs it for one user |

The Mac app is signed and notarized by Apple. The Windows installer is not signed by Microsoft, so \
Windows asks first: More info, then Run anyway. `SHA256SUMS.txt` has every file's checksum.

### Where it comes from

This is a modified version of [Nimbra](https://github.com/nimbra-mail/desktop) {original} by Luan Gjokaj \
and its contributors, changed and released separately at [{repo}](https://github.com/{repo}). The \
Nimbra project doesn't make, check or support it, so please don't send it reports about this version. \
It is free software under the GNU General Public License, version 3 or later, and this release's \
source is the tag `v{version}` here.""")
