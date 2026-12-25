from io import BytesIO
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import lyoka


def archive(version):
    return f"Lyoka-{version}-windows-macos.vkplugin"


def release(version):
    return dict(tag_name=f"v{version}", draft=False, prerelease=False,
                assets=[dict(name=archive(version) + suffix, state="uploaded")
                        for suffix in ("", ".sha256")])


ARCHIVE = archive("0.2.2")
RELEASE = release("0.2.2")
PIN = json.dumps({"version": "0.2.1", "url": "u", "sha256": "s"})
SHA = "a" * 64


class Release(unittest.TestCase):
    def test_skip_ineligible(self):
        for change in (dict(draft=True), dict(prerelease=True), dict(tag_name="v0.2.2-rc1"),
                       dict(tag_name="v0.2.2/other"), dict(assets=RELEASE["assets"][:1]),
                       dict(tag_name="v0.2.1"), dict(tag_name="v0.1.9")):
            self.assertEqual(lyoka.candidates([RELEASE | change], "0.2.1"), [])

    def test_newest_first(self):
        releases = [release("0.2.2"), release("0.2.10"), release("0.2.9")]
        versions = [v for v, _ in lyoka.candidates(releases, "0.2.1")]
        self.assertEqual(versions, ["0.2.10", "0.2.9", "0.2.2"])

    def test_bad_checksum_or_wrong_filename(self):
        for checksum in (SHA, SHA + " other", "123  " + ARCHIVE):
            with self.assertRaises(ValueError):
                lyoka.pin("0.2.2", ARCHIVE, checksum)

    def test_reviewed_release_is_skipped(self):
        prs = [{"headRepositoryOwner": {"login": "TheMiniBoss"}}]
        with patch.object(lyoka, "gh", side_effect=[[RELEASE], prs]), \
             patch.object(lyoka, "urlopen") as download, \
             patch.object(Path, "read_text", return_value=PIN):
            lyoka.main()
            download.assert_not_called()

    def test_ship_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "release.json"
            output = Path(tmp) / "out"
            file.write_text(PIN)
            body = BytesIO(f"{SHA}  {ARCHIVE}\r\n".encode())
            with patch.object(lyoka, "PIN", file), \
                 patch.dict("os.environ", GITHUB_OUTPUT=str(output)), \
                 patch.object(lyoka, "gh", side_effect=[[RELEASE], [], [RELEASE]]), \
                 patch.object(lyoka, "urlopen", return_value=body) as download:
                lyoka.main()
                lyoka.main()
            url = f"{lyoka.RELEASES}/v0.2.2/{ARCHIVE}"
            download.assert_called_once_with(url + ".sha256", timeout=30)
            self.assertEqual(output.read_text(), "version=0.2.2\n")
            self.assertEqual(json.loads(file.read_text()),
                             {"version": "0.2.2", "url": url, "sha256": SHA})
