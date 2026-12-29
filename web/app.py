"""Vibefy web beta. Public catalogue only; never accepts account cookies or arbitrary URLs."""
import asyncio
import json
import os
import re
import threading
import time
from collections import OrderedDict, defaultdict, deque
from concurrent.futures import Future, ThreadPoolExecutor
from pathlib import Path
from urllib.parse import urlparse

import httpx
import yt_dlp
import match_pool
from fastapi import BackgroundTasks, FastAPI, HTTPException, Query, Request
from fastapi.responses import FileResponse, JSONResponse, Response, RedirectResponse
from fastapi.staticfiles import StaticFiles
from ytmusicapi import YTMusic
from services import canonical_soundcloud_set, soundcloud_playlist, spotify_page, soundcloud_search, recording_score, studio_title
from search_quality import describe, normalize, rank_tracks, view_count
from unreleased_world import load_catalogue as load_unreleased_catalogue, load_detail as load_unreleased_detail
from pydantic import BaseModel, Field
from jam_gateway import router as jam_router
from google_session import router as google_router, configured as google_renewal_configured
from listening_stats import router as stats_router
from playlist_covers import router as covers_router
from match_feedback import router as feedback_router

ROOT = Path(__file__).resolve().parent
app = FastAPI(title="Vibefy", docs_url=None, redoc_url=None, openapi_url=None)
app.include_router(jam_router)
app.include_router(google_router)
app.include_router(stats_router)
app.include_router(covers_router)
app.include_router(feedback_router)
VIDEO = re.compile(r"^[A-Za-z0-9_-]{11}$")
PLAYLIST = re.compile(r"^(?:PL|OLAK5uy_|RDCLAK5uy_|RDAMPL|RDAMVM)[A-Za-z0-9_-]{8,180}$")
CACHE = OrderedDict()
IN_FLIGHT = {}
LOCK = threading.Lock()
LIMITS = defaultdict(deque)
SLOTS = threading.BoundedSemaphore(4)
EXECUTOR = ThreadPoolExecutor(max_workers=4, thread_name_prefix="vibefy-music")

def cached(key, ttl, work, *, cache_if=lambda value: True):
    with LOCK:
        found = CACHE.get(key)
        if found and found[0] > time.monotonic():
            CACHE.move_to_end(key)
            return found[1]
        pending = IN_FLIGHT.get(key)
        owner = pending is None
        if owner:
            pending = IN_FLIGHT[key] = Future()
    if not owner:
        return pending.result()
    try:
        value = work()
        if not cache_if(value):
            pending.set_result(value)
            return value
        with LOCK:
            CACHE[key] = (time.monotonic() + ttl, value)
            CACHE.move_to_end(key)
            while len(CACHE) > 128:
                CACHE.popitem(last=False)
        pending.set_result(value)
        return value
    except BaseException as error:
        pending.set_exception(error)
        raise
    finally:
        with LOCK:
            del IN_FLIGHT[key]

def safe_art(value):
    try:
        url = urlparse(value)
        if url.scheme == "https" and url.hostname and (url.hostname == "i.ytimg.com" or url.hostname.endswith((".googleusercontent.com", ".ggpht.com"))) and not url.username and not url.password and not url.port:
            return value
    except (ValueError, TypeError):
        pass
    return ""

def album_art(thumbnails):
    """Choose genuine cover art by pixel dimensions, independent of provider ordering."""
    best, best_size = "", -1
    for thumb in thumbnails or []:
        if not isinstance(thumb, dict):
            continue
        image = safe_art(thumb.get("url"))
        if not image or urlparse(image).hostname == "i.ytimg.com":
            continue
        width, height = thumb.get("width"), thumb.get("height")
        size = min(width, height) if isinstance(width, int) and isinstance(height, int) else 0
        if size >= best_size:
            best, best_size = image, size
    return best

def track(row):
    identity = row.get("videoId", "")
    # Presentation uses artwork; a playable recording may still originate from a clip.
    if not isinstance(identity, str) or not VIDEO.fullmatch(identity) or row.get("isAvailable") is False:
        return None
    title = str(row.get("title", "Untitled"))[:300]
    return {"id": identity, "title": title,
            "artist": ", ".join(str(a.get("name", "")) for a in row.get("artists", []))[:300],
            "artistId": next((a["id"] for a in row.get("artists", []) if re.fullmatch(r"UC[A-Za-z0-9_-]{22}", a.get("id") or "")), ""),
            "explicit": row.get("isExplicit") if isinstance(row.get("isExplicit"), bool) else None,
            "album": str((row.get("album") or {}).get("name", ""))[:300],
            "duration": row.get("duration_seconds") or 0,
            "image": album_art(row.get("thumbnails"))}

