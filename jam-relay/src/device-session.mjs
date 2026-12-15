import { publicCover } from './protocol.mjs';

const MAX_QUEUE = 500;
const MAX_POSITION = 86400;
const DEVICE = /^[a-f0-9-]{36}$/;
const TRACK = /^(?:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22}|audio:[a-f0-9]{64}|local:[a-f0-9]{64}|jv:[a-fA-F0-9-]{36})$/;

export function newSession(now) {
  return { revision: 0, queueVersion: 0, seekVersion: 0, queue: [], index: -1, position: 0, updatedAt: now,
    playing: false, output: null, handoff: null, shuffle: false, repeat: false, order: null, volume: 80 };
}

export function sessionPosition(state, now) {
  const duration = state.queue[state.index]?.duration || MAX_POSITION;
  return Math.min(duration, state.position + (state.playing ? Math.max(0, now - state.updatedAt) / 1000 : 0));
}

function track(value) {
  if (typeof value?.id !== 'string' || !TRACK.test(value.id)) return null;
  const text = (value, limit) => typeof value === 'string' ? value.slice(0, limit) : '';
  const image = typeof value.image === 'string' && value.image.length <= 384 ? publicCover(value.image) : null;
  return { id: value.id, title: text(value.title, 240), artist: text(value.artist, 160),
    ...(image ? { image } : {}), duration: Number.isFinite(value.duration) ? Math.max(0, Math.min(MAX_POSITION, value.duration)) : 0 };
}

function indexIn(queue, index) {
  return Number.isInteger(index) && index >= 0 && index < queue.length;
}

