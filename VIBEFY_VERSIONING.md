# Vibefy releases

Current source version: **0.4.145**. The imported Spotifast base was 0.14.2.

0.4.145 — Restore missing song artwork in personalized playlists and retire automatic artist mixes.

0.4.144 — One Daily Mix, cover recovery, crossfade handoff and playback diagnostics. Android 0.2.41.

0.4.143 — Playback recovery for imported playlists.

0.4.142 — Mod creator guide, local preview and community review on GitHub.

0.4.141 — Windows playback recovery, parallel fallback metadata and privacy-safe failure categories.

0.4.140 — Smart Queue, audio preparation, live EQ transitions, playback quality and Wrapped. Android 0.2.40.

0.4.139 — Faster fallback searches, improved SoundCloud coverage and desktop dependency fixes.

0.4.138 — Combined search, source icons and public SoundCloud playlist import. Android 0.2.39.

0.4.137 — Drag Home cards and playlists directly. Refresh listening stats across devices on the same account. Isolate radio tablet input and stop the standalone radio on game exit without raising its volume.

0.4.136: Faster recording lookups, verified fallback recordings and shared match feedback. Customizable Home, cover colors and monthly and yearly listening stats. Android 0.2.38.

0.4.135: Align Home panels and place Listening stats before Accounts. Android 0.2.37 uses the shared web layout.

0.4.134: Equal-power crossfade and stable track normalization. Android 0.2.37.

0.4.133: Match feedback, inline listening stats and personalized playlists on Home. Android 0.2.36.

0.4.132: Reworked JuiceVault spectrum, gradients, Neon and 16 to 128 bars on Windows.

0.4.131: Four JuiceVault visualizers and Vibefy Radio 0.2.2 for Windows.

0.4.130: Made For You mixes use the standard playlist page on Windows, web and Android 0.2.35.

0.4.129: Install radio into the selected Bogdy engine version, including custom libraries.

0.4.128: Accept the standard VIctoryBogdy mods directory even when the launcher executable is elsewhere.

0.4.127: Resolve the launcher mods directory on clean installations and distinguish a copied radio from a live connection.

0.4.126: Windows Mods catalogue cards for both radio stations, with a shared offline game plugin installer and folder chooser. Radio 0.2.1 adds volume keys and suspends playback on Escape or focus loss.

0.4.125: Windows game radio controller, separate Vibefy and JuiceVault Cuts options in Mods, and protection against duplicate Play requests while loading.

0.4.115: Account-specific Made For You mixes, private listening controls, public playlist search, album metadata and Connect improvements. Android version: 0.2.23.

0.4.114: Return playback to the sole remaining Vibefy Connect device when leaving Android, clarify device controls, and process transfers while Windows is in the tray. Android version: 0.2.22.

0.4.112: Faster and steadier Vibefy Connect updates, shared public artwork, Android streaming priority and Google authorization in the YouTube account menu. Android version: 0.2.21.

0.4.111: Automatically join Vibefy Connect on Windows, Android and web with the same Google account. Keep Jam invitations together, preserve the active audio output until transfer, and repair the Windows integration suite. Android version: 0.2.20.

0.4.105: Reserve the full desktop volume track beside playback controls, including with Track Peek enabled. Skip idle visualizer work and reduce repeated playlist and lyric processing during playback.

For each future user-requested functional update, increment the Vibefy patch version once, update Cargo.toml and the root package in Cargo.lock, and record the changes here. Do not auto-update this fork from the Spotifast release feed.

0.4.4: About and Mods credits, clearer buttons, cache management and 2 GB advisory, performance improvements.

0.4.54: Optional Windows Spotify browser connection beside public playlist import. Select account playlists and Liked Songs, import complete metadata snapshots sequentially and optionally save unlisted YouTube copies after the local batch. Reuses the existing WebView2 host with isolated profiles, fixed resources and validated track additions and protected local session storage. No developer Client ID or new runtime dependencies. Opt-in additions-only background checks and confirmed writes use a separate durable outbox. Unofficial web-session access remains subject to Spotify changes and rate limits.

0.4.5: Shopping cart beside Search opens the optional Mods catalogue with a performance advisory.

0.4.6: Optional native mod catalogue, cats and rainbow progress, live fullscreen visualizers, public SoundCloud playback, local YouTube playlist imports, direct LAN/VPN Listen Together, and Vibefy support link.