@app.middleware("http")
async def security(request: Request, call_next):
    if request.method == "POST":
        try:
            # The cover handler bounds streamed input separately and re-encodes
            # to 64 KiB after decoding the JPEG/PNG/WebP upload.
            limit = 370000 if request.url.path == "/api/playlist-covers" else 64 * 1024
            if int(request.headers.get("content-length", "0")) > limit:
                return JSONResponse({"detail": "Request is too large."}, 413)
        except ValueError:
            return JSONResponse({"detail": "Invalid request size."}, 400)
    if request.url.path.startswith("/api/"):
        # Per-instance burst protection, not a substitute for a deployment firewall.
        ip = request.client.host if request.client else "unknown"
        if os.getenv("VERCEL"):
            ip = request.headers.get("x-vercel-forwarded-for", ip).split(",")[0][:80]
        now = time.monotonic()
        with LOCK:
            if len(LIMITS) > 2048:
                LIMITS.clear()
            bucket = LIMITS[ip]
            while bucket and bucket[0] < now - 60:
                bucket.popleft()
            busy = len(bucket) >= 80
            if not busy:
                bucket.append(now)
        if busy:
            return JSONResponse({"detail": "Too many requests. Please try again shortly."}, 429, headers={"Retry-After": "60"})
    try:
        response = await call_next(request)
    except Exception:
        # Never send extraction URLs, cookies, local paths or a stack trace to a client.
        return JSONResponse({"detail": "The music service is temporarily unavailable."}, 502)
    response.headers["X-Content-Type-Options"] = "nosniff"
    response.headers["Referrer-Policy"] = "strict-origin-when-cross-origin"
    response.headers["X-Frame-Options"] = "DENY"
    if request.url.path.startswith("/api/") and (
        not request.url.path.startswith("/api/unreleased-world") or response.status_code != 200
    ):
        response.headers["Cache-Control"] = "no-store"
    return response

async def worker(work):
    if not SLOTS.acquire(blocking=False):
        raise HTTPException(503, "The music service is busy. Please retry shortly.")
    def run():
        try:
            return work()
        finally:
            SLOTS.release()
    try:
        # A timed-out request must not release its concurrency slot while its
        # blocking extractor is still running. No unbounded executor queue.
        future = asyncio.get_running_loop().run_in_executor(EXECUTOR, run)
        return await asyncio.wait_for(asyncio.shield(future), timeout=24)
    except HTTPException:
        raise
    except Exception:
        raise HTTPException(502, "The music source could not answer. Please try again shortly.") from None

from for_you import register as register_for_you
register_for_you(app, worker, cached, track)

@app.get("/api/capabilities")
def capabilities():
    return {"version": "0.4.74", "beta": True, "search": True, "playback": "official-embedded-player",
            "nativeOnly": ["local Whisper Auto Sync", "audio-reactive desktop visualizers", "classic mini window"],
            "storage": "browser-local", "analytics": False, "jam": "shared Cloudflare relay; desktop and web"}

@app.get("/api/google-config")
def google_config():
    identity = os.getenv("VIBEFY_GOOGLE_WEB_CLIENT_ID", "")
    if not re.fullmatch(r"[0-9]+-[A-Za-z0-9_-]+\.apps\.googleusercontent\.com", identity):
        identity = ""
    return {"clientId": identity, "renewable": google_renewal_configured()}

@app.get("/api/audio-catalog-config")
def audio_catalog_config():
    origin = os.getenv("VIBEFY_AUDIO_CATALOG_ORIGIN", "").strip().rstrip("/")
    if not re.fullmatch(r"https://[a-z0-9-]+\.[a-z0-9-]+\.workers\.dev", origin):
        origin = ""
    return {"origin": origin}

@app.get("/api/import/spotify")
async def import_spotify(id: str = Query(max_length=22), offset: int = Query(default=0, ge=0, le=20000)):
    return await spotify_page(id, offset)

@app.get("/api/unreleased-world")
async def unreleased_catalogue():
    data = await worker(lambda: cached(("unreleased-world",), 1800, load_unreleased_catalogue))
    return JSONResponse(data, headers={"Cache-Control": "public, max-age=300, s-maxage=1800, stale-while-revalidate=86400"})

@app.get("/api/unreleased-world/{artist}")
@app.get("/api/unreleased-world/{artist}/{era}")
async def unreleased_detail(artist: str, era: str = ""):
    data = await worker(lambda: cached(("unreleased-world", artist, era), 1800, lambda: load_unreleased_detail(artist, era)))
    return JSONResponse(data, headers={"Cache-Control": "public, max-age=300, s-maxage=1800, stale-while-revalidate=86400"})

