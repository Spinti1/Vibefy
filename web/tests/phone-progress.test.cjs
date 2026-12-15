const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync(require('node:path').join(__dirname,'../public/player.js'),'utf8');
function progress(duration){
 const nodes=new Map(),node=id=>{if(!nodes.has(id))nodes.set(id,{value:0,max:100});return nodes.get(id);};let observed;
 const c={$:node,media:{duration,currentTime:45},current:()=>({duration:180}),seekingSlider:false,pendingAudioSeek:null,shownPosition:()=>45,time:n=>String(n),lyricLines:[],window:{},navigator:{},Event,document:{dispatchEvent(){observed=node('mini-seek').value;}}};
 vm.createContext(c);vm.runInContext(source.slice(source.indexOf('function lyricIndex('),source.indexOf("audio.addEventListener('timeupdate'")),c);return {c,node,observed:()=>observed};
}
test('unknown stream duration uses track metadata and notifies Nyan after the slider is updated',()=>{
 const p=progress(NaN);p.c.updatePosition();assert.equal(p.node('seek').max,180);assert.equal(p.node('mini-seek').max,180);assert.equal(p.node('mini-progress').value,.25);assert.equal(p.observed(),45);
});

test('position is published through MediaSession itself for lock-screen progress',()=>{
 const p=progress(200);let state;p.c.navigator.mediaSession={setPositionState(value){state=value;}};
 p.c.updatePosition();assert.equal(state.position,45);assert.equal(state.duration,200);assert.equal(state.playbackRate,1);
});

test('lyric DOM updates only on line changes, including seeking backwards',()=>{
 const p=progress(200);let writes=0;
 const rows=[0,1].map(()=>({classList:{add(){writes++;},remove(){writes++;}},setAttribute(){},removeAttribute(){}}));
 Object.assign(p.c,{lyricLines:[{at:0},{at:60}],lyricOffset:0,activeLyric:-1,lyricScrollUntil:Infinity});
 p.node('lyrics-content').children=rows;
 p.c.updatePosition();p.c.updatePosition();assert.equal(writes,1);
 p.c.shownPosition=()=>80;p.c.updatePosition();assert.equal(writes,3);
 p.c.shownPosition=()=>20;p.c.updatePosition();assert.equal(writes,5);
 p.c.shownPosition=()=>-1;p.c.updatePosition();assert.equal(writes,6);
});
test('position updates never pull a dragged thumb back to the playing position',()=>{
 const p=progress(200);p.c.seekingSlider=true;p.node('seek').value=120;p.node('mini-seek').value=120;p.c.updatePosition();assert.equal(p.node('seek').value,120);assert.equal(p.node('mini-seek').value,120);assert.equal(p.node('position').textContent,'120');assert.equal(p.node('mini-progress').value,.6);
});

test('a remote speaker duration takes precedence over stale local audio',()=>{
 const p=progress(210);
 p.c.window.vibefyDeviceSync={remoteTransport:()=>({position:45,paused:false})};
 p.c.current=()=>({duration:240});
 p.c.updatePosition();
 assert.equal(p.node('seek').max,240);
 assert.equal(p.node('mini-duration').textContent,'240');
});

test('hidden queue rendering is deferred until explicitly opened',()=>{
 const calls=[],nodes={};const c={window:{},syncTransport(){},playOrder:()=>[0,1],$:id=>nodes[id]||(nodes[id]={getClientRects:()=>[],querySelectorAll:()=>[]}),queue:[{id:'a'},{id:'b'}],index:0,renderTracks:(...args)=>calls.push(args)};
 vm.createContext(c);vm.runInContext(source.slice(source.indexOf('function renderQueue('),source.indexOf("for(const id of ['mini-play'",source.indexOf('function renderQueue('))),c);c.renderQueue();assert.equal(calls.length,0);c.renderQueue(true);assert.equal(calls.length,1);assert.equal(calls[0][1][0].id,'b');
});

test('blocked or failed playback restores a Play state instead of leaving a false playing intent',()=>{
 const c={window:{},current:()=>null,playOrder:()=>[],index:-1,lookupSequence:0,pendingAudioSeek:{paused:false},playbackTimer:null,playbackError:false,$:()=>({}),audio:{pause(){c.paused=true;}},clearTimeout(){},selectLyricsTrack(){},updatePlay(){c.updates++;},toast(){},updates:0};
 vm.createContext(c);vm.runInContext(source.match(/function audioPlayFailed\([^\n]+/)[0]+'\n'+source.slice(source.indexOf('function playbackFailed('),source.indexOf('function syncTransport(')),c);
 c.audioPlayFailed({name:'NotAllowedError'});assert.equal(c.pendingAudioSeek.paused,true);assert.equal(c.updates,1);
 c.playbackFailed();assert.equal(c.pendingAudioSeek,null);assert.equal(c.paused,true);assert.equal(c.updates,2);
});
