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
  const phone = await connect('bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb');
  await desktop.command('start', { queue: [{ id: 'abcdefghijk', duration: 180 }], index: 0 });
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