class MatchSong(BaseModel):
    title: str = Field(min_length=1, max_length=300)
    artist: str = Field(max_length=300)
    duration: float = Field(default=0, ge=0, le=86400)
    primary_artist: str = Field(default="", max_length=300)
    explicit: bool | None = None

class MatchCandidate(MatchSong):
    id: str = Field(pattern=r"^[A-Za-z0-9_-]{11}$")
    image: str = Field(default="", max_length=600)


class RecordingMatch(MatchSong):
    rejected: list[str] = Field(default_factory=list, max_length=12)
    refresh: bool = False
    previous: str | None = Field(default=None, pattern=r"^[A-Za-z0-9_-]{11}$")
    candidates: list[MatchCandidate] | None = Field(default=None, max_length=8)


class RecordingBatch(BaseModel):
    songs: list[MatchSong] = Field(min_length=1, max_length=3)


def best_recording(source, tracks):
    return max(((recording_score(source, item), item) for item in tracks),
               key=lambda item: item[0], default=(0, None))


def find_recording(song, pool=False, avoided=()):
    source = song.model_dump(exclude={"candidates"})
    key = ("recording-match-v6", *(source[field] for field in MatchSong.model_fields))

    def load():
        music = YTMusic(requests_session=False)
        query = f"{song.title} {song.primary_artist or song.artist}".strip()[:160]
        base_title = studio_title(song.title)
        studio_query = f"{base_title} {song.primary_artist or song.artist}".strip()[:160]
        best = (0, None)
        original = (0, None)
        ranked = {}
        previous = getattr(song, "previous", None) if getattr(song, "refresh", False) else None
        rejected = set(getattr(song,"rejected",())) if previous else set()
        failed = False
        lead_query = f"{song.primary_artist or song.artist} {base_title}".strip()[:160]
        queries = dict.fromkeys(((lead_query, "songs"), (studio_query, "songs"), (query, "songs"), (query, None), (query, "videos"),
                                 (song.title.strip()[:160], "videos")))
        for words, category in queries:
            try:
                rows = music.search(words, filter=category, limit=35)
            except Exception:
                failed = True
                continue
            matches = [item for row in rows if (item := track(row))]
            if previous:
                same = next((t for t in matches if t["id"] == previous), None)
                if same:
                    original = (recording_score(source, same), same)
                matches = [t for t in matches if t["id"] != previous and t["id"] not in rejected]
            if pool:
                for item in matches:
                    if item["id"] in avoided:
                        continue
                    score = recording_score(source, item)
                    if score >= .7 and score > ranked.get(item["id"], (0,))[0]:
                        ranked[item["id"]] = (score, item)
                result = max(ranked.values(), key=lambda pair: pair[0], default=(0, None))
            else:
                result = best_recording(source, matches)
            if result[0] > best[0]:
                best = result
            if best[0] >= .96 and (source.get("explicit") is not True or best[1]["explicit"] is True):
                break
        if pool and ranked:
            ordered = sorted(ranked.values(), key=lambda pair: -pair[0])
            return [item for i, (score, item) in enumerate(ordered)
                    if i == 0 or score >= .90][:3]
        if best[0] >= .7:
            return best[1]
        if previous not in rejected and previous not in avoided and original[0] >= .7:
            return [original[1]] if pool else original[1]
        if failed:
            raise HTTPException(503, "Recording lookup is temporarily unavailable.")
        return [] if pool else None

    return load() if pool or getattr(song, "refresh", False) else cached(key, 900, load)


@app.post("/api/match/batch")
async def match_batch(batch: RecordingBatch, background: BackgroundTasks):
    async def lookup(item):
        song = RecordingMatch(**item.model_dump())
        try:
            return await worker(lambda: match_pool.resolve(song, find_recording, background, cached))
        except HTTPException as error:
            if error.status_code not in (502, 503):
                raise
            return error

    started = time.monotonic()
    results = await asyncio.gather(*(lookup(song) for song in batch.songs))
    failed = [i for i, result in enumerate(results) if isinstance(result, HTTPException)]
    if len(failed) == len(results):
        # The client already retries full batches on 503.
        raise HTTPException(503, "Recording lookup is temporarily unavailable.")
    if failed and time.monotonic() - started < 5:
        # Keep successful rows and their order. Retry only transient failures,
        # without stretching a slow batch beyond the client's 35 second limit.
        retried = await asyncio.gather(*(lookup(batch.songs[i]) for i in failed))
        for i, result in zip(failed, retried):
            results[i] = result
    return {"tracks": [None if isinstance(row, HTTPException) else row for row in results]}


