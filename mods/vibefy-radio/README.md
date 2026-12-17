# Vibefy Radio 0.1.0 for Windows x64

An optional native radio station for VIctory (game build 1.0.2.1). Uses the existing Vibefy Windows desktop player, Windows media controls and per-process audio on Windows 11. Only install it in a compatible offline game setup that already supports ASI plugins. This is native code running inside the game. Keep it out of the Vibefy WebAssembly mods directory.

## Install

1. Close the game normally. Extract the complete ZIP into its own folder.
2. For the standard VIctoryBogdy layout run **Install-VibefyRadio.ps1** with PowerShell. It verifies the plugin and backs up the original vi_radio 0.3.3-rc.1 outside the mods folder before replacing it. The original settings remain intact. If you have another layout, move your existing vi_radio.asi out of the game's mods folder and copy this package's vi_radio.asi there. Keep only one radio plugin enabled.
3. In Vibefy for Windows, select this PC as the playback device. Start a track, then pause it so the media session is ready. Keep Vibefy open.
4. Launch the game and tune to **Vibefy** on the radio wheel. The station uses your Vibefy queue. Switching away normally pauses it. Use the keyboard media keys or hold D-pad left and press B for next or X for previous (Circle or Square on DualSense).

The station reads the track and artist from Windows and shows the album cover when available. It uses local Windows process audio capture and temporarily lowers the player's direct audio while the game plays it. A local volume guard restores the previous mixer level on exit. No Spotify login or separate Vibefy password is required. Audio sent to a different device via Vibefy Connect is not available on this PC.

Optional settings in **vibefy_radio.toml** next to the ASI, one per line:

    album_art = true
    pause_on_start = true
    controller_skip = true
    world_radios = false

Use **pause_on_start = false** to leave music already playing at startup alone. **album_art = false** keeps the Vibefy logo on the wheel. The original Spotify updater and Spotify-specific UI, file scanning and settings access are disabled.

## Restore

Close the game. With the same extracted package, run `.\Install-VibefyRadio.ps1 -Restore` in PowerShell. This only restores a verified backup made by the installer. For a first install with no previous radio, remove the new vi_radio.asi while the game is closed.

## Source and verification

Adapted from [c4k3ss/VI Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio/tree/v0.3.3-rc.1) under the MIT license. The pinned upstream revision is 17096259ac697cc7c70a593338808de05835f330. See LICENSE-vi_radio.txt. No game files are included.

From the Vibefy repository root with Git, Node.js, Rust 1.100.1 MSVC and the MSVC build tools, use fresh directories:

    git clone --branch v0.3.3-rc.1 --depth 1 https://github.com/c4k3ss/GTA-VI-Spotify-Radio.git upstream-radio
    node mods/vibefy-radio/prepare.cjs upstream-radio radio-build
    cd radio-build/asi
    cargo +1.100.1 test --release --locked --lib
    cargo +1.100.1 run --release --locked --example check
    cargo +1.100.1 build --release --locked

The example checks for an active Vibefy media session without modifying playback. The release library vi_radio.dll is distributed as vi_radio.asi with a SHA-256 file. This package has its own version and does not replace the Vibefy desktop installer.
