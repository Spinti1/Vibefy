import { DurableObject } from 'cloudflare:workers';
import { applyCommand, newSession, sessionPosition } from './device-session.mjs';

const PROTOCOL = 'vibefy-device';
const ID = /^[a-f0-9-]{36}$/;
const GOOGLE_IDENTITY = [
  'https://openidconnect.googleapis.com/v1/userinfo',
  'https://www.googleapis.com/oauth2/v3/userinfo'
];
const encoder = new TextEncoder();
const hex = data => Array.from(new Uint8Array(data), byte => byte.toString(16).padStart(2, '0')).join('');
const json = (body, status = 200) => Response.json(body, { status, headers: { 'Cache-Control': 'no-store' } });

async function signature(secret, text) {
  const key = await crypto.subtle.importKey('raw', encoder.encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return hex(await crypto.subtle.sign('HMAC', key, encoder.encode(text)));
}

async function googleIdentity(authorization) {
  const failures = [];
  for (const url of GOOGLE_IDENTITY) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 3000);
    try {
      const response = await fetch(url, {
        // This Worker predates support for redirect: 'error'. Manual mode
        // also keeps the bearer token from ever following a redirect.
        headers: { Authorization: authorization }, redirect: 'manual', signal: controller.signal
      });
      if (response.status === 429 || response.status >= 500 || (response.status >= 300 && response.status < 400)) {
        failures.push(`http-${response.status}`);
        continue;
      }
      if (!response.ok) return { status: 401 };
      const { sub } = await response.json();
      return typeof sub === 'string' && sub.length > 0 && sub.length <= 128
        ? { status: 200, sub } : { status: 401 };
    } catch (error) {
      failures.push(controller.signal.aborted ? 'timeout' : error instanceof SyntaxError ? 'invalid-response' : 'transport');
      // Try the alternate official endpoint when Google's transport fails.
    } finally {
      clearTimeout(timer);
    }
  }
  return { status: 503, reason: failures.join(',') };
}

export async function deviceRequest(request, env, respond) {
  const path = new URL(request.url).pathname;
  const secret = env.DEVICE_SESSION_SECRET;
  if (!secret || secret.length < 32) return respond({ error: 'Device sync is unavailable' }, 503);
  if (path === '/devices/ticket' && request.method === 'POST') {
    const auth = request.headers.get('Authorization') || '';
    if (!/^Bearer [A-Za-z0-9._~+\/-]{16,8192}={0,2}$/.test(auth)) return respond({ error: 'Connect Google first' }, 401);
    try {
      const { status, sub, reason } = await googleIdentity(auth);
      if (!sub) return respond({ error: status === 401 ? 'Google account could not be verified' : 'Google verification unavailable', reason }, status);
      const account = await signature(secret, 'account:' + sub);
      const ticket = account + '.' + (Date.now() + 60000) + '.' + crypto.randomUUID();
      return respond({ ticket: ticket + '.' + await signature(secret, 'ticket:' + ticket) });
    } catch { return respond({ error: 'Google verification unavailable', reason: 'identity-processing' }, 503); }
  }
  if (path !== '/devices/session' || request.headers.get('Upgrade')?.toLowerCase() !== 'websocket') {
    return respond({ error: 'Not found' }, 404);
  }
  const protocols = (request.headers.get('Sec-WebSocket-Protocol') || '').split(',').map(p => p.trim());
  const ticket = protocols.find(p => /^[a-f0-9]{64}\.\d{13}\.[a-f0-9-]{36}\.[a-f0-9]{64}$/.test(p));
  if (!protocols.includes(PROTOCOL) || !ticket) return respond({ error: 'Invalid session ticket' }, 401);
  const [account, expires, nonce, proof] = ticket.split('.');
  const expected = await signature(secret, 'ticket:' + [account, expires, nonce].join('.'));
  let mismatch = 0;
  for (let i = 0; i < proof.length; i++) mismatch |= proof.charCodeAt(i) ^ expected.charCodeAt(i);
  if (mismatch || Number(expires) <= Date.now()) return respond({ error: 'Expired or invalid session ticket' }, 401);
  return env.DEVICE_SESSIONS.get(env.DEVICE_SESSIONS.idFromName(account)).fetch('https://devices/session', {
    headers: { Upgrade: 'websocket', 'X-Device-Nonce': nonce, 'X-Device-Expires': expires }
  });
}

