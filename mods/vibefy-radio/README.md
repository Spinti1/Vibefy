# Vibefy Radio 0.4.10 • Windows x64

## Installation

Close the game. Extract the whole ZIP. Run Install-VibefyRadio.ps1 with the VIctory launcher folder, or copy vi_radio.asi and the entire VibefyRadio directory into the selected game version's mods folder. Back up any other radio plugin first. Never run two radio plugins at once. The installation script preserves recognized previous versions. Use -Restore to restore the previous plugin.

## Radio tablet

Requires ViceHook with the pixel texture API (tested SDK target 0.16.0). Select Vibefy on the radio wheel. In a vehicle, tap Left once to open the tablet and again to close it. On a controller, hold D-pad Left. You can also hold 8 for the tablet and release to close. Opening it does not resume paused audio. Click Search and type an artist or track. Choose a song to play from that position in the search results. Next and Previous follow the active queue. Escape returns to playlists. JV Cuts switches stations. Settings controls live playback and the read-only local desktop library link. Click a queue row to play it, or use the plus icon to move it to the front. Use the progress bar to seek. The clock switches between pause and estimated live progress while away.

7, 8 and 9 control previous, play/pause and next. Minus and equals control radio volume independently. After Escape, playback resumes when the selected station is active again. A manual pause or leaving the game still requires 8 to resume.

The mod starts its own VibefyRadio.exe process. When linked, it checks for local playlist changes and refreshes the library in the background. Radio favorites, volume, queue source and playback position are local to the radio. Online tracks require internet. Desktop playback and login are not required. The Windows output and game mixer still apply. The ASI centers the tablet at native resolution and draws it through the ViceHook overlay. Only tablet pixels and pointer actions within the panel are shared locally. The player runs offscreen. A captured mouse can limit pointer interaction.

## Build

Build the Windows spotifast target in release mode. Package the executable as VibefyRadio/VibefyRadio.exe with yt-dlp.exe alongside it. The game component uses the pinned upstream project under the included MIT license.

    git clone --branch v0.3.3-rc.1 --depth 1 https://github.com/c4k3ss/GTA-VI-Spotify-Radio.git upstream-radio
    node mods/vibefy-radio/prepare.cjs upstream-radio radio-build
    cd radio-build/asi
    cargo +1.100.1 test --release --locked --lib
    cargo +1.100.1 build --release --locked