@app.post("/api/match/v2")
async def match_v2(song: RecordingMatch, background: BackgroundTasks):
    return {"track": await worker(lambda: match_pool.resolve(song, find_recording, background, cached))}


@app.post("/api/match")
async def match_recording(song: RecordingMatch):
    source = song.model_dump(exclude={"candidates"})
    if song.candidates is None:
        return {"track": await worker(lambda: find_recording(song))}
    tracks = [candidate.model_dump() for candidate in song.candidates
              if candidate.id not in getattr(song, "rejected", ())]
    for recording in tracks:
        recording["image"] = safe_art(recording["image"])
    score, best = best_recording(source, tracks)
    return {"track": best if score >= .7 else None}

@app.get("/api/engine/config")
def engine_config():
    return JSONResponse({
        "soundcloud": os.environ.get("VIBEFY_SOUNDCLOUD_AUTHORIZED") == "1",
    }, headers={"Cache-Control": "no-store"})


@app.get("/api/engine/soundcloud")
async def engine_soundcloud(q: str = Query(min_length=2, max_length=160)):
    if os.environ.get("VIBEFY_SOUNDCLOUD_AUTHORIZED") != "1":
        raise HTTPException(503, "Combined SoundCloud playback is not available.")
    return await search_soundcloud(q)


@app.get("/api/import/soundcloud")
async def import_soundcloud(url: str = Query(max_length=512)):
    canonical = canonical_soundcloud_set(url)
    return await worker(lambda: cached(("soundcloud-set", canonical), 120, lambda: soundcloud_playlist(canonical)))


@app.get("/api/soundcloud/search")
async def search_soundcloud(q: str = Query(min_length=2, max_length=160)):
    return await worker(lambda: cached(("soundcloud", q.casefold()), 120, lambda: soundcloud_search(q), cache_if=lambda result: bool(result["tracks"])))

async def juice_request(operation, token="", body=None):
    """Compatibility endpoint; the browser calls the fixed Cloudflare adapter directly."""
    headers = {"Authorization": "Bearer " + token} if token else {}
    async with httpx.AsyncClient(timeout=20, follow_redirects=False) as client:
        async with client.stream("POST" if body is not None else "GET", "https://vibefy-jam.pex-am.workers.dev/juice/" + operation, json=body, headers=headers) as response:
            data = bytearray()
            async for chunk in response.aiter_bytes():
                data.extend(chunk)
                if len(data) > 2 * 1024 * 1024:
                    raise HTTPException(502, "JuiceVault returned too much data.")
            if response.status_code != 200:
                raise HTTPException(429 if response.status_code == 429 else 401 if response.status_code == 401 else 502, "JuiceVault could not answer. Please try again later.")
            return json.loads(data)

def juice_token(request):
    value = request.headers.get("authorization", "")
    if not value:
        return ""
    if not re.fullmatch(r"Bearer [A-Za-z0-9_.-]{1,16384}", value):
        raise HTTPException(400, "Invalid session.")
    return value[7:]

class JuiceLogin(BaseModel):
    username: str = Field(min_length=1, max_length=100)
    password: str = Field(min_length=1, max_length=1024)

@app.post("/api/juice/login")
async def juice_login(value: JuiceLogin):
    return await juice_request("login", body=value.model_dump())

@app.get("/api/juice/search")
async def juice_search(q: str = Query(min_length=2, max_length=160)):
    from urllib.parse import urlencode
    # Older cached clients can follow the same CORS-enabled public adapter,
    # without another data-centre-to-provider request.
    return RedirectResponse("https://vibefy-jam.pex-am.workers.dev/juice/search?" + urlencode({"q": q}), status_code=307)

@app.get("/api/juice/playlists")
async def juice_playlists(request: Request, username: str = Query(min_length=1, max_length=100)):
    from urllib.parse import urlencode
    return await juice_request("playlists?" + urlencode({"username": username}), token=juice_token(request))

@app.get("/api/juice/playlist")
async def juice_playlist(request: Request, id: str = Query(max_length=36)):
    if not re.fullmatch(r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}", id):
        raise HTTPException(400, "Invalid playlist ID.")
    return await juice_request("playlist?id=" + id, token=juice_token(request))

