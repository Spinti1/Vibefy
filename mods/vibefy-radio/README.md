# Vibefy gta 6 radio & JuiceWrld_Vault gta 6 radio · 0.4.14

## Installation

Close the game. Run `Vibefy_gta_6_radio-0.4.14-Setup.exe` or `JuiceWrld_Vault_gta_6_radio-0.4.14-Setup.exe` and click Install / Update. VIctory by Bogdy follows the active version. For another installation, browse to the game folder or drop it on the window. Run Setup again after switching versions.

For a manual install, copy the shared `VibefyRadio` folder and either or both station files (`Vibefy_Radio.asi`, `JuiceVault_Cuts_Radio.asi`) into the engine mods folder. Remove legacy vi_radio.asi before updating. Vodka, VIctory and similar engines require ASI loading and a compatible game build. ViceHook is not bundled.

## Radio tablet

Requires ViceHook with the pixel texture API (tested SDK target 0.16.0). Select a station on the wheel. Each ASI works independently with the shared player. Close the game before adding or removing either station. In a vehicle, tap T to open or close the tablet. Use Up and Down for volume while open. Opening it does not resume paused audio. Click Search and type an artist or track. Choose a song to play from that position in the search results. Next and Previous follow the active queue. Escape returns to playlists. Use - for previous and = for next outside search. JuiceWrld_Vault gta 6 radio always shuffles. On Vibefy gta 6 radio, open a playlist and select a track to start it. Settings controls live playback and the read-only local desktop library link. Click a queue row to play it, or use the plus icon to move it to the front. Use the progress bar to seek. The clock switches between pause and estimated live progress while away.

Use the tablet for playback controls. Alt-Tab keeps the radio playing when the station remains active. Alt-F4 requests a pause. The dedicated radio player stays attenuated outside the game, including during shutdown. If you cancel the exit, press Play to resume.

The mod starts its own VibefyRadio.exe process. When linked, it checks for local playlist changes and refreshes the library in the background. Radio favorites, volume, queue source and playback position are local to the radio. Online tracks require internet. Desktop playback and login are not required. The Windows output and game mixer still apply. The ASI centers the tablet at native resolution and draws it through the ViceHook overlay. Tablet frames and controls are exchanged locally. The player runs offscreen. While the tablet is visible, the mod also uses ViceHook's per-frame control API to suppress camera, weapon and radio inputs mapped from the mouse. On VIctory and Bogdy with a dedicated native mouse window, the tablet also filters camera movement on that game thread while foreground and freshly drawn. It leaves launcher bindings and raw mouse registration untouched. Older hosts without this API use ViceHook's standard pointer blocking.

## Build

Build the Windows spotifast target in release mode. Package the executable as VibefyRadio/VibefyRadio.exe with yt-dlp.exe alongside it. The game component uses the pinned upstream project under the included MIT license.

    git clone --branch v0.3.3-rc.1 --depth 1 https://github.com/c4k3ss/GTA-VI-Spotify-Radio.git upstream-radio
    node mods/vibefy-radio/prepare.cjs upstream-radio radio-build
    cd radio-build/asi
    cargo +1.100.1 test --release --locked --lib
    cargo +1.100.1 build --release --locked