export class DeviceSession extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.ctx = ctx;
    this.ctx.blockConcurrencyWhile(async () => {
      this.session = await ctx.storage.get('session') ?? newSession(Date.now());
    });
  }

  async fetch(request) {
    if (this.ctx.getWebSockets().length >= 16) return json({ error: 'Too many devices' }, 409);
    const nonce = request.headers.get('X-Device-Nonce') || '';
    const expires = Number(request.headers.get('X-Device-Expires'));
    const now = Date.now();
    if (!ID.test(nonce) || !Number.isSafeInteger(expires) || expires <= now || expires > now + 60000) {
      return json({ error: 'Invalid ticket' }, 401);
    }
    const accepted = await this.ctx.storage.transaction(async tx => {
      const tickets = (await tx.get('used-tickets') ?? []).filter(entry => entry.expires > now);
      if (tickets.length >= 256 || tickets.some(entry => entry.nonce === nonce)) return false;
      await tx.put('used-tickets', [...tickets, { nonce, expires }]);
      return true;
    });
    if (!accepted) return json({ error: 'Ticket already used or unavailable' }, 401);
    const { 0: client, 1: server } = new WebSocketPair();
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ id: null });
    return new Response(null, { status: 101, webSocket: client, headers: { 'Sec-WebSocket-Protocol': PROTOCOL } });
  }

  devices(exclude) {
    const peers = new Map();
    for (const socket of this.ctx.getWebSockets()) {
      const peer = socket.deserializeAttachment();
      if (socket !== exclude && peer?.id) peers.set(peer.id, { ...peer, localTracks: new Set(peer.localTracks) });
    }
    return peers;
  }

  broadcast() {
    const peers = this.devices();
    const devices = [...peers.values()].map(({ id, name, kind }) => ({ id, name, kind }));
    const output = peers.get(this.session.output);
    const outputSeenAt = output?.resumeOutput ? output.lastSeen : undefined;
    const now = Date.now();
    const version = this.session.queueVersion ?? 0;
    let full, compact;
    for (const socket of this.ctx.getWebSockets()) {
      const peer = socket.deserializeAttachment();
      if (!peer?.id) continue;
      try {
        if (peer.compact && peer.queueVersion === version) {
          if (!compact) {
            const state = { ...this.session, queue: undefined };
            compact = JSON.stringify({ type: 'session', state, devices, now, outputSeenAt });
          }
          socket.send(compact);
        } else {
          full ??= JSON.stringify({ type: 'session', state: this.session, devices, now, outputSeenAt });
          socket.send(full);
          if (peer.compact) socket.serializeAttachment({ ...peer, queueVersion: version });
        }
      } catch {}
    }
  }

  async webSocketMessage(socket, raw) {
    if (typeof raw !== 'string' || raw.length > 400000) return socket.close(1009, 'Invalid message size');
    let message;
    try { message = JSON.parse(raw); } catch { return socket.close(1008, 'Invalid message'); }
    const peer = socket.deserializeAttachment();
    if (!peer?.id) {
      if (message?.type !== 'hello' || typeof message.id !== 'string' || !ID.test(message.id)) {
        return socket.close(1008, 'Device identification required');
      }
      for (const other of this.ctx.getWebSockets()) {
        if (other !== socket && other.deserializeAttachment()?.id === message.id) {
          other.serializeAttachment({ id: null });
          other.close(1000, 'Device reconnected');
        }
      }
      const name = typeof message.name === 'string' ? message.name.slice(0, 60) : 'Vibefy';
      const localTracks = Array.isArray(message.localTracks) ? message.localTracks.slice(0, 500)
        .filter(id => typeof id === 'string' && /^local:[a-f0-9]{64}$/.test(id)) : [];
      socket.serializeAttachment({ id: message.id, name, kind: ['phone','desktop'].includes(message.kind) ? message.kind : undefined, localTracks, compact: message.compact === true, resumeOutput: message.resumeOutput === true, window: Date.now(), lastSeen: Date.now(), messages: 0 });
      // The room may have restarted without receiving the old socket's close event.
      const state = this.session;
      if (state.output && !this.devices().has(state.output) && (state.playing || state.handoff?.device !== null)) {
        const now = Date.now();
        this.session = { ...state, revision: state.revision + 1,
          position: sessionPosition(state, now), updatedAt: now,
          playing: false, handoff: { device: null, playing: false } };
        await this.ctx.storage.put('session', this.session);
      }
      return this.broadcast();
    }
    const now = Date.now();
    if (now - peer.window >= 1000) { peer.window = now; peer.messages = 0; }
    if (++peer.messages > 30) return socket.close(1008, 'Too many commands');
    peer.lastSeen = now;
    socket.serializeAttachment(peer);
    if (message?.type === 'rename') {
      if (typeof message.name !== 'string') return;
      const name = Array.from(message.name.trim().replace(/[\u0000-\u001f\u007f]/g, '')).slice(0, 32).join('');
      if (!name || name === peer.name) return;
      socket.serializeAttachment({ ...peer, name });
      this.broadcast();
      return;
    }
    if (message?.type === 'taste-changed') {
      // Only a hint within this account. Never forward a user-supplied payload.
      if (peer.lastTaste && now - peer.lastTaste < 5000) return;
      peer.lastTaste = now;
      socket.serializeAttachment(peer);
      for (const other of this.ctx.getWebSockets()) {
        if (other !== socket && other.deserializeAttachment()?.id) {
          try { other.send('{"type":"taste-changed"}'); } catch { /* disconnected */ }
        }
      }
      return;
    }
    if (message?.type === 'ping') {
      socket.send(JSON.stringify({ type: 'pong' }));
      if (peer.resumeOutput && peer.id === this.session.output && this.devices().size > 1) this.broadcast();
      return;
    }
    const next = applyCommand(this.session, message, peer.id, this.devices(), now);
    if (!next) {
      socket.send(JSON.stringify({ type: 'command_rejected',
        reason: message?.revision !== this.session.revision ? 'stale' : this.session.handoff ? 'waiting-for-output' : 'unavailable' }));
      return;
    }
    this.session = next;
    await this.ctx.storage.put('session', next);
    this.broadcast();
  }

  async webSocketClose(socket, code) {
    const peer = socket.deserializeAttachment();
    socket.serializeAttachment({ id: null });
    if (peer?.id && peer.id === this.session.output && !this.devices(socket).has(peer.id)) {
      const now = Date.now();
      const paused = code === 1000 && !this.session.playing && !this.session.handoff;
      this.session = { ...this.session, revision: this.session.revision + 1,
        position: sessionPosition(this.session, now), updatedAt: now, playing: false,
        output: paused ? null : this.session.output,
        handoff: paused ? null : peer.resumeOutput && (!this.session.handoff || this.session.handoff.interrupted)
          ? { device: null, playing: this.session.handoff?.playing ?? this.session.playing, interrupted: true }
          : { device: null, playing: false } };
      await this.ctx.storage.put('session', this.session);
    }
    try { socket.close(code === 1006 ? 1011 : code); } catch {}
    this.broadcast();
  }
}
