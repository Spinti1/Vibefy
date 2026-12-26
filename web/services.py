"""Bounded public metadata adapters. No account cookies, passwords or user tokens."""
import json
import re

import httpx
import yt_dlp
from fastapi import HTTPException

SPOTIFY_QUERY = "c685ca91fb0019c87ff1225f84e1d85b26cd631fa6187f3f0900da182cb0953d"


async def bounded(response):
    if response.status_code == 429:
        raise HTTPException(429, "The source is limiting imports. Please retry later.", headers={"Retry-After": "60"})
    if response.status_code != 200:
        raise HTTPException(502, "The public playlist could not be read. Check that it is public and try again later.")
    chunks = bytearray()
    async for chunk in response.aiter_bytes():
        chunks.extend(chunk)
        if len(chunks) > 8 * 1024 * 1024:
            raise HTTPException(502, "The source response is too large.")
    return chunks.decode("utf-8")


async def spotify_page(identity, offset):
    if not re.fullmatch(r"[A-Za-z0-9]{22}", identity):
        raise HTTPException(400, "Use a public Spotify playlist link. No Spotify login is needed.")
    async with httpx.AsyncClient(timeout=15, follow_redirects=False) as client:
        async with client.stream("GET", "https://open.spotify.com/embed/playlist/" + identity) as response:
            html = await bounded(response)
        match = re.search(r'<script\b[^>]*\bid="__NEXT_DATA__"[^>]*>(.*?)</script>', html, re.S)
        try:
            state = json.loads(match[1])["props"]["pageProps"]["state"]
            if state["data"]["entity"]["uri"] != "spotify:playlist:" + identity:
                raise ValueError()
            token = state["settings"]["session"]["accessToken"]
            if not isinstance(token, str) or not re.fullmatch(r"[!-~]{1,8192}", token):
                raise ValueError()
        except (ValueError, KeyError, TypeError):
            raise HTTPException(502, "Spotify did not provide this public playlist. Private playlists and Liked Songs are not supported.") from None
        payload = {"operationName": "queryPlaylist", "variables": {"uri": "spotify:playlist:" + identity, "offset": offset, "limit": 100, "includeItemV3": False}, "extensions": {"persistedQuery": {"version": 1, "sha256Hash": SPOTIFY_QUERY}}}
        async with client.stream("POST", "https://api-partner.spotify.com/pathfinder/v2/query", json=payload, headers={"Authorization": "Bearer " + token}) as response:
            value = json.loads(await bounded(response))
    entity = value.get("data", {}).get("playlistV2", {})
    content = entity.get("content", {})
    rows = content.get("items")
    if entity.get("uri") != "spotify:playlist:" + identity or not isinstance(rows, list) or len(rows) > 100:
        raise HTTPException(502, "Spotify could not return this public playlist.")
    tracks, skipped = [], []
    for position, row in enumerate(rows, offset + 1):
        t = None
        try:
            t = row["itemV2"]["data"]
            title, uri = t.get("name"), t.get("uri")
            if t.get("__typename") != "Track" or not isinstance(title, str) or not title.strip() or not re.fullmatch(r"spotify:track:[A-Za-z0-9]{22}", str(uri)):
                raise ValueError()
            artists = [a["profile"]["name"] for a in t["artists"]["items"]]
            duration = t["duration"]["totalMilliseconds"]
            if not artists or any(not isinstance(artist, str) or not artist.strip() for artist in artists) or not isinstance(duration, (int, float)):
                raise ValueError()
            tracks.append({"id": uri, "title": title[:300], "artist": ", ".join(artists)[:300], "primary_artist": artists[0][:300], "duration": duration / 1000, "explicit": (t.get("contentRating") or {}).get("label") == "EXPLICIT"})
        except (ValueError, KeyError, TypeError, AttributeError):
            display = t.get("name") if isinstance(t, dict) else None
            skipped.append(f"#{position} {display[:200] if isinstance(display, str) and display.strip() else 'Title unavailable'}")
    next_offset = content.get("pagingInfo", {}).get("nextOffset")
    total = content.get("totalCount", 0)
    if not isinstance(total, int) or not 0 <= total <= 20000 or (next_offset is not None and (not isinstance(next_offset, int) or next_offset != offset + len(rows) or next_offset <= offset or next_offset >= total)):
        raise HTTPException(502, "Unsupported playlist pagination.")
    return {"title": str(entity.get("name", "Spotify playlist"))[:200], "tracks": tracks, "skipped": skipped, "next": next_offset, "total": total}


