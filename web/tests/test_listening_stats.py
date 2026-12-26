import os
import sys
import unittest
from hashlib import sha256
from pathlib import Path
from unittest.mock import AsyncMock, patch

import httpx
from fastapi import FastAPI
from fastapi.testclient import TestClient

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import listening_stats


class StatsPrivacyTests(unittest.TestCase):
    def setUp(self):
        listening_stats.verified_tokens.clear()
        app = FastAPI()
        app.include_router(listening_stats.router)
        self.client = TestClient(app)

    @patch.dict(os.environ, {
        "VIBEFY_STATS_SUPABASE_URL": "https://stats.example.com",
        "VIBEFY_STATS_SUPABASE_KEY": "test-key",
    })
    def test_stats_lookup_uses_google_subject_even_if_request_supplies_an_account(self):
        upstream = AsyncMock()
        upstream.get.return_value = httpx.Response(200, json={"sub": "verified-subject"})
        upstream.post.return_value = httpx.Response(200, json={"seconds": 42})
        with patch.object(httpx, "AsyncClient", return_value=upstream):
            upstream.__aenter__.return_value = upstream
            result = self.client.get(
                "/api/listening-stats?account=other-account",
                headers={"Authorization": "Bearer test-token"},
            )
        self.assertEqual(result.status_code, 200)
        self.assertEqual(result.headers["Cache-Control"], "private, no-store")
        self.assertEqual(upstream.post.call_args.kwargs["json"], {"account": "verified-subject"})

    @patch.dict(os.environ, {
        "VIBEFY_STATS_SUPABASE_URL": "https://stats.example.com",
        "VIBEFY_STATS_SUPABASE_KEY": "test-key",
    })
    def test_guest_has_no_database_access(self):
        with patch.object(httpx, "AsyncClient") as upstream:
            result = self.client.get("/api/listening-stats")
        self.assertEqual(result.status_code, 401)
        upstream.assert_not_called()

    @patch.dict(os.environ, {
        "VIBEFY_STATS_SUPABASE_URL": "https://stats.example.com",
        "VIBEFY_STATS_SUPABASE_KEY": "test-key",
    })
    def test_google_sign_in_without_youtube_cannot_read_stats(self):
        upstream = AsyncMock()
        upstream.__aenter__.return_value = upstream
        upstream.get.side_effect = [
            httpx.Response(200, json={"sub": "verified-subject"}),
            httpx.Response(403),
        ]
        with patch.object(httpx, "AsyncClient", return_value=upstream):
            result = self.client.get("/api/listening-stats",
                                     headers={"Authorization": "Bearer google-only"})
        self.assertEqual(result.status_code, 401)
        upstream.post.assert_not_called()

    @patch.dict(os.environ, {
        "VIBEFY_STATS_SUPABASE_URL": "https://stats.example.com",
        "VIBEFY_STATS_SUPABASE_KEY": "test-key",
    })
    def test_desktop_pairing_is_bound_to_the_google_verified_channel(self):
        upstream = AsyncMock()
        upstream.__aenter__.return_value = upstream
        upstream.get.side_effect = [
            httpx.Response(200, json={"sub": "verified-subject"}),
            httpx.Response(200, json={"items": [{"id": "UC" + "a" * 22}]}),
            httpx.Response(200, json={"items": [{"id": "UC" + "b" * 22}]}),
        ]
        with patch.object(httpx, "AsyncClient", return_value=upstream):
            result = self.client.post("/api/listening-stats/device",
                                      json={"device": "a" * 64, "channel": "@another"},
                                      headers={"Authorization": "Bearer token"})
        self.assertEqual(result.status_code, 403)
        upstream.post.assert_not_called()

    @patch.dict(os.environ, {
        "VIBEFY_STATS_SUPABASE_URL": "https://stats.example.com",
        "VIBEFY_STATS_SUPABASE_KEY": "test-key",
    })
    def test_desktop_pairing_records_the_same_google_owner_as_web_stats(self):
        upstream = AsyncMock()
        upstream.__aenter__.return_value = upstream
        upstream.get.side_effect = [
            httpx.Response(200, json={"sub": "verified-subject"}),
            httpx.Response(200, json={"items": [{"id": "UC" + "a" * 22,
                                               "snippet": {"customUrl": "@original"}}]}),
        ]
        upstream.post.return_value = httpx.Response(200, json=True)
        with patch.object(httpx, "AsyncClient", return_value=upstream):
            result = self.client.post("/api/listening-stats/device",
                                      json={"device": "a" * 64, "channel": "@ORIGINAL"},
                                      headers={"Authorization": "Bearer paired-token"})
        self.assertEqual(result.status_code, 200)
        self.assertEqual(upstream.post.call_args.kwargs["json"],
                         {"account": "verified-subject", "fingerprint": "a" * 64})

    @patch.dict(os.environ, {
        "VIBEFY_STATS_SUPABASE_URL": "https://stats.example.com",
        "VIBEFY_STATS_SUPABASE_KEY": "test-key",
    })
    def test_desktop_sync_uses_only_the_device_fingerprint_for_ownership(self):
        upstream = AsyncMock()
        upstream.__aenter__.return_value = upstream
        upstream.post.return_value = httpx.Response(200, json={"seconds": 22})
        token = "b" * 64
        snapshot = {"milliseconds": 22000, "plays": 1, "tracks": {}, "playlists": {}, "artists": {}}
        with patch.object(httpx, "AsyncClient", return_value=upstream):
            result = self.client.put("/api/listening-stats/device",
                                     json={**snapshot, "owner": "someone-else"},
                                     headers={"Authorization": "VibefyDevice " + token})
        self.assertEqual(result.status_code, 200)
        self.assertEqual(upstream.post.call_args.kwargs["json"],
                         {"fingerprint": sha256(token.encode()).hexdigest(), "snapshot": snapshot})
        upstream.get.assert_not_called()

    def test_calendar_rejects_bad_month_and_inflated_totals(self):
        for key, ms in [('2026-13', 900), ('2026-12', 1001)]:
            result = self.client.put('/api/listening-stats/device', json={
                'milliseconds': 1000, 'plays': 1, 'tracks': {}, 'playlists': {}, 'artists': {},
                'months': {key: {'milliseconds': ms, 'plays': 1}},
            }, headers={'Authorization': 'VibefyDevice ' + 'c' * 64})
            self.assertEqual(result.status_code, 400)