0.4.7: Original Nyan PNG frames and Cat Jam animation at track-tempo speed; fullscreen visualizer selector and per-visualizer settings; generated build files cleaned after installation.

0.4.8: Responsive, ordered Mods catalogue without categories; YouTube imports saved automatically on Home; all library playlists shown in the virtualized Home grid; complete sequential Liked Songs loading and partial-cache continuation.

0.4.9: Saved YouTube/source playlists use the shared Spotify playlist hero, artwork tint, large playback controls, filtering/sorting and native track table with covers and durations. Original imports retain compatibility; new imports preserve playlist cover/owner metadata. Source view playback retains video identity, repeated entries and the displayed order.

0.4.10: Installed WaveLink adds SoundCloud search beside the main search, with an independent query/results page. Spotify search starts after 180 ms, reuses eight complete queries for two minutes per account session, and reserves transport capacity for search/track metadata. Playback reuses inspected yt-dlp metadata, shares in-flight preparation with prefetch, cancels superseded work and avoids reading whole cached files just to check prefetch eligibility.

0.4.11: Correct cache accounting/cleanup under Windows MSIX file virtualization while rejecting linked roots and child junctions. Search shows loaded account metadata immediately, requests music first and auxiliary categories on demand, caches music independently, returns promptly on rate limits, and bounds search network work to eight seconds.

0.4.12: Main search moves to public YouTube Music, with category filters, native browse/continuation, exact source playback and Save on Home. Imported playlists progressively acquire confidently matched 600 px music artwork while retaining source IDs, order and timing. Primary uploader thumbnails replace numbered frame selection.

0.4.13: Strict audio-only search, generic Search label, prominent artist/top-result cards and shelves, cached Spotify artwork assist, native browse pagination fix, complete Mods catalogue including built-in lyrics, optional native Track Peek, removed obsolete external preset renderer and media/build support.

0.4.14: Built-in Listen Together replaces Listening Activity; compact top-left lyrics information; edge-anchored Cat Jam with persistent size control and 90% default; removed custom skin catalogue/import controls; branded Vibefy classic mini player.

0.4.15: Public Vibefy project and website preparation, dedicated Windows installer, and GitHub HTTPS updates bound to release asset size and SHA-256 digests. Mobile web capabilities are documented separately from native desktop features.

0.4.16: Desktop presentation-only website, phone-specific player, optional read-only Spotify PKCE integration awaiting publisher configuration/approval, browser adaptations of Nyan Cat, Oneko, Cat Jam and Track Peek. No new Windows installer for this web-only update.

0.4.17: Website uses an isolated desktop demo screenshot, factual copy and visible project/mod credits, including the Spotifast mini-player origin. Native source-track menus offer Spotify recording search, ranked suggestions and user-confirmed playlist insertion.

0.4.18: Profile-menu GitHub update checks open the verified installer flow; square artwork in Spotify recording choices; undersized framework-restored windows recover the saved main size without changing the mini player.

0.4.19: Bounded similarity replaces exact cleaned-title equality for Spotify-to-YouTube playback; exact matches rank higher, with artist/version/duration and sequel guards preserved. Settings show the actual automatic AAC/M4A format in place of inactive legacy bitrate buttons.

0.4.20: Shared immutable lyrics for rendering and sync settings; recycled visualizer buffers and history only for Vivy; removed unused constants; full release LTO and stronger installer compression, with all source helpers and sync models retained.

0.4.21: Native lossless background AAC/MP4 cache compaction; process search/inspection responses as they arrive for fully verified catalogue playback; skip identical recording-index writes. No new runtime executable, bitrate reduction or changed artist/version/duration rules.

0.4.22: Plain lyrics no longer stop synchronized-provider lookup; plain Spotify lyrics can fall back to timed LRCLIB entries, and timed More Lyrics results replace plain text. Pre-fix plain caches are rechecked once; new plain caches and misses expire after six hours. Existing word timing, credits and plain-text fallback are retained.

0.4.23: Bundle Mozilla HTTPS trust roots alongside native OS roots; retry OAuth connection-establishment failures once without replaying sent grants; provide redacted certificate/DNS/proxy/timeout diagnostics. Document unsigned installer/SmartScreen limits; no code-signing identity is configured.

