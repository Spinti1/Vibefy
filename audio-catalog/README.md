# Authorized audio catalog

Vibefy still imports YouTube and Spotify playlist metadata through its existing
flows. **Prepare audio** in a web playlist looks up the approved audio already
associated with the exact source IDs. It does not download YouTube content.
Unmatched songs keep their existing playback source.

**Upload audio** lets a catalog curator attach an authorized MP3 to a playlist
song or add a new song. The optional YouTube video link identifies the exact
recording. Uploads are limited to 24 MiB. The dialog confirms permission to
store and publicly stream the recording and records the license or authorization
reference. Keep the curator key private. Playback does not require that key.

The browser checks for an existing source association or SHA-256 hash before
sending the file. The Worker independently validates new files and uses an
atomic R2 conditional write. Supabase enforces one row per hash and one
association per source ID. Different encodes with no shared source ID can
remain separate files. A retry after a database failure can reuse the R2
object and register it. A simultaneous upload of two different encodes for
the same source can leave a second object with its own catalog row.

## Setup

1. Apply `schema.sql` in a Supabase project. Keep the project's server API
   key in Worker secrets. The browser never contacts Supabase directly.
2. Create a private R2 Standard bucket named `vibefy-authorized-audio`.
3. Set the Worker variables `SUPABASE_URL` and `ALLOWED_ORIGINS`. The latter
   is a comma-separated list of exact web origins. Set the Worker secrets
   `SUPABASE_SERVER_KEY` and `UPLOAD_TOKEN`. Use a random upload token of at
   least 32 characters. Deploy with the included Wrangler configuration.
4. Set `VIBEFY_AUDIO_CATALOG_ORIGIN` on the web app to that Worker's
   `https://<worker>.<account>.workers.dev` origin and redeploy the web app.
   The playlist controls are hidden until that origin is configured.

The Worker handles HTTP byte ranges for the existing web audio player. The
player's current Next, Previous, Shuffle and Repeat controls apply to prepared
tracks. This stage does not implement a continuous HLS queue or establish
that iOS advances tracks with the screen locked.

Playlist offline downloads show the number of catalog matches and size before
saving. Windows and Android keep verified files by SHA-256 in the app's own
storage, with a 512 MB native-library limit. Windows uses the same local queue
and prefers downloaded recordings. On Android the native Media3 player opens
the saved file, so background controls continue to use the native session.
Web copies use the browser's offline storage. Removal leaves recordings
referenced by another downloaded playlist available.

Run the Worker integration test with `node --test worker.test.mjs` in this directory.
