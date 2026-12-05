"""Ranking and edition labels for interactive catalogue search."""
import re
import unicodedata

EDITIONS = (
    ("Live", r"live(?: (?:version|at|from|in)\b.*)?"),
    ("Remix", r"(?:.* )?remix(?: version)?"),
    ("Acoustic", r"(?:.* )?acoustic(?: version| session)?"),
    ("Lyrics", r"(?:official )?(?:lyrics|lyric video)"),
    ("Cover", r"(?:.* )?cover(?: version)?"),
    ("Instrumental", r"instrumental(?: version)?"),
    ("Karaoke", r"karaoke(?: version)?"),
    ("Sped up", r"sped up|nightcore"),
    ("Slowed", r"slowed(?: (?:and )?reverb)?"),
    ("Official audio", r"official audio"),
    ("Official music video", r"official (?:music )?video"),
)
ALTERNATES = {"Live", "Remix", "Acoustic", "Lyrics", "Cover", "Instrumental", "Karaoke", "Sped up", "Slowed"}


def normalize(value):
    letters = (c for c in unicodedata.normalize("NFKD", value.casefold()) if not unicodedata.combining(c))
    return " ".join("".join(c if c.isalnum() else " " for c in letters).split())


def edition(value, query=False):
    for label, pattern in EDITIONS:
        expression = r"(?:^| )(?:" + pattern + r")$"
        if re.search(expression, value):
            if query and value == normalize(label):
                continue
            return label
    return ""


def describe(title, artist, source, album=""):
    title_parts = re.split(r"\s+[–—-]\s+|[()\[\]{}]", title)
    labels = [edition(normalize(part)) for part in title_parts[1:]]
    labels.append(edition(normalize(title), query=True))
    for label in labels:
        if label in ALTERNATES:
            return label
    for credit in (artist, album):
        if re.search(r"\bkaraoke\b", normalize(credit)):
            return "Karaoke"
    if source == "MUSIC_VIDEO_TYPE_ATV":
        return "Official audio"
    if source == "MUSIC_VIDEO_TYPE_OMV" or "Official music video" in labels:
        return "Official music video"
    if "Official audio" in labels or album or artist.casefold().strip().endswith(" - topic"):
        return "Audio"
    return ""


def view_count(value):
    if isinstance(value, int) and not isinstance(value, bool):
        return value if 0 < value <= 10**12 else None
    match = re.fullmatch(r"([0-9][0-9.,\s]*?)\s*([kmb]?)\s*(?:views|plays)?", str(value or "").strip().lower())
    if not match:
        return None
    digits, unit = match.groups()
    try:
        if unit:
            number = int(float(digits.replace(" ", "").replace(",", ".")) * {"k": 1000, "m": 10**6, "b": 10**9}[unit])
        else:
            number = int(re.sub(r"[.,\s]", "", digits))
    except (ValueError, OverflowError):
        return None
    return number if 0 < number <= 10**12 else None


def fill_search_covers(items):
    """Share catalogue covers within this response without changing playback identities."""
    def key(item, credit_from_title=False):
        artist = normalize(re.sub(r"(?:\s+-\s+Topic|VEVO)$", "", item["artist"], flags=re.I))
        title = re.sub(r"\s*[(\[](?:official (?:music )?(?:audio|video)|lyrics?|lyric video)[)\]]\s*$",
                       "", item["title"], flags=re.I).strip()
        parts = re.split(r"\s+[–—-]\s+", title, maxsplit=1)
        if len(parts) == 2 and (credit_from_title or artist == normalize(parts[0])):
            artist = normalize(parts[0])
            title = parts[1]
        edition = item.get("version")
        return artist, normalize(title), edition if edition in ALTERNATES - {"Lyrics"} else ""

    albums, songs = {}, {}
    for item in items:
        image = item.get("image")
        artist, title, version = key(item)
        if not image or not artist or not title:
            continue
        album = normalize(item["album"])
        if album:
            albums.setdefault((artist, album), image)
        songs.setdefault((artist, title, version), []).append((album, item.get("duration"), image))
    for item in items:
        if item.get("image"):
            continue
        artist, title, version = key(item, credit_from_title=True)
        album, duration = normalize(item["album"]), item.get("duration")
        image = albums.get((artist, album)) or next((
            image for other, seconds, image in songs.get((artist, title, version), ())
            if (not album or album == other) and (not duration or not seconds or abs(duration - seconds) <= 30)
        ), "")
        if image:
            item["image"] = image
    return items


def rank_tracks(items, query):
    query = normalize(query)
    words = set(query.split())
    requested = edition(query, query=True)

    def key(item):
        title, artist, album = (normalize(item[field]) for field in ("title", "artist", "album"))
        label = item.get("version")
        edition_words = normalize(label).split() if label == requested else []
        combined = set(title.split() + artist.split() + edition_words)
        covered = len(words & combined)
        album_matches = len((words & set(album.split())) - combined)
        partial = sum(any(part.startswith(word) for part in combined) for word in words - combined if len(word) >= 3)
        exact = title == query or query in (f"{title} {artist}", f"{artist} {title}")
        relevance = 3 if covered == len(words) else 2 if covered + partial == len(words) else 1
        if requested:
            version = 3 if label == requested else 2 if requested == "Official audio" and label == "Audio" else 0
        elif label in ALTERNATES:
            version = 0
        elif label == "Official audio" or label == "Audio" and item["album"]:
            version = 3
        elif label in {"Audio", "Official music video"}:
            version = 2
        else:
            version = 1
        views = item.get("views") or 0
        # Bucket popularity so catalogue and local preferences can still break near ties.
        return (relevance, covered, version, exact, album_matches, partial, len(str(views)) if views else 0)

    ranked = sorted(
        ((key(item), item) for item in items),
        key=lambda pair: (pair[0], pair[1].get("views") or 0),
        reverse=True,
    )
    return fill_search_covers([{**item, "rankGroup": list(score)} for score, item in ranked[:60]])
