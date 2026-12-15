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

function player({ hidden = false, storage = new Map(), scope = 'a'.repeat(64), desktop = false, connected = true, id = phone, playingLocally = false, confirm = () => false, checkpoint } = {}) {
  const messages = [], sockets = [], events = {}, calls = [], timers = new Map();
  let clock = 10000, nextTimer = 0;
  const nodes = {
    'phone-output': {},
    'phone-output-panel': {hidden:true},
    'phone-output-remember': {},
    'phone-output-reconnect': {},
    'phone-output-detail': {},
    'phone-output-switch': { setAttribute(key,value){this[key]=value;} },
    'phone-output-choices': { replaceChildren(...buttons){this.buttons=buttons;} },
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
        outputSeenAt: patch.outputSeenAt, state: { output, revision, queue: index < 0 ? [] : queue, index, position: 37, updatedAt: 10000, playing: index >= 0, queueVersion: 1, seekVersion: 0, ...patch },
        devices }) });
    }
  }
  const account = { connected, sessionRevision: 0,
    async deviceTicket() { calls.push('ticket'); return scope+'.fixture-ticket'; } };
  const window = {
    VibefyMobile:desktop?undefined:{postMessage:value=>messages.push(JSON.parse(value))},
    confirm, vibefyYouTube: account, vibefyNativeInfo: desktop ? undefined : { platform: 'android', backgroundAudio: Boolean(checkpoint) },
    vibefyPlayerBridge: {
      deviceOutputCheckpoint: () => checkpoint,
      deviceQueue: () => ({ queue, index: 0, position: 37, paused: !playingLocally }),
      applyDeviceSession: (state, _previous, device) => calls.push(state.output === device ? 'local' : 'remote'),
      confirmDeviceOutputStopped: async () => { calls.push('confirm-stop'); return 37; },
      suspendDeviceOutput: () => calls.push('suspend')
    },
    addEventListener(name, callback) { events[name] = callback; }
  };
  vm.runInNewContext(source, {
    localStorage:{getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
    document: { hidden, getElementById: name => nodes[name], createElement: () => ({ setAttribute(k,v) {this[k]=v;} }), addEventListener(k,f) {events[k]=f;} },
    window, WebSocket: Socket, crypto: { randomUUID: () => id }, performance: { now: () => clock },
    setTimeout: fn => { timers.set(++nextTimer,fn); return nextTimer; }, clearTimeout: id => timers.delete(id), setInterval: () => 1, clearInterval() {}
  });
  return { messages, timers, nodes, window, account, sockets, events, calls, setClock: now => { clock = now; }, outputs: nodes['device-sync-outputs'] };
}

test('picker always lists current and remote devices and waits for an explicit choice',async()=>{
 const {nodes,sockets}=player();await settle();
 const ws=sockets[0];ws.onopen();ws.snapshot(pc);
 const picker=nodes['phone-output-switch'],choices=nodes['phone-output-choices'];
 picker.onclick();
 assert.equal(nodes['phone-output-panel'].hidden,false);
 assert.equal(choices.buttons.length,2);
 assert.equal(choices.buttons[0]['aria-pressed'],'true');
 assert.equal(choices.buttons[0].disabled,true);
 assert.equal(ws.sent.length,1);
 const select=choices.buttons[1];select.onclick();select.onclick();
 assert.equal(ws.sent.filter(m=>m.action==='transfer').length,1);
 assert.equal(ws.sent.at(-1).device,phone);
 ws.snapshot(pc,2,0,{handoff:{device:phone}});
 assert.ok(choices.buttons.every(b=>b.disabled));
 ws.snapshot(phone,3);
 assert.equal(choices.buttons[1]['aria-pressed'],'true');
 choices.buttons[0].onclick();
 assert.equal(ws.sent.at(-1).device,pc);
 ws.snapshot(phone,4,0,{},[{id:phone,name:'Phone'}]);
 assert.equal(choices.buttons.length,1);
 ws.close();ws.onclose();
 assert.equal(nodes['phone-output-detail'].textContent,'Reconnecting…');
});

test('two phones and a third destination are separately selectable without guessing',async()=>{
 const {nodes,sockets}=player();await settle();
 const ws=sockets[0];ws.onopen();
 ws.snapshot(phone,1,0,{},[{id:phone,name:'Vibefy Android'},{id:pc,name:'Vibefy Android'},{id:'tablet',name:'Tablet'}]);
 nodes['phone-output-switch'].onclick();
 const choices=nodes['phone-output-choices'];
 assert.equal(choices.buttons.length,3);
 assert.match(choices.buttons[1].textContent,/AAAA/);
 choices.buttons[2].onclick();
 assert.equal(ws.sent.at(-1).device,'tablet');
});