@app.get("/api/search")
async def search(q: str = Query(min_length=1, max_length=160), kind: str = Query(default="all", pattern="^(all|songs|videos|artists|albums|playlists)$")):
    q = " ".join(q.split())
    if not q:
        raise HTTPException(400, "Enter an artist or song.")
    def load(filter_name):
        def fetch():
            rows = YTMusic(requests_session=False).search(q, filter=filter_name, limit=40)
            tracks, artists, albums, playlists = [], [], [], []
            seen, artist_seen, collection_seen = set(), set(), set()
            for row in rows:
                if row.get("resultType") in {"song", "video"}:
                    item = track(row)
                    if item and item["id"] not in seen:
                        seen.add(item["id"])
                        source = row.get("videoType")
                        item["version"] = describe(item["title"], item["artist"], source, item["album"])
                        item["views"] = (
                            view_count(row.get("views") or row.get("viewCount"))
                            if row.get("resultType") == "video" else None
                        )
                        tracks.append(item)
                elif row.get("resultType") == "artist":
                    identity = str(row.get("browseId") or "")
                    if re.fullmatch(r"UC[A-Za-z0-9_-]{22}", identity) and identity not in artist_seen:
                        artist_seen.add(identity)
                        artists.append({"id": identity, "name": str(row.get("artist") or row.get("title") or "Artist")[:200], "image": safe_art((row.get("thumbnails") or [{}])[-1].get("url", ""))})
                elif row.get("resultType") in {"album", "playlist"}:
                    kind = row["resultType"]
                    identity = str(row.get("browseId") or "")
                    if kind == "playlist":
                        identity = str(row.get("playlistId") or identity)
                        if identity.startswith("VL"):
                            identity = identity[2:]
                        valid = PLAYLIST.fullmatch(identity)
                    else:
                        valid = re.fullmatch(r"MPREb_[A-Za-z0-9_-]{5,100}", identity)
                    if not valid or (kind, identity) in collection_seen:
                        continue
                    collection_seen.add((kind, identity))
                    collection = {"id": identity, "title": str(row.get("title") or kind.title())[:200]}
                    if kind == "album":
                        collection["image"] = album_art(row.get("thumbnails"))
                        collection["subtitle"] = ", ".join(str(a.get("name", "")) for a in row.get("artists") or [] if isinstance(a, dict))[:200]
                        albums.append(collection)
                    else:
                        collection["image"] = safe_art((row.get("thumbnails") or [{}])[-1].get("url", ""))
                        author = row.get("author") or ""
                        if isinstance(author, list):
                            author = ", ".join(str(entry.get("name", "")) for entry in author if isinstance(entry, dict))
                        collection["subtitle"] = str(author)[:200]
                        playlists.append(collection)
            return {"tracks": tracks, "artists": artists, "albums": albums, "playlists": playlists}
        return cached(("search-v6", q.casefold(), filter_name), 120, fetch)
    if kind != "all":
        result = await worker(lambda: load(kind))
        return {**result, "tracks": rank_tracks(result["tracks"], q)}
    primary, clips = await asyncio.gather(
        worker(lambda: load(None)),
        asyncio.wait_for(worker(lambda: load("videos")), timeout=2.2),
        return_exceptions=True,
    )
    if isinstance(primary, Exception):
        if isinstance(clips, Exception):
            raise primary
        primary = {"tracks": [], "artists": [], "albums": [], "playlists": []}
    if not isinstance(clips, Exception):
        merged = {item["id"]: item for item in primary["tracks"]}
        for item in clips["tracks"]:
            previous = merged.get(item["id"])
            merged[item["id"]] = {
                **item, **previous,
                "version": previous["version"] or item["version"],
                "views": (previous.get("views") or item["views"]),
                "image": previous["image"] or item["image"],
            } if previous else item
        primary = {**primary, "tracks": list(merged.values())}
    artists = sorted(primary["artists"], key=lambda item: normalize(item["name"]) != normalize(q))
    tracks = rank_tracks(primary["tracks"], q)
    query = normalize(q)
    def missing_album(item):
        title, artist = normalize(item["title"]), normalize(item["artist"])
        return (artist and not item["album"] and item["version"] in {"", "Audio", "Official audio"}
                and query in (f"{title} {artist}", f"{artist} {title}"))
    if any(missing_album(item) for item in tracks) or any(
        item["artist"] and not item["image"] for item in tracks[:8]
    ):
        try:
            songs = await asyncio.wait_for(worker(lambda: load("songs")), timeout=1.2)
        except (HTTPException, TimeoutError):
            pass
        else:
            albums = {song["id"]: song for song in songs["tracks"] if song["album"]}
            enriched = [
                {**item, **albums[item["id"]], "views": item["views"],
                 "image": albums[item["id"]]["image"] or item["image"]}
                if item["id"] in albums else item for item in tracks
            ]
            seen = {item["id"] for item in enriched}
            enriched.extend(item for item in albums.values() if item["id"] not in seen)
            tracks = rank_tracks(enriched, q)
    return {**primary, "tracks": tracks, "artists": artists}