0.4.24: Account-scoped durable Spotify playlist additions retry explicit rate limits in the background, preserving Retry-After across restarts and suppressing duplicate pending clicks. Uncertain writes are not automatically replayed; authorization and quota errors remain visible.

0.4.25: YouTube Music browser-session import, protected local session storage, private/saved Music playlist reading and Home snapshots without Google OAuth. Optional JuiceVault browser handoff, public playlists and direct archive playback. Independent music-account entry points; Spotify remains separate.

0.4.26: Opt-in account-paired Spotify → private YouTube Music playlist copies, cached recording matches and manual review, durable dual-destination song additions, source snapshot checks, interrupted-write reconciliation and one linked playlist on Home. LEOPARD rollback backup preserves the complete 0.4.25 source and installer outside the repository.

0.4.27: New YouTube Music playlist copies are unlisted, with clear link-access wording. Existing private copies retain their visibility and recovery markers.

0.4.28: Direct Connect YouTube button below Spotify and on Home; official Google browser sign-in with PKCE and protected refresh tokens; YouTube Data API playlist reading and unlisted copying with single-write recovery. Browser-header import removed from the connection UI; existing stored sessions remain readable.

0.4.29: Independent Windows first-party YouTube sign-in window with a dedicated WebView2 profile, same-origin authenticated requests and local session removal. Direct Connect YouTube no longer opens the Google Cloud OAuth/testing flow. Native Spotify, playback and unlisted-copy journals remain in place; existing stored OAuth connections remain readable. No YTubic application code is incorporated.

0.4.30: Fix the confirmed post-2FA block of accounts.google.ro by accepting exact Google regional domains from the official supported_domains list, with hostname boundary checks. Keep bounded host/status-only local navigation diagnostics, explicit blocked-redirect errors and the canonical Music return URL. Remove the speculative cookie-based handoff recovery; Google controls the full authentication sequence.

0.4.31: Ordered Spotify then YouTube setup with matching centered account buttons, playlist selection, transfer progress and an explicit not-recommended skip. Account-paired setup state and selection survive restarts. Match before creating new copies; upload confirmed recordings progressively and reuse existing copies and complete source snapshots. Home exposes the connected YouTube library separately and deduplicates linked copies; Settings retains account/transfer controls rather than a second library list.

0.4.32: Dedicated playlist-selection gallery with cached artwork, searchable selectable cards and persistent visible actions. Separate transfer screen with confirmed-song progress, per-playlist status, service cooldowns and selection editing; remove collapsible onboarding menus.

0.4.33: Home shelves ordered Linked, Spotify, YouTube and optional JuiceVault. JuiceVault mod beside WaveLink includes title-ranked archive search, protected account sessions, username/password login and public/private library access. Remove linked/review dropdowns from Settings. Additional exact-video YouTube Music plain-lyrics fallback; timed sources remain preferred.

0.4.34: Durable linked-playlist renaming, stricter artist identity for lyrics with metadata cleanup and bounded exact lookups, concurrent More Lyrics fallback, and shared YouTube recording cache across linked and Spotify tracks.

0.4.35: Handle audio-engine completion while YouTube is connected and Spotify verification is pending. Prevent the restored-session startup race that discarded the engine and left playback stuck in Connecting.

0.4.36: Artist discography without related-artist shelves, navigable cached Music pages, one contextual fullscreen control, queue alongside lyrics/visualizers, compact appearance presets and visualizer controls. Preserve upstream credits and compatibility identifiers.

0.4.37: Separate lyrics and visualizer buttons, permanent Track Peek neighbours with artwork and reserved shuffle next track, removal of proxy controls and manual/system proxy routing. Existing saved proxy options are ignored; native HTTP, yt-dlp and YouTube sign-in use direct connections.

0.4.38: Hidden playlists at the bottom of Home with account-scoped local visibility and restore actions. Removes the Home top-song shelf and its background request. Playlist context menus expose supported service actions. Visualizers open inside the current window; fullscreen remains a separate control.

0.4.39: Removes the Recommended for you Home shelf, its preference, data state, request/response handling and unused Spotify API endpoint wrapper.

0.4.40: Track Peek cards are capped at 180 logical pixels and sit beside the transport controls instead of stretching across the player.

