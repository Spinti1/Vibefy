"""Private listening statistics. Only Google supplies the account identifier."""
import os
import re
from collections import OrderedDict
from hashlib import sha256
from time import monotonic
from uuid import UUID

import httpx
from fastapi import APIRouter, HTTPException, Request, Response
from pydantic import BaseModel, Field, ValidationError
from urllib.parse import unquote

router = APIRouter(prefix="/api/listening-stats")
verified_tokens = OrderedDict()


class ListeningSample(BaseModel):
    id: UUID
    play_id: UUID
    track_id: str = Field(min_length=1, max_length=200)
    track: str = Field(min_length=1, max_length=300)
    artist: str = Field(max_length=300)
    playlist_id: str = Field(max_length=200)
    playlist: str = Field(max_length=200)
    seconds: int = Field(ge=1, le=60)


class DevicePair(BaseModel):
    device: str = Field(pattern=r"^[0-9a-f]{64}$")
    channel: str = Field(min_length=2, max_length=150)


class Counter(BaseModel):
    label: str = Field(max_length=300)
    milliseconds: int = Field(ge=0, le=10**13)
    plays: int = Field(ge=0, le=10**8)


class Month(BaseModel):
    milliseconds: int = Field(ge=0, le=10**13)
    plays: int = Field(ge=0, le=10**8)


class Snapshot(BaseModel):
    months: dict[str, Month] = Field(default_factory=dict, max_length=1200)
    milliseconds: int = Field(ge=0, le=10**13)
    plays: int = Field(ge=0, le=10**8)
    tracks: dict[str, Counter] = Field(max_length=15000)
    playlists: dict[str, Counter] = Field(max_length=15000)
    artists: dict[str, Counter] = Field(max_length=15000)


async def youtube_account(client, header, expected_channel=None):
    # Cache only a short-lived fingerprint and Google's stable account ID.
    key = sha256(header.encode()).digest()
    now = monotonic()
    cached = verified_tokens.get(key)
    if not expected_channel and cached and cached[0] > now:
        verified_tokens.move_to_end(key)
        return cached[1]
    credentials = {"Authorization": header}
    account = await client.get("https://openidconnect.googleapis.com/v1/userinfo",
                               headers=credentials)
    if account.status_code == 429 or account.status_code >= 500:
        raise HTTPException(503, "Google account verification is temporarily unavailable.")
    identity = account.json().get("sub") if account.status_code == 200 else None
    if not isinstance(identity, str) or not 1 <= len(identity) <= 128:
        raise HTTPException(401, "Reconnect YouTube to enable listening stats.")
    channels = await client.get("https://www.googleapis.com/youtube/v3/channels",
                                headers=credentials,
                                params={"part": "id,snippet" if expected_channel else "id", "mine": "true"})
    if channels.status_code == 429 or channels.status_code >= 500:
        raise HTTPException(503, "YouTube verification is temporarily unavailable.")
    if not channels.is_success:
        raise HTTPException(401, "Connect YouTube with playlist access to see listening stats.")
    if expected_channel:
        rows = channels.json().get("items") or []
        channel_ids = {row["id"] for row in rows if isinstance(row, dict) and isinstance(row.get("id"), str)}
        handles = {unquote(str((row.get("snippet") or {}).get("customUrl", ""))).casefold()
                   for row in rows if isinstance(row, dict)}
        expected = expected_channel.casefold() if expected_channel.startswith("@") else expected_channel
        match = expected in (handles if expected.startswith("@") else channel_ids)
        if not match and expected.startswith("@") and channel_ids:
            resolved = await client.get("https://www.googleapis.com/youtube/v3/channels",
                                        headers=credentials, params={"part": "id", "forHandle": expected})
            if resolved.status_code == 429 or resolved.status_code >= 500:
                raise HTTPException(503, "YouTube verification is temporarily unavailable.")
            match = resolved.is_success and any(
                row.get("id") in channel_ids for row in resolved.json().get("items", []) if isinstance(row, dict)
            )
        if not match:
            raise HTTPException(403, "Choose the same YouTube channel that is connected in Vibefy Desktop.")
    verified_tokens[key] = (now + 120, identity)
    verified_tokens.move_to_end(key)
    if len(verified_tokens) > 512:
        verified_tokens.popitem(last=False)
    return identity


def stats_connection():
    origin = os.getenv("VIBEFY_STATS_SUPABASE_URL", "").rstrip("/")
    secret = os.getenv("VIBEFY_STATS_SUPABASE_KEY", "")
    if not origin.startswith("https://") or not secret:
        raise HTTPException(503, "Listening stats are unavailable right now.")
    headers = {"apikey": secret}
    if not secret.startswith("sb_secret_"):
        headers["Authorization"] = "Bearer " + secret
    return origin, headers