@app.get("/api/recording-artist")
async def recording_artist(id: str = Query(max_length=11)):
    if not VIDEO.fullmatch(id):
        raise HTTPException(400, "Invalid recording.")
    def load():
        music = YTMusic(requests_session=False)
        rows = music.get_watch_playlist(videoId=id, limit=1).get("tracks", [])
        recording = next((row for row in rows if row.get("videoId") == id), None)
        for item in (recording or {}).get("artists", []):
            artist_id = item.get("id") or ""
            if re.fullmatch(r"UC[A-Za-z0-9_-]{22}", artist_id):
                return {"id": artist_id, "name": str(item.get("name", "Artist"))[:200]}
        raise HTTPException(404, "No artist profile is available for this recording.")
    return await worker(lambda: cached(("recording-artist", id), 3600, load))

@app.get("/api/artist")
async def artist(id: str = Query(max_length=24)):
    if not re.fullmatch(r"UC[A-Za-z0-9_-]{22}", id):
        raise HTTPException(400, "Invalid artist.")
    def load():
        data = YTMusic(requests_session=False).get_artist(id)
        songs = data.get("songs", {}).get("results", [])
        for song in songs:
            song.setdefault("videoType", "MUSIC_VIDEO_TYPE_ATV")
        albums = [{"id": a.get("browseId", ""), "title": str(a.get("title", "Album"))[:200], "image": safe_art((a.get("thumbnails") or [{}])[-1].get("url", ""))} for a in data.get("albums", {}).get("results", []) if re.fullmatch(r"MPREb_[A-Za-z0-9_-]{5,100}", a.get("browseId", ""))]
        return {"name": str(data.get("name", "Artist"))[:200], "image": safe_art((data.get("thumbnails") or [{}])[-1].get("url", "")), "description": str(data.get("description", ""))[:2000], "tracks": [t for row in songs if (t := track(row))], "albums": albums}
    return await worker(lambda: cached(("artist", id), 300, load))

@app.get("/api/album")
async def album(id: str = Query(max_length=110)):
    if not re.fullmatch(r"MPREb_[A-Za-z0-9_-]{5,100}", id):
        raise HTTPException(400, "Invalid album.")
    def load():
        data = YTMusic(requests_session=False).get_album(id)
        rows = data.get("tracks", [])
        for row in rows:
            row.setdefault("videoType", "MUSIC_VIDEO_TYPE_ATV")
            if not any(isinstance(artist, dict) and str(artist.get("name") or "").strip()
                       for artist in (row.get("artists") or [])):
                row["artists"] = data.get("artists") or []
            if not row.get("thumbnails"):
                row["thumbnails"] = data.get("thumbnails", [])
            if not row.get("album"):
                row["album"] = {"name": data.get("title", "")}
        cover = album_art(data.get("thumbnails"))
        tracks = [item for row in rows if (item := track(row))]
        for item in tracks:
            item["image"] = item["image"] or cover
        return {"title": str(data.get("title", "Album"))[:200], "image": cover, "tracks": tracks}
    return await worker(lambda: cached(("album", id), 300, load))

@app.get("/api/playlist")
async def playlist(id: str = Query(min_length=10, max_length=200)):
    if not PLAYLIST.fullmatch(id):
        raise HTTPException(400, "Enter a public YouTube Music playlist ID or URL.")
    def load():
        def fetch():
            data = YTMusic(requests_session=False).get_playlist(id, limit=500)
            rows = data.get("tracks", [])
            items = [item for row in rows if (item := track(row))]
            return {"id": id, "title": str(data.get("title", "Imported playlist"))[:200], "tracks": items,
                    "image": safe_art((data.get("thumbnails") or [{}])[-1].get("url", "")),
                    "omitted": len(rows) - len(items), "limited": len(rows) >= 500}
        return cached(("playlist", id), 120, fetch)
    return await worker(load)