test('remembered speaker restores once in an idle session only, with account isolation',async()=>{
 const storage=new Map();
 const first=player({storage});await settle();
 first.sockets[0].snapshot(pc);
 const remember=first.nodes['phone-output-remember'];
 remember.checked=true;remember.onchange();
 assert.ok(!JSON.stringify([...storage]).includes('fixture-ticket'));
 for(const [scope,output,expected] of [['a',null,1],['b',null,0],['a',phone,0],['a',pc,0]]){
   const next=player({storage,scope:scope.repeat(64)});await settle();
   const ws=next.sockets[0];ws.snapshot(output,1,-1);ws.snapshot(output,1,-1);
   assert.equal(ws.sent.length,expected);
   if(expected)assert.deepEqual(ws.sent[0],{action:'transfer',device:pc,revision:1});
 }
 remember.checked=false;remember.onchange();
 const off=player({storage});await settle();off.sockets[0].snapshot(null,1,-1);
 assert.equal(off.sockets[0].sent.length,0);
});

test('leaving a paired phone does not move audio from speakers and pause keeps the bridge alive',async()=>{
 const {window,sockets,messages}=player();await settle();
 const ws=sockets[0],devices=[{id:pc,name:'Vibefy Android'},{id:phone,name:'Vibefy Android'}];
 ws.snapshot(phone,1,0,{},devices);window.vibefyDeviceSync.leaveAndroidApp();
 ws.snapshot(phone,2,0,{playing:false},devices);
 assert.equal(messages.at(-1).active,true);
 ws.snapshot(phone,3,0,{playing:true},devices);
 assert.equal(ws.sent.length,0);
 ws.snapshot(phone,4,0,{playing:false},[devices[1]]);
 assert.equal(messages.at(-1).active,false);
});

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
  const client = player({ desktop: true, confirm: () => confirmed });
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

test('a saved playback state cannot report active audio from an absent device', async () => {
  const client = player();
  await settle();
  const [ws] = client.sockets;
  ws.onopen();
  ws.snapshot(pc, 1, 0, {}, [{ id: phone, name: 'Android' }]);
  assert.equal(client.window.vibefyDeviceSync.remoteTransport().paused, true);
  assert.equal(client.window.vibefyDeviceSync.remoteTransport().position, 37);
  client.window.vibefyDeviceSync.toggle();
  assert.equal(ws.sent.at(-1).action, 'play');
});

test('a locked phone reclaims the interrupted output on wake at its native checkpoint', async () => {
  const checkpoint = { id: queue[0].id, index: 0, position: 54, paused: false };
  const client = player({ checkpoint });
  await settle();
  const first = client.sockets[0];
  first.onopen();
  assert.equal(first.sent[0].resumeOutput, true);
  first.snapshot(phone);
  first.close();
  first.onclose();
  assert.equal(client.calls.at(-1), 'suspend');
  client.events['vibefy-android-resumed']();
  await settle();
  const returning = client.sockets[1];
  returning.onopen();
  returning.snapshot(phone, 2, 0, { playing: false, handoff: { device: null, playing: true, interrupted: true } });
  assert.deepEqual(returning.sent.at(-1), {
    action: 'resume-output', revision: 2, id: queue[0].id, index: 0, position: 54, playing: true
  });
  assert.ok(!client.calls.includes('confirm-stop'));
  returning.snapshot(phone, 3, 0, { position: 54 });
  assert.equal(client.calls.at(-1), 'local');
});

test('screen-off native tick checks a paused speaker and accepts remote play and next',async()=>{
 const p=player({hidden:true});await settle();
 const ws=p.sockets[0];ws.onopen();
 const songs=[...queue,{id:'bbbbbbbbbbb',duration:200}];
 ws.snapshot(phone,1,0,{queue:songs,playing:false});
 p.events['vibefy-native-state']({detail:{ready:false}});
 assert.equal(ws.sent.at(-1).type,'ping');
 ws.onmessage({data:JSON.stringify({type:'pong'})});
 ws.snapshot(phone,2,0,{queue:songs,playing:true});
 ws.snapshot(phone,3,1,{queue:songs,playing:true});
 assert.deepEqual(p.calls.slice(-3),['local','local','local']);
 assert.equal(p.messages.at(-1).active,true);
 ws.close();ws.onclose();p.setClock(21000);
 p.events['vibefy-native-state']({detail:{ready:false}});
 await settle();
 assert.equal(p.sockets.length,2);
});

