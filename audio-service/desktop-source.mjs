import {spawn} from 'node:child_process';
import {ResolverPool} from './resolver-pool.mjs';

// Keep identical to src/player.rs::YOUTUBE_AUDIO_FORMAT. Regression test checks it.
export const AUDIO_FORMAT = 'ba[ext=m4a][vcodec=none]/ba[acodec^=mp4a][vcodec=none]';
export function inspectionArgs(id) {
  if (typeof id !== 'string' || !/^[A-Za-z0-9_-]{11}$/.test(id) || id.length !== 11) {
    throw Error('Invalid recording ID');
  }
  return ['--proxy', '', '--ignore-config', '--no-warnings', '--skip-download',
    '--no-playlist', '--socket-timeout', '10', '--retries', '1',
    '-f', AUDIO_FORMAT, '-J', '--', 'https://www.youtube.com/watch?v=' + id];
}

// Bounded metadata inspection with the desktop extractor. No account cookies,
// arbitrary URLs, shell command interpolation, video download or public listener.
export function createDesktopResolver(binary, {pool = new ResolverPool()} = {}) {
  if (typeof binary !== 'string' || !binary) throw Error('Missing yt-dlp binary');
  return id => {
    const args = inspectionArgs(id);
    return pool.resolve(id, () => new Promise((resolve, reject) => {
      const child = spawn(binary, args, {stdio: ['ignore', 'pipe', 'pipe'], shell: false});
      const parts = []; let bytes = 0, failed = false, restricted = false, tail = '';
      const stop = () => { failed = true; child.kill('SIGKILL'); };
      const timeout = setTimeout(stop, 30000);
      child.stdout.on('data', part => {
        bytes += part.length;
        if (bytes > 2 * 1024 * 1024) stop();
        else parts.push(part);
      });
      child.stderr.on('data', part => {
        const text = tail + part.toString();
        restricted ||= /sign in|not a bot|LOGIN_REQUIRED|HTTP Error 403/i.test(text);
        tail = text.slice(-80);
      });
      child.once('error', () => {
        clearTimeout(timeout); reject(Error('Audio resolution failed'));
      });
      child.once('close', code => {
        clearTimeout(timeout);
        if (failed || code !== 0) {
          reject(Error(restricted ? 'Audio source restricted' : 'Audio resolution failed')); return;
        }
        try {
          const info = JSON.parse(Buffer.concat(parts).toString());
          if (info.id !== id || info.is_live === true || info.vcodec !== 'none' ||
              !(info.ext === 'm4a' || info.acodec?.startsWith('mp4a')) ||
              info.has_drm === true || typeof info.url !== 'string') throw Error();
          const source = new URL(info.url);
          if (source.protocol !== 'https:' || !source.hostname.endsWith('.googlevideo.com') ||
              source.username || source.password || source.port) throw Error();
          resolve(Object.freeze({id, duration: info.duration, format: info.format_id,
            codec: info.acodec, video: false, source: source.href}));
        } catch { reject(Error('Audio resolution failed')); }
      });
    }));
  };
}
