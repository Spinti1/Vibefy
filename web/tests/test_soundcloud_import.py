import sys
import unittest
from pathlib import Path
from unittest.mock import patch

from fastapi.testclient import TestClient
from yt_dlp.extractor.soundcloud import SoundcloudSetIE

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import app


class SoundCloudImportTests(unittest.TestCase):
    def setUp(self):
        app.CACHE.clear()
        app.LIMITS.clear()
        self.client = TestClient(app.app)

    def request(self, url="https://soundcloud.com/user/sets/test"):
        return self.client.get("/api/import/soundcloud", params={"url": url})

    def test_only_public_sets(self):
        with patch("services.yt_dlp.YoutubeDL.extract_info") as lookup:
            for url in ("https://soundcloud.com/user/test", "https://soundcloud.com.evil/user/sets/test",
                        "https://soundcloud.com/user/sets/test?secret_token=x"):
                self.assertEqual(self.request(url).status_code, 400)
            lookup.assert_not_called()

    def test_flat_metadata_and_order(self):
        rows = [{"id": "32"}, {"id": "31"}, {"id": "32"}, {"id": "30"}]
        items = [dict(id=i, title=f"Test {i}", sharing="public" if i != 30 else "private",
                      user={"username": "Fixture"}, permalink_url=f"https://soundcloud.com/example/{i}",
                      duration=100000) for i in [30, 31, 32]]
        with patch("services.yt_dlp.YoutubeDL.extract_info", return_value={"title": "Test", "entries": rows}) as extract, \
                patch.object(SoundcloudSetIE, "_call_api", autospec=True, return_value=items) as lookup:
            response = self.request("https://m.soundcloud.com/user/sets/test?si=x")
            self.assertEqual(response.status_code, 200, response.text)
            self.assertEqual([t["id"] for t in response.json()["tracks"]], ["sc:32", "sc:31", "sc:32"])
            self.assertEqual(response.json()["tracks"][0]["permalink"], "https://soundcloud.com/example/32")
            self.assertEqual(self.request().json(), response.json())
            extract.assert_called_once_with("https://soundcloud.com/user/sets/test", download=False)
            lookup.assert_called_once()

    def test_limit_no_partial_save(self):
        with patch("services.yt_dlp.YoutubeDL.extract_info", return_value={"entries": [{"id": "2"}] * 501}):
            self.assertEqual(self.request().status_code, 400)
