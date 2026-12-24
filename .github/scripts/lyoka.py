"""Prepare one reviewed registry addition per stable Lyoka release."""
import json
import os
from pathlib import Path
import re
import subprocess
from urllib.request import urlopen

ENTRY = Path("registry/theminiboss/lyoka.vk")
RELEASES = "https://github.com/TheMiniBoss/Lyoka/releases/download"
TAG = re.compile(r"v((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))")


def gh(*args):
    return json.loads(subprocess.check_output(["gh", *args]))


def published():
    page = 1
    while True:
        batch = gh("api", f"repos/TheMiniBoss/Lyoka/releases?per_page=100&page={page}")
        yield from batch
        if len(batch) < 100:
            return
        page += 1


def candidates(releases, entry):
    listed = set(re.findall(r'\bversion:\s*"([^"]+)"', entry))
    for release in releases:
        match = TAG.fullmatch(release["tag_name"])
        if not match or release["draft"] or release["prerelease"]:
            continue
        version = match[1]
        if version in listed or tuple(map(int, version.split("."))) <= (0, 2, 0):
            continue
        archive = f"Lyoka-{version}-windows-macos.vkplugin"
        names = {a["name"] for a in release["assets"] if a["state"] == "uploaded"}
        if {archive, archive + ".sha256"} <= names:
            yield version, archive


def insert(entry, version, url, checksum):
    archive = url.rsplit("/", 1)[-1]
    match = re.fullmatch(r"([0-9a-f]{64})[ \t]+" + re.escape(archive), checksum.strip())
    if not match:
        raise ValueError("Invalid Lyoka SHA-256 file or archive name")
    marker = "    versions: [\n"
    if entry.count(marker) != 1:
        raise ValueError("Unexpected registry format")
    block = f'''        {{
            version: "{version}",
            url: "{url}",
            sha256: "{match[1]}",
        }},
'''
    return entry.replace(marker, marker + block)


def main():
    entry = ENTRY.read_text(encoding="utf-8")
    for version, archive in candidates(published(), entry):
        # A closed PR is a review decision. Never reopen it automatically.
        prs = gh("pr", "list", "--state", "all", "--base", "main",
                 "--head", f"registry/lyoka-{version}", "--json", "number,headRepositoryOwner")
        if any((p.get("headRepositoryOwner") or {}).get("login","").lower() == "theminiboss" for p in prs):
            continue
        url = f"{RELEASES}/v{version}/{archive}"
        with urlopen(url + ".sha256", timeout=30) as response:
            checksum = response.read(1025).decode("ascii")
        if len(checksum) > 1024:
            raise ValueError("Oversized SHA-256 file")
        ENTRY.write_text(insert(entry, version, url, checksum), encoding="utf-8")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            print(f"version={version}", file=output)
        print(f"Prepared Lyoka {version}")
        return
    print("No new complete stable Lyoka release.")


if __name__ == "__main__":
    main()
