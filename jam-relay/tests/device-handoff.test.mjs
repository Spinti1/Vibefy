import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as protocol from '../src/device-session.mjs';

test('device tickets fall back to Google’s alternate endpoint when the first request cannot connect', async () => {
  const source = readFileSync(new URL('../src/device-relay.mjs', import.meta.url), 'utf8')
    .replace(/^import .*$/gm, '').replaceAll('export ', '');
  const requests = [];
  const verify = vm.runInNewContext(source + ';deviceRequest', {
    DurableObject: class {}, URL, TextEncoder, AbortController, setTimeout, clearTimeout, crypto,
    fetch: async (url, options) => {
      assert.equal(options.redirect, 'manual');
      requests.push(url);
      if (requests.length === 1) throw Error('unreachable');
      return Response.json({ sub: 'synthetic-google-account' });
    }
  });
  const response = await verify(new Request('https://relay.example/devices/ticket', {
    method: 'POST', headers: { Authorization: 'Bearer fixture-access-token' }
  }), { DEVICE_SESSION_SECRET: 'test-secret'.repeat(4) }, (body, status = 200) => Response.json(body, { status }));
  assert.equal(response.status, 200);
  assert.equal(requests.length, 2);
  assert.match((await response.json()).ticket, /^[a-f0-9]{64}\.\d{13}\.[a-f0-9-]{36}\.[a-f0-9]{64}$/);
});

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
  async function connect(id, compact = false, resumeOutput = false) {
    let attachment = { id: null };
    const inbox = [];
    const socket = {
      deserializeAttachment: () => attachment,
      serializeAttachment: value => { attachment = value; },
      send: data => inbox.push(JSON.parse(data)),
      close() {}
    };
    sockets.push(socket);
    await room.webSocketMessage(socket, JSON.stringify({ type: 'hello', id, compact, resumeOutput }));
    return { id, socket, inbox, command: (action, fields = {}) => room.webSocketMessage(socket,
      JSON.stringify({ action, revision: room.session.revision, ...fields })) };
  }
  const desktop = await connect('aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa');
  await desktop.command('start', { queue: [{ id: 'abcdefghijk', duration: 180 }], index: 0 });
  const phone = await connect('bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb', true);
  assert.equal(phone.inbox.at(-1).state.output, desktop.id);
  assert.equal(phone.inbox.at(-1).state.queue[0].id, 'abcdefghijk');
  const beforeRename=room.session.revision;
  await room.webSocketMessage(phone.socket,JSON.stringify({type:'rename',name:'  Speakers  ',id:desktop.id}));
  assert.equal(desktop.inbox.at(-1).devices.find(d=>d.id===phone.id).name,'Speakers');
  assert.equal(desktop.inbox.at(-1).devices.find(d=>d.id===desktop.id).name,'Vibefy');
  assert.equal(room.session.revision,beforeRename);
  assert.equal(room.session.output,desktop.id);
  await phone.command('volume', { volume: 32 });
  assert.equal(phone.inbox.at(-1).state.volume, 32);
  assert.equal(Object.hasOwn(phone.inbox.at(-1).state, 'queue'), false);
  assert.equal(desktop.inbox.at(-1).state.queue[0].id, 'abcdefghijk');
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
  await desktop.command('pause');
  await room.webSocketClose(desktop.socket, 1000);
  assert.equal(room.session.output, null);
  assert.equal(room.session.handoff, null);
  assert.equal(room.session.position, 51);

  // A restored room can still have an output ID without a matching live socket.
  const lost = 'cccccccc-cccc-cccc-cccc-cccccccccccc';
  room.session = { ...room.session, output: lost, playing: true };
  const joined = await connect(desktop.id, true);
  assert.equal(joined.inbox.at(-1).state.playing, false);
  assert.equal(joined.inbox.at(-1).state.output, lost);
  assert.equal(joined.inbox.at(-1).state.queue[0].id, 'bcdefghijkl');
  assert.equal(room.session.handoff.device, null);
  await joined.command('recover-output', { confirmedStopped: true });
  assert.equal(room.session.output, null);
  assert.equal(room.session.playing, false);
  const mobile = await connect(phone.id, true, true);
  await joined.command('play');
  await joined.command('transfer', { device: mobile.id });
  await joined.command('release-output', { position: 30 });
  time += 8000;
  await room.webSocketMessage(mobile.socket, JSON.stringify({ type: 'ping' }));
  assert.equal(joined.inbox.at(-1).outputSeenAt, time);
  await room.webSocketClose(mobile.socket, 1006);
  assert.equal(room.session.handoff.interrupted, true);
  assert.equal(room.session.playing, false);
  await joined.command('resume-output', { id: 'bcdefghijkl', index: 0, position: 39, playing: true });
  assert.equal(room.session.playing, false);
  const resumed = await connect(mobile.id, true, true);
  await resumed.command('resume-output', { id: 'bcdefghijkl', index: 0, position: 39, playing: true });
  assert.equal(room.session.output, mobile.id);
  assert.equal(room.session.position, 39);
  assert.equal(room.session.playing, true);
  assert.equal(room.session.handoff, null);

  // The phone is only a controller while Windows plays. Rejoining or closing
  // its replaced socket must not interrupt playback or change the revision.
  await resumed.command('transfer', { device: joined.id });
  await resumed.command('release-output', { position: 42 });
  const windows = await connect(joined.id, true, true);
  const revision = room.session.revision;
  await room.webSocketClose(resumed.socket, 1006);
  const controller = await connect(phone.id, true, true);
  assert.equal(room.session.revision, revision);
  assert.equal(room.session.output, windows.id);
  assert.equal(room.session.playing, true);
  await room.webSocketClose(windows.socket, 1006);
  const reconnect = await connect(windows.id, true, true);
  await reconnect.command('resume-output', { id: 'bcdefghijkl', index: 0, position: 44, playing: true });
  assert.equal(room.session.playing, true);
  assert.equal(room.session.position, 44);
  await room.webSocketClose(reconnect.socket, 1006);
  await controller.command('pause');
  const again = await connect(windows.id, true, true);
  await again.command('resume-output', { id: 'bcdefghijkl', index: 0, position: 45, playing: true });
  assert.equal(room.session.playing, false);
});

