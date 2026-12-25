#!/usr/bin/env python3
"""Check that README.md and every page under doc/ has its translations.

A translation sits beside the English page: doc/usage/01-installation.ru.md. The website
build stops when one is missing or has a different number of headings, so this finds the
problem before the push. It reads the files git knows about, so a translation you forgot
to `git add` counts as missing.
"""

import os
import re
import subprocess
import sys
from pathlib import Path

LANGUAGES = ["de", "es", "fr", "ja", "ko", "pt-br", "ru", "zh-cn", "zh-tw"]
TRANSLATION = re.compile(rf"\.({'|'.join(LANGUAGES)})\.md$")
FENCE = re.compile(r"\s{0,3}(`{3,}|~{3,})")
HEADING = re.compile(r"\s{0,3}#{1,6}\s+\S")


def heading_count(path):
    count = 0
    fence = None
    with open(path, encoding="utf-8") as page:
        for line in page:
            marker = FENCE.match(line)
            if marker:
                if fence is None:
                    fence = marker[1]
                elif marker[1].startswith(fence):
                    fence = None
            elif fence is None and HEADING.match(line):
                count += 1
    return count


def problems(pages):
    for page in sorted(pages):
        if TRANSLATION.search(page):
            english = TRANSLATION.sub(".md", page)
            if english not in pages:
                yield f"{page}: no English page {english}"
            continue
        headings = heading_count(page)
        for language in LANGUAGES:
            translation = page.removesuffix(".md") + f".{language}.md"
            if translation not in pages:
                yield f"{translation}: missing, or not added to git"
            elif (translated := heading_count(translation)) != headings:
                yield f"{translation}: {translated} headings, the English page has {headings}"


def main():
    os.chdir(Path(__file__).resolve().parents[2])  # the repository root, wherever it is run from
    listed = subprocess.run(
        ["git", "ls-files", "-z", "README*.md", "doc/*.md"], check=True, capture_output=True, text=True
    )
    found = list(problems(set(filter(None, listed.stdout.split("\0")))))
    for problem in found:
        print(problem)
    if found:
        sys.exit(f"{len(found)} translation problem(s)")


if __name__ == "__main__":
    main()
