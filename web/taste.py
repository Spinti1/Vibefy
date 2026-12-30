"""Per-account taste model. No network, tokens, or global user state."""
from collections import Counter
from datetime import timedelta
from hashlib import sha256
import re
import unicodedata


def key(text):
    return " ".join(re.findall(r"\w+", unicodedata.normalize("NFKC", text or "").casefold()))


def recording(t):
    title = re.sub(r"\s*[\[(]official (music video|audio|video)[\])]", "", t["title"], flags=re.I)
    return key(t["artist"].split(",")[0]), key(title)


class Profile:
    def __init__(self, data):
        self.artists, self.genres, self.albums = Counter(), Counter(), Counter()
        self.likes, self.banned, self.heard = set(), set(), set()
        self.tracks, self.scores, self.plays = {}, Counter(), Counter()
        self.tags = {t["id"]: t["genre"] for t in (data.get("cache") or {}).get("pool", []) if t.get("genre")}
        prefs = data.get("prefs", {})
        events = data.get("events") or []
        seeds = 12 / (1 + len(events) / 20)
        for a in prefs.get("artists", []):
            self.artists[a] += seeds
        for g in prefs.get("genres", []):
            self.genres[g] += seeds
        for signal in data.get("signals") or []:
            t = signal["track"]
            sid = t["song"]
            self.tracks[sid] = t
            if signal.get("count"):
                self.heard.update((sid, recording(t)))
                self.scores[sid] += min(5, signal["count"] * .3)
            if signal.get("hide"):
                self.banned.update((sid, recording(t)))
            if signal.get("like"):
                self.likes.add(sid)
                self.scores[sid] += 10
            if signal.get("add"):
                self.scores[sid] += 7
        skips = Counter()
        for e in reversed(events):
            sid = e["song"]
            if sid not in self.tracks or (e.get("recording") and not self.tracks[sid].get("recording")):
                self.tracks[sid] = e
            if e.get("image"):
                self.tracks[sid] = {**self.tracks[sid], "image": e["image"]}
            age = e.get("age", 0)
            weight = 2 ** (-age / 21)
            ratio = e["seconds"] / (e["duration"] or 240)
            if e["seconds"] >= 1:
                self.heard.update((sid, recording(e)))
            if e["skip"] and (e["position"] < 15 or ratio < .5):
                skips[sid] += 1
                if skips[sid] > 1:
                    self.scores[sid] -= weight * (4 if e["position"] < 15 else 2)
            elif ratio >= .5 or e["seconds"] >= 30:
                self.plays[sid] += 1
                self.scores[sid] += weight * ((5 if ratio >= .9 else 3 if ratio >= .6 else 1)
                                              + (4 if self.plays[sid] > 1 else 0) + 2 * e.get("search", False))
        for sid, score in self.scores.items():
            t = self.tracks[sid]
            if t["artist"]:
                self.artists[t["artist"]] += score
            genre = t.get("genre") or self.tags.get(sid)
            if genre:
                self.genres[genre] += score
            if t.get("album"):
                self.albums[key(t["album"])] += score

    def resolve(self, pool):
        # A matched Spotify import and its YouTube recording represent the same listen.
        from services import recording_score
        by_artist = {}
        for sid, source in self.tracks.items():
            if sid.startswith("spotify:"):
                by_artist.setdefault(key(source["artist"]), []).append(source)
        for t in pool:
            for source in by_artist.get(key(t["artist"]), []):
                if source.get("recording") == t["id"] or (not source.get("recording") and recording_score(source, t) >= .85):
                    sid = source["song"]
                    self.plays[t["id"]] += self.plays[sid]
                    self.scores[t["id"]] += self.scores[sid]
                    if sid in self.heard:
                        self.heard.add(t["id"])
                    if sid in self.banned:
                        self.banned.add(t["id"])
                    break

    def sources(self):
        return [(kind, name) for kind, counts in (("artist", self.artists), ("genre", self.genres))
                for name, score in counts.most_common(6) if score > 0]

    def rank(self, t, salt):
        sid = t["id"]
        artist = self.artists[t["artist"]]
        genre = self.genres[t.get("genre", "")]
        near = self.artists[t.get("related", "")]
        noise = int(sha256((salt + sid).encode()).hexdigest()[:6], 16) / 0xffffff
        return (min(12, artist * .6) + min(6, genre * .4) + min(5, near * .35)
                + min(4, self.albums[key(t.get("album"))]) + min(8, self.scores[sid])
                + t.get("pop", 0) + 3 * noise + 2 * (sid not in self.heard))


def self_artist(profile, t):
    return profile.artists[t["artist"]] > 0


def build(profile, candidates, today, account, previous=None):
    monday = today - timedelta(days=today.weekday())
    friday = today - timedelta(days=(today.weekday()-4) % 7)
    used, mixes, unique = Counter(), [], {}
    for t in candidates:
        rid = recording(t)
        if t["id"] in profile.banned or rid in profile.banned or not all(rid):
            continue
        if rid not in unique or profile.plays[t["id"]] > profile.plays[unique[rid]["id"]]:
            unique[rid] = t
    pool = list(unique.values())

    def known(t):
        return t["id"] in profile.heard or recording(t) in profile.heard

    def add(name, desc, rows, limit=30, period=today, repeat=False, split=False):
        salt = account + period.isoformat() + name
        ranked = sorted(rows, key=lambda t: (profile.plays[t["id"]] if repeat else 0,
                        profile.rank(t, salt) - 6 * used[t["id"]]), reverse=True)
        if split:
            old = [t for t in ranked if known(t)]
            fresh = [t for t in ranked if not known(t)]
            close = [t for t in fresh if self_artist(profile, t)]
            explore = [t for t in fresh if not self_artist(profile, t)]
            chosen = old[:int(limit*.6)] + close[:round(limit*.25)] + explore[:round(limit*.15)]
            chosen.extend(t for t in ranked if t not in chosen and len(chosen)<limit)
            ranked = sorted(chosen, key=ranked.index)
        prior = next((m for m in previous or [] if m["name"] == name and m["period"] == str(period)), None)
        if prior and not repeat:
            order = {sid: i for i, sid in enumerate(prior["ids"])}
            ranked.sort(key=lambda t: order.get(t["id"], 1000))
        ids = [t["id"] for t in ranked[:limit]]
        if ids and (split or not any(set(ids) == set(m["ids"]) for m in mixes)):
            used.update(ids)
            mixes.append(dict(name=name, description=desc, period=str(period), ids=ids,
                              updated=prior["updated"] if prior and prior["ids"] == ids else str(today)))

    add("Discover Weekly", "New to you · Mondays", [t for t in pool if not known(t)], period=monday)
    add("Release Radar", "Recent releases · Fridays", [t for t in pool if t.get("released") and
        str(today-timedelta(days=28)) <= t["released"] <= str(today)], period=friday)
    add("On Repeat", "Most played in the last 30 days", [t for t in pool if profile.plays[t["id"]] > 1], repeat=True)
    if any(known(t) for t in pool):
        add("Daily Mix", "Your favourites and new discoveries · Daily", pool, 50, split=True)
    for kind, name in profile.sources():
        exact = [t for t in pool if key(t.get(kind)) == key(name)]
        related = [t for t in pool if key(t.get("related")) == key(name) and t not in exact]
        if exact:
            add(name + " Mix", kind.title() + " favourites & discoveries", exact + related[:min(5, len(related)//2)])
    return mixes
