import unittest
from unittest.mock import patch, AsyncMock
import httpx
from fastapi import FastAPI
from fastapi.testclient import TestClient
from match_feedback import router

app = FastAPI()
app.include_router(router)
client = TestClient(app)
url = "/api/match-feedback"
body = dict(title="Song", artist="Artist", platform="android", video="abcdefghijk")
auth = {"Authorization": "Bearer example-session"}


class FeedbackTests(unittest.TestCase):
    def test_requires_login_and_rejects_extra_data(self):
        self.assertEqual(client.post(url, json=body).status_code, 401)
        for bad in [dict(email="private"), dict(video="bad"), dict(platform="unknown")]:
            self.assertEqual(client.post(url, json={**body, **bad}, headers=auth).status_code, 422)
        self.assertEqual(client.get(url).status_code, 405)

    @patch("match_feedback.stats_connection", return_value=("https://db.invalid", {}))
    @patch("match_feedback.verified_account", new_callable=AsyncMock, return_value="account-private")
    @patch("match_feedback.httpx.AsyncClient.post", new_callable=AsyncMock)
    def test_private_receipt_and_errors(self, send, *_):
        for result, code in [(True, 200), (False, 429), (None, 503)]:
            send.return_value = httpx.Response(200 if result is not None else 500,
                json=result, request=httpx.Request("POST", "https://db.invalid"))
            response = client.post(url, json=body, headers=auth)
            self.assertEqual(response.status_code, code)
            data = send.call_args.kwargs["json"]
            self.assertEqual(len(data["p_reporter"]), 64)
            self.assertEqual(data["p_video"], body["video"])
            self.assertNotIn("account-private", str(send.call_args))
            self.assertNotIn("example-session", str(send.call_args))
            self.assertNotIn(data["p_reporter"], response.text)
