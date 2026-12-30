from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import re
from typing import Literal
from uuid import UUID
import httpx
from fastapi import HTTPException, Request
from pydantic import BaseModel, Field
from ytmusicapi import YTMusic
from listening_stats import bearer, verified_account, stats_store, taste_revision
from search_quality import rank_tracks
from math import log10
from taste import Profile, build, key, recording

checks = ThreadPoolExecutor(max_workers=4)
GENRES = ("Alternative Rock", "Hard Rock", "Heavy Metal", "Hip Hop", "Trap", "Rap", "R&B",
          "Metal", "Rock", "Indie", "Pop", "Dance", "Electronic", "House", "Jazz",
          "Classical", "Country", "Reggae", "Latin", "Folk", "Blues", "Soul", "Punk")


class Play(BaseModel):
    id: UUID
    kind: Literal["listen", "like", "add", "hide"]
    song: str = Field(pattern=r"^([a-zA-Z0-9_-]{11}|spotify:[a-zA-Z0-9]{22})$")
    title: str = Field(min_length=1, max_length=300)
    artist: str = Field(max_length=300)
    album: str = Field("", max_length=300)
    genre: str = Field("", max_length=80)
    duration: int = Field(0, ge=0, le=86400)
    seconds: int = Field(0, ge=0, le=86400)
    position: int = Field(0, ge=0, le=86400)
    value: bool = True
    skip: bool = False
    search: bool = False
    image: str = ""
    recording: str | None = Field(None, pattern=r"^[a-zA-Z0-9_-]{11}$")


class Preferences(BaseModel):
    artists: list[str] = Field(default_factory=list, max_length=6)
    genres: list[str] = Field(default_factory=list, max_length=6)
    disabled: bool = False
    private: bool = False


class Query(BaseModel):
    cmd: Literal["read", "prefs", "reset", "exclude", "events"] = "read"
    prefs: Preferences | None = None
    events: list[Play] = Field(default_factory=list, max_length=24)
    id: UUID | None = None
    known: int | None = Field(None, ge=0)


def cover(url):
    # Store only public album artwork. Never persist signed URLs or local paths.
    if isinstance(url, str) and len(url) <= 384 and re.fullmatch(
            r"https://(?:lh3\.googleusercontent\.com/|i\.scdn\.co/image/)[\w=./-]+", url, re.ASCII):
        return url
    return ""


def repair_art(pool):
    artwork = {recording(t): t["image"] for t in pool if t.get("image")}
    for t in pool:
        if not t.get("image"):
            t["image"] = artwork.get(recording(t), "")


def heard_recordings(profile):
    # A real playback checkpoint is stronger evidence than a failed server lookup.
    # Only use the current account's recent, non-skipped, playable recordings.
    for sid, count in profile.plays.most_common(60):
        if not count or sid in profile.banned:
            continue
        t = profile.tracks[sid]
        video = t.get("recording") if sid.startswith("spotify:") else sid
        if not video or not re.fullmatch(r"[a-zA-Z0-9_-]{11}", video):
            continue
        yield dict(id=video, title=t["title"], artist=t["artist"], image=cover(t.get("image")),
                   album=t.get("album",""), genre=t.get("genre",""), duration=t.get("duration",0))


