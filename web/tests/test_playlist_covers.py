import base64
import io
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

from fastapi import FastAPI
from fastapi.testclient import TestClient
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import playlist_covers as covers


class CoverTests(unittest.TestCase):
    def test_formats_and_privacy(self):
        for fmt in ("PNG", "JPEG", "WEBP"):
            data = io.BytesIO()
            exif = Image.Exif()
            exif[315] = "private credit"
            Image.new("RGB", (432, 256), "red").save(data, fmt, exif=exif)
            small = base64.b64decode(covers.thumbnail(data.getvalue()))
            self.assertLessEqual(len(small), 65536)
            result = Image.open(io.BytesIO(small))
            self.assertEqual(result.size, (384, 384))
            self.assertFalse(result.getexif())
        with self.assertRaises(covers.HTTPException):
            covers.thumbnail(b"not an image")

    def test_reinstall_binding_and_owner_isolation(self):
        app = FastAPI()
        app.include_router(covers.router)
        client = TestClient(app)
        rows = {}

        async def verify(header, client):
            return header.split()[-1]

        async def store(client, method="GET", params=None, **kw):
            matches = [r for r in rows.values() if all(
                r.get(k) == v[3:] for k, v in params.items() if str(v).startswith("eq."))]
            if method == "PATCH":
                for row in matches:
                    row.update(kw["json"])
            if method == "DELETE":
                for row in matches:
                    del rows[(row["owner"], row["playlist"])]
            return matches

        async def post(client, url, headers, json):
            rows[(json["owner"], json["playlist"])] = json
            return covers.httpx.Response(201, request=covers.httpx.Request("POST", url))

        def sync(user, body):
            response = client.post("/api/playlist-covers", json=body,
                                   headers={"Authorization": "Bearer " + user})
            self.assertEqual(response.status_code, 200, response.text)
            return response.json()

        local, remote = "local:test", "youtube:PLtest123456"
        data = io.BytesIO()
        Image.new("RGB", (100, 100), "green").save(data, "PNG")
        with patch.object(covers, "verified_account", verify), patch.object(covers, "store", store), \
                patch.object(covers, "stats_connection", return_value=("https://example.test", {})), \
                patch.object(covers.httpx.AsyncClient, "post", post):
            self.assertEqual(client.post("/api/playlist-covers", json={}).status_code, 401)
            link = sync("user1", {"playlist": local, "image": base64.b64encode(data.getvalue()).decode()})[local]
            self.assertTrue(link.startswith(covers.ORIGIN))
            sync("user1", {"bind": local, "remote": remote})
            self.assertEqual(sync("user1", {})[remote], link)
            updated = sync("user1", {"playlist": remote, "image": base64.b64encode(data.getvalue()).decode()})
            self.assertEqual(updated[remote], updated[local])
            self.assertNotEqual(updated[remote], link)
            link = updated[remote]
            self.assertEqual(sync("user2", {}), {})
            self.assertEqual(client.get(link).headers["content-type"], "image/jpeg")
            self.assertEqual(sync("user1", {"playlist": remote, "image": None}), {})
            self.assertEqual(client.get(link).status_code, 404)
