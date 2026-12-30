const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const source=require('fs').readFileSync(require('path').join(__dirname,'../public/player.js'),'utf8');
function player(){
 const created=[];
 const ctx={audio:{duration:90,currentTime:88,readyState:4,volume:.8},preferredVolume:80,
  window:{vibefyPreferences:{crossfade:4}},navigator:{},embedded:{},soundcloud:{},
  index:0,queue:[{id:'jv:a'},{id:'jv:b'},{id:'jv:c'}],playOrder:()=>[0,2,1],current:()=>ctx.queue[0],
  setInterval:()=>1,clearInterval:()=>{},
  Audio:class{
   constructor(){created.push(this);this.duration=100;this.currentTime=0;this.readyState=4}
   play(){this.paused=false;return Promise.resolve()}
   pause(){this.paused=true}
   removeAttribute(){}
   load(){}
  }};
 const a=source.indexOf('let overlap=null;');
 vm.runInNewContext(source.slice(a,source.indexOf('if(!window.vibefyNativePlayback){',a)),ctx);
 return {ctx,created};
}
test('direct overlap follows shuffled order and immediately restores volume on pause',()=>{
 const {ctx,created}=player();ctx.blendNext();
 assert.ok(created[0].src.endsWith('/c'));
 created[0].currentTime=2;ctx.blendNext();
 assert.equal(ctx.audio.volume,created[0].volume);
 assert.ok(Math.abs(Math.hypot(ctx.audio.volume,created[0].volume)-.8)<1e-8);
 ctx.audio.paused=true;ctx.blendNext();
 assert.equal(ctx.audio.volume,.8);assert.ok(created[0].paused);
});
test('disabled, Jam, and unsupported destinations do not open another stream',()=>{
 const {ctx,created}=player();
 ctx.window.vibefyPreferences.crossfade=0;ctx.blendNext();
 ctx.window.vibefyPreferences.crossfade=5;ctx.window.vibefyJam={active:true};ctx.blendNext();
 ctx.window.vibefyJam.active=false;ctx.queue[2]={id:'abcdefghijk'};ctx.blendNext();
 assert.equal(created.length,0);assert.equal(ctx.audio.volume,.8);
});

test('a stalled overlap restores the full outgoing level without resuming mid-fade',()=>{
 const {ctx,created}=player();ctx.blendNext();
 const next=created[0]; next.currentTime=1;ctx.blendNext();
 assert.ok(ctx.audio.volume<.8);
 next.readyState=2;ctx.blendNext();
 assert.equal(ctx.audio.volume,.8);assert.ok(next.paused);
 next.readyState=4;ctx.blendNext();assert.equal(ctx.audio.volume,.8);assert.ok(next.paused);
});
test('handoff keeps the decoded element, clock and handlers without a reload',()=>{
 const {ctx,created}=player();ctx.blendNext();
 const old=ctx.audio, incoming=created[0];
 incoming.currentTime=1.5;ctx.blendNext();
 let installed,attached;
 Object.assign(old,{id:'audio',addEventListener(){},removeEventListener(){},removeAttribute(){},load(){},replaceWith(el){installed=el}});
 incoming.addEventListener=type=>{attached=type};
 incoming.load=()=>assert.fail('reloaded incoming audio');
 ctx.onAudio('playing',()=>{});
 assert.equal(ctx.keepOverlap(ctx.queue[1]),false);
 assert.equal(ctx.keepOverlap(ctx.queue[2]),true);
 assert.equal(ctx.audio,incoming);
 assert.equal(installed,incoming);
 assert.equal(attached,'playing');
 assert.equal(ctx.audio.currentTime,1.5);
 assert.equal(ctx.audio.volume,.8);
 assert.equal(ctx.audio.paused,false);
});