def audio_url(identity):
    def extract():
        opts = {"quiet": True, "no_warnings": True, "noplaylist": True, "skip_download": True,
                "socket_timeout": 12, "retries": 1, "extractor_retries": 1,
                "format": "bestaudio[vcodec=none][ext=m4a]/bestaudio[vcodec=none]", "cachedir": False}
        with yt_dlp.YoutubeDL(opts) as extractor:
            data = extractor.extract_info("https://www.youtube.com/watch?v=" + identity, download=False)
        if not data or data.get("is_live") or data.get("has_drm") or data.get("vcodec") != "none" or data.get("acodec") in (None, "none"):
            raise ValueError("Unavailable recording")
        uri = data.get("url", "")
        parsed = urlparse(uri)
        if not (parsed.scheme == "https" and parsed.hostname and parsed.hostname.endswith(".googlevideo.com") and not parsed.username and not parsed.password and parsed.port in (None, 443)):
            raise ValueError("Untrusted audio source")
        mime = "audio/mp4" if data.get("ext") == "m4a" else "audio/webm"
        return uri, mime
    return cached(("audio", identity), 180, extract)

@app.get("/api/soundcloud/resolve")
async def resolve_soundcloud(url: str = Query(max_length=512)):
    parsed = urlparse(url)
    if parsed.scheme != "https" or parsed.hostname != "soundcloud.com" or parsed.username or parsed.password or parsed.port or parsed.query or parsed.fragment or not re.fullmatch(r"/[A-Za-z0-9_%~-]+/[A-Za-z0-9_%~-]+", parsed.path):
        raise HTTPException(400, "Use a public SoundCloud song link.")
    def resolve():
        def fetch():
            options = {"quiet":True,"no_warnings":True,"skip_download":True,"extract_flat":True,"socket_timeout":8,"retries":0,"cachedir":False}
            with yt_dlp.YoutubeDL(options) as extractor:
                data = extractor.extract_info(url, download=False)
            identity = str((data or {}).get("id", ""))
            if not re.fullmatch(r"\d{1,20}", identity):
                raise ValueError("Unsupported recording")
            return {"track":{"id":"sc:"+identity,"title":str(data.get("title","Untitled"))[:300],"artist":str(data.get("uploader","SoundCloud"))[:300],"duration":data.get("duration") or 0,"image":data.get("thumbnail") or "","album":"SoundCloud"}}
        return cached(("sc-resolve",url),300,fetch)
    return await worker(resolve)

@app.get("/api/audio/{identity}")
async def audio(identity: str, request: Request):
    if os.getenv("VERCEL") and os.getenv("VIBEFY_DIRECT_AUDIO") != "1":
        raise HTTPException(501, "Audio-only YouTube playback requires the updated mobile or desktop app on this host.")
    if not VIDEO.fullmatch(identity):
        raise HTTPException(400, "Invalid recording ID.")
    range_header = request.headers.get("range", "bytes=0-")
    match = re.fullmatch(r"bytes=(\d{1,12})-(\d{0,12})", range_header)
    if not match:
        raise HTTPException(416, "Unsupported audio range.")
    start = int(match[1])
    end = min(int(match[2]) if match[2] else start + 2 * 1024 * 1024 - 1, start + 2 * 1024 * 1024 - 1)
    if end < start:
        raise HTTPException(416, "Invalid audio range.")
    uri, mime = await worker(lambda: audio_url(identity))
    async with httpx.AsyncClient(follow_redirects=False, timeout=20) as client:
        async with client.stream("GET", uri, headers={"Range": f"bytes={start}-{end}"}) as upstream:
            if upstream.status_code not in (200, 206):
                raise HTTPException(502, "This recording is unavailable from the web player.")
            content_range = upstream.headers.get("content-range", "")
            if not re.fullmatch(r"bytes \d+-\d+/\d+", content_range):
                raise HTTPException(502, "The audio source did not return a bounded range.")
            body = bytearray()
            async for chunk in upstream.aiter_bytes():
                body.extend(chunk)
                if len(body) > 2 * 1024 * 1024:
                    raise HTTPException(502, "The audio source exceeded the range limit.")
    return Response(bytes(body), status_code=206, media_type=mime,
                    headers={"Accept-Ranges": "bytes", "Content-Range": content_range, "Cache-Control": "private, max-age=60"})

