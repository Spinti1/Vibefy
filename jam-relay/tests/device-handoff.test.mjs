import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as protocol from '../src/device-session.mjs';

test('network loss never grants a second output before the original device confirms it stopped', async () => {
  const source = readFileSync(new URL('../src/device-relay.mjs', import.meta.url), 'utf8')
    .replace(/^import .*$/gm, '').replaceAll('export ', '');
  let time = 1_000_000;
  const Room = vm.runInNewContext(source + ';DeviceSession', {
    ...protocol, DurableObject: class {}, Date: { now: () => time }, TextEncoder
  });
  let ready;
  const sockets = [];
  const room = new Room({
    storage: { get: async () => null, put: async () => {} },
    getWebSockets: () => sockets,
    blockConcurrencyWhile(fn) { ready = fn(); }
  });
  await ready;
  async function connect(id) {
    let attachment = { id: null };
    const inbox = [];
    const socket = {
      deserializeAttachment: () => attachment,
      serializeAttachment: value => { attachment = value; },
      send: data => inbox.push(JSON.parse(data)),
      close() {}
    };
    sockets.push(socket);
    await room.webSocketMessage(socket, JSON.stringify({ type: 'hello', id }));
    return { id, socket, inbox, command: (action, fields = {}) => room.webSocketMessage(socket,
      JSON.stringify({ action, revision: room.session.revision, ...fields })) };
  }
  const desktop = await connect('aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa');
  await desktop.command('start', { queue: [{ id: 'abcdefghijk', duration: 180 }], index: 0 });
  const phone = await connect('bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb');
  assert.equal(phone.inbox.at(-1).state.output, desktop.id);
  assert.equal(phone.inbox.at(-1).state.queue[0].id, 'abcdefghijk');
  await phone.command('start', { queue: [{ id: 'bcdefghijkl', duration: 180 }], index: 0 });
  assert.equal(desktop.inbox.at(-1).state.queue[0].id, 'bcdefghijkl');
  assert.equal(room.session.output, desktop.id);
  await phone.command('transfer', { device: phone.id });
  assert.equal(room.session.output, desktop.id);
  await desktop.command('release-output', { position: 45 });
  assert.equal(room.session.output, phone.id);
  time += 5000;
  await room.webSocketClose(phone.socket, 1006);
  assert.equal(room.session.output, phone.id);
  assert.equal(room.session.playing, false);
  assert.equal(room.session.position, 50);
  await desktop.command('play');
  assert.equal(desktop.inbox.at(-1).reason, 'waiting-for-output');
  await desktop.command('release-output', { position: 50 });
  assert.equal(room.session.output, phone.id);
  const returning = await connect(phone.id);
  await returning.command('release-output', { position: 51 });
  await desktop.command('play');
  assert.equal(room.session.output, desktop.id);
  assert.equal(room.session.playing, true);
  assert.equal(room.session.position, 51);
});

test('either device can reorder upcoming tracks without changing the current track or source order', () => {
  const desktop = 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa';
  const phone = 'bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb';
  const devices = new Map([[desktop, {}], [phone, {}]]);
  const queue = ['aaaaaaaaaaa', 'bbbbbbbbbbb', 'ccccccccccc', 'ddddddddddd'].map(id => ({ id }));
  const command = (state, sender, action, fields) => protocol.applyCommand(
    state, { revision: state.revision, action, ...fields }, sender, devices, 1000
  );
  let state = command(protocol.newSession(1000), desktop, 'start', { queue, index: 0, position: 25 });
  state = command(state, phone, 'move-upcoming', { from: 3, to: 1 });
  assert.deepEqual(state.order, [0, 3, 1, 2]);
  assert.deepEqual(state.queue.map(track => track.id), queue.map(track => track.id));
  assert.equal(state.index, 0);
  assert.equal(state.position, 25);
  assert.equal(command(state, phone, 'move-upcoming', { from: 3, to: 0 }), null);
  state = command(state, desktop, 'modes', { shuffle: true, repeat: false, order: [0, 2, 1, 3] });
  state = command(state, phone, 'move-upcoming', { from: 3, to: 2 });
  assert.deepEqual(state.order, [0, 3, 2, 1]);
  state = command(state, desktop, 'modes', { shuffle: false, repeat: false, order: [0, 1, 2, 3] });
  assert.equal(state.order, null);
});
