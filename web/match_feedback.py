"""Explicit recording reports. There is deliberately no public listing route."""
from hashlib import sha256
from typing import Literal
import httpx
from fastapi import APIRouter, HTTPException, Request, Response
from pydantic import BaseModel, ConfigDict, Field
from listening_stats import bearer, verified_account, stats_connection

router = APIRouter()


class Feedback(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    title: str = Field(min_length=1, max_length=300)
    artist: str = Field(max_length=300)
    video: str = Field(pattern=r"^[A-Za-z0-9_-]{11}$")
    platform: Literal["windows", "android", "web"]


@router.post("/api/match-feedback")
async def report(body: Feedback, request: Request, response: Response):
    response.headers["Cache-Control"] = "private, no-store"
    auth = bearer(request)
    async with httpx.AsyncClient(timeout=8, follow_redirects=False) as client:
        identity = await verified_account(auth, client)
        origin, headers = stats_connection()
        reporter = sha256(("vibefy-feedback-v1:" + identity).encode()).hexdigest()
        fields = {"p_" + key: value for key, value in body.model_dump().items()}
        try:
            result = await client.post(origin + "/rest/v1/rpc/report_vibefy_match",
                                       headers=headers, json={**fields, "p_reporter": reporter})
            result.raise_for_status()
            if result.json() is not True:
                raise HTTPException(429, "Daily report limit reached.")
        except (httpx.HTTPError, ValueError):
            raise HTTPException(503, "Report not saved.") from None
    return {"saved": True}
