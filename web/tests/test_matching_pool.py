"""No live accounts, network, or audio. Exercise the real scoring and HTTP routes."""
import time
import unittest
from unittest.mock import patch
from fastapi.testclient import TestClient
import app

SONG = dict(title="Lunar Ladders", artist="Example Band", duration=180)


def row(letter, title=SONG["title"], artist=SONG["artist"], duration=180):
    return dict(videoId=letter * 11, title=title, artists=[dict(name=artist)], duration_seconds=duration)


class MatchingPoolTests(unittest.TestCase):
    def setUp(self):
        for state in (app.CACHE, app.LIMITS):
            state.clear()
            self.addCleanup(state.clear)
        self.client = TestClient(app.app)
        self.addCleanup(self.client.close)
        self.rpc = self.enterContext(patch("match_pool._rpc", return_value={"items": None, "avoid": []}))
        self.search = self.enterContext(patch("app.YTMusic")).return_value.search

    def request(self, **args):
        response = self.client.post("/api/match/v2", json={**SONG, **args})
        self.assertEqual(response.status_code, 200, response.text)
        return response.json()["track"]

    def test_primary_reserves_and_cache(self):
        def search(*args, **kwargs):
            time.sleep(.04)
            return [row("f", artist="Other Band"), row("g", title="Lunar Ladders Live"),
                    row("h", title="Lunar Ladders Remix"), row("i", duration=300),
                    row("a"), row("a"), row("b", duration=181), row("c", duration=182), row("d")]
        self.search.side_effect = search
        cold = self.request()
        self.assertEqual(cold["id"], "a"*11)
        self.assertEqual(cold["alternatives"], ["d"*11, "b"*11])
        self.assertEqual(self.rpc.call_args.args[0], "save_vibefy_recordings")
        warm = self.request()
        self.assertEqual(self.search.call_count, 1)
        self.assertEqual(self.rpc.call_count, 2)
        print("Simulated catalogue delay 40ms, cold / warm matchMs:", cold["matchMs"], warm["matchMs"])

    def test_shared_results_rechecked_after_restart_and_feedback(self):
        self.rpc.return_value = {"items": [None, app.track(row("a")), app.track(row("b")),
                                            app.track(row("c", artist="Someone Else"))], "avoid": ["a"*11]}
        self.assertEqual(self.request()["id"], "b"*11)
        self.search.assert_not_called()
        self.search.return_value = [row("a"), row("b"), row("d")]
        self.assertEqual(self.request(refresh=True, previous="b"*11)["id"], "d"*11)
        self.assertEqual(self.rpc.call_count, 2)

    def test_negative_not_cached_and_unavailable_database(self):
        self.rpc.return_value = None
        self.search.return_value = []
        self.assertIsNone(self.request())
        self.search.return_value = [row("a")]
        self.assertEqual(self.request()["id"], "a"*11)
        self.assertEqual(self.request(refresh=True, previous="a"*11)["id"], "a"*11)
        self.assertIsNone(self.request(refresh=True, previous="a"*11, rejected=["a"*11]))

    def test_batch_and_account_fallback(self):
        self.search.return_value = [row("a")]
        response = self.client.post("/api/match/batch", json={"songs": [SONG, SONG, SONG]})
        self.assertEqual([x["id"] for x in response.json()["tracks"]], ["a"*11]*3)
        self.assertEqual(self.search.call_count, 1)
        response = self.client.post("/api/match", json={**SONG, "rejected": ["a"*11],
            "candidates": [app.track(row("a")), app.track(row("b"))]})
        self.assertEqual(response.json()["track"]["id"], "b"*11)

    def test_batch_does_not_discard_successes_when_one_lookup_fails(self):
        def search(query, **kwargs):
            if "Missing" in query:
                raise TimeoutError
            return [row("a")]
        self.search.side_effect = search
        response = self.client.post("/api/match/batch", json={"songs": [
            SONG, {**SONG, "title": "Missing"}, SONG]})
        self.assertEqual(response.status_code, 200)
        self.assertEqual([x and x["id"] for x in response.json()["tracks"]], ["a"*11, None, "a"*11])
