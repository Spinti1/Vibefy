import sys
import unittest
from pathlib import Path
from unittest.mock import patch

from fastapi.testclient import TestClient

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import app as module


class AlbumMetadataTests(unittest.TestCase):
    def test_album_fills_empty_credits_and_artwork(self):
        image = "https://lh3.googleusercontent.com/recording-cover=w120-h120"
        artist_id = "UC" + "a" * 22
        album = {
            "title": "Older Album",
            "artists": [{"name": "Album artist", "id": artist_id}],
            "thumbnails": [{"url": image, "width": 120, "height": 120}],
            "tracks": [
                {"videoId": "abcdefghijk", "title": "First", "artists": []},
                {"videoId": "lmnopqrstuv", "title": "Second", "artists": None},
                {"videoId": "wxyzabcdefg", "title": "Third", "artists": [{"name": "Guest"}]},
            ],
        }
        with patch.object(module, "YTMusic") as music:
            music.return_value.get_album.return_value = album
            response = TestClient(module.app).get("/api/album?id=MPREb_metadataFixture")
        self.assertEqual(response.status_code, 200)
        data = response.json()
        self.assertEqual(data["image"], image)
        self.assertEqual([x["artist"] for x in data["tracks"]], ["Album artist", "Album artist", "Guest"])
        self.assertEqual(data["tracks"][0]["artistId"], artist_id)
        self.assertTrue(all(x["image"] == image and x["album"] == "Older Album" for x in data["tracks"]))
