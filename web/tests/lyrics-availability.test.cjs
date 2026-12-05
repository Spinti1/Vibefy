const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../public/player.js'),'utf8');
function page(response,failed=false){const buttons=[{hidden:false},{hidden:false}],track={id:'abcdefghijk',title:'Example',artist:'Artist',duration:200};let requests=0;const context={document:{querySelectorAll:()=>buttons},lyricsTrack:track,current:()=>track,URLSearchParams,AbortSignal,Date,Map,String,Math,fetch:async()=>{requests++;if(failed)throw Error('Offline');return {ok:true,json:async()=>response};}};vm.createContext(context);vm.runInContext(source.slice(source.indexOf('const lyricRequests='),source.indexOf('async function loadLyrics')),context);return {context,track,buttons,requests:()=>requests};}
test('confirmed missing lyrics hide both actions, while concurrent checks share one lookup',async()=>{const p=page({plain:'',synced:'',complete:true});await Promise.all([p.context.probeLyrics(p.track),p.context.probeLyrics(p.track)]);assert.ok(p.buttons.every(b=>b.hidden));assert.equal(p.requests(),1);});
test('incomplete providers and network errors never hide a potentially available lyric action',async()=>{for(const p of [page({plain:'',synced:'',complete:false}),page({},true)]){await p.context.probeLyrics(p.track);assert.ok(p.buttons.every(b=>!b.hidden));}});
test('available plain lyrics retain the lyric action',async()=>{const p=page({plain:'Available words',synced:'',complete:true});await p.context.probeLyrics(p.track);assert.ok(p.buttons.every(b=>!b.hidden));});
test('opening lyrics reuses the preview cache and ignores a late response from the failed song',awaitableLyrics);
async function awaitableLyrics(){
 const nodes=new Map(),pending=[],old={id:'abcdefghijk',title:'Old',artist:'Band'},newTrack={id:'lmnopqrstuv',title:'New',artist:'Band'};
 let selected=old;
 const $=id=>{if(!nodes.has(id))nodes.set(id,{children:[],replaceChildren(...items){this.children=items;},append(item){this.children.push(item);},contains:()=>false});return nodes.get(id);};
 const context={URLSearchParams,AbortSignal,$,current:()=>selected,artwork:()=>'',text:(_tag,textContent)=>({textContent}),
  document:{querySelectorAll:()=>[]},lyricSequence:0,lyricLines:[],activeLyric:-1,lyricScrollUntil:0,lyricsTrack:null,renderedLyrics:null,
  fetch:()=>new Promise(resolve=>pending.push(text=>resolve({ok:true,json:async()=>({plain:text})})))};
 const start=source.indexOf('const lyricRequests='),end=source.indexOf("$('lyrics-content').addEventListener('wheel'",start);
 vm.createContext(context);vm.runInContext(source.slice(start,end),context);
 context.selectLyricsTrack(old);
 const stale=context.loadLyrics();
 context.selectLyricsTrack(null);
 selected=newTrack;
 context.selectLyricsTrack(newTrack);
 const preview=context.lyricData(newTrack);
 pending[1]('New lyrics');await preview;
 await context.loadLyrics();
 pending[0]('Wrong lyrics');await stale;
 assert.equal(pending.length,2);
 assert.equal($('lyrics-title').textContent,'New');
 assert.deepEqual($('lyrics-content').children.map(item=>item.textContent),['New lyrics']);
}
test('a legacy lyrics shortcut opens the player on phones without opening another lyric dialog',()=>{
 const calls=[],context={
  $:id=>({showModal(){calls.push(id);}}),window:{},
  embedded:{active:false},soundcloud:{active:false},phoneLayout:()=>true,current:()=>({id:'abcdefghijk'}),
  loadLyrics:()=>calls.push('lyrics'),showNowPanel:name=>calls.push(name+' panel'),activeOverlay:null
 };
 vm.runInNewContext(source.match(/function openDialog\([^\n]+/)[0],context);
 context.openDialog('lyrics');
 assert.deepEqual(calls,['now-dialog']);
});