async def more_lyrics(title, artist, duration):
    """Accept a fallback only when it identifies the requested recording."""
    try:
        async with httpx.AsyncClient(timeout=5, follow_redirects=False) as client:
            response = await client.get("https://lyrics.kamiloo13.me/api/get", params={"track": title, "artist": artist, "duration": duration})
        if response.status_code == 404:
            return None
        if response.status_code != 200 or len(response.content) > 512 * 1024:
            return None
        data = response.json()
        meta = data.get("metadata") or data
        candidate = {"title": str(meta.get("trackName") or meta.get("track") or meta.get("title") or ""), "artist": str(meta.get("artistName") or meta.get("artist") or "")}
        if not candidate["title"] or not candidate["artist"] or recording_score({"title": title, "artist": artist}, candidate) < .85:
            return None
        lines = data.get("lines")
        if not isinstance(lines, list):
            return None
        plain, synced = [], []
        for line in lines[:2000]:
            if not isinstance(line, dict) or not isinstance(line.get("words"), str):
                continue
            words = line["words"][:2000]
            plain.append(words)
            if data.get("isSynced") is True:
                try:
                    milliseconds = int(line["startTimeMs"])
                    if not 0 <= milliseconds <= 86400000:
                        continue
                    synced.append(f"[{milliseconds // 60000:02d}:{milliseconds % 60000 / 1000:05.2f}]{words}")
                except (ValueError, TypeError, KeyError):
                    pass
        if not plain:
            return None
        provider = str(data.get("providerLyricsDisplayName") or data.get("provider") or "Lyrics")[:100]
        return {"plain": "\n".join(plain)[:100000], "synced": "\n".join(synced)[:100000], "source": provider + " via More Lyrics", "complete": True}
    except (httpx.HTTPError, ValueError, TypeError, AttributeError):
        return None

@app.get("/api/lyrics")
async def lyrics(refresh: bool = False, title: str = Query(min_length=1, max_length=300), artist: str = Query(max_length=300), duration: int = Query(default=0, ge=0, le=86400), id: str = Query(default="", max_length=11)):
    if id and not VIDEO.fullmatch(id):
        raise HTTPException(400, "Invalid recording.")
    params = {"track_name": title, "artist_name": artist}
    if duration:
        params["duration"] = str(duration)
    async with httpx.AsyncClient(timeout=8, follow_redirects=False) as client:
        answer = await client.get("https://lrclib.net/api/get", params=params, headers={"User-Agent": "Vibefy/0.4.15 (https://github.com/Spinti1/Vibefy)"})
    if answer.status_code not in (200, 404) or len(answer.content) > 512 * 1024:
        raise HTTPException(502, "Lyrics are temporarily unavailable.")
    data = answer.json() if answer.status_code == 200 else {}
    result = {"plain": str(data.get("plainLyrics") or "")[:100000], "synced": str(data.get("syncedLyrics") or "")[:100000], "source": "LRCLIB", "complete": not bool(id)}
    if result["synced"]:
        result["complete"] = True
        return result
    more_task = asyncio.create_task(more_lyrics(title, artist, duration))
    if not id:
        extra = await more_task
        return extra if extra and (extra["synced"] or not result["plain"]) else result
    def music_lyrics():
        api = YTMusic(requests_session=False)
        reference = api.get_watch_playlist(videoId=id).get("lyrics")
        if not reference:
            return None
        data = api.get_lyrics(reference, timestamps=True)
        if not data:
            return None
        if data.get("hasTimestamps"):
            synced = "\n".join(f"[{line.start_time // 60000:02d}:{line.start_time % 60000 / 1000:05.2f}]{line.text}" for line in data["lyrics"][:2000])
            return {"plain": "", "synced": synced[:100000], "source": "YouTube Music · " + str(data.get("source") or "lyrics")[:100]}
        return {"plain": str(data.get("lyrics") or "")[:100000], "synced": "", "source": "YouTube Music · " + str(data.get("source") or "lyrics")[:100]}
    try:
        extra = await worker(lambda: music_lyrics() if refresh else cached(("lyrics", id), 3600, music_lyrics))
        result["complete"] = True
        if extra and (extra["synced"] or not result["plain"]):
            result = {**extra, "complete": True}
    except HTTPException:
        pass
    extra = await more_task
    if extra and not result["synced"] and (extra["synced"] or not result["plain"]):
        return extra
    return result

@app.get("/phone", include_in_schema=False)
@app.get("/web", include_in_schema=False)
@app.get("/app", include_in_schema=False)
def player_page():
    return FileResponse(ROOT / "public" / "app.html")

@app.get("/share/{share_id}", include_in_schema=False)
def shared_playlist_page(share_id: str):
    if not re.fullmatch(r"[a-f0-9]{32}", share_id):
        raise HTTPException(404)
    return player_page()

@app.get("/.well-known/assetlinks.json", include_in_schema=False)
def android_app_links():
    return FileResponse(ROOT / "public" / "assetlinks.json", media_type="application/json")

@app.get("/privacy", include_in_schema=False)
def privacy_page():
    return FileResponse(ROOT / "public" / "privacy.html")

# Vercel serves public/ at the edge and excludes it from the function bundle.
# Local preview serves the same files through ASGI.
if (ROOT / "public").is_dir():
    app.mount("/", StaticFiles(directory=ROOT / "public", html=True), name="public")
