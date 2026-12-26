const test=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const source=require('fs').readFileSync(require('path').join(__dirname,'../public/player.js'),'utf8');
test('preparation respects data saver, slow and fast connections',()=>{
 const depth=vm.runInNewContext('('+source.slice(source.indexOf('function preloadDepth'),source.indexOf('async function prepareNativeUpcoming'))+')');
 assert.equal(depth({saveData:true}),0);
 assert.equal(depth({effectiveType:'2g'}),1);
 assert.equal(depth(),2);
 assert.equal(depth({effectiveType:'4g',downlink:9}),3);
});
test('recovery ignores duplicate callbacks, user skips and delayed results', async()=>{
 let resolve;
 const calls=[];
 const song={id:'abcdefghijk',spotifyId:'a'};
 const c={window:{},current:()=>c.queue[c.index],index:0,queue:[song],lookupSequence:1,
  media:{currentTime:37},embedded:{active:true,wantsPlayback:true},recoveredTracks:new WeakSet(),recoveringTracks:new WeakSet(),
  lookupPlaybackTrack:()=>new Promise(r=>resolve=r),loadCurrent:(...a)=>calls.push(a), playbackFailed:()=>calls.push('failed')};
 const start=source.indexOf('embedded.onError=async');
 vm.runInNewContext(source.slice(start,source.indexOf("document.addEventListener('visibilitychange'",start)),c);
 const first=c.embedded.onError('error');
 await c.embedded.onError('error');
 c.lookupSequence++;
 resolve({id:'bcdefghijkl'});
 await first;
 assert.deepEqual(calls,[]);
 assert.equal(c.queue[0],song);
 c.queue=[{...song}];
 const second=c.embedded.onError('error');
 c.embedded.wantsPlayback=false;
 resolve({id:'bcdefghijkl'});
 await second;
 assert.deepEqual(calls,[[true,37]]);
 assert.equal(c.queue[0].id,'bcdefghijkl');
});

test('verified reserves are exhausted in order without repeated searches',async()=>{
 const song={id:'a'.repeat(11),spotifyId:'a',alternatives:['b'.repeat(11),'c'.repeat(11)]};
 const calls=[];
 const c={window:{},current:()=>c.queue[0],index:0,queue:[song],lookupSequence:1,
  media:{currentTime:19},embedded:{active:true,wantsPlayback:true},recoveredTracks:new WeakSet(),recoveringTracks:new WeakSet(),
  lookupPlaybackTrack:()=>assert.fail('unexpected catalogue search'),loadCurrent:(...a)=>calls.push(a), playbackFailed:()=>calls.push('failed')};
 const start=source.indexOf('embedded.onError=async');
 vm.runInNewContext(source.slice(start,source.indexOf("document.addEventListener('visibilitychange'",start)),c);
 for(const id of ['b','c']){
  await c.embedded.onError('error');
  assert.equal(c.queue[0].id,id.repeat(11));
 }
 await c.embedded.onError('error');
 assert.deepEqual(calls,[[false,19],[false,19],'failed']);
});
