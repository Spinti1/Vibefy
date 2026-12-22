# Vibefy Radio 0.4.0 • Windows x64

## Installation

Close the game. Extract the whole ZIP. Run Install-VibefyRadio.ps1 with the VIctory launcher folder, or copy vi_radio.asi and the entire VibefyRadio directory into the selected game version's mods folder. Back up any other radio plugin first. Never run two radio plugins at once. The installation script preserves recognized previous versions. Use -Restore to restore the previous plugin.

## Radio tablet

Use windowed or borderless mode. Select Vibefy on the radio wheel. The tablet opens on tuning and when the station wheel is visible. Hold 8 to reopen it. Click the station name to switch between your saved playlists and JuiceVault Cuts. Click a queue row to play it, or use the plus icon to move it to the front. Use the progress bar to seek. The clock switches between pause and estimated live progress while away.

7, 8 and 9 control previous, play/pause and next. Minus and equals control radio volume independently. Escape or leaving the game suspends playback. Tap 8 to resume.

The mod starts its own VibefyRadio.exe process. It reads local Vibefy playlists once at startup. Radio favorites, volume, queue source and playback position are local to the radio. Online tracks require internet. Desktop playback and login are not required. The Windows output and game mixer still apply. The tablet uses a separate transparent window. Exclusive fullscreen or a captured mouse can limit interaction.

## Build

Build the Windows spotifast target in release mode. Package the executable as VibefyRadio/VibefyRadio.exe with yt-dlp.exe alongside it. The game component uses the pinned upstream project under the included MIT license.

    git clone --branch v0.3.3-rc.1 --depth 1 https://github.com/c4k3ss/GTA-VI-Spotify-Radio.git upstream-radio
    node mods/vibefy-radio/prepare.cjs upstream-radio radio-build
    cd radio-build/asi
    cargo +1.100.1 test --release --locked --lib
    cargo +1.100.1 build --release --locked
