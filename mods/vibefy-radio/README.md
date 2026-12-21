# Vibefy Radio 0.2.2 for Windows x64

An optional native radio station for VIctory (game build 1.0.2.1). Uses the existing Vibefy Windows desktop player, Windows media controls and per-process audio on Windows 11. Only install it in a compatible offline game setup that already supports ASI plugins. This is native code running inside the game. Keep it out of the Vibefy WebAssembly mods directory.

## Install

On Windows with Vibefy 0.4.129 or later, close the game and open **Mods**. Choose **Install for game** on either radio card. For VIctory AMD by Bogdy, first select an installed version in the launcher. Vibefy resolves the version from launcher/config.json and looks in install_dir first, then launcher/versions. Confirm the mods directory beside the selected victory-amd.exe. Repeat installation after changing engine versions. Use Change folder to choose a version manually. A portable launcher folder containing victory-amd.exe or victory.exe also works. Confirm the displayed path. The mods folder is created if missing. The game data directory is separate. Use **Check radio** after loading a save to distinguish an installed file from an active connection. The stations share one plugin. The installer skips identical copies and leaves different plugins untouched. Move a different vi_radio.asi out of the mods folder before installing the new one. The bundled plugin is the Windows x64 artifact from Vibefy Radio 0.2.2, SHA-256 `ba2c7b4d743a55da0fdefc03cd7a3af7d61e1dfc23ca4290ea2e3e95b5d97f4e`.

### Standalone ZIP

1. Close the game normally. Extract the complete ZIP into its own folder.
2. For the standard VIctoryBogdy layout run **Install-VibefyRadio.ps1** with PowerShell. The installer backs up supported originals and Vibefy Radio 0.1.0 or 0.2.0 outside the mods folder. For a portable launcher, pass -LauncherFolder "D:\Path\To\VIctory" to the script. Keep only one radio plugin installed.
3. Use **Vibefy for Windows 0.4.125** with local output. In Mods enable Vibefy Radio for your current queue and JuiceVault Cuts Radio for shuffled Cut Files. They can be enabled independently. Both are available by default with the bridge installed. Start a track, pause it and leave Vibefy open. End any Jam first.
4. Start VIctory. The desktop switches to a connection panel when the game reports its radio ready. Select **Vibefy** on the radio wheel. The two stations share one wheel slot. While the wheel is visible, the controller uses the song and artist lines. Leave the station to pause. The app unlocks on disconnect. Use **Disconnect for this game session** to take back control early. To reconnect use **Mods → Reconnect**.

| Action | Keyboard | Hold D-pad left, then press |
|---|---|---|
| Open / close controller | Hold 8 | LB / L1 |
| Switch station | Hold 8, choose with 7 or 9, tap 8 | Y / Triangle |
| Previous / menu left | 7 | X / Square |
| Play or pause / select | Tap 8 | A / Cross |
| Next / menu right | 9 | B / Circle |

Manual pause stays in effect through brief mixer interruptions. Leaving the station or switching Radio Off cancels playback immediately. The local radio log records mode changes without track names.

Press - or = to lower or raise radio volume by 5% (also NumPad minus and plus). Escape and focus loss suspend active radio playback. Return to the game and tap 8 on the station to resume. Use the number row or NumPad with Num Lock on. The wheel's second line shows the current bindings and changes when you open the menu.

Switching back from Cuts restores the original queue, shuffle order and playback position. The local bridge exchanges short-lived status and control messages under the user's LocalAppData folder. It sends no account details or media files over the network. The public Cuts catalogue and music playback still need internet access.

The station reads the track and artist from Windows and shows the album cover when available. It uses local Windows process audio capture and temporarily lowers the player's direct audio while the game plays it. A local volume guard restores the previous mixer level on exit. No Spotify login or separate Vibefy password is required. Audio sent to a different device via Vibefy Connect is not available on this PC.

Optional settings in **vibefy_radio.toml** next to the ASI, one per line:

    album_art = true
    controller_skip = true
    world_radios = false

**album_art = false** keeps the Vibefy logo on the wheel. The original Spotify updater and Spotify-specific UI, file scanning and settings access are disabled.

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
