const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
function page(){const packets=[],events=[],window={vibefyNativeInfo:{backgroundAudio:true},VibefyMobile:{postMessage:p=>packets.push(JSON.parse(p))}};vm.runInNewContext(fs.readFileSync(path.join(__dirname,'../public/native-playback.js'),'utf8'),{window,EventTarget,Event,setTimeout:()=>0,document:{dispatchEvent:e=>events.push(e)},CustomEvent:class{constructor(type,o){this.type=type;this.detail=o.detail;}}});return{window,api:window.vibefyNativePlayback,packets,events};}
test('native queue is loaded once; pause, seek, volume and modes use the Android media session',()=>{const p=page(),tracks=[{id:'abcdefghijk',title:'One'},{id:'lmnopqrstuv',title:'Two'}];p.api.loadQueue(tracks,0,false,0,false,false);p.api.syncQueue(tracks,0,false,false);assert.equal(p.packets.filter(p=>p.command==='queue').length,1);p.api.pause();p.api.currentTime=42;p.api.volume=.4;p.api.modes(true,true);assert.deepEqual(p.packets.slice(-4).map(p=>p.command),['pause','seek','volume','modes']);assert.equal(p.packets.at(-3).position,42000);assert.equal(p.api.paused,true);});
test('native failures dispatch one error and stale queue snapshots cannot overwrite current playback',()=>{const p=page();let errors=0;p.api.addEventListener('error',()=>errors++);p.api.loadQueue([{id:'abcdefghijk'}],0,false,0,false,false);p.api.loadQueue([{id:'lmnopqrstuv'}],0,true,7,false,false);p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',position:100});assert.equal(p.api.currentTime,7);p.window.vibefyNativePlaybackState({generation:2,error:'Unavailable'});p.window.vibefyNativePlaybackState({generation:2,error:'Unavailable'});assert.equal(errors,1);});
test('Android track transitions update the interface without asking JavaScript to advance the queue',()=>{const p=page();p.api.loadQueue([{id:'abcdefghijk'},{id:'lmnopqrstuv'}],0,false,0,false,false);p.window.vibefyNativePlaybackState({generation:1,id:'lmnopqrstuv',index:1,position:3,duration:180,paused:false,ready:true});assert.equal(p.events.at(-1).detail.id,'lmnopqrstuv');assert.equal(p.api.duration,180);assert.equal(p.packets.filter(p=>p.command==='queue').length,1);assert.throws(()=>p.api.loadQueue([{id:'https://evil.test/audio'}],0,false,0,false,false));});
test('unmatched playlist entries do not block Android playback or renumber native next and previous in the UI',()=>{
 const p=page(),tracks=[{id:'abcdefghijk'},{id:'spotify:unmatched'},{id:'lmnopqrstuv'}];
 p.api.loadQueue(tracks,2,false,0,false,false);
 assert.deepEqual(p.packets.at(-1).tracks,[tracks[0],tracks[2]]);
 assert.equal(p.packets.at(-1).index,1);
 p.api.previous();
 assert.equal(p.packets.at(-1).command,'previous');
 p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',index:0});
 assert.equal(p.events.at(-1).detail.index,0);
 p.api.next();
 assert.equal(p.packets.at(-1).command,'next');
 p.window.vibefyNativePlaybackState({generation:1,id:'lmnopqrstuv',index:1});
 assert.equal(p.events.at(-1).detail.index,2);
});

test('Android sends exact authorized recording hashes in shuffle order',()=>{
 const p=page(),hash='f'.repeat(64);
 const tracks=[{id:'abcdefghijk'},{id:'audio:'+hash,audioId:hash},{id:'lmnopqrstuv'}];
 p.window.vibefyNativeInfo.offlineAudio=true;
 p.api.loadQueue(tracks,0,false,0,false,false,[0,2,1]);
 assert.deepEqual(p.packets.at(-1).tracks,[tracks[0],tracks[2],tracks[1]]);
 p.window.vibefyNativePlaybackState({generation:1,id:tracks[1].id,index:2});
 assert.equal(p.events.at(-1).detail.index,1);
 assert.throws(()=>p.api.loadQueue([{id:'https://invalid.example',audioId:hash}],0,false,0,false,false));
});

test('media-session connection failures leave loading state and surface an error',()=>{const p=page();let failed=0;p.api.addEventListener('error',()=>failed++);p.api.loadQueue([{id:'abcdefghijk'}],0,false,0,false,false);p.window.vibefyNativePlaybackState({generation:0,error:'Connection unavailable'});assert.equal(failed,1);});

test('late native callbacks cannot replace a newly selected recording while its source resolves',()=>{const p=page();p.api.loadQueue([{id:'abcdefghijk'}],0,false,0,false,false);p.api.expectTrack('lmnopqrstuv');p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',position:99,ready:true});assert.equal(p.api.currentTime,0);assert.equal(p.events.length,0);});

test('position ticks do not redraw every playlist row or replace the native queue',()=>{const p=page();p.api.loadQueue([{id:'abcdefghijk'}],0,false,0,false,false);p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',index:0,position:1});p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',index:0,position:2});assert.equal(p.events.filter(event=>event.type==='vibefy-native-track').length,0);assert.equal(p.api.currentTime,2);});

test('reattaching Android to a running service keeps its queue and advances the generation on the next explicit selection',()=>{
 const p=page(),tracks=[{id:'abcdefghijk'},{id:'lmnopqrstuv'}];
 p.window.vibefyNativePlaybackState({generation:14,id:tracks[1].id,index:8,paused:false,ready:true});
 p.api.syncQueue([tracks[1]],0,false,false);
 assert.equal(p.packets.filter(packet=>packet.command==='queue').length,0);
 p.api.next();
 assert.equal(p.packets.at(-1).command,'next');
 p.api.loadQueue(tracks,0,false,0,false,false);
 assert.equal(p.packets.at(-1).generation,15);
 p.window.vibefyNativePlaybackState({generation:14,id:tracks[1].id,index:8,position:45});
 assert.equal(p.api.currentTime,0);
});


test('Android applies the latest drag order after an earlier queue edit is acknowledged',()=>{
 const p=page(),tracks=['abcdefghijk','lmnopqrstuv','wxyzabcdefg'].map(id=>({id}));
 p.window.vibefyNativeInfo.preservePlaybackOnQueueSync=true;
 p.api.loadQueue(tracks,0,true,42,false,false);
 p.api.syncQueue(tracks,0,false,false,[0,2,1]);
 assert.equal(p.packets.at(-1).preservePlayback,true);
 p.api.syncQueue(tracks,0,false,false,[0,1,2]);
 assert.equal(p.packets.filter(packet=>packet.command==='queue').length,2);
 p.window.vibefyNativePlaybackState({generation:2,id:tracks[0].id,index:0,position:42,paused:true});
 assert.deepEqual(p.packets.at(-1).tracks.map(track=>track.id),tracks.map(track=>track.id));
 assert.equal(p.packets.at(-1).position,42000);
 assert.equal(p.packets.at(-1).paused,true);
 assert.equal(p.packets.at(-1).generation,3);
});

test('a failed or replaced track can still confirm a native pause for Connect',()=>{
 const p=page();p.api.loadQueue([{id:'abcdefghijk'}],0,false,0,false,false);
 p.api.expectTrack('lmnopqrstuv');
 p.window.vibefyNativePlaybackState({generation:0,id:'abcdefghijk',position:11,paused:true,playing:false});
 p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',position:12,paused:true,playing:true});
 assert.equal(p.events.length,0);
 p.window.vibefyNativePlaybackState({generation:1,id:'abcdefghijk',position:13,paused:true,playing:false,error:'Unavailable'});
 assert.equal(p.events.length,1);
 assert.equal(p.events[0].type,'vibefy-native-paused');
 assert.equal(p.events[0].detail.position,13);
});

test('after a cold resume, a repeated song maps to its actual shuffle slot',()=>{
 const p=page(),tracks=[{id:'abcdefghijk'},{id:'lmnopqrstuv'},{id:'spotify:missing'},{id:'abcdefghijk'}];
 const order=[1,0,2,3];
 p.window.vibefyNativePlaybackState({generation:0,id:'abcdefghijk',index:2,count:3,paused:true,position:72.4});
 assert.equal(p.api.restoreOrder(tracks,order),3);
 p.api.adoptQueue(tracks,order,false);
 assert.equal(p.api.currentTime,72.4);
 assert.equal(p.api.canMoveTo(0),true);
 assert.equal(p.api.canMoveTo(2),false);
 p.api.play();
 assert.equal(p.packets.at(-1).command,'play');
 assert.equal(p.packets.filter(t=>t.command==='queue').length,0);
 p.window.vibefyNativePlaybackState({generation:0,id:'abcdefghijk',index:1,count:3,paused:false,position:1});
 assert.equal(p.api.snapshot().index,0);
});

test('a disconnected empty service cannot keep a stale audio source',()=>{
 const p=page();
 p.api.loadQueue([{id:'abcdefghijk'}],0,true,17,false,false);
 p.window.vibefyNativePlaybackState({generation:1,id:'',index:0,count:0,paused:true,position:0});
 assert.equal(p.api.getAttribute('src'),'');
 assert.equal(p.api.canMoveTo(0),false);
});

test('native queues hand back to the page before a widget track, including shuffle and repeat',()=>{
 const p=page(),tracks=[{id:'abcdefghijk'},{id:'sc:47'},{id:'12345678901'},{id:'lmnopqrstuv'}];
 p.api.loadQueue(tracks,3,false,0,false,true,[3,0,1,2]);
 assert.deepEqual(p.packets.at(-1).tracks,[tracks[3],tracks[0]]);
 assert.equal(p.packets.at(-1).repeat,false);
 p.api.modes(false,true);
 assert.equal(p.packets.at(-1).repeat,false);
 let ends=0;p.api.addEventListener('ended',()=>ends++);
 const last={id:tracks[0].id,index:1,generation:1,ended:true};
 p.window.vibefyNativePlaybackState(last);p.window.vibefyNativePlaybackState(last);
 assert.equal(ends,1);assert.equal(p.api.snapshot().index,0);
 p.api.loadQueue(tracks,2,false,0,false,true,[3,0,1,2]);
 assert.deepEqual(p.packets.at(-1).tracks,[tracks[2]]);
 p.api.loadQueue([tracks[2]],0,false,0,false,true);
 assert.equal(p.packets.at(-1).repeat,true);
});