async def taste_revision(client, owner):
    # Only the verified Google subject may be used here.
    origin, headers = stats_connection()
    try:
        response = await client.get(origin + "/rest/v1/vibefy_taste", headers=headers,
                                    params={"owner": "eq." + owner, "select": "rev,month,bytes_sent", "limit": 1})
        response.raise_for_status()
        rows = response.json()
    except (httpx.HTTPError, ValueError):
        raise HTTPException(503, "Recommendations could not be refreshed.") from None
    return rows[0] if rows else None


async def stats_store(client, operation, body, sample=False):
    origin, headers = stats_connection()
    if sample:
        headers["Prefer"] = "resolution=ignore-duplicates,return=minimal"
    try:
        response = await client.post(origin + "/rest/v1/" + operation, json=body, headers=headers)
        if response.is_success:
            return response.json() if response.content else {"ok": True}
    except (httpx.RequestError, ValueError):
        pass
    raise HTTPException(503, "Listening stats are temporarily unavailable.")


def bearer(request):
    header = request.headers.get("authorization", "")
    if not header.startswith("Bearer ") or not 8 < len(header) < 8200:
        raise HTTPException(401, "Connect YouTube to see your listening stats.")
    return header


async def verified_account(header, client, channel=None):
    try:
        return await youtube_account(client, header, channel)
    except (httpx.RequestError, ValueError):
        raise HTTPException(503, "Google account verification is temporarily unavailable.") from None


async def database(request, operation, sample=None):
    header = bearer(request)
    async with httpx.AsyncClient(timeout=8, follow_redirects=False) as client:
        identity = await verified_account(header, client)
        body = {"owner": identity, **sample.model_dump(mode="json")} if sample else {"account": identity}
        return await stats_store(client, operation, body, sample is not None)


@router.get("")
async def stats(request: Request, response: Response):
    response.headers["Cache-Control"] = "private, no-store"
    return await database(request, "rpc/vibefy_listening_totals")


@router.post("")
async def log_sample(request: Request, sample: ListeningSample):
    return await database(request, "vibefy_listening_samples?on_conflict=owner,id", sample)


@router.post("/device")
async def pair_device(request: Request, pair: DevicePair, response: Response):
    response.headers["Cache-Control"] = "private, no-store"
    header = bearer(request)
    async with httpx.AsyncClient(timeout=8, follow_redirects=False) as client:
        owner = await verified_account(header, client, pair.channel)
        paired = await stats_store(client, "rpc/vibefy_pair_listening_device",
                                   {"account": owner, "fingerprint": pair.device})
    if paired is not True:
        raise HTTPException(409, "This device is already linked to a different account.")
    return {"ok": True}


def device_fingerprint(request):
    auth = request.headers.get("authorization", "")
    if not re.fullmatch(r"VibefyDevice [0-9a-f]{64}", auth):
        raise HTTPException(401, "This device is not linked.")
    return sha256(auth.removeprefix("VibefyDevice ").encode("ascii")).hexdigest()


async def device_totals(fingerprint, snapshot=None):
    async with httpx.AsyncClient(timeout=12, follow_redirects=False) as client:
        totals = await stats_store(client, "rpc/vibefy_sync_listening_device",
                                   {"fingerprint": fingerprint, "snapshot": snapshot})
    if totals is None:
        raise HTTPException(401, "This device is not linked.")
    return totals


@router.get("/device")
async def read_device(request: Request, response: Response):
    response.headers["Cache-Control"] = "private, no-store"
    return await device_totals(device_fingerprint(request))


@router.put("/device")
async def sync_device(request: Request, response: Response):
    response.headers["Cache-Control"] = "private, no-store"
    fingerprint = device_fingerprint(request)
    body = bytearray()
    async for chunk in request.stream():
        if len(body) + len(chunk) > 2_500_000:
            raise HTTPException(413, "The listening history exceeds the sync limit.")
        body.extend(chunk)
    try:
        snapshot = Snapshot.model_validate_json(body)
        if (any(not re.fullmatch(r"[0-9]{4}-(0[1-9]|1[0-2])", key) for key in snapshot.months)
                or sum(m.milliseconds for m in snapshot.months.values()) > snapshot.milliseconds
                or sum(m.plays for m in snapshot.months.values()) > snapshot.plays):
            raise ValueError()
        if any(not 1 <= len(key) <= 240 for items in (snapshot.tracks, snapshot.playlists, snapshot.artists)
               for key in items):
            raise ValueError()
    except (ValidationError, ValueError):
        raise HTTPException(400, "Invalid listening statistics.") from None
    return await device_totals(fingerprint, snapshot.model_dump(exclude_unset=True))