def catalog(profile, prior, cached, track, step):
    def music():
        return YTMusic(requests_session=False)

    def verify(t):
        sid = t["id"]
        try:
            def check():
                song = music().get_song(sid)
                info = song.get("videoDetails") or {}
                if info.get("videoId") != sid or song.get("playabilityStatus", {}).get("status") != "OK":
                    return None
                formats = song.get("microformat") or {}
                meta = formats.get("playerMicroformatRenderer") or formats.get("microformatDataRenderer") or {}
                release = re.search(r"Released on: (\d{4}-\d{2}-\d{2})", meta.get("description", ""))
                if not release and info.get("musicVideoType") == "MUSIC_VIDEO_TYPE_ATV":
                    # YouTube's auto-generated description contains an explicit release date on some recordings.
                    release = re.search(r"Released on: (\d{4}-\d{2}-\d{2})", info.get("shortDescription", ""))
                tags = {key(tag) for tag in (meta.get("tags") or [])}
                genre = next((g for g in GENRES if key(g) in tags), "")
                thumb = track({"videoId":sid,"thumbnails":info.get("thumbnail",{}).get("thumbnails", [])}) if info.get("musicVideoType") == "MUSIC_VIDEO_TYPE_ATV" else None
                return dict(genre=genre, image=(thumb or {}).get("image",""), duration=int(info.get("lengthSeconds") or 0),
                            released=meta.get("releaseDate") or info.get("releaseDate") or (release[1] if release else ""),
                            pop=min(3, log10(1 + int(info.get("viewCount") or 0))/3))
            details = cached(("playable", sid), 21600, check)
            if details:
                return {**t, **details, "genre": t.get("genre") or details["genre"],
                        "image": t.get("image") or details["image"]}
        except Exception:
            return None

    existing = {t["id"]: t for t in prior}
    candidates = {}
    for t in heard_recordings(profile):
        candidates[t["id"]] = t
    sources = profile.sources()
    if sources:
        kind, seed = sources[step % len(sources)]
        try:
            rows = cached(("taste", kind, seed), 43200, lambda: music().search(seed, filter="songs", limit=24))
            ranked = rank_tracks([t for row in rows if (t := track(row))], seed)
            for t in ranked:
                candidates[t["id"]] = {**t, "related": seed, "genre": seed if kind == "genre" else ""}
            if ranked:
                sid = ranked[0]["id"]
                radio = cached(("taste-radio", sid), 43200,
                               lambda: music().get_watch_playlist(videoId=sid, radio=True, limit=30))
                for row in radio.get("tracks", []):
                    if (t := track(row)) and key(t["artist"]) != key(seed):
                        candidates.setdefault(t["id"], {**t, "related": seed, "genre": seed if kind=="genre" else ""})
        except Exception:
            pass
        # Check recent singles as well as popular catalogue hits. A year alone never
        # qualifies a song for Release Radar.
        if kind == "artist" and step % 2 == 0:
            try:
                channel = next(t["artistId"] for t in candidates.values()
                               if t.get("artistId") and key(t["artist"]) == key(seed))
                artist = cached(("taste-artist", channel), 86400, lambda: music().get_artist(channel))
                singles = (artist.get("singles") or {}).get("results") or []
                album_id = next(s["browseId"] for s in singles if s.get("browseId"))
                album = cached(("taste-single", album_id), 86400, lambda: music().get_album(album_id))
                for row in (album.get("tracks") or [])[:2]:
                    single = track({**row, "artists":row.get("artists") or album.get("artists") or [],
                                    "thumbnails":row.get("thumbnails") or album.get("thumbnails") or [],
                                    "album":{"name":album.get("title","")}})
                    if single:
                        candidates = {single["id"]:{**single,"related":seed}, **candidates}
            except Exception:
                # Artist details can be missing even when song search succeeds.
                pass
    # Resolve a previously imported play without a stored recording once per refresh.
    # An artist's popular results need not contain the exact album track.
    from services import recording_score
    for sid, count in profile.plays.most_common(12):
        source = profile.tracks[sid]
        if not count or not sid.startswith("spotify:") or source.get("recording") or sid in profile.banned:
            continue
        if not source.get("artist") or any(recording_score(source, t) >= .85 for t in prior):
            continue
        query = source["artist"] + " " + source["title"]
        try:
            rows = cached(("taste-recording", query), 43200,
                          lambda: music().search(query, filter="songs", limit=8))
            best = max((t for row in rows if (t := track(row))),
                       key=lambda t: recording_score(source, t), default=None)
            if best and recording_score(source, best) >= .85:
                candidates = {best["id"]: best, **candidates}
        except Exception:
            pass
        break
    for sid, t in candidates.items():
        if sid in existing and not existing[sid].get("image") and t.get("image"):
            existing[sid]["image"] = t["image"]

    # Older plays have no artwork. Backfill a bounded batch per refresh,
    # matching the recording ID or exact artist/title, never a video still.
    missing = {**existing, **{k: v for k, v in candidates.items() if k not in existing}}
    def lookup(t):
        try:
            q = t["artist"] + " " + t["title"]
            rows = cached(("taste-cover", q), 86400,
                          lambda: music().search(q, filter="songs", limit=8))
            hits = [s for row in rows if (s := track(row)) and s.get("image")]
            for s in sorted(hits, key=lambda s: s["id"] != t["id"]):
                if s["id"] == t["id"] or recording(s) == recording(t):
                    return s["image"]
        except Exception:
            pass
        return ""

    gaps = [t for t in missing.values() if not t.get("image") and profile.plays[t["id"]]]
    if gaps:
        offset = step * 4 % len(gaps)
        gaps = (gaps[offset:] + gaps[:offset])[:4]
    for t, url in zip(gaps, checks.map(lookup, gaps)):
        if url:
            t["image"] = url
    new = [t for sid, t in candidates.items() if sid not in existing]
    new.sort(key=lambda t: profile.plays[t["id"]] == 0)
    batch = new[:12]
    if sources:
        outsiders = [t for t in new if key(t["artist"]) != key(seed)]
        selected = batch[:6] + [t for t in outsiders if t not in batch[:6]][:6]
        batch = (selected + [t for t in batch if t not in selected])[:12]
    # Reserve room for discoveries even with a long listening history.
    unfamiliar = [t for t in new if t["id"] not in profile.heard]
    selected = batch[:6] + [t for t in unfamiliar if t not in batch[:6]][:6]
    batch = (selected + [t for t in batch if t not in selected])[:12]
    for t in checks.map(verify, batch):
        if t:
            existing[t["id"]] = t
    return list(existing.values())[-240:]


