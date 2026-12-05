// Experimental backend component, separate from the desktop and browser bundles.
import {Player, Platform} from 'youtubei.js';
import {getQuickJS} from 'quickjs-emscripten';
import {SabrStream} from 'googlevideo/sabr-stream';
import {buildSabrFormat, EnabledTrackTypes} from 'googlevideo/utils';

const ID = /^[A-Za-z0-9_-]{11}$/;
let enginePromise;
// The fetched player decoder runs without filesystem, network or account APIs.
Platform.shim.eval = async data => {
  const engine = await (enginePromise ||= getQuickJS());
  const runtime = engine.newRuntime();
  runtime.setMemoryLimit(16 * 1024 * 1024);
  const deadline = Date.now() + 1000;
  runtime.setInterruptHandler(() => Date.now() > deadline);
  const context = runtime.newContext();
  try {
    const result = context.evalCode('(function(){' + data.output + '})()');
    if (result.error) {
      result.error.dispose();
      throw Error('Player decoder failed');
    }
    try { return context.dump(result.value); } finally { result.value.dispose(); }
  } finally { context.dispose(); runtime.dispose(); }
};

export function mediaUrl(input) {
  const url = new URL(typeof input === 'string' ? input : input.url || input.href);
  if (url.protocol !== 'https:' || !url.hostname.endsWith('.googlevideo.com') ||
      url.username || url.password || url.port) throw Error('Invalid media source');
  return url;
}

export function playerResponse(html) {
  const match = /(?:var\s+)?ytInitialPlayerResponse\s*=\s*/.exec(html);
  if (!match) throw Error('Public player response missing');
  const start = match.index + match[0].length;
  let depth = 0, quoted = false, escaped = false;
  for (let i = start; i < html.length; i++) {
    const c = html[i];
    if (quoted) {
      if (escaped) escaped = false;
      else if (c === '\\') escaped = true;
      else if (c === '"') quoted = false;
    } else if (c === '"') quoted = true;
    else if (c === '{') depth++;
    else if (c === '}' && --depth === 0) return JSON.parse(html.slice(start, i + 1));
  }
  throw Error('Incomplete public player response');
}

async function boundedText(url, maxBytes, signal) {
  const response = await fetch(url, {
    redirect: 'error', signal: AbortSignal.any([signal, AbortSignal.timeout(12000)]),
    headers: {'Accept-Language': 'en-US,en;q=0.9'}
  });
  if (!response.ok) { await response.body?.cancel(); throw Error('Source request failed'); }
  const reader = response.body.getReader(), decoder = new TextDecoder();
  let bytes = 0, text = '';
  try {
    for (;;) {
      const item = await reader.read();
      if (item.done) return text + decoder.decode();
      bytes += item.value.byteLength;
      if (bytes > maxBytes) throw Error('Source response limit');
      text += decoder.decode(item.value, {stream: true});
    }
  } finally { await reader.cancel(); }
}

/** Resolve public audio without accounts. Caller MUST close() on disconnect.
 * No HTTP server or production route is enabled by this research component.
 */
export async function openAudio(identity, {signal = new AbortController().signal} = {}) {
  if (typeof identity !== 'string' || identity.length !== 11 || !ID.test(identity)) throw Error('Invalid recording ID');
  const controller = new AbortController();
  const combined = AbortSignal.any([signal, controller.signal, AbortSignal.timeout(1200000)]);
  const html = await boundedText('https://www.youtube.com/watch?v=' + identity, 2 * 1024 * 1024, combined);
  const data = playerResponse(html);
  if (data.playabilityStatus?.status !== 'OK') throw Error('Public source unavailable: ' + (data.playabilityStatus?.status || 'unknown'));
  if (data.videoDetails?.videoId !== identity) throw Error('Recording identity mismatch');
  const formats = (data.streamingData?.adaptiveFormats || []).filter(f =>
    f.mimeType?.startsWith('audio/mp4') && !f.drmFamilies?.length);
  const abr = data.streamingData?.serverAbrStreamingUrl;
  const config = data.playerConfig?.mediaCommonConfig?.mediaUstreamerRequestConfig?.videoPlaybackUstreamerConfig;
  const asset = data.assets?.js || html.match(/"jsUrl":"([^"]+)"/)?.[1] || '';
  const playerId = asset.match(/\/s\/player\/([A-Za-z0-9_-]{6,32})\//)?.[1];
  if (!formats.length || !abr || !config || !playerId) throw Error('Audio protocol unavailable');
  const player = await Player.create(undefined, async input => {
    const url = new URL(input.href || input.url || input);
    if (url.origin !== 'https://www.youtube.com' ||
        !/^\/s\/player\/[A-Za-z0-9_-]+\/player_es6\.vflset\/en_US\/base\.js$/.test(url.pathname) || url.search)
      throw Error('Invalid player asset');
    return new Response(await boundedText(url.href, 8 * 1024 * 1024, combined));
  }, undefined, playerId);
  const decoded = await player.decipher(abr);
  mediaUrl(decoded);
  let requests = 0;
  const stream = new SabrStream({
    videoId: identity, serverAbrStreamingUrl: decoded, videoPlaybackUstreamerConfig: config,
    formats: formats.map(buildSabrFormat), audioHighWaterMark: 128 * 1024, videoHighWaterMark: 1,
    clientInfo: {clientName: 1, clientVersion: html.match(/"INNERTUBE_CLIENT_VERSION":"([^"]+)"/)?.[1] || ''},
    fetchFunction: async (input, init) => {
      const url = mediaUrl(input);
      if (++requests > 256) throw Error('Audio request limit');
      return fetch(url, {...init, redirect: 'error',
        signal: AbortSignal.any([combined, ...(init?.signal ? [init.signal] : []), AbortSignal.timeout(15000)])});
    }
  });
  const close = async () => {controller.abort(); await stream.abort();};
  try {
    const result = stream.start({enabledTrackTypes: EnabledTrackTypes.AUDIO_ONLY,
      audioPreferences: {container: 'mp4', preferredAudioCodec: 'aac'},
      maxRetries: 0, stallDetectionMs: 5000});
    return {audio: result.audioStream, mime: result.selectedFormats.audioFormat.mimeType, close};
  } catch (error) {await close(); throw error;}
}