0.4.40 also fixes immediate playlist removal and stale library responses, and updates the Vibefy installer introduction while retaining upstream license notices.

0.4.41: Optional verified mod packages loaded in-process after restart; aligned mod catalogue and separate settings; removed JuiceVault browser sign-in button; collection reload no longer truncates at 30; installer version validation. Windows signing remains unavailable.

0.4.42: Fix audio-worker runtime shutdown, clear stale network-wait state on reconnect, preserve optimistic queue selection, restore encoded local-track labels safely, distinguish same-name Cast devices, and redact untrusted OAuth redirect paths. Repair obsolete unit-test fixtures for the current native queue, search, account setup and interface.

0.4.43: Continue the queue past unavailable recordings with a three-failure limit; distinguish source connectivity and rate-limit errors; invalidate pending playback work during shutdown.

0.4.44: Optional SoundVisualizer package with 12 adapted 2D effects, bounded visual history and clipping; Cloudflare Jam shared by desktop and mobile web with link/code invitations; audio-edition checks for censored recordings, faster confirmed official-audio selection and hydrated queued tracks; durable linked deletion and owned YouTube playlist deletion.

0.4.45: Built-in native Vivy, Backmusic and SoundVisualizer with all 16 effects in one top-level selector. Remove visualizer packages from Mods and nested style dropdowns; preserve existing per-provider settings. Persist last-song metadata, position and exact playlist occurrence for paused restoration without a network lookup.

0.4.46: Album covers in all 16 native visualizers, a shared cover toggle, source/thumbnail artwork fallback, and spatial multi-colour lines, bars and particles with brightness preserved.

0.4.47: Center covers consistently across all 16 effects and derive line/bar/particle gradients from the playing artwork palette, independently of interface accent preferences. Reuse existing cached background artwork analysis.

0.4.48: Optional account connections and guest playback; native Home playlist imports, editable local Vibefy playlists, metadata-only file backups and opt-in account-scoped unlisted YouTube backups with interrupted-write reconciliation. Remove mandatory account/transfer onboarding and the redundant playlist-import mod. Migrate existing local collections without removing old files or linked account journals.

0.4.49: Remove the Linked shelf and retired cross-platform transfer actor, commands, queues and review state. Recover existing local transfer snapshots once as independent playlists, retaining original files. Spotify operations and explicit YouTube backups remain separate.

0.4.50: Remove the redundant YouTube import button from Home. Connected YouTube playlists still open from their existing shelf. Provide bounded build-artifact cleanup for development disk use.

0.4.51: Remove Spotify connection controls and automatic Spotify grant restoration. Import public Spotify playlists anonymously from their public web data, with validated sequential pagination and complete-list checks. YouTube connections and local playlists remain available.

0.4.52: Redesigned playlist dialogs; versioned metadata-only guest backups with non-destructive restore and legacy-file compatibility; explicit search submission/history; public artist browsing without Spotify authentication and artist headers; native local/YouTube library with working source filters, sort and grid/list, removal of the podcast-only saved queue.

0.4.53: Clear square YouTube backup checkbox with a larger target, contrasting outline and accent-colored checked state.
Web companion for 0.4.53: explicit /web and /phone routes; presentation homepage, local playlist editing and backups, public Spotify/YouTube imports, optional Google account integration, browser-compatible mods and artist pages. Browser playback uses official source players and keeps its documented limits.

0.4.55: Read authenticated Spotify library and playlist metadata from the rendered first-party web player instead of issuing extra Web API GETs. Complete positioned snapshots preserve repeats and reject missing rows. Private-library import does not require Premium or a developer Client ID. Spotify searches and writes retain their service cooldowns.

0.4.56: Restore verified Spotify connection on startup independently from library availability; preserve connection and saved lists on transient read errors. Spotify playlists and Liked Songs have their own Home shelf below Vibefy, with bounded recovery when the rendered library count changes during loading. Read the desktop page layout and reject empty loading placeholders.

0.4.57: Freeze paused playback and lyrics clocks; reject stale decoder updates, preserve replacement commands and stop on audio errors. Bound stalled device queues, stop idle audio workers on drop, and prefetch the actual next shuffle/manual/repeat selection. Coalesce small position updates instead of repeatedly copying entire playlists. Move recording cache I/O off the async runtime and release metadata locks before disk writes.

