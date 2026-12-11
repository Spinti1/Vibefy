const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '../public/device-sync.js'), 'utf8');
const pc = 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa';
const phone = 'bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb';
const queue = [{ id: 'abcdefghijk', duration: 180 }];
const settle = () => new Promise(setImmediate);

function player({ connected = true, id = phone, playingLocally = false, confirm = () => false } = {}) {
  const sockets = [], events = {}, calls = [];
  const nodes = {
    'device-sync-status': {},
    'device-sync-outputs': { replaceChildren(...buttons) { this.buttons = buttons; } }
  };
  class Socket {
    static OPEN = 1;
    readyState = Socket.OPEN;
    sent = [];
    constructor() { sockets.push(this); }
    send(json) { this.sent.push(JSON.parse(json)); }
    close() { this.readyState = 3; }
    snapshot(output, revision = 1, index = 0, patch = {}, devices = [{ id: pc, name: "PC" }, { id: phone, name: "Android" }]) {
      this.onmessage({ data: JSON.stringify({ type: 'session', now: 10000,
        state: { output, revision, queue: index < 0 ? [] : queue, index, position: 37, updatedAt: 10000, playing: index >= 0, queueVersion: 1, seekVersion: 0, ...patch },
        devices }) });
    }
  }
  const account = { connected, sessionRevision: 0,
    async deviceTicket() { calls.push('ticket'); return 'fixture-ticket'; } };
  const window = {
    confirm, vibefyYouTube: account, vibefyNativeInfo: { platform: 'android' },
    vibefyPlayerBridge: {
      deviceQueue: () => ({ queue, index: 0, position: 37, paused: !playingLocally }),
      applyDeviceSession: (state, _previous, device) => calls.push(state.output === device ? 'local' : 'remote'),
      confirmDeviceOutputStopped: async () => { calls.push('confirm-stop'); return 37; },
      suspendDeviceOutput: () => calls.push('suspend')
    },
    addEventListener(name, callback) { events[name] = callback; }
  };
  vm.runInNewContext(source, {
    document: { getElementById: name => nodes[name], createElement: () => ({ setAttribute() {} }), addEventListener() {} },
    window, WebSocket: Socket, crypto: { randomUUID: () => id }, performance: { now: () => 10000 },
    setTimeout: () => 1, clearTimeout() {}, setInterval: () => 1, clearInterval() {}
  });
  return { window, account, sockets, events, calls, outputs: nodes['device-sync-outputs'] };
}

test('opening a signed-in device joins the current output without starting local audio', async () => {
  for (const [first, second] of [[pc, phone], [phone, pc]]) {
    const client = player({ id: second });
    await settle();
    const [ws] = client.sockets;
    ws.onopen();
    assert.equal(ws.sent[0].id, second);
    ws.snapshot(first);
    assert.deepEqual(client.calls, ['ticket', 'remote']);
    assert.equal(client.window.vibefyDeviceSync.remoteTransport().position, 37);
    client.outputs.buttons.find(button => button.textContent === 'Switch to this device').onclick();
    assert.equal(ws.sent.at(-1).action, 'transfer');
    assert.equal(ws.sent.at(-1).device, second);
  }
});

test('local playback already in progress seeds an empty session once after account restoration', async () => {
  const client = player({ connected: false, playingLocally: true });
  assert.equal(client.sockets.length, 0);
  client.account.connected = true;
  client.events['vibefy-account']();
  client.events['vibefy-account']();
  await settle();
  assert.equal(client.sockets.length, 1);
  const [ws] = client.sockets;
  ws.snapshot(null, 0, -1);
  ws.snapshot(null, 0, -1);
  assert.equal(ws.sent.length, 1);
  assert.equal(ws.sent[0].action, 'start');
  assert.equal(ws.sent[0].position, 37);
});

test('Jam waits for playback release and Connect returns automatically after it ends', async () => {
  const client = player();
  await settle();
  const [ws] = client.sockets;
  ws.snapshot(phone);
  const connect = client.window.vibefyDeviceSync;
  const entering = connect.pauseForJam();
  await settle();
  assert.equal(ws.sent.at(-1).action, 'detach-output');
  assert.equal(ws.readyState, 1);
  ws.snapshot(null, 2);
  assert.equal(await entering, true);
  assert.equal(ws.readyState, 3);
  connect.resumeAfterJam();
  await settle();
  assert.equal(client.sockets.length, 2);
});

test('both controllers preview a seek while compact volume updates arrive', async () => {
  for (const [output, controller] of [[pc, phone], [phone, pc]]) {
    const client = player({ id: controller });
    await settle();
    const [ws] = client.sockets;
    ws.onopen();
    assert.equal(ws.sent[0].compact, true);
    ws.snapshot(output);
    const connect = client.window.vibefyDeviceSync;
    assert.equal(connect.command('seek', { position: 72 }), true);
    assert.deepEqual(ws.sent.at(-1), {
      action: 'seek', index: 0, position: 72, track: queue[0].id, revision: 1
    });
    ws.snapshot(output, 2, 0, { queue: undefined, volume: 43 });
    assert.equal(connect.seekPreview(), 72);
    assert.equal(ws.readyState, 1);
    ws.snapshot(output, 3, 0, { queue: undefined, position: 72, seekVersion: 1 });
    assert.equal(connect.seekPreview(), null);
    assert.equal(connect.remoteTransport().position, 72);
  }
});

test('recovering an offline output never starts or releases it without confirmation', async () => {
  let confirmed = false;
  const client = player({ confirm: () => confirmed });
  await settle();
  const [ws] = client.sockets;
  ws.onopen();
  ws.snapshot('cccccccc-cccc-cccc-cccc-cccccccccccc', 2, 0, {
    playing: false, handoff: { device: null, playing: false }
  });
  const button = client.outputs.buttons.find(item => item.textContent === 'Release offline device');
  assert.ok(button);
  button.onclick();
  assert.equal(ws.sent.length, 1);
  confirmed = true;
  button.onclick();
  assert.deepEqual(ws.sent[1], { action: 'recover-output', confirmedStopped: true, revision: 2 });
});

test('leaving Android requests a handoff only when the phone owns playback and one other device is online', async () => {
  const client = player();
  await settle();
  const [ws] = client.sockets;
  ws.onopen();
  const sync = client.window.vibefyDeviceSync;
  ws.snapshot(pc);
  sync.leaveAndroidApp();
  ws.snapshot(phone, 2, 0, {}, [{ id: phone, name: 'Android' }]);
  sync.leaveAndroidApp();
  ws.snapshot(phone, 2);
  assert.equal(ws.sent.length, 1);
  sync.leaveAndroidApp();
  assert.deepEqual(ws.sent[1], { action: 'leave-output', revision: 2 });
  ws.snapshot(phone, 3, 0, { handoff: { device: pc, playing: true } });
  await settle();
  assert.deepEqual(ws.sent[2], { action: 'release-output', position: 37, revision: 3 });
  assert.equal(client.calls.at(-1), 'confirm-stop');
});
