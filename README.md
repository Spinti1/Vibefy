# Vibefy

A desktop music player with YouTube libraries, public Spotify playlist imports, lyrics and optional mods.
Built in Rust, based on [Spotifast](https://github.com/crmne/spotifast).

[Download for Windows](https://github.com/Spinti1/Vibefy/releases/latest) · [Website](https://usevibefy.online) · [Report a bug](https://github.com/Spinti1/Vibefy/issues) · [Credits](CREDITS.md)

![Vibefy desktop with a demo account and sample playlists](web/public/assets/desktop-player.png)

*Demo library from an earlier build; the current layout may differ. Sample artwork: [Lorem Picsum](https://picsum.photos/).*

## Features

- **Library:** local Vibefy playlists, optional YouTube connection and public Spotify imports by link. On Windows, Connect Spotify opens a separate Spotify browser session to select account playlists and Liked Songs, with optional unlisted YouTube copies and additions-only background refresh. Confirmed songs can also be added to editable Spotify playlists. Export/import metadata backups without storing audio.
- **Vibefy Connect and Jam:** sign in with the same Google account to auto-sync your player and queue between devices. Choose the playback device to transfer audio. Use a Jam invitation to listen with other people.
- **Playback:** search results appear after 1.5 seconds of inactivity or immediately on submit. Includes artist pages, queue controls and a ten-band equalizer.
- **Lyrics:** synchronized or plain lyrics from available providers, with background controls.
- **Visualizers:** 14 built-in effects from Vivy and SoundVisualizer. Adjust audio response, smoothing, motion, detail, album colours and cover size in the player.
- **Mods:** optional cats, Track Peek and additional music sources. Install from the in-app catalogue and reload.
- **Listen Together:** desktop and mobile web sessions through Cloudflare, using an invitation link or code.
- **Updates:** check GitHub releases from the profile menu, with size and SHA-256 verification.

## Mini player

![Vibefy mini player showing a demo track](web/public/assets/mini-player.png)

The classic mini player comes from **Spotifast**, with Vibefy branding and redesigned colours.

## Install

Download the **Windows x64 Setup** from [Releases](https://github.com/Spinti1/Vibefy/releases/latest). Windows 10/11 and Microsoft Edge WebView2 Runtime are required for YouTube sign-in.

**The installer is unsigned.** Windows SmartScreen may display a warning.

Service limits still apply. Matching songs and lyric timing are not guaranteed for every recording. Optional mods can use more system resources. Playlist copies on YouTube are **unlisted**: anyone with the link can view them.

Spotify imports read the signed-in web player rather than issuing extra Web API library requests. Browser imports are an unofficial integration and can stop working if Spotify changes or restricts its web player. No developer Client ID is required. Imports leave Spotify unchanged; adding songs there is a separate explicit action. Service rate limits still apply.

The [mobile web player](https://usevibefy.online/app) is a separate beta with fewer features. [Details](web/README.md).

## Build

Use the repository's pinned Rust toolchain:

```sh
cargo build --release --locked -j 2
```

The internal build name remains `spotifast`; Windows releases ship as `vibefy.exe`. [Packaging](packaging/vibefy) · [Mod packages](mods/README.md)

Windows Discord Rich Presence uses the Discord desktop client. Set `VIBEFY_DISCORD_APP_ID` to the public Application ID registered for Vibefy before launching or building. The activity shows the current song, artist and a button to the Vibefy repository, and clears when playback pauses.

## Credits

Vibefy by **Spinti**, based on **Spotifast by Carmine Paolino and contributors**. Lyrics and mods adapt community projects including Spicy Lyrics, More Lyrics and Spicetify extensions.

[Full credits](CREDITS.md) · [Third-party notices](THIRD_PARTY_LICENSES.txt) · [MIT license](LICENSE) · [Support](https://buymeacoffee.com/spinti)

Not affiliated with Spotify, YouTube or Spicetify. Third-party assets retain their original licenses.

Lyrics appearance: Background and Lyrics settings offer visible style choices. Save a named style to keep both together, select it to restore it, or delete it. Existing names are replaced when saved again. Background choices include Aurora, Fluid, Orbit, Beat Glow and Beat Waves. The two Beat styles respond to local audio. Visualizers have a compact Customize window with Visualizer and Background tabs and independent active settings, with the same saved-style library. Advanced controls and saved styles open on demand. Animated backgrounds respect system reduced-motion preferences and render at no more than 60 FPS.

Search includes a dedicated YouTube channels filter. Exact channel names rank first; opening a channel browses its public uploads. Metadata-based lyrics fallbacks require matching title and artist; unavailable lyrics are reported clearly.

Music published as clips is searchable in All and Songs and plays through native audio-only streams. Search considers titles, artists, albums and available view counts, with labels for different recordings. Retired playlist snapshots are no longer imported automatically. Previously restored snapshots are kept under Hidden playlists and can be shown again.
