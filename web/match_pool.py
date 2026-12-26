"""Bounded shared catalogue. Only server-ranked public metadata can enter the pool."""
import hashlib
import json
import logging
import re
import time
from functools import lru_cache

import httpx
from fastapi import HTTPException
from listening_stats import stats_connection
from services import recording_score

log = logging.getLogger("uvicorn.error")


@lru_cache(maxsize=1)
def _client():
    return httpx.Client(timeout=.45, follow_redirects=False, limits=httpx.Limits(max_connections=4))


def _rpc(name, payload):
    try:
        origin, headers = stats_connection()
        response = _client().post(origin + "/rest/v1/rpc/" + name, headers=headers, json=payload)
        if response.is_success:
            return response.json()
    except (HTTPException, httpx.HTTPError, ValueError):
        pass
    return None


def identity(source):
    parts = [source.get(k, "").strip().casefold() for k in ("title", "artist", "primary_artist")]
    if parts[2] == parts[1]:
        parts[2] = ""
    parts.extend([round(source.get("duration") or 0), source.get("explicit")])
    return hashlib.sha256(json.dumps(parts).encode()).hexdigest()


def remember(key, rows):
    if rows:
        _rpc("save_vibefy_recordings", {"k": key, "items": rows})


def resolve(song, search, background, cache):
    source = song.model_dump(exclude={"candidates"})
    key = identity(source)
    rejected = set(song.rejected)
    # A manual metadata refresh may keep its original when no alternative exists.
    # Failed or explicitly reported recordings are always in song.rejected.
    started = time.perf_counter()

    def load():
        snapshot = _rpc("read_vibefy_recordings", {"k": key, "t": song.title, "a": song.artist}) or {}
        bad = rejected.union(snapshot.get("avoid") or [])

        def valid(rows):
            result = []
            seen = set(bad)
            for row in rows:
                try:
                    if row["id"] in seen or not re.fullmatch(r"[a-zA-Z0-9_-]{11}", row["id"]):
                        continue
                    if recording_score(source, row) < (.9 if result else .7):
                        continue
                except (KeyError, TypeError, ValueError, AttributeError):
                    continue
                result.append(row)
                seen.add(row["id"])
                if len(result) == 3:
                    break
            return result

        saved = valid(snapshot.get("items") or [])
        if saved and (not song.refresh or song.previous in rejected):
            return saved, "shared"
        rows = valid(search(song, pool=True, avoided=bad))
        if rows and not song.refresh and not rejected and snapshot:
            background.add_task(remember, key, rows)
        return rows, "catalogue"

    if song.refresh or rejected:
        rows, stage = load()
    else:
        rows, stage = cache(("pool-v2", key), 300, load, cache_if=lambda result: bool(result[0]))
    elapsed = round(1000 * (time.perf_counter() - started))
    log.info("match_v2 source=%s candidates=%d ms=%d", stage, len(rows), elapsed)
    if not rows:
        return None
    return dict(rows[0], alternatives=[r["id"] for r in rows[1:]], options=rows[1:], matchMs=elapsed)