test('a missing output heartbeat stops the controller timer instead of playing in empty space', async () => {
  const client = player({ id: pc });
  await settle();
  const ws = client.sockets[0];
  ws.snapshot(phone, 1, 0, { outputSeenAt: 10000 });
  assert.equal(client.window.vibefyDeviceSync.remoteTransport().paused, false);
  client.setClock(37000);
  const stale = client.window.vibefyDeviceSync.remoteTransport();
  assert.equal(stale.paused, true);
  assert.equal(stale.position, 62);
  client.setClock(42000);
  assert.equal(client.window.vibefyDeviceSync.remoteTransport().position, stale.position);
});

test('phone releases a paused offline output once, preserving queue without autoplay', async () => {
  const {sockets, timers, outputs} = player();
  await settle();
  const ws = sockets[0];
  ws.onopen();
  assert.equal(ws.sent[0].name, 'Vibefy Android');
  const gone = () => ws.snapshot(pc, 2, 0, {playing:false, handoff:{device:null, interrupted:true}}, [{id:phone}]);
  gone();
  gone();
  assert.equal(timers.size, 1);
  assert.ok(!outputs.buttons.some(b => b.textContent === 'Release offline device'));
  assert.equal(ws.sent.length, 1);
  [...timers.values()][0]();
  assert.deepEqual(ws.sent.slice(1), [{action:'recover-output', confirmedStopped:true, revision:2}]);
});
test('a returning output cancels phone recovery even when the revision stays the same', async () => {
  const {sockets, timers} = player();
  await settle();
  const ws = sockets[0], patch = {playing:false, handoff:{device:null}};
  ws.onopen();
  ws.snapshot(pc, 2, 0, patch, [{id:phone}]);
  const stale = [...timers.values()][0];
  ws.snapshot(pc, 2, 0, patch);
  stale();
  assert.equal(ws.sent.length, 1);
  assert.equal(timers.size, 0);
});

test('only the speaker repairs a wrong length and corrects delayed startup without a seek', async () => {
  const p = player();
  await settle();
  const ws = p.sockets[0];
  ws.snapshot(phone);
  p.setClock(12000);
  const emit = fields => p.events['vibefy-native-state']({detail: {
    ready:true, id:queue[0].id, index:0, paused:false, playing:true, position:39, duration:180, ...fields
  }});
  emit({position:38.88});
  const updates = () => ws.sent.filter(m => m.action === 'output-state');
  assert.equal(updates().length,0);
  emit({position:37.5});
  assert.equal(updates()[0].position,37.5);
  p.setClock(13000);
  emit({duration:240,position:40});
  assert.equal(updates()[1].duration,240);
  ws.snapshot(pc,2);
  p.setClock(14000);
  emit({duration:200});
  assert.equal(updates().length,2);
});

test('browser speaker reports real position only after local playback starts', async () => {
  const p = player({desktop:true});
  await settle();
  const ws = p.sockets[0];
  ws.snapshot(phone);
  p.setClock(12000);
  p.window.vibefyDeviceSync.reportBrowserClock(0,queue[0].id,225,37.9);
  assert.equal(ws.sent.at(-1).action,'output-state');
  assert.equal(ws.sent.at(-1).duration,225);
  assert.equal(ws.sent.at(-1).position,37.9);
});

test('a late native report advances from the sample and cannot undo a new seek', async () => {
  const p = player({hidden:true});
  await settle();
  const ws = p.sockets[0];
  ws.snapshot(phone);
  const event = {detail:{id:queue[0].id,index:0,ready:true,playing:true,paused:false,duration:240,position:37}};
  p.events['vibefy-native-state'](event);
  const first = [...p.timers.values()].at(-1);
  p.setClock(10450);
  first();
  assert.equal(ws.sent.at(-1).position,37.45);
  p.events['vibefy-native-state'](event);
  const delayed = [...p.timers.values()].at(-1);
  ws.snapshot(phone,2,0,{seekVersion:1,position:80});
  p.setClock(11000);
  delayed();
  assert.equal(ws.sent.filter(m=>m.action==='output-state').length,1);
});
