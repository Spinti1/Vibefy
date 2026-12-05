# Background audio: Safari Home Screen and Brave

Investigation: 22 November 2026. Physical iPhone lock-screen testing was not available in this environment. Browser unit tests cannot establish background playback on a real device.

## What Brave actually provides

Brave documents background streaming in its built-in Playlist feature. Its iOS `PlayerModel.swift` uses AVKit, configures and activates an `AVAudioSession` with the playback category, and owns native remote controls and queue state. `PlaylistMediaStreamer.swift` resolves playable assets through a native web loader and checks `AVURLAsset` playability. This is browser application functionality, not an API granted to any website installed from that browser. This finding concerns Playlist specifically; it does not imply every Brave YouTube tab uses this same route.

- [Brave Playlist documentation](https://support.brave.app/hc/en-us/articles/360060768611-How-do-I-use-Brave-Playlist)
- [Brave native player](https://github.com/brave/brave-core/blob/master/ios/brave-ios/Sources/PlaylistUI/PlayerModel.swift)
- [Brave media resolver](https://github.com/brave/brave-core/blob/master/ios/brave-ios/Sources/Playlist/PlaylistMediaStreamer.swift)
- [Apple native background playback configuration](https://developer.apple.com/documentation/avfoundation/configuring-your-app-for-media-playback)

No Brave source was copied into Vibefy.

## Safari is not categorically unable to play background audio

WebKit's historical Home Screen audio issue was marked as a duplicate of a fixed platform bug. A more recent Safari 26 bug report describes frozen media and silent audio after interruptions, and reports that setting `navigator.audioSession.type = 'playback'` at page load prevented that reproduction. The latter is a reporter's finding, not proof that it fixes Vibefy's embedded YouTube player.

- [Historical Home Screen issue](https://bugs.webkit.org/show_bug.cgi?id=198277)
- [Fixed WebKit platform change](https://bugs.webkit.org/show_bug.cgi?id=232909)
- [Recent interruption report](https://bugs.webkit.org/show_bug.cgi?id=323022)
- [Audio Session specification](https://w3c.github.io/audio-session/)

Vibefy now requests the playback category during initialization, before the first media start, and reapplies it on direct audio play. Unsupported/rejected APIs are ignored safely. Native Android retains its own session. This introduces no background polling, forced resume, silent tracks, or microphone permission.

## Current Vibefy routes

| Route | Owns audio playback | Background status |
| --- | --- | --- |
| Safari/PWA YouTube | Cross-origin YouTube iframe | Unresolved; Vibefy cannot control the provider's internal media element |
| Safari/PWA direct audio | Existing HTML audio element | Correct playback category and Media Session controls; requires physical device tests |
| Android 0.2.11 | Native Media3 service | Implemented native queue and notification controls; not a Safari solution |

On 22 November, the public Vercel audio endpoint returned 502 without delivering audio; the runtime log identified YouTube's bot sign-in challenge. The experimental flag was removed afterwards. Moving the same extractor to another datacenter is not evidence that the source will work there. No user account cookies were uploaded for extraction.

## Recommended route for the requested cross-browser PWA

Use the existing HTML audio element with a real audio-only HTTPS stream, byte ranges for seek/resume, accurate media type and Media Session metadata/actions. For Safari, use a compatible audio codec/container such as AAC in M4A or supported audio-only HLS. Keep the same element mounted while navigating. Resolve the next queue item ahead of time in a bounded metadata cache where possible; test actual transitions while locked because background JavaScript execution is not guaranteed. Do not depend on UI timers, service workers, wake locks or a hidden video as the audio engine.

The missing component is a dependable, authorized source of playable audio URLs, with delivery that works from the user's phone. Vercel's current YouTube extraction route does not meet that requirement. A separate streaming service must demonstrate source access and successful byte-range delivery before it is enabled. It should stream in bounded chunks without persistent music storage, validate source hosts and IDs, rate-limit access, and renew expired source URLs. A native iOS player is another technical route, but would require native app distribution; it does not repair the user's Safari installation.

Acceptance requires real-device checks in Safari tab, Home Screen standalone, and other target browsers: start from a user gesture, lock for several minutes, advance to the next song while locked, pause/resume and seek from lock-screen controls, handle a call/audio interruption and reconnect after a network change. Test direct audio separately from YouTube to distinguish browser failures from source delivery failures. Do not claim full background support until the source path and these cases pass.

## Separate Cloudflare service test

A temporary, separate Worker was deployed on 22 November with a fixed public recording and three requests per minute per client. It accepted no arbitrary URLs, user cookies or credentials and did not change the production Jam Worker or browser player.

- The ordinary public watch response reported `OK`, with four audio format descriptions, but zero direct audio URLs. Metadata success was not playback success.
- A bounded audio-only SABR test using `googlevideo` 5.0.1 reached the media host, which returned HTTP 403. No usable audio sample was obtained. No proof-of-origin token minting or challenge workaround was added.
- A separate check of the protocol used by the existing NewPipe-based native resolver returned `LOGIN_REQUIRED` and zero audio formats from the hosting environment. No account credentials were supplied to continue past that response.

The first SABR test omitted complete decoding of the URL's `n` parameter with the matching YouTube player. Its 403 therefore did not establish that source hosting alone was the cause. No PWA switch was enabled. The temporary Worker was removed after the investigation; its failed routes are not advertised as a playback service. A working source-delivery path remains the prerequisite for Safari background playback.

## Decoded SABR follow-up

The matching player decoder now runs successfully inside QuickJS with a 16 MiB
memory limit, a one-second execution deadline, and no host account/network APIs.
The decoder and audio request were repeated on the desktop network: the bounded
probe obtained 324,487 bytes of fragmented MP4. ffprobe identified AAC, 44.1 kHz,
stereo and no video stream. This validates a real audio sample, not a full song,
seek support or locked-screen queue transitions. The equivalent Cloudflare probe
returned LOGIN_REQUIRED before streaming, so deploying that Worker would not fix
the current public PWA.

The separate [audio source prototype](../audio-service/README.md) retains the
working resolver and bounded in-memory probe without adding dependencies to the
desktop, APK or browser bundles. It is not an active public service. Production
still needs verified hosting source access, HTTPS delivery, bounded buffering and
seekable transport, followed by physical Safari/Home Screen acceptance checks.
No account cookies, rotating proxies or permanent music storage were introduced.

## Oracle hosting and full-recording limitation

The free Oracle ARM instance was provisioned and its Node probe ran successfully
on 22 November 2026. All three resolver unit tests passed, but the ordinary watch,
NewPipe-protocol and YouTube Music source probes returned `LOGIN_REQUIRED` with
no playable audio. No public streaming endpoint was enabled and production
playback was not switched to this instance.

The desktop's earlier 324,487-byte sample also reported StreamProtectionStatus 2.
The upstream [BgUtils documentation](https://github.com/LuanRT/BgUtils#readme)
describes this as an initial allowance of roughly 1–2 MB before a valid player
proof token is needed. The sample therefore does not demonstrate uninterrupted
playback even on the desktop network. A successful test must exceed that initial
allowance and verify a complete recording before integration.

An anonymous player-attestation probe initially required specific authorization
after automatic approval review rejected execution. The user then explicitly
approved this test. It ran on the existing Oracle instance without account cookies
or additional paid services. Native Canvas support was installed only in the
research directory. A cross-realm Function/Uint8Array compatibility error between
JSDOM and Node was corrected without fabricating signals or changing the provider
response. A player proof token was generated, but the WEB, MWEB and YTMUSIC
requests still returned `LOGIN_REQUIRED`, with zero audio formats and no SABR URL.
Thus token generation did not establish source access. No public audio endpoint
was enabled and the production player remains unchanged.

The actual desktop extractor path was then checked using the official ARM
yt-dlp 2026.10.26 executable with proxy disabled, the desktop AAC/M4A-only format
selector and bounded inspection. It also returned the bot sign-in restriction.
A separate bounded resolver pool passed five focused tests; thirty concurrent
same-recording requests share one operation. Its server probe returned the same
restriction. This verifies admission/deduplication behavior, not simultaneous
audio playback capacity. See the prototype README for limits and bandwidth
estimates. No product dependency, public route or user account was changed.

### Authorized authenticated-session test

After explicit user authorization, a test Google account was signed in on the
Oracle host using Ubuntu's sandboxed Chromium. The user authorized CAPTCHA
completion and approved Google's phone confirmation. The browser password-save
prompt was declined; no password was placed in scripts or shell commands.
The private server profile was read by yt-dlp's cookie importer for the approved
YouTube test only. Session values were not printed, copied into the repository,
or exposed through a public service.

The authenticated extractor obtained AAC audio-only metadata for the 187-second
public recording. This was metadata access, not playable audio: the media host
returned HTTP 403 with zero audio bytes. After a separate, explicit approval,
bgutil-ytdlp-pot-provider 2.0.2 was built from its upstream release and bound to
127.0.0.1:4416. Both plugin discovery and a GVS token-generation request were
confirmed. The selected source URL contained a proof token, but the media host
still returned 403. Direct extraction/download, bypassing JSON handoff between
processes, produced the same result. Official yt-dlp nightly 2026.11.21.232659,
verified against its release SHA256, also returned 403; no JS challenge failure
was reported. The Safari/HLS client did not offer an eligible audio-only format
in this test. No video fallback, recompression or production route was enabled.

These results do not establish a capacity for shared-account playback or Safari
background support. The account remains signed in for authorized testing; its
credentials must not be published or packaged. The local token-provider process
was stopped after the investigation to avoid idle resource use.

### Upstream diagnosis and remaining choices

The yt-dlp maintainers' [known issues](https://github.com/yt-dlp/yt-dlp/issues/3766)
classify the exact logged-out bot sign-in error as an IP block, and explicitly
say that a PO-token provider does not fix an already blocked IP. This supports
the source-access diagnosis, rather than a title-filter or audio-decoder fault.
The [EJS setup guide](https://github.com/yt-dlp/yt-dlp/wiki/EJS) requires explicit
`--js-runtimes node` when using Node. A further bounded Oracle check enabled
the installed Node runtime; the same bot sign-in error persisted.

The [YouTube extractor guide](https://github.com/yt-dlp/yt-dlp/wiki/Extractors)
warns that authenticated extraction can result in account suspension and states
that OAuth is not supported for this extraction route. Playlist Google OAuth
therefore cannot be presented as a source-access fix. No user's cookies should
be uploaded or shared across listeners as an unannounced workaround.

An alternative to investigate is an explicitly opted-in, private desktop audio
relay using a computer/network where full audio access has first been verified.
It would require that computer to stay powered and connected, a secure transport
and pairing, buffering/seek support and real-device testing. It is not implemented
and is not yet a solution for a public twenty-to-thirty-user deployment. Another
hosting address would also require a source test before any migration; neither
a change of provider nor a PO-token provider guarantees access.

## Direct audio handoff correction

The user confirmed that one JuiceVault track remains audible with the iPhone locked, but the next track appeared to progress silently. The direct audio transition previously paused the element, removed its source, called `load()` with no source, then set the next source and called `load()` again. JuiceVault now assigns its next URL and calls `play()` synchronously before UI work, retaining the same audio element without the empty-source reset. A normal zero-position start no longer seeks back to zero after metadata arrives. Pausing while metadata loads also updates the pending intent, so metadata cannot undo the user's pause.

Late play failures from a superseded source are ignored. Browser Media Session reports direct audio as playing only after the media `playing` event, and reports paused while buffering. Position updates now call `navigator.mediaSession.setPositionState` on the correct object. No silent keep-alive audio, microphone access, extra download, automatic foreground restart, or background polling was introduced. The behavioral tests verify transition ordering, pending pause, old promise rejection isolation, and lock-screen state/position publication. A repeated physical iPhone queue test is still required; these changes do not solve the separate YouTube source-access limitation.