// Every authenticated peer may issue commands. The output is only a rendering destination.
export function applyCommand(state, message, sender, devices, now) {
  if (!message || !devices.has(sender)) return null;
  const current = state.queue[state.index];
  const recent = Number.isSafeInteger(message.revision) && message.revision >= Math.max(0, state.revision - 32)
    && message.revision <= state.revision;
  const sameTrack = current && message.track === current.id && message.index === state.index;
  const refreshSafe = recent && (message.action === 'volume' || message.action === 'seek' && sameTrack ||
    message.action === 'leave-output' && state.output === sender);
  if (message.revision !== state.revision && !refreshSafe) return null;
  // A seek from a newer client still refers to a particular queue occurrence.
  if (message.action === 'seek' && message.track !== undefined && !sameTrack) return null;
  const next = { ...state, position: sessionPosition(state, now), updatedAt: now };
  if (state.handoff && !['release-output', 'resume-output', 'detach-output', 'recover-output', 'pause'].includes(message.action)) return null;
  if (state.output && !devices.has(state.output) && ['start', 'play', 'transfer'].includes(message.action)) return null;
  switch (message.action) {
    case 'start': {
      if (!Array.isArray(message.queue) || message.queue.length > MAX_QUEUE ||
          !indexIn(message.queue, message.index)) return null;
      const queue = message.queue.map(track);
      if (queue.some(item => !item)) return null;
      const position = Number.isFinite(message.position) && message.position >= 0
        ? Math.min(queue[message.index].duration || MAX_POSITION, message.position) : 0;
      const playing = message.playing !== false;
      const output = state.output ?? sender;
      const selected = queue[message.index];
      if (selected.id.startsWith('local:') && !devices.get(output).localTracks?.has(selected.id)) return null;
      const shuffle = typeof message.shuffle === 'boolean' ? message.shuffle : state.shuffle;
      const order = shuffle ? queue.map((_, index) => index).filter(index => index !== message.index) : null;
      if (order) {
        for (let i = order.length - 1; i > 0; i--) {
          const swap = Math.floor(Math.random() * (i + 1));
          [order[i], order[swap]] = [order[swap], order[i]];
        }
        order.unshift(message.index);
      }
      Object.assign(next, { queue, index: message.index, position, playing, output, order, shuffle });
      break;
    }
    case 'transfer':
      if (typeof message.device !== 'string' || !DEVICE.test(message.device) || !devices.has(message.device)) return null;
      if (current?.id.startsWith('local:') && !devices.get(message.device).localTracks?.has(current.id)) return null;
      if (message.device !== state.output && state.output) {
        next.handoff = { device: message.device, playing: state.playing };
      } else next.output = message.device;
      break;
    case 'leave-output': {
      if (sender !== state.output || !current || devices.size !== 2) return null;
      const target = [...devices.keys()].find(id => id !== sender);
      if (current.id.startsWith('local:') && !devices.get(target).localTracks?.has(current.id)) return null;
      next.handoff = { device: target, playing: state.playing };
      break;
    }
    case 'release-output': {
      if (sender !== state.output || !state.handoff) return null;
      const { device, playing, queue, index, position } = state.handoff;
      next.handoff = null;
      next.output = devices.has(device) ? device : null;
      next.playing = Boolean(next.output && playing);
      if (queue && next.output) Object.assign(next, { queue, index, position: position ?? 0, order: null, shuffle: false });
      else if (Number.isFinite(message.position) && message.position >= 0) {
        next.position = Math.min(current?.duration || MAX_POSITION, message.position);
      }
      break;
    }
    case 'resume-output': {
      // Only the same interrupted device can reclaim its existing output.
      if (sender !== state.output || !state.handoff?.interrupted || state.handoff.device !== null ||
          !indexIn(state.queue, message.index) || state.queue[message.index].id !== message.id ||
          typeof message.playing !== 'boolean' || !Number.isFinite(message.position) ||
          message.position < 0 || message.position > MAX_POSITION) return null;
      next.index = message.index;
      next.position = Math.min(state.queue[next.index].duration || MAX_POSITION, message.position);
      next.playing = state.handoff.playing && message.playing;
      next.handoff = null;
      break;
    }
    case 'recover-output': {
      // Only a deliberate user action can release an unconfirmed offline output.
      // Keep the queue paused until someone chooses to play it.
      if (!state.output || !state.handoff || state.handoff.device !== null ||
          state.playing || devices.has(state.output) || message.confirmedStopped !== true) return null;
      next.output = null;
      next.handoff = null;
      break;
    }
    case 'detach-output':
      if (sender !== state.output || !Number.isFinite(message.position) || message.position < 0) return null;
      next.position = Math.min(current?.duration || MAX_POSITION, message.position);
      next.output = null;
      next.handoff = null;
      next.playing = false;
      break;
    case 'play':
      if (!current) return null;
      if (!devices.has(next.output)) {
        if (current.id.startsWith('local:') && !devices.get(sender).localTracks?.has(current.id)) return null;
        next.output = sender;
      }
      next.playing = true;
      break;
    case 'pause':
      next.playing = false;
      if (next.handoff) next.handoff = { ...next.handoff, playing: false };
      break;
    case 'seek':
      if (!current || !Number.isFinite(message.position) || message.position < 0 || message.position > MAX_POSITION) return null;
      next.position = Math.min(current.duration || MAX_POSITION, message.position);
      next.seekVersion = (state.seekVersion ?? 0) + 1;
      break;
    case 'select':
      if (!indexIn(state.queue, message.index)) return null;
      next.index = message.index;
      next.position = 0;
      break;
    case 'output-state':
      if (sender !== state.output || !indexIn(state.queue, message.index) ||
          state.queue[message.index].id !== message.id || typeof message.playing !== 'boolean' ||
          !Number.isFinite(message.position) || message.position < 0 || message.position > MAX_POSITION) return null;
      next.index = message.index;
      const item = state.queue[next.index];
      if (Number.isFinite(message.duration) && Math.abs(message.duration - item.duration) >= 0.001 && message.duration > 0 && message.duration <= MAX_POSITION) {
        next.queue = state.queue.slice();
        next.queue[next.index] = { ...item, duration: message.duration };
      }
      next.position = Math.min(next.queue[next.index].duration || MAX_POSITION, message.position);
      next.playing = message.playing;
      break;
    case 'next':
    case 'previous': {
      if (!current) return null;
      const order = state.order ?? state.queue.map((_, index) => index);
      const destination = order.indexOf(state.index) + (message.action === 'next' ? 1 : -1);
      if (!indexIn(state.queue, destination) && !state.repeat) {
        if (message.action === 'next') next.playing = false;
        else next.position = 0;
        break;
      }
      next.index = order[(destination + order.length) % order.length];
      next.position = 0;
      break;
    }
    case 'add':
    case 'add-many': {
      const requested = message.action === 'add' ? [message.track] : message.tracks;
      if (!Array.isArray(requested) || requested.length > MAX_QUEUE - state.queue.length) return null;
      const items = requested.map(track);
      if (!items.length || items.some(item => !item)) return null;
      next.queue = [...state.queue, ...items];
      if (state.order) next.order = [...state.order, ...items.map((_, index) => state.queue.length + index)];
      if (!current) next.index = 0;
      break;
    }
    case 'move-upcoming': {
      const order = state.order?.slice() ?? state.queue.map((_, index) => index);
      const currentPosition = order.indexOf(state.index);
      const from = order.indexOf(message.from);
      const to = order.indexOf(message.to);
      if (from <= currentPosition || to <= currentPosition || from < 0 || to < 0 || from === to) return null;
      order.splice(to, 0, order.splice(from, 1)[0]);
      next.order = order;
      break;
    }
    case 'remove':
    case 'remove-many':
    case 'clear-upcoming': {
      const order = state.order ?? state.queue.map((_, index) => index);
      const at = order.indexOf(state.index);
      const indices = message.action === 'remove' ? [message.index] : message.action === 'clear-upcoming'
        ? order.slice(at + 1) : message.indices;
      if (!Array.isArray(indices) || indices.length > MAX_QUEUE || !indices.every(index => indexIn(state.queue, index))) return null;
      const removing = new Set(indices);
      const remap = new Map();
      next.queue = state.queue.filter((_, index) => {
        if (removing.has(index)) return false;
        remap.set(index, remap.size);
        return true;
      });
      if (state.order) next.order = order.filter(index => remap.has(index)).map(index => remap.get(index));
      next.index = remap.get(state.index) ?? -1;
      if (removing.has(state.index)) {
        const upcoming = order.slice(at + 1).find(index => remap.has(index));
        next.index = remap.get(upcoming) ?? (next.order ?? []).at(-1) ?? next.queue.length - 1;
        next.position = 0;
        if (upcoming === undefined) next.playing = false;
      }
      break;
    }
    case 'modes': {
      if (typeof message.shuffle !== 'boolean' || typeof message.repeat !== 'boolean') return null;
      if (!Array.isArray(message.order) || message.order.length !== state.queue.length ||
          new Set(message.order).size !== state.queue.length || !message.order.every(index => indexIn(state.queue, index))) return null;
      next.order = message.shuffle ? message.order : null;
      next.shuffle = message.shuffle;
      next.repeat = message.repeat;
      break;
    }
    case 'volume':
      if (!Number.isInteger(message.volume) || message.volume < 0 || message.volume > 100) return null;
      next.volume = message.volume;
      break;
    default: return null;
  }
  if (next.queue !== state.queue) next.queueVersion = (state.queueVersion ?? 0) + 1;
  next.revision++;
  return next;
}