def sync_delay(row, now):
    # Reserve half of the 60 MB allowance for normal refreshes and explicit edits.
    if not row or row.get("month") != now.date().replace(day=1).isoformat():
        return 0
    used = row.get("bytes_sent", 0)
    return 21600 if used >= 30_000_000 else 900 if used >= 15_000_000 else 0


def register(app, worker, cached, track):
    @app.post("/api/for-you")
    async def for_you(request: Request, query: Query):
        async with httpx.AsyncClient(timeout=8) as client:
            owner = await verified_account(bearer(request), client)

            delay = 0
            if query.cmd == "read" and query.known is not None:
                marker = await taste_revision(client, owner)
                delay = sync_delay(marker, datetime.now(timezone.utc))
                if delay >= 21600 or (marker and marker["rev"] == query.known):
                    return {"unchanged": True, "retryAfter": delay}

            async def store(cmd, payload):
                return await stats_store(client, "rpc/vibefy_taste_sync",
                                         dict(account=owner, cmd=cmd, payload=payload))
            if query.cmd == "events":
                events = []
                for e in query.events:
                    item = e.model_dump(mode="json", exclude={"image"})
                    if url := cover(e.image):
                        item["image"] = url
                    events.append(item)
                return await store("events", events)
            if query.cmd == "reset":
                return await store("reset", {})
            if query.cmd == "exclude" and query.id:
                await store("exclude", {"id": str(query.id)})
            if query.cmd == "prefs" and query.prefs:
                prefs = query.prefs.model_dump()
                for field in ("artists", "genres"):
                    prefs[field] = list(dict.fromkeys(x.strip()[:64] for x in prefs[field] if x.strip()))
                data = await store("prefs", prefs)
            else:
                data = await store("read", {})
            if data.get("limited") or data.get("prefs", {}).get("disabled"):
                return data
            now = datetime.now(timezone.utc)
            cache = data.get("cache") or {}
            if data.get("ready") and cache.get("mixes"):
                return response(data, cache["pool"], cache["mixes"], delay)
            profile = Profile({**data, "prefs": {}})
            step = cache.get("step", 0)
            pool = cache.get("pool", [])
            heard = list(heard_recordings(profile))
            original_art = {t["id"]: t.get("image") for t in pool}
            interval = 21600 if cache.get("mixes") and cache.get("step") else 300
            if profile.sources() and (now.timestamp() - cache.get("at", 0) >= interval or not pool):
                if now.timestamp() - cache.get("start", 0) >= 7*86400:
                    prior = []
                else:
                    prior = pool
                try:
                    refreshed = await worker(lambda: catalog(profile, prior, cached, track, step))
                except HTTPException as error:
                    if error.status_code not in (502, 503, 504):
                        raise
                    refreshed = []
                if not refreshed and heard:
                    cache["at"] = now.timestamp()
                if refreshed:
                    pool = refreshed
                    if not prior:
                        cache["start"] = now.timestamp()
                    cache.update(step=step+1, at=now.timestamp())
            # Never discard actual listens when the catalogue is offline or stale.
            by_id = {t["id"]: t for t in pool}
            for t in reversed(heard):
                saved = by_id.setdefault(t["id"], t)
                if not saved.get("image") and t["image"]:
                    saved["image"] = t["image"]
            pool = list(by_id.values())[-240:]
            repair_art(pool)
            cache["pool"] = pool
            profile.resolve(pool)
            mixes = build(profile, pool, now.date(), owner, cache.get("mixes"))
            artwork_changed = any(t.get("image") and t["image"] != original_art.get(t["id"]) for t in pool)
            if mixes and (artwork_changed or cache.get("mixes") != mixes or step != cache.get("step") or cache.get("rev") != data["rev"]):
                cache.update(mixes=mixes, rev=data["rev"])
                await store("cache", cache)
            return response(data, pool, mixes, delay)


def response(data, pool, mixes, delay=0):
    repair_art(pool)
    songs = {t["id"]: t for t in pool}
    # Migrate still-valid six-hour snapshots without another database read.
    numbered = [m for m in mixes if re.fullmatch(r"Daily Mix [0-9]+", m["name"])]
    if numbered:
        mixes = [m for m in mixes if m not in numbered]
        if not any(m["name"] == "Daily Mix" for m in mixes):
            ids = dict.fromkeys(i for m in numbered for i in m["ids"])
            mixes.append({**numbered[0], "name": "Daily Mix", "ids": list(ids)[:50],
                          "description": "Your favourites and new discoveries · Daily"})
    # Old snapshots can still contain per-artist and per-genre shelves.
    # This endpoint serves generated mixes only, never the saved library.
    mixes = [m for m in mixes if m["name"] in
             {"Daily Mix", "On Repeat", "Discover Weekly", "Release Radar"}]
    midnight = 86400 - int(datetime.now(timezone.utc).timestamp()) % 86400
    return dict(revision=data["rev"], refreshAfter=min(midnight, 21600), retryAfter=delay, prefs=data.get("prefs", {}), recent=(data.get("events") or [])[:12],
                mixes=[dict(**m, tracks=[songs[i] for i in m["ids"]]) for m in mixes])
