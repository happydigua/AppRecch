"""Offline regression coverage for the maintainer-only download counter."""
import unittest

from release_downloads import kind, summarize, totals


class DownloadTests(unittest.TestCase):
    def test_one_full_verification_is_fourteen_files(self):
        files = [
            "AppRecch_1_x64.dmg", "AppRecch_1_aarch64.dmg", "AppRecch_1.msi",
            "AppRecch_1.deb", "AppRecch-1.rpm", "AppRecch_1_x64-setup.exe",
            "AppRecch_1.AppImage", "AppRecch_aarch64.app.tar.gz", "AppRecch_x64.app.tar.gz",
        ]
        files += [name + ".sig" for name in files[-4:]] + ["latest.json"]
        entry = {"tag_name": "v1", "assets": [{"name": f, "download_count": 1} for f in files]}
        result = summarize([entry, dict(entry, tag_name="draft", draft=True),
                            dict(entry, tag_name="test", prerelease=True)])
        self.assertEqual(set(result), {"v1"})
        self.assertEqual(totals(result["v1"]), (5, 2, 2, 5, 0, 14))

    def test_signatures_manifests_and_other_files_never_count_as_installers(self):
        self.assertEqual(kind("AppRecch_1_x64-setup.exe.sig"), "signature")
        self.assertEqual(kind("latest.json"), "manifest")
        self.assertEqual(kind("source.tar.gz"), "other")
        self.assertEqual(kind("debug.exe"), "other")
        self.assertEqual(kind("AppRecch_notes.txt"), "other")


if __name__ == "__main__":
    unittest.main()
