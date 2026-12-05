# Experimental audio source service

Separate Node 22+ backend research component. Not bundled into the desktop app,
APK or PWA; not an active public audio service. It is not a completed Safari fix.

`npm ci --ignore-scripts`, `npm test`, `npm run probe`.

For a disposable hosting source-access check, build from this directory:

```sh
docker build -t vibefy-audio-probe .
docker run --rm --read-only --memory=512m --cpus=1 --pids-limit=64 vibefy-audio-probe
```

The container runs the bounded probe once and exits. It exposes no port and is
not an HTTP player service. Its build context explicitly excludes all account
files, music, app data and other repository directories. Docker execution on a
remote VM has not yet been verified; the Node source probe was verified locally.
Run it on the intended free instance before developing/deploying public delivery.
Keep the account within its free resource allocation; a successful probe does not
guarantee continuous source access or capacity for multiple listeners.

The public recording resolver matches the watch page's player version, decodes
the SABR URL inside memory/time-limited QuickJS, and requests only AAC/MP4 audio.
It never accepts Google cookies, account tokens or arbitrary source URLs.
The probe consumes a small sample in memory and closes the source. No music is
stored permanently or transcoded. The caller of `openAudio()` must call `close()`
on completion/disconnect and enforce total bytes, concurrency and request limits.

On 22 November 2026, the desktop-network probe produced an AAC stereo 44.1 kHz
sample with no video, verified by ffprobe. The equivalent Cloudflare source request
returned LOGIN_REQUIRED before streaming. Decoder success is not source access.
Do not rotate proxies or upload user cookies to continue past that response.

The free Oracle ARM hosting probe was also executed: all three unit tests passed,
but watch, native-protocol and YouTube Music requests returned LOGIN_REQUIRED.
No public endpoint was enabled. The earlier desktop sample had protection status
2, which upstream documents as a limited initial allowance; it is not evidence
of full-recording playback. After explicit user approval, a separate anonymous
player-attestation test generated a proof token on Oracle, but WEB, MWEB and
YTMUSIC still returned LOGIN_REQUIRED with no audio formats or SABR URL. The
token did not resolve source access. Additional test dependencies remain confined
to the server research directory; the product bundles were not changed.

Before enabling public playback: verify source access on the intended hosting;
provide a bounded HTTPS delivery endpoint with abuse limits and codec validation;
implement tested seekable delivery (e.g. audio-only HLS) rather than pretending
SABR segments have ordinary file byte ranges; verify complete recordings,
disconnect cancellation, and queue transitions while a physical iPhone is locked.
The prototype only verifies a sample and does not establish any of these outcomes.

Dependencies are pinned and remain separately installed. googlevideo (LuanRT),
YouTube.js (LuanRT and contributors), and quickjs-emscripten (Just Jake and
contributors) are MIT-licensed; retain their distributed notices when packaging.
No source from the AGPL SABR-to-DASH proof of concept was copied.

## Desktop extractor and simultaneous requests

`desktop-source.mjs` is a second, separate research path using the official
yt-dlp executable, as the PC engine does. It accepts a validated YouTube ID only,
disables proxies/config files, bounds inspection to 30 seconds and 2 MiB of JSON,
and uses exactly `src/player.rs::YOUTUBE_AUDIO_FORMAT`. The selected format must
contain AAC/M4A audio and no video or DRM. Music videos remain eligible sources
when they provide that audio-only format. No transcoding or quality downgrade
is introduced. The source URL is retained in memory only and never printed.

The cloud resolver preserves the recording ID selected by the application; it
does not run a new, less strict title search or substitute a censored recording.
For future metadata-only searches, retain the desktop title/artist/duration,
edition and explicit/clean checks from `recording_match.rs`. Those matching
functions have not been independently ported into this prototype.

`resolver-pool.mjs` caps extraction at two processes and sixteen distinct queued
jobs. Concurrent requests for the same ID share one operation. Successful
metadata lives for sixty seconds, failures for fifteen seconds, with at most
128 entries. No persistent audio cache or per-user extraction process is added.
These are extraction limits, not a claim that only two people can listen or
that thirty distinct audio streams have passed a load test.

Focused checks: `node --test audio-service/resolver-pool.test.mjs` from the
repository root. Five tests cover thirty-listener deduplication, concurrency and
queue saturation/recovery, failure suppression/redaction/expiry, bounded cache,
desktop-format parity and argument injection rejection. The Oracle probe of
thirty same-ID requests also shared one operation, but the official ARM yt-dlp
2026.10.26 executable returned the bot sign-in restriction. Its SHA256 was
verified against the upstream release checksum. No playable audio was delivered,
so throughput, seek, full recordings and Safari lock-screen use remain untested.

For scale planning only, thirty listeners at 128 kbit/s require about 3.84 Mbit/s
of audio egress, or 1.73 GB per hour, before protocol overhead. At 192 kbit/s the
figures become 5.76 Mbit/s and 2.59 GB/hour. Actual load depends on source bitrate,
distinct recordings, retries and buffering; these are arithmetic estimates,
not measured service capacity. Do not enable production delivery until source
access succeeds and the delivery path is implemented and load-tested.
