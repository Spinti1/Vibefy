import os
import sys
import unittest
from pathlib import Path
from unittest.mock import patch
from fastapi.testclient import TestClient

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import app


class EngineConfigTests(unittest.TestCase):
    def setUp(self):
        app.CACHE.clear()
        app.LIMITS.clear()
        self.client = TestClient(app.app)

    @patch.dict(os.environ, {"VIBEFY_SOUNDCLOUD_AUTHORIZED": "0"})
    def test_closed_by_default(self):
        with patch.object(app, "soundcloud_search") as provider:
            self.assertEqual(self.client.get("/api/engine/soundcloud?q=test").status_code, 503)
            provider.assert_not_called()
        config = self.client.get("/api/engine/config")
        self.assertEqual(config.json(), {"soundcloud": False})
        self.assertIn("no-store", config.headers["cache-control"])

    @patch.dict(os.environ, {"VIBEFY_SOUNDCLOUD_AUTHORIZED": "1"})
    def test_public_config_and_retry_empty_lookup(self):
        self.assertEqual(self.client.get("/api/engine/config").json(),
                         {"soundcloud": True})
        with patch.object(app, "soundcloud_search", return_value={"tracks": []}) as provider:
            for query in ("Test", "test"):
                response = self.client.get("/api/engine/soundcloud", params={"q": query})
                self.assertEqual(response.status_code, 200)
                self.assertEqual(response.json(), {"tracks": []})
            self.assertEqual(provider.call_count, 2)  # empty replies must be retried


    def test_cache_nonempty_cloud_results(self):
        with patch.object(app, "soundcloud_search", return_value={"tracks": [{"id": "sc:1"}]}) as provider:
            for query in ("Test", "test"):
                response = self.client.get("/api/soundcloud/search", params={"q": query})
                self.assertEqual(response.json()["tracks"][0]["id"], "sc:1")
            provider.assert_called_once()

    def test_cloud_retry_preserves_music_version(self):
        from services import soundcloud_search
        with patch("services.yt_dlp.YoutubeDL") as client:
            lookup = client.return_value.__enter__.return_value.extract_info
            lookup.side_effect = [{"entries": []}, {"entries": [{"id": "1", "title": "Track"}]}]
            self.assertEqual(len(soundcloud_search("Artist - Track (Live) [Official Video]")["tracks"]), 1)
            self.assertEqual(lookup.call_args.args[0], "scsearch40:Artist Track (Live)")
            self.assertFalse(lookup.call_args.kwargs["download"])

    def test_sc_results_are_metadata_only_and_deduplicated(self):
        from services import soundcloud_metadata
        row = dict(id="soundcloud:tracks:123", uploader="Label", title="A-B - Test - Mix",
                   thumbnails=[{"url":"https://i1.sndcdn.com/art-large.jpg"}], formats=[{"url":"private"}])
        with patch("sclib.sync.urlopen", side_effect=AssertionError("unexpected network call")):
            results = soundcloud_metadata([dict(row, availability="private"), row, row, None])
        self.assertEqual(len(results["tracks"]), 1)
        track = results["tracks"][0]
        self.assertEqual((track["artist"], track["title"]), ("A-B", "Test - Mix"))
        self.assertEqual(track["image"], "https://i1.sndcdn.com/art-t300x300.jpg")
        self.assertNotIn("formats", track)
