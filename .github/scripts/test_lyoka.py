from io import BytesIO
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import lyoka

ARCHIVE = "Lyoka-0.2.1-windows-macos.vkplugin"
RELEASE = dict(tag_name="v0.2.1", draft=False, prerelease=False,
               assets=[dict(name=ARCHIVE + suffix, state="uploaded")
                       for suffix in ("", ".sha256")])
ENTRY = '    versions: [\n        { version: "0.2.0" },\n    ],\n'
SHA = "a" * 64


class Registry(unittest.TestCase):
    def test_skip_ineligible(self):
        for change in (dict(draft=True), dict(prerelease=True), dict(tag_name="v0.2.1-rc1"),
                       dict(tag_name="v0.2.1/other"), dict(assets=RELEASE["assets"][:1]),
                       dict(tag_name="v0.2.0")):
            self.assertEqual(list(lyoka.candidates([RELEASE | change], ENTRY)), [])

    def test_bad_checksum_or_wrong_filename(self):
        for checksum in (SHA, SHA + " other", "123  " + ARCHIVE):
            with self.assertRaises(ValueError):
                lyoka.insert(ENTRY, "0.2.1", ARCHIVE, checksum)

    def test_reviewed_release_is_skipped(self):
        prs = [{"headRepositoryOwner": {"login": "TheMiniBoss"}}]
        with patch.object(lyoka, "gh", side_effect=[[RELEASE], prs]), \
             patch.object(lyoka, "urlopen") as download, \
             patch.object(Path, "read_text", return_value=ENTRY):
            lyoka.main()
            download.assert_not_called()

    def test_add_once_and_keep_history(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "lyoka.vk"
            output = Path(tmp) / "out"
            file.write_text(ENTRY)
            body = BytesIO(f"{SHA}  {ARCHIVE}\r\n".encode())
            with patch.object(lyoka, "ENTRY", file), \
                 patch.dict("os.environ", GITHUB_OUTPUT=str(output)), \
                 patch.object(lyoka, "gh", side_effect=[[RELEASE], [], [RELEASE]]), \
                 patch.object(lyoka, "urlopen", return_value=body) as download:
                lyoka.main()
                lyoka.main()
            url = f"{lyoka.RELEASES}/v0.2.1/{ARCHIVE}"
            download.assert_called_once_with(url + ".sha256", timeout=30)
            self.assertEqual(output.read_text(), "version=0.2.1\n")
            self.assertIn(f'url: "{url}"', file.read_text())
            self.assertIn(SHA, file.read_text())
            self.assertTrue(file.read_text().endswith(ENTRY.split("\n", 1)[1]))