0.4.58: Improve built-in visualizer band mapping, preserve paused frames, reset audio history on track changes and add smoothing, motion speed, detail, cover size and album/theme colours with bounded settings menus. Bring the browser playlist view closer to desktop with a searchable library sidebar, large playlist header, album/duration columns, filtering/sorting, context menus, navigation and transport controls. Refresh the offline shell while preserving existing browser libraries and optional mods.

0.4.59: Web-only interface update. Reuse native Lucide/Spotifast SVGs throughout navigation, playlist actions, transport, lyrics and queue controls. Match native soft buttons, toolbar, Home backup actions and persistent desktop transport, with seek and source-player volume. Connect YouTube directly from Home or the toolbar, request read access once and automatically load selectable playlists. Restore retry controls on popup/load failure and timeout; keep writes a separate permission. Existing guest libraries are preserved. Desktop installation remains 0.4.58; no native installer rebuild is needed.

0.4.60: Web-only Mods catalogue redesign, platform-specific import forms without a provider selector, one toolbar YouTube connection entry and removal of the synthetic Liked Songs collection. Existing saved metadata and backups are preserved. Desktop installation remains 0.4.58.

0.4.61: Web-only YouTube account explanation shown before Google consent: verification pending, invited test-account limit, actual read/write permission scope, password/token handling and optional guest use. The toolbar opens the explanation; only Continue to Google requests access. No Google configuration or desktop binary changes.

0.4.62: Web source searches beside the main search, visible JuiceVault account controls, aligned mod cards and separate Cat Jam settings, appearance/playback preferences, explicit site-data reset with backup warning, lightweight reduced-motion-aware transitions and YouTube account playlists only on Home. Jam uses the working Vercel invitation address and same-origin entry point.

0.4.63: Repair web Jam actions after icon replacement, retain the connection indicator, bound connection attempts and show joined/waiting states. Notify browser and desktop listeners when a participant joins.

0.4.64: Engine-driven background Jam timing, validated shared queue/seek controls, public JuiceVault Jam support, draggable application-only host status overlay, mobile controls and refreshed browser lyrics. YouTube remains official visible playback; direct audio sources play without video.

0.4.65: Full-site browser Jam workspace, shared seek controls, public track artwork in Jam, confirmed lyrics availability, native JuiceVault Genius Quick Lyrics adaptation, centered invitation menus and a compact application-only host monitor.

0.4.66: Track Peek follows the engine shuffle reservation and actual manual queue. Browser Jam uses a single playback surface, an integrated shared queue and local volume/mute controls.

0.4.67: Explicit shared Jam play/pause, optimistic seek protected from stale snapshots, no redundant jump field, consistent host status reopening, bounded JuiceVault catalogue/account adapter on Cloudflare, artist-aware catalogue queries without aggressive result rejection, and visible-bar/browser-modal fixes for Nyan Cat and Cat Jam.

0.4.68: Simplified lyrics settings to Background and Lyrics, visible style choices, user-saved appearances, independent animated backgrounds and correct blur transitions. Removed source/API and local analysis controls from the lyrics interface.

0.4.69: Five additional palette backgrounds, two reactive to local audio; shared background controls and saved styles for visualizers; complete removal of Backmusic effects with safe preference migration.

0.4.70: Simpler background and visualizer appearance controls, compact Customize window, optional advanced controls, and migration of removed background styles.

0.4.71: Channel-only YouTube search, exact-name result ranking and verified metadata for More Lyrics fallback. Clear missing-lyrics message.

0.4.72: Music clips are searchable and playable through strict audio-only streams. Retired snapshot recovery no longer runs automatically; recovered playlists move to Hidden playlists without deletion.

0.4.73: Allocation-free visualizer audio windows and native input buffers, borrowed Track Peek neighbours, and preallocated animated background meshes. Same audio samples, frame pacing and visual detail.

0.4.74: Opt-in QR playlist sharing with bounded metadata snapshots, protected owner credentials, read-only phone copies, conditional refreshes and revocable links. No music files are uploaded.

0.4.75: Retire WaveLink from the desktop Mods catalogue and migrate its old enabled state without resetting account or playlist data. Phone web UI removes Cat Jam, fixes Nyan positioning and seek previews, embeds transport glyphs, and adds a verified More Lyrics fallback.