test('transport changes retain artwork and a seek survives a concurrent volume update', () => {
  const pc = 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa';
  const phone = 'bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb';
  const devices = new Map([[pc, {}], [phone, {}]]);
  const image = 'https://lh3.googleusercontent.com/recording=w320-h320';
  const queue = [{ id: 'abcdefghijk', image }, { id: 'bcdefghijkl', image: image + '?token=private' }];
  let state = protocol.applyCommand(protocol.newSession(1000), { action: 'start', revision: 0, queue, index: 0 }, pc, devices, 1000);
  assert.equal(state.queue[0].image, image);
  assert.equal(state.queue[1].image, undefined);
  const version = state.queueVersion;
  state = protocol.applyCommand(state, { action: 'volume', revision: 1, volume: 20 }, phone, devices, 1100);
  state = protocol.applyCommand(state, { action: 'seek', revision: 1, position: 40, track: queue[0].id, index: 0 }, pc, devices, 1200);
  assert.equal(state.position, 40);
  assert.equal(state.seekVersion, 1);
  assert.equal(state.queueVersion, version);
  assert.equal(protocol.applyCommand(state,
    { action: 'seek', revision: state.revision, position: 50, track: queue[1].id, index: 0 }, pc, devices, 1200), null);
  state = protocol.applyCommand(state, { action: 'output-state', revision: state.revision,
    index: 0, id: queue[0].id, playing: true, position: 41, duration: 183 }, pc, devices, 2000);
  assert.equal(state.queue[0].duration, 183);
  const correction = { action: 'output-state', revision: state.revision, index: 0,
    id: queue[0].id, playing: true, position: 192, duration: 240.5 };
  assert.equal(protocol.applyCommand(state, correction, phone, devices, 3000), null);
  const measured = protocol.applyCommand(state, correction, pc, devices, 3000);
  assert.equal(measured.queue[0].duration, 240.5);
  assert.equal(measured.position, 192);
  assert.equal(measured.seekVersion, state.seekVersion);
  assert.equal(measured.queueVersion, version + 2);
  const shorter = protocol.applyCommand(measured, { ...correction, revision: measured.revision,
    duration: 164 }, pc, devices, 4000);
  assert.equal(shorter.position, 164);
  assert.equal(shorter.queue[0].duration, 164);
  assert.equal(state.seekVersion, 1);
  assert.equal(state.queueVersion, version + 1);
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

test('a stopped offline device is released only after explicit confirmation', () => {
  const prior = 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa';
  const phone = 'bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb';
  const peers = new Map([[phone, {}]]);
  const queue = [{ id: 'abcdefghijk', duration: 180 }];
  const state = { ...protocol.newSession(1000), queue, output: prior, index: 0,
    position: 72, handoff: { device: null, playing: false } };
  const recover = (peers, confirmedStopped) => protocol.applyCommand(state,
    { action: 'recover-output', revision: 0, confirmedStopped }, phone, peers, 2000);
  assert.equal(recover(peers, false), null);
  assert.equal(recover(new Map([...peers, [prior, {}]]), true), null);
  const updated = recover(peers, true);
  assert.equal(updated.playing, false);
  assert.equal(updated.output, null);
  assert.equal(updated.handoff, null);
  assert.equal(updated.position, 72);
  assert.equal(updated.queue, queue);
});

test('leaving Android moves to the sole remaining device after the old output stops', () => {
  const pc = 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa';
  const phone = 'bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb';
  const third = 'cccccccc-cccc-cccc-cccc-cccccccccccc';
  const peers = new Map([[pc, {}], [phone, {}]]);
  const queue = [{ id: 'abcdefghijk', duration: 180 }];
  for (const playing of [true, false]) {
    const start = { ...protocol.newSession(1000), queue, output: phone, index: 0, position: 35, playing };
    const leave = { action: 'leave-output', revision: 0 };
    assert.equal(protocol.applyCommand(start, leave, pc, peers, 1010), null);
    assert.equal(protocol.applyCommand(start, leave, phone, new Map([[phone, {}]]), 1010), null);
    assert.equal(protocol.applyCommand(start, leave, phone, new Map([...peers, [third, {}]]), 1010), null);
    const requested = protocol.applyCommand(start, leave, phone, peers, 1020);
    assert.equal(requested.output, phone);
    assert.deepEqual(requested.handoff, { device: pc, playing });
    const released = protocol.applyCommand(requested, { action: 'release-output', revision: 1, position: 36 }, phone, peers, 1030);
    assert.equal(released.output, pc);
    assert.equal(released.playing, playing);
    assert.equal(released.position, 36);
    assert.equal(released.queue, queue);
  }
});

test('taste signal reaches only authenticated peers and never edits playback',async()=>{
 const source=readFileSync(new URL('../src/device-relay.mjs',import.meta.url),'utf8')
  .replace(/^import .*$/gm,'').replaceAll('export ','');
 const Room=vm.runInNewContext(source+';DeviceSession',{...protocol,DurableObject:class{},TextEncoder});
 const sockets=[];let ready;
 const room=new Room({storage:{get:async()=>null,put:async()=>assert.fail('unexpected write')},
  getWebSockets:()=>sockets,blockConcurrencyWhile(fn){ready=fn()}});
 await ready;
 for(const id of ['desktop','phone',null]){
  let peer={id,window:Date.now(),messages:0};
  sockets.push({inbox:[],serializeAttachment:p=>peer=p,deserializeAttachment:()=>peer,send(data){this.inbox.push(JSON.parse(data))}});
 }
 const original=JSON.stringify(room.session);
 for(let i=0;i<3;i++)await room.webSocketMessage(sockets[0],JSON.stringify({type:'taste-changed',title:'private'}));
 assert.deepEqual(sockets[1].inbox,[{type:'taste-changed'}]);
 assert.equal(sockets[0].inbox.length+sockets[2].inbox.length,0);
 assert.equal(JSON.stringify(room.session),original);
});
