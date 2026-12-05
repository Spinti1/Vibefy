import {openAudio} from './source.mjs';

// Consume a bounded sample in memory. Never prints signed URLs or stores music.
const controller = new AbortController();
const timeout = setTimeout(() => controller.abort(), 30000);
let source;
try {
  source = await openAudio(process.argv[2] || 'kXYiU_JCYtU', {signal: controller.signal});
  const reader = source.audio.getReader();
  let bytes = 0, header = '';
  while (bytes < 256 * 1024) {
    const item = await reader.read();
    if (item.done) break;
    if (!header) header = Buffer.from(item.value.buffer, item.value.byteOffset, Math.min(16, item.value.byteLength)).toString('hex');
    bytes += item.value.byteLength;
    if (bytes > 2 * 1024 * 1024) throw Error('Sample limit exceeded');
  }
  if (!bytes || !header.includes('66747970')) throw Error('No MP4 initialization');
  console.log(JSON.stringify({bytes, header, mime: source.mime, audioOnly: true}));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  clearTimeout(timeout);
  if (source) await source.close();
}