0.4.76: Resume incomplete YouTube playlist copies, verify uncertain additions before retrying, recognize YouTube audio substitutions, accept equivalent studio reissues and display unmatched songs honestly. Web saves reuse their existing YouTube playlist instead of creating duplicates.

0.4.77: Manual saves recover confirmed removed YouTube copies; background sync never recreates them. Existing copies receive missing songs only, preserving YouTube additions and order. Visible save progress and web copy existence checks.

0.4.78: Remove redundant Find songs and local-status chips from playlist controls. Mobile 0.2.8 adds local in-app QR camera scanning, explicit camera permissions and simpler phone-only navigation/library controls.

0.4.79: Explicit additions-only Sync Spotify playlist action for connected desktop accounts; browser public-playlist sync with cached Spotify identities and opt-in periodic checks, excluded from native phone apps.

0.4.80: Suspend inactive account WebViews after two seconds, close them after fifteen seconds, and stop idle account-thread timer wakeups. Add foreground-only phone discovery and confirmed pairing from Playback devices using the existing Jam relay. Browser/mobile mods avoid idle snapshots, and synced lyrics update row styling only when the active line changes.

0.4.81: Phone QR shares use the desktop playback recording matcher, prefer the recording already played on desktop, and carry the confirmed video ID without audio. Redesigned the desktop QR card with a Vibefy badge and high error correction.

0.4.82: Publish phone QR shares before resolving uncached recordings, then update the same link in the background.

0.4.83: Use a dedicated Android App Link for playlist QR codes. Previous QR links still open in the web player.

0.4.84: Add the optional Unreleased World artist directory and recent tracks catalogue with source links.

0.4.85: Browse Unreleased World artist profiles, eras and tracklists inside Vibefy.

0.4.86: Reorder the active shuffle queue, preview searches after typing, match playlist songs in parallel, edit playlist covers, and save authorized audio offline after a size estimate. Windows Discord Rich Presence supports Vibefy's registered Application ID.

0.4.87: Fix a desktop startup hang in the search field so the shuffled queue controls can load.

0.4.88: Refresh the open queue as soon as the local player reports a new shuffle order.
0.4.89: Drag upcoming tracks to a new queue position with or without shuffle.
0.4.90: Show account-scoped desktop listening stats, improve YouTube playlist matching, and shorten live search to 1.5 seconds.
0.4.91: Keep listening-stat labels and values readable at narrow modal widths.
0.4.92: Link desktop listening statistics to the same YouTube profile on web and mobile.
0.4.93: Automatically sync listening statistics after signing in with Google.
0.4.94: Reduce account browser idle work and batch web playlist rendering during imports.
0.4.95: Remove six SoundVisualizer modes and migrate saved selections to Bars.
0.4.96: Rank music searches with artist, album, edition and available view counts.
0.4.97: Verify search edition labels, prefer album recordings, and fill missing album credits.

0.4.98: Search reuses matching album covers instead of video stills. Native playback can decode fast-start YouTube Music audio during transfer and reuse previously cached verified recordings.

0.4.99: Redesigned the shared mobile player and loading states. Home and Search lift above the mini-player during playback. Added touch gestures, a first-use guide, grouped settings and desktop colour themes on phones.
On handheld screens the search keyboard temporarily hides the player controls. In landscape the cover sits beside the transport buttons.

0.4.100: Home groups music accounts and listening stats beside playlist actions, or above them on phones.

0.4.101: Compact Home cards, dedicated platform libraries and redesigned listening statistics.

0.4.102: Remove playlist songs from supported editable sources and show compact browser action menus.

0.4.103: Verify playback signal and retry silent recordings. Select YouTube playlist imports, fix backup and delete actions, share up to 4,000 tracks by QR, simplify Spotify to public link import, preserve Android playback artwork, and reorder songs locally and on editable YouTube playlists.

0.4.104: Consistent playlist and listening stats dialogs with platform icons, phone transport controls, and a confirmed local profile reset.

0.4.106: Compact account actions and content-sized menu headers, a mobile queue popup with swipe removal, and a return-to-current-line control for lyrics.

0.4.107: Show both desktop Home card titles in full, wrapping when space is limited.

0.4.108: Personal Liked Songs with automatic YouTube playlist backup and account recovery.