def soundcloud_search(query):
    options = {"quiet": True, "no_warnings": True, "skip_download": True, "extract_flat": True, "socket_timeout": 8, "retries": 0, "cachedir": False}
    with yt_dlp.YoutubeDL(options) as api:
        data = api.extract_info("scsearch15:" + query, download=False)
    tracks = []
    for t in (data or {}).get("entries", []):
        identity = str(t.get("id", ""))
        if not re.fullmatch(r"\d{1,20}", identity):
            continue
        tracks.append({"id": "sc:" + identity, "title": str(t.get("title", "Untitled"))[:300], "artist": str(t.get("uploader", "SoundCloud"))[:300], "duration": t.get("duration") or 0, "image": t.get("thumbnail") or "", "album": "SoundCloud"})
    return {"tracks": tracks}


def studio_title(value):
    """Remove a reissue label only when it describes the entire suffix."""
    return re.sub(r"\s*(?:[-–—]|[\[(])\s*(?:(?:19|20)\d{2}\s*[-–—]?\s*)?(?:digitally\s+|digital\s+|stereo\s+)?remaster(?:ed)?(?:\s+(?:in\s+)?(?:19|20)\d{2})?(?:\s+version)?\s*[\])]?$",
                  "", value, flags=re.IGNORECASE)


def recording_score(source, candidate):
    import unicodedata

    def key(value):
        return "".join(c for c in unicodedata.normalize("NFKD", value.casefold())
                       if not unicodedata.combining(c))

    def terms(value):
        return set(re.findall(r"[^\W_]+", key(value)))

    credited_artist = re.sub(r"\s+-\s+Topic$|VEVO$|\s+Official$", "", candidate["artist"], flags=re.IGNORECASE)
    lead = source.get("primary_artist") or source["artist"].split(",")[0]
    primary = terms(lead) - {"the", "and", "feat", "ft"} or terms(lead)

    def title_terms(value):
        credit = set()
        parts = re.split(r"\s+[-–—:]\s+", value, maxsplit=1)
        if len(parts) == 2 and primary and primary <= terms(parts[0]):
            credit, value = terms(parts[0]), parts[1]
        value = re.sub(r"\s*[\[(]\s*(?:feat\.?|ft\.?|featuring)\s+[^)\]]+[)\]]", "", value, flags=re.IGNORECASE)
        value = re.sub(r"\s+(?:[\[(]|[-–—])?\s*(?:(?:official\s+)?(?:music\s+video|video|audio|lyrics?(?:\s+video)?|visuali[sz]er)|videoclip oficial)(?:\s+(?:HD|4K|HQ))?\s*[\])]?[\s]*$",
                       "", value, flags=re.IGNORECASE)
        # A reissue year is not a song number. Keep remix/live labels intact.
        value = studio_title(value)
        return terms(value), credit

    a, _ = title_terms(source["title"])
    b, video_credit = title_terms(candidate["title"])
    title = 2 * len(a & b) / max(1, len(a) + len(b))
    artist = len(primary & (terms(credited_artist) | video_credit)) / max(1, len(primary))
    duration = abs(source.get("duration", 0) - candidate.get("duration", 0))
    # Preserve explicit/version identity; no silent clean, live or cover replacements.
    for label in ("clean", "censored", "karaoke", "cover", "live", "remix", "slowed", "sped", "instrumental", "acoustic", "demo"):
        if (label in a) != (label in b):
            return 0
    if ({"radio", "edit"} <= a) != ({"radio", "edit"} <= b):
        return 0
    if source.get("explicit") is True and candidate.get("explicit") is False:
        return 0
    if {word for word in a if word.isnumeric()} != {word for word in b if word.isnumeric()}:
        return 0
    # A typo is weaker evidence than an exact title. Only allow one differing
    # word, with a matching lead artist and a measured duration on both sides.
    left, right = a - b, b - a
    spelling = False
    if (len(left) == len(right) == 1 and artist == 1 and source.get("duration")
            and candidate.get("duration") and duration <= 4):
        from difflib import SequenceMatcher
        x, y = next(iter(left)), next(iter(right))
        if (min(len(x), len(y)) >= (5 if a & b else 8) and max(len(x), len(y)) <= 100
                and re.findall(r"\d+", x) == re.findall(r"\d+", y)
                and SequenceMatcher(None, x, y, autojunk=False).ratio() >= .87):
            title = max(title, .84)
            spelling = True
    if len(a) == 1 and a != b and not spelling:
        return 0
    if title < .65 or artist < .65 or (source.get("duration") and candidate.get("duration") and duration > max(15, source["duration"] * .08)):
        return 0
    # A title credit can identify a label upload, but never let it end the
    # search early if the channel itself does not match the lead artist.
    credit_terms = terms(credited_artist)
    direct = primary <= credit_terms and not (credit_terms - primary) & {"fan", "fans", "uploads", "lyrics", "archive", "covers"}
    score = title * .65 + artist * .35 - min(duration / 300, .1)
    if not direct:
        if not primary <= video_credit:
            return 0
        return min(.94, score - .05)
    return score
