#!/usr/bin/env python3
"""The fork's version numbers: scripts/fork-version.py <owner/repo> [<version>]

Prints the next version to release, or checks the one given. A fork version is the Nimbra
release the fork is on, with two digits of the fork's own on its last number: on 0.1.88,
0.1.8801 to 0.1.8899. It is newer than 0.1.88 and older than the first one on 0.1.89 (0.1.8901),
so an update never goes backwards, and Nimbra's own tags never take the same number. Windows
takes no number over 65535, which this reaches at Nimbra 0.1.655.
"""
import re
import subprocess
import sys


def base(changelog: str) -> tuple[int, int, int]:
    """The Nimbra release the fork is on: the newest in Nimbra's own changelog."""
    found = re.search(r"(?m)^## \[(\d+)\.(\d+)\.(\d+)\]", changelog)
    if not found:
        sys.exit("CHANGELOG.md names no release.")
    return tuple(int(n) for n in found.groups())


def choose(on: tuple[int, int, int], released: list[str], wanted: str | None) -> str:
    """The version to release on the Nimbra release `on`, after those in `released`."""
    major, minor, patch = on
    if patch == 0:
        sys.exit(f"Nimbra {major}.{minor}.0 leaves no room for the fork's own digits: "
                 "decide how to number it here (scripts/fork-version.py).")
    first, last = patch * 100 + 1, patch * 100 + 99
    if last > 65535:
        sys.exit("Windows takes no version number over 65535: number the fork another way.")
    used = [int(m.group(3)) for v in released
            if (m := re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)", v))
            and (int(m.group(1)), int(m.group(2))) == (major, minor)
            and first <= int(m.group(3)) <= last]
    following = max(used, default=first - 1) + 1
    if wanted is None:
        if following > last:
            sys.exit("All 99 numbers on this Nimbra release are used.")
        return f"{major}.{minor}.{following}"
    given = re.fullmatch(rf"{major}\.{minor}\.(\d+)", wanted)
    if not given or not first <= int(given.group(1)) <= last:
        sys.exit(f"On Nimbra {major}.{minor}.{patch} a fork version is "
                 f"{major}.{minor}.{first} to {major}.{minor}.{last}, not {wanted}.")
    if int(given.group(1)) < following:
        sys.exit(f"{wanted} is not newer than the last release: {major}.{minor}.{following} is next.")
    return wanted


def main() -> None:
    repo, wanted = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else None)
    listed = subprocess.run(
        ["git", "ls-remote", "--tags", "--refs", f"https://github.com/{repo}", "v*"],
        capture_output=True, text=True, check=True).stdout.splitlines()
    released = [line.rsplit("refs/tags/", 1)[-1] for line in listed]
    print(choose(base(open("CHANGELOG.md").read()), released, wanted))


if __name__ == "__main__":
    main()
