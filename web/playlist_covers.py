"""Private playlist index and unguessable, read-only artwork links for QR recipients."""
import base64
import binascii
import io
import json
import re
import secrets

import httpx
from fastapi import APIRouter, HTTPException, Request, Response
from PIL import Image, ImageOps
from starlette.concurrency import run_in_threadpool
from listening_stats import bearer, verified_account, stats_connection

router = APIRouter(prefix="/api/playlist-covers")
ORIGIN = "https://vibefy-neon.vercel.app/api/playlist-covers/"
KEY = re.compile(r"(?:youtube|spotify|local|shared):[A-Za-z0-9_-]{1,180}|likes")


def thumbnail(raw):
    try:
        with Image.open(io.BytesIO(raw), formats=("JPEG", "PNG", "WEBP")) as img:
            if max(img.size) > 1024 or getattr(img, "is_animated", False):
                raise ValueError()
            square = ImageOps.fit(ImageOps.exif_transpose(img).convert("RGB"), (384, 384))
            square.info.clear()
            for quality in (87, 75, 58, 40):
                buf = io.BytesIO()
                square.save(buf, "JPEG", quality=quality, optimize=True)
                if buf.tell() <= 65536:
                    return base64.b64encode(buf.getvalue()).decode("ascii")
    except (OSError, ValueError, Image.DecompressionBombError, SyntaxError):
        pass
    raise HTTPException(422, "Choose a valid, smaller playlist image.")


async def store(client, method="GET", **kwargs):
    origin, headers = stats_connection()
    try:
        response = await client.request(method, origin + "/rest/v1/vibefy_covers",
                                        headers=headers, **kwargs)
        response.raise_for_status()
        return response.json() if response.content else []
    except (ValueError, httpx.HTTPError):
        raise HTTPException(503, "Cover sync is unavailable. Try again later.") from None


@router.get("/{code}")
async def artwork(code: str):
    if not re.fullmatch("[0-9a-f]{48}", code):
        raise HTTPException(404)
    async with httpx.AsyncClient(timeout=10) as client:
        rows = await store(client, params={"code": "eq." + code, "select": "jpeg", "limit": 1})
    if not rows:
        raise HTTPException(404)
    return Response(base64.b64decode(rows[0]["jpeg"]), media_type="image/jpeg",
                    headers={"Cache-Control": "public, max-age=86400, s-maxage=604800",
                             "X-Content-Type-Options": "nosniff", "Access-Control-Allow-Origin": "*"})


@router.post("")
async def covers(request: Request, response: Response):
    response.headers["Cache-Control"] = "private, no-store"
    auth = bearer(request)
    raw = bytearray()
    async for chunk in request.stream():
        if len(raw) + len(chunk) > 370000:
            raise HTTPException(413, "Image too large.")
        raw.extend(chunk)
    try:
        body = json.loads(raw)
    except (ValueError, RecursionError):
        raise HTTPException(400, "Invalid cover request.") from None
    if not isinstance(body, dict):
        raise HTTPException(400)
    async with httpx.AsyncClient(timeout=12) as client:
        owner = await verified_account(auth, client)
        params = {"owner": "eq." + owner, "select": "playlist,code,remote"}
        rows = await store(client, params=params)
        if "bind" in body:
            source, remote = body["bind"], body.get("remote")
            if not isinstance(source, str) or not KEY.fullmatch(source) or not isinstance(remote, str) or not re.fullmatch(r"youtube:[A-Za-z0-9_-]{1,160}", remote):
                raise HTTPException(400)
            if any(r["playlist"] == source and r.get("remote") != remote for r in rows) and not any(
                    remote in (r["playlist"], r.get("remote")) for r in rows):
                await store(client, "PATCH", params={"owner": "eq."+owner, "playlist": "eq."+source},
                            json={"remote": remote})
        elif body:
            key = body.get("playlist")
            if not isinstance(key, str) or not KEY.fullmatch(key) or "image" not in body:
                raise HTTPException(400, "Invalid playlist.")
            key = next((r["playlist"] for r in rows if r.get("remote") == key), key)
            remote = next((r.get("remote") for r in rows if r["playlist"] == key), None)
            if body["image"] is None:
                await store(client, "DELETE", params={"owner": "eq."+owner, "playlist": "eq."+key})
            else:
                try:
                    image = base64.b64decode(body["image"], validate=True)
                except (ValueError, TypeError, binascii.Error):
                    raise HTTPException(422, "Invalid image.") from None
                jpeg = await run_in_threadpool(thumbnail, image)
                origin, headers = stats_connection()
                headers["Prefer"] = "resolution=merge-duplicates,return=minimal"
                try:
                    result = await client.post(origin+"/rest/v1/vibefy_covers", headers=headers,
                        json={"owner": owner, "playlist": key, "remote": remote, "code": secrets.token_hex(24), "jpeg": jpeg})
                    result.raise_for_status()
                except httpx.HTTPError:
                    raise HTTPException(503, "Could not save this cover. Check the cover limit.") from None
        if body:
            rows = await store(client, params=params)
    return {key: ORIGIN + row["code"] for row in rows
            for key in (row["playlist"], row.get("remote")) if key}
