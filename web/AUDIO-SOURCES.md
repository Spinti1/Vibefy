# Audio sources and playlist transfer

## SoundCloud search and playback

All and Songs search YouTube and SoundCloud concurrently. Results appear as each provider responds. Each recording has a source logo. Playing a result uses the selected recording without automatic source switching.

Under Accounts & Imports, paste a public https://soundcloud.com/artist/sets/playlist URL. The desktop and web clients need the same /api/import/soundcloud endpoint. Deploy the web server before distributing clients. The endpoint accepts up to 500 entries, preserves their original order and repetitions, and skips unavailable tracks. Shortened and private links are unsupported.

On Windows the Rust client uses the existing catalogue helper (yt-dlp) for public results and the native Vibefy queue for playback. It does not open a SoundCloud WebView or preload additional SoundCloud results. Other features such as signing in can still use WebView2. Playback depends on availability and access to the recording.

Web and mobile use the dedicated metadata endpoint and the embedded SoundCloud player. Background playback can be limited when a browser suspends the page.

## Spotify playlists

Only public playlist links are accepted. Vibefy imports playlist metadata and uses its existing matching pipeline. No Spotify account, app registration or Spotify authorization callback is needed.
