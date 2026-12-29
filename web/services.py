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


def soundcloud_metadata(entries, *, deduplicate=True):
    # soundcloud-lib has no text search. Adapt metadata from the existing
    # search provider without starting the library's client-ID discovery.
    from sclib import Track, SoundcloudAPI
    from sclib.util import get_large_artwork_url

    class MetadataOnly(SoundcloudAPI):
        def __init__(self):
            self.client_id = None

    client = MetadataOnly()
    seen = set()
    tracks = []
    for row in entries:
        if not isinstance(row, dict):
            continue
        identity = str(row.get("id", "")).removeprefix("soundcloud:tracks:")
        if not re.fullmatch(r"[0-9]{1,20}", identity) or (deduplicate and identity in seen):
            continue
        if row.get("availability") in {"private", "needs_auth", "premium_only", "subscriber_only"} or row.get("has_drm") or row.get("is_drm") or row.get("streamable") is False:
            continue
        name = str(row.get("title") or "").strip()
        if not name:
            continue
        user = str(row.get("uploader") or "SoundCloud").strip() or "SoundCloud"
        try:
            item = Track(client=client, obj={"id": identity, "title": name, "user": {"username": user}})
        except (ValueError, KeyError, TypeError, IndexError, AttributeError):
            continue
        # Keep names such as Jay-Z intact even if the package splits the first hyphen.
        artist, separator, title = name.partition(" - ")
        if separator and "-" in artist:
            item.artist, item.title = artist, title
        permalink = row.get("webpage_url") or row.get("url") or ""
        if not isinstance(permalink, str) or not re.fullmatch(r"https://soundcloud[.]com/[a-zA-Z0-9_%-]+/[a-zA-Z0-9_%-]+", permalink):
            permalink = ""
        images = [row.get("thumbnail")] + [t.get("url") for t in (row.get("thumbnails") or []) if isinstance(t, dict)]
        images = [url for url in images if isinstance(url, str) and re.fullmatch(r"https://i[0-9]+[.]sndcdn[.]com/[a-zA-Z0-9._%/-]+", url)]
        cover = next((url for url in images if "-t500x500." in url or "-t300x300." in url), None)
        if not cover and images:
            cover = get_large_artwork_url(images[-1])
        seen.add(identity)
        tracks.append({"permalink": permalink, "id": "sc:" + identity, "title": (item.title or name)[:300],
                       "artist": (row.get("artist") if isinstance(row.get("artist"), str) and row["artist"].strip() else item.artist or user)[:300],
                       "duration": row.get("duration") or 0, "image": cover or "", "album": "SoundCloud"})
    return {"tracks": tracks}


def canonical_soundcloud_set(url):
    from urllib.parse import parse_qs, urlsplit

    match = re.fullmatch(r"https://(?:(?:www|m)\.)?soundcloud\.com/([a-zA-Z0-9_-]+)/sets/([a-zA-Z0-9_-]+)/?(?:\?[^#]*)?(?:#.*)?", url)
    if not match or "secret_token" in parse_qs(urlsplit(url).query, keep_blank_values=True):
        raise HTTPException(400, "Use a public SoundCloud playlist link.")
    return f"https://soundcloud.com/{match[1]}/sets/{match[2]}"


def complete_soundcloud_set(api, entries):
    # Flat sets often return only track IDs. Fetch public metadata in batches,
    # then reconstruct the original order, including repeated tracks.
    def key(row):
        return str(row.get("id", "")).removeprefix("soundcloud:tracks:") if isinstance(row, dict) else ""

    missing = list(dict.fromkeys(key(row) for row in entries if re.fullmatch(r"[0-9]{1,20}", key(row))
                                and not row.get("title") and row.get("availability") in (None, "public")))
    if not missing:
        return entries
    extractor = api.get_info_extractor("SoundcloudSet")
    resolved = {}
    for start in range(0, len(missing), 50):
        batch = missing[start:start + 50]
        items = extractor._call_api(extractor._API_V2_BASE + "tracks", "public-set",
                                    query={"ids": ",".join(batch)}, headers=extractor._HEADERS)
        for item in items or []:
            if (not isinstance(item, dict) or key(item) not in batch or item.get("sharing") != "public"
                    or item.get("streamable") is False or item.get("policy") in ("BLOCK", "SNIP")):
                continue
            resolved[key(item)] = {
                "id": key(item), "title": item.get("title"),
                "uploader": (item.get("user") or {}).get("username"),
                "artist": (item.get("publisher_metadata") or {}).get("artist"),
                "webpage_url": item.get("permalink_url"), "thumbnail": item.get("artwork_url"),
                "duration": (item.get("duration") or 0) / 1000,
            }
    return [resolved.get(key(row), row) if isinstance(row, dict) and not row.get("title")
            and row.get("availability") in (None, "public") else row for row in entries]


def soundcloud_playlist(url):
    canonical = canonical_soundcloud_set(url)
    options = {"quiet": True, "no_warnings": True, "skip_download": True, "extract_flat": True,
               "socket_timeout": 8, "retries": 0, "cachedir": False, "playlistend": 501}
    try:
        with yt_dlp.YoutubeDL(options) as api:
            data = api.extract_info(canonical, download=False) or {}
            entries = list(data.get("entries") or [])
            if len(entries) <= 500 and data.get("availability") in (None, "public"):
                entries = complete_soundcloud_set(api, entries)
    except (yt_dlp.utils.DownloadError, yt_dlp.utils.ExtractorError):
        raise HTTPException(502, "Cannot read this public SoundCloud playlist.") from None
    if data.get("availability") not in (None, "public") or not entries:
        raise HTTPException(400, "No public tracks found.")
    if len(entries) > 500:
        raise HTTPException(400, "SoundCloud import supports up to 500 songs.")
    tracks = [t for t in soundcloud_metadata(entries, deduplicate=False)["tracks"] if t["permalink"]]
    if not tracks:
        raise HTTPException(400, "No public tracks found.")
    return {"title": (data.get("title") or "SoundCloud")[:200], "tracks": tracks,
            "skipped": len(entries) - len(tracks)}


def soundcloud_search(query):
    options = {"quiet": True, "no_warnings": True, "skip_download": True, "extract_flat": True, "socket_timeout": 8, "retries": 0, "cachedir": False}
    query = " ".join(query.split())
    if not query:
        return {"tracks": []}
    with yt_dlp.YoutubeDL(options) as api:
        def lookup(text):
            data = api.extract_info("scsearch40:" + text, download=False)
            return soundcloud_metadata((data or {}).get("entries") or [])

        results = lookup(query)
        if not results["tracks"]:
            # Retry a pasted video title without platform labels. Never strip
            # musical versions such as live, remix or acoustic.
            clean = re.sub(r"[\[(]\s*(?:official\s+)?(?:music video|video|audio|lyrics?)\s*[\])]", " ", query, flags=re.I)
            clean = " ".join(re.sub(r"\s+[-–—]\s+", " ", clean).split())
            if clean != query and len(clean) >= 2:
                return lookup(clean)
        return results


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
