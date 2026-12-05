"""Read Unreleased World's approved public pages and published RSS metadata."""
import json
import re
from html.parser import HTMLParser
from urllib.parse import parse_qs, urljoin, urlsplit
from xml.etree import ElementTree

import httpx

ORIGIN = "https://www.unreleased.world"
SLUG = re.compile(r"[a-z0-9][a-z0-9_-]{0,99}", re.I)
COVER = re.compile(r"/(?:uploads/)?covers/(?:[a-z0-9_-]{1,100}/)?[a-z0-9_-]{1,150}\.(?:jpe?g|png|webp|avif)", re.I)


def source_link(value):
    try:
        url = urlsplit(urljoin(ORIGIN, value))
    except ValueError:
        return ""
    if url.scheme == "https" and url.netloc == "www.unreleased.world":
        return url.geturl()
    return ""


def artist_cover(value):
    try:
        parsed = urlsplit(value)
        if parsed.path == "/_next/image":
            value = parse_qs(parsed.query).get("url", [""])[0]
            parsed = urlsplit(value)
    except ValueError:
        return ""
    if (parsed.scheme == "https" and parsed.netloc == "audio.unreleased.world"
            and COVER.fullmatch(parsed.path) and not parsed.query and not parsed.fragment):
        return value
    return ""


def is_juice_wrld(value):
    return re.sub(r"[^a-z0-9]", "", value.casefold()) in {"juicewrld", "juiceworld"}


def catalogue_path(value):
    link = source_link(value)
    if not link:
        return ()
    parts = tuple(urlsplit(link).path.strip("/").split("/"))
    return parts if len(parts) <= 2 and all(SLUG.fullmatch(part) for part in parts) else ()


class ArtistCards(HTMLParser):
    def __init__(self, directory=False):
        super().__init__()
        self.directory = directory
        self.artists = {}
        self.row = None
        self.field = None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "a":
            path = catalogue_path(attrs.get("href") or "")
            if len(path) == 1 and (not self.directory or "data-bl-link" in attrs):
                self.row = {"slug": path[0], "name": "", "count": "", "image": ""}
            return
        if self.row is None:
            return
        if tag == "span" and "data-bl-name" in attrs:
            self.field = "name"
        elif tag == "span" and "data-bl-slot" in attrs:
            self.field = "count"
        elif tag == "img":
            self.row["image"] = artist_cover(attrs.get("src") or "")

    def handle_data(self, data):
        if self.row and self.field:
            self.row[self.field] += data

    def handle_endtag(self, tag):
        if tag == "span":
            self.field = None
        if tag == "a" and self.row:
            row, self.row = self.row, None
            self.field = None
            if self.directory and row["name"].strip():
                self.artists[row["slug"]] = row
            elif not self.directory and row["image"]:
                self.artists[row["slug"]] = row


def assemble_catalogue(directory_html, home_html, rss):
    directory, home = ArtistCards(directory=True), ArtistCards()
    directory.feed(directory_html)
    home.feed(home_html)
    artists = {}
    for slug, row in directory.artists.items():
        name = row["name"].strip()[:160]
        if is_juice_wrld(slug) or is_juice_wrld(name):
            continue
        number = re.match(r"[\d,]+", row["count"].strip())
        artists[slug] = {
            "name": name, "url": f"{ORIGIN}/{slug}",
            "image": home.artists.get(slug, {}).get("image", ""),
            "trackCount": int(number[0].replace(",", "")) if number else None,
        }
    if not artists:
        raise ValueError("Unreleased World did not return its artist directory.")

    recent = []
    if rss and "<!doctype" not in rss.lower():
        try:
            channel = ElementTree.fromstring(rss)
        except ElementTree.ParseError:
            channel = None
        seen = set()
        for item in channel.findall("./channel/item")[:100] if channel is not None else []:
            link = source_link(item.findtext("link", "").strip())
            slug = urlsplit(link).path.strip("/").partition("/")[0]
            artist = artists.get(slug)
            category = item.findtext("category", "").strip()
            title = item.findtext("title", "").strip()
            if not artist or is_juice_wrld(category) or not title:
                continue
            prefix, separator, song = title.partition(" — ")
            if separator and prefix.casefold() in {category.casefold(), artist["name"].casefold()}:
                title = song
            key = (slug, title.casefold(), link)
            if key in seen:
                continue
            seen.add(key)
            recent.append({"title": title[:200], "artist": artist["name"], "image": artist["image"], "url": link})
    return {"artists": sorted(artists.values(), key=lambda row: row["name"].casefold()), "tracks": recent}


