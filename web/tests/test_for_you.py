import sys
import unittest
from datetime import date
from pathlib import Path
from unittest.mock import AsyncMock, patch

from fastapi import FastAPI
from fastapi.testclient import TestClient

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import for_you
from taste import Profile, build

DAY = date(2026, 12, 12)
SOURCE = dict(song="abcdefghijk", title="A", artist="Band", duration=180, genre="Metal", album="Demo",
              age=0, skip=False, position=175, seconds=175)
TRACK = dict(id=SOURCE["song"], title="A", artist="Band", genre="Metal", album="Demo", duration=180)
POOL = [TRACK, dict(TRACK, id="bbbbbbbbbbb", title="B", released="2026-12-10"),
        dict(TRACK, id="ccccccccccc", title="C", artist="Similar", related="Band"),
        dict(TRACK, id="ddddddddddd", title="A (Official Audio)"),
        dict(TRACK, id="eeeeeeeeeee", title="E", artist="Related", related="Band", released="2025-01-02")]


class Recommendations(unittest.TestCase):
    def test_new_account(self):
        new = Profile({"prefs":{"artists":["Band"]}})
        mixes = build(new, POOL, DAY, "account")
        self.assertNotIn("Band Mix", [m["name"] for m in mixes])
        self.assertNotIn("Daily Mix", [m["name"] for m in mixes])
        self.assertEqual(len(mixes),len({frozenset(m["ids"]) for m in mixes}))

    def test_daily_mix_combines_artists_and_refreshes(self):
        other = dict(SOURCE, song="bbbbbbbbbbb", title="B", artist="Other")
        profile = Profile({"events": [SOURCE, other]})
        pool = [TRACK, dict(POOL[1], artist="Other"), POOL[2]]
        previous = []
        for day in (DAY, DAY, date(2026, 12, 13)):
            mixes = build(profile, pool, day, "one", previous)
            daily = [m for m in mixes if m["name"].startswith("Daily Mix")]
            self.assertEqual([m["name"] for m in daily], ["Daily Mix"])
            self.assertEqual(daily[0]["period"], str(day))
            self.assertTrue({TRACK["id"], other["song"]}.issubset(daily[0]["ids"]))
            previous = mixes

    def test_legacy_mixes_and_covers(self):
        url = "https://lh3.googleusercontent.com/cover"
        self.assertEqual(for_you.cover(url + "?token=private"), "")
        profile = Profile({"events": [dict(SOURCE, image=url)]})
        self.assertEqual(next(for_you.heard_recordings(profile))["image"], url)
        rows = [dict(TRACK, image=""), dict(POOL[3], image=url)]
        mixes = [dict(name=f"Daily Mix {n}", ids=[TRACK["id"]]) for n in (1, 2)]
        mixes.extend(dict(name=name, ids=["stale"]) for name in ("Band Mix", "Metal Mix"))
        result = for_you.response(dict(rev=1), rows, mixes)["mixes"]
        self.assertEqual(len(result), 1)
        self.assertEqual(result[0]["name"], "Daily Mix")
        self.assertEqual(result[0]["tracks"], [dict(TRACK, image=url)])

    def test_backfill_for_old_repeat_never_uses_another_artist(self):
        p = Profile({"events": [SOURCE, SOURCE]})
        with patch.object(for_you, "YTMusic") as music:
            client = music.return_value
            good = "https://lh3.googleusercontent.com/correct"
            client.search.side_effect = lambda text, **kw: [
                dict(TRACK, artist="Other", id="ccccccccccc", image="wrong"),
                dict(TRACK, id="bbbbbbbbbbb", image=good)
            ] if text == "Band A" else []
            pool = for_you.catalog(p, [dict(TRACK, image="")], lambda k,t,f:f(), lambda row:row, 0)
            self.assertEqual(pool[0]["image"], good)
            self.assertEqual(pool[0]["id"], TRACK["id"])

    def test_skip(self):
        skip = dict(SOURCE, seconds=8, position=8, skip=True)
        self.assertEqual(Profile({"events":[skip]}).scores[SOURCE["song"]], 0)
        self.assertEqual(Profile({"events":[skip,skip]}).scores[SOURCE["song"]], -4)
        self.assertEqual(Profile({"events":[dict(skip, skip=False, position=170)]}).scores[SOURCE["song"]], 0)

    def test_mix_membership(self):
        p = Profile({"events":[SOURCE,SOURCE]})
        mixes = {m["name"]:m for m in build(p,POOL,DAY,"first")}
        self.assertEqual(mixes["On Repeat"]["ids"], [SOURCE["song"]])
        self.assertEqual(mixes["Release Radar"]["ids"], ["bbbbbbbbbbb"])
        self.assertEqual(mixes["Release Radar"]["period"], "2026-12-11")
        self.assertEqual(mixes["Discover Weekly"]["period"], "2026-12-07")
        self.assertEqual(set(mixes), {"Daily Mix", "On Repeat", "Discover Weekly", "Release Radar"})
        self.assertNotIn(SOURCE["song"],mixes["Discover Weekly"]["ids"])
        for m in mixes.values():
            self.assertNotIn("ddddddddddd",m["ids"])
            self.assertEqual(len(m["ids"]),len(set(m["ids"])))

    def test_feedback_and_seeds(self):
        p = Profile({"signals":[{"track":SOURCE,"like":True,"add":True,"hide":True}]})
        self.assertEqual(p.scores[SOURCE["song"]],17)
        self.assertTrue(all(SOURCE["song"] not in m["ids"] for m in build(p,POOL,DAY,"one")))
        self.assertNotEqual(Profile({"prefs":{"artists":["One"]}}).sources(),Profile({"prefs":{"artists":["Two"]}}).sources())

    def test_no_unverified_tracks(self):
        with patch.object(for_you,"YTMusic") as music:
            music.return_value.search.return_value=[]
            music.return_value.get_song.return_value={"playabilityStatus":{"status":"UNPLAYABLE"}}
            self.assertEqual(for_you.catalog(Profile({"events":[SOURCE]}),[],lambda k,t,f:f(),lambda row:row,0),[])

    def test_automatic_mix_after_import_with_unavailable_catalog(self):
        app = FastAPI()
        async def offline(_):
            raise for_you.HTTPException(503)
        for_you.register(app, offline, None, None)
        client = TestClient(app)
        source = dict(SOURCE, song="spotify:" + "A" * 22, recording="abcdefghijk", seconds=30, position=30)
        source.pop("age")
        snapshot = dict(prefs={}, rev=11, events=[source], ready=True, cache={"mixes":[]})
        with patch.object(for_you, "verified_account", AsyncMock(return_value="real")), patch.object(
                for_you, "stats_store", AsyncMock(return_value=snapshot)) as db:
            result = client.post("/api/for-you", json={}, headers={"Authorization":"Bearer test1234"}).json()
            self.assertEqual(result["mixes"][0]["name"], "Daily Mix")
            self.assertEqual(result["mixes"][0]["ids"], ["abcdefghijk"])
            self.assertEqual(db.await_args.args[2]["cmd"], "cache")
            self.assertEqual(db.await_args.args[2]["account"], "real")

    def test_no_mix_from_short_skips_or_another_account(self):
        for events in [[], [dict(SOURCE, seconds=4, position=4, skip=True)]]:
            self.assertEqual(list(for_you.heard_recordings(Profile({"events":events}))), [])

    def test_old_import_finds_the_album_track_by_title_and_checks_availability(self):
        song = dict(SOURCE, song="spotify:" + "A" * 22)
        p = Profile({"events":[song]})
        with patch.object(for_you, "YTMusic") as music:
            client = music.return_value
            client.search.side_effect = lambda text, **kw: [TRACK] if text == "Band A" else []
            client.get_song.return_value = {"playabilityStatus":{"status":"OK"},
                                           "videoDetails":{"videoId":TRACK["id"], "lengthSeconds":"180"}}
            pool = for_you.catalog(p, [], lambda k,t,f:f(), lambda row:row, 0)
            p.resolve(pool)
            self.assertEqual(p.plays[TRACK["id"]], 1)
            self.assertEqual(build(p,pool,DAY,"test")[0]["name"], "Daily Mix")
            client.get_song.assert_called_once_with(TRACK["id"])

    def test_identity(self):
        app=FastAPI()
        for_you.register(app,None,None,None)
        client=TestClient(app)
        self.assertEqual(client.post("/api/for-you",json={}).status_code,401)
        with patch.object(for_you,"verified_account",AsyncMock(return_value="real")), patch.object(for_you,"stats_store",AsyncMock(return_value={})) as db:
            r=client.post("/api/for-you",json={"cmd":"reset","owner":"fake"},headers={"Authorization":"Bearer test1234"})
            self.assertEqual(r.status_code,200)
            self.assertEqual(db.await_args.args[2]["account"],"real")

    def test_revision_and_budget(self):
        app=FastAPI()
        for_you.register(app,None,None,None)
        client=TestClient(app)
        now=for_you.datetime.now(for_you.timezone.utc)
        marker=dict(rev=7,month=now.date().replace(day=1).isoformat(),bytes_sent=1)
        with patch.object(for_you,"verified_account",AsyncMock(return_value="real")), patch.object(for_you,"taste_revision",AsyncMock(return_value=marker)) as probe, patch.object(for_you,"stats_store",AsyncMock(return_value={"prefs":{"disabled":True}})) as db:
            def read():
                return client.post("/api/for-you",json={"known":7,"owner":"foreign"},headers={"Authorization":"Bearer test1234"}).json()
            self.assertTrue(read()["unchanged"])
            self.assertEqual(probe.await_args.args[1],"real")
            marker.update(rev=8,bytes_sent=30000000)
            self.assertEqual(read()["retryAfter"],21600)
            db.assert_not_awaited()
            marker["month"]="2020-01-01"
            self.assertTrue(read()["prefs"]["disabled"])
            db.assert_awaited_once()