class CatalogueMetadata(HTMLParser):
    def __init__(self):
        super().__init__()
        self.documents = []
        self.buffer = None

    def handle_starttag(self, tag, attrs):
        if tag == "script" and dict(attrs).get("type") == "application/ld+json":
            self.buffer = []

    def handle_data(self, data):
        if self.buffer is not None:
            self.buffer.append(data)

    def handle_endtag(self, tag):
        if tag != "script" or self.buffer is None:
            return
        raw = "".join(self.buffer)
        self.buffer = None
        try:
            document = json.loads(raw)
        except json.JSONDecodeError:
            return
        if isinstance(document, dict):
            graph = document.get("@graph")
            self.documents.extend(graph if isinstance(graph, list) else [document])


def text_field(value, limit=200):
    return value.strip()[:limit] if isinstance(value, str) else ""


def assemble_detail(html, artist, era=""):
    parser = CatalogueMetadata()
    parser.feed(html)
    kind = "MusicAlbum" if era else "MusicGroup"
    expected = (artist, era) if era else (artist,)
    main = next((entry for entry in parser.documents if isinstance(entry, dict)
                 and entry.get("@type") == kind and catalogue_path(text_field(entry.get("url"), 500)) == expected), None)
    if not main:
        raise ValueError("Catalogue page does not contain an artist or era.")
    title = text_field(main.get("name"))
    by_artist = main.get("byArtist") if era else main
    name = text_field(by_artist.get("name")) if isinstance(by_artist, dict) else ""
    if not title or not name or is_juice_wrld(artist) or is_juice_wrld(name):
        raise ValueError("Unsupported catalogue entry.")
    image = artist_cover(text_field(main.get("image"), 500))
    albums = []
    for value in main.get("album") or []:
        if not isinstance(value, dict):
            continue
        label = text_field(value.get("name"))
        path = catalogue_path(text_field(value.get("url"), 500))
        if label and len(path) == 2 and path[0] == artist:
            count = value.get("numTracks")
            albums.append({"title": label, "path": "/".join(path),
                           "trackCount": count if type(count) is int and 0 <= count <= 100000 else None})
    raw_tracks = main.get("track") or []
    if isinstance(raw_tracks, dict):
        raw_tracks = [row.get("item") for row in raw_tracks.get("itemListElement", []) if isinstance(row, dict)]
    if not isinstance(raw_tracks, list):
        raw_tracks = []
    tracks = []
    for row in raw_tracks[:5000]:
        if not isinstance(row, dict):
            continue
        label = text_field(row.get("name"))
        if label and label != "???":
            tracks.append({"title": label, "artist": name, "duration": text_field(row.get("duration"), 32)})
    return {"title": title, "artist": name, "image": image, "albums": albums, "tracks": tracks}


def read_page(client, path, limit):
    with client.stream("GET", ORIGIN + path) as response:
        response.raise_for_status()
        content = bytearray()
        for chunk in response.iter_bytes():
            content.extend(chunk)
            if len(content) > limit:
                raise ValueError("Unreleased World catalogue response is too large.")
        return content.decode("utf-8")


def load_detail(artist, era=""):
    if not SLUG.fullmatch(artist) or is_juice_wrld(artist) or (era and not SLUG.fullmatch(era)):
        raise ValueError("Unsupported catalogue entry.")
    path = f"/{artist}/{era}" if era else f"/{artist}"
    with httpx.Client(follow_redirects=False, timeout=8) as client:
        return assemble_detail(read_page(client, path, 4 * 1024 * 1024), artist, era)


def load_catalogue():
    with httpx.Client(follow_redirects=False, timeout=6) as client:
        def optional(path, limit):
            try:
                return read_page(client, path, limit)
            except (httpx.HTTPError, ValueError):
                return ""

        return assemble_catalogue(
            read_page(client, "/artists", 2 * 1024 * 1024),
            optional("/home", 2 * 1024 * 1024),
            optional("/leaks.xml", 256 * 1024),
        )
