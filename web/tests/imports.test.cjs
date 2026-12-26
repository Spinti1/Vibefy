const {test}=require('node:test');
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const read=name=>fs.readFileSync(path.join(__dirname,'../public',name),'utf8');
test('reload keeps source ID and does not restart a different song',async()=>{
 const code=read('player.js'),track={id:'abcdefghijk',artist:'Original',title:'Song'};
 const list={id:'local:test',tracks:[track]},saved=[],queue=[track,{id:'12345678901'}];
 const env={state:{collections:[list]},window:{vibefyWebLibrary:{save:c=>saved.push(c)}},
   toast(){},lyricRequests:new Map(),lyricKey:t=>t.id,lyricData:async()=>{},
   lookupPlaybackTrack:async()=>({...track,id:'lmnopqrstuv',artist:'Corrected'}),
   playingCollection:list,normalizeTrack:t=>({...t}),queue,current:()=>queue[1],
   renderQueue(){},loadCurrent(){env.restarted=true;}};
 vm.runInNewContext(code.slice(code.indexOf('function applyReload('),code.indexOf('async function lookupPlaybackTrack(')),env);
 await env.reloadSong(list,track);
 assert.equal(saved[0].tracks[0].id,track.id);
 assert.equal(saved[0].tracks[0].artist,'Original','a replacement recording must not replace the original artist with its uploader');
 assert.equal(queue[0].id,'lmnopqrstuv');
 assert.equal(env.restarted,undefined);
 env.lookupPlaybackTrack=async()=>{list.tracks=[];return track;};
 await env.reloadSong(list,track);
 assert.equal(saved.length,1);
});
test('report excludes the actual played recording and keeps the original when alternatives fail',async()=>{
 const code=read('player.js'),track={id:'spotify:'+'a'.repeat(22),title:'Title',artist:'Original',rejected:['bbbbbbbbbbb']};
 const list={id:'local:test',tracks:[track]},saved=[],reports=[];
 const env={state:{collections:[list]},window:{vibefyWebLibrary:{save:c=>saved.push(c)},
   vibefyYouTube:{connected:true,sessionVersion:1,reportMatch:async(t,id)=>reports.push(id)}},
   toast(){},lyricRequests:new Map(),lyricKey:t=>t.id,lyricData:async()=>{},
   lookupPlaybackTrack:async()=>({id:'bbbbbbbbbbb'}),playingCollection:list,normalizeTrack:t=>({...t}),
   queue:[],current:()=>({spotifyId:track.id.slice(8),id:'abcdefghijk'}),renderQueue(){}};
 vm.runInNewContext(code.slice(code.indexOf('function applyReload('),code.indexOf('async function lookupPlaybackTrack(')),env);
 await env.reloadSong(list,track,true);
 assert.deepEqual(reports,['abcdefghijk']);
 assert.equal(saved.length,0);
 env.lookupPlaybackTrack=async()=>({id:'12345678901',artist:'Uploader'});
 await env.reloadSong(list,track,true);
 assert.deepEqual([...saved[0].tracks[0].rejected],['abcdefghijk','bbbbbbbbbbb']);
 assert.equal(saved[0].tracks[0].artist,'Original');
 assert.equal(saved[0].tracks[0].reloadId,'12345678901');
});
test('playlist drag waits for YouTube and moves only the chosen song in the saved copy', async()=>{
 const code=read('web-library.js');
 const tracks=['aaaaaaaaaaa','bbbbbbbbbbb','ccccccccccc','spotify:1234567890123456789012'].map(id=>({id}));
 let list={id:'local:test',youtubeId:'PLtest',tracks,youtubeRecordings:{[tracks[3].id]:'ddddddddddd'}};
 const calls=[],messages=[];
 const bridge={collections:()=>[list],save:c=>{list=c;},toast:t=>messages.push(t)};
 let confirm;
 const youtube={moveVideo(...args){calls.push(args);return new Promise(resolve=>{confirm=resolve;});}};
 const ctx={bridge,window:{vibefyYouTube:youtube},removing:new Set(),$:()=>null};
 vm.runInNewContext(code.slice(code.indexOf(' bridge.moveSong='),code.indexOf(" document.addEventListener('vibefy-track-menu'")),ctx);
 const pending=bridge.moveSong(list.id,tracks[3],-3);
 await bridge.moveSong(list.id,tracks[1],1);
 assert.equal(list.tracks,tracks);
 assert.deepEqual(calls,[['PLtest','ddddddddddd','aaaaaaaaaaa',false]]);
 confirm();await pending;
 assert.deepEqual([...list.tracks],[tracks[3],tracks[0],tracks[1],tracks[2]]);
 const saved=list;
 youtube.moveVideo=async()=>{throw Error('Not confirmed');};
 await bridge.moveSong(list.id,tracks[3],3);
 assert.equal(list,saved);
 assert.equal(messages.at(-1),'Not confirmed');
 list={...list,youtubeId:undefined};
 await bridge.moveSong(list.id,tracks[3],3);
 assert.deepEqual([...list.tracks],tracks);
});
function importer(){
 const nodes=new Map(),calls=[],saved=[];
 const node=id=>{if(!nodes.has(id))nodes.set(id,{value:'',textContent:'',disabled:false,close(){}});return nodes.get(id);};
 const track={id:'abcdefghijk',title:'Demo track',artist:'Demo artist'};
 const bridge={save:c=>saved.push(c),toast(){},open(){},collections:()=>[]};
 vm.runInNewContext(read('web-library.js'),{document:{getElementById:node,addEventListener(){}},window:{vibefyWebLibrary:bridge,vibefyMatchBatch:async()=>{calls.push('/api/match/batch');return [track];},addEventListener(){}},crypto:{},URL,AbortSignal,fetch:async(url)=>{calls.push(url);return {ok:true,json:async()=>String(url).startsWith('/api/import/spotify')?{title:'Spotify demo',tracks:[{...track,id:'spotify:1234567890123456789012'}],next:null}:String(url)==='/api/match'?{track}:{title:'YouTube demo',tracks:[track]}};}});
 return {node,calls,saved,async submit(platform,url){node(platform+'-playlist-url').value=url;const button={disabled:false};await node('import-'+platform+'-form').onsubmit({preventDefault(){},submitter:button});assert.equal(button.disabled,false);}};
}
test('each import accepts only its own platform and rejects unsupported URLs before network requests',async()=>{
 const p=importer();
 await p.submit('spotify','https://music.youtube.com/playlist?list=PLabcdefghijklmnop');
 await p.submit('youtube','https://open.spotify.com/playlist/1234567890123456789012');
 await p.submit('youtube','https://music.youtube.com.evil.test/playlist?list=PLabcdefghijklmnop');
 assert.equal(p.calls.length,0);assert.equal(p.saved.length,0);
 assert.match(p.node('spotify-import-status').textContent,/Only public playlists/);
 assert.match(p.node('youtube-import-status').textContent,/YouTube playlist link/);
});
test('Spotify import matches recordings while YouTube import preserves source IDs',async()=>{
 const p=importer();
 await p.submit('spotify','https://open.spotify.com/playlist/1234567890123456789012');
 await p.submit('youtube','https://music.youtube.com/playlist?list=PLabcdefghijklmnop');
 assert.deepEqual(p.saved.map(c=>c.id),['spotify:1234567890123456789012','youtube:PLabcdefghijklmnop']);
 assert.ok(p.calls.includes('/api/match/batch'));assert.equal(p.saved[0].tracks[0].id,'abcdefghijk');
 assert.equal(p.saved[0].youtubeRecordings['spotify:1234567890123456789012'],'abcdefghijk');
});
test('Home uses a single account entry and dedicated import dialogs without a provider switch',()=>{
 const html=read('app.html');
 assert.ok(!html.includes('import-platform'));assert.ok(!html.includes('home-connect'));
 assert.equal((html.match(/id="header-connect"/g)||[]).length,1);
 for(const name of ['spotify','youtube'])assert.ok(html.includes('data-dialog="import-'+name+'"'));
 assert.doesNotMatch(read('player.js'),/title:'Liked songs'|function toggleLike|function liked/);
 // The old backup schema remains readable, including previously saved likes.
 assert.match(read('player.js'),/clean\.likes=value\.likes\.map\(normalizeTrack\)/);
});

test('YouTube retry reuses saved IDs including matches from a partial failure',async()=>{
 const code=read('youtube-account.js');
 const id='spotify:1234567890123456789012', other='spotify:abcdefghijklmnopqrstuv';
 let list={id:'local:test',youtubeId:'PLexisting',tracks:[{id},{id:other}],youtubeRecordings:{[id]:'abcdefghijk'}};
 let searches=0,fail=true;
 const library={collections:()=>[list],save:c=>{list=structuredClone(c)}};
 const context={generation:1,writable:true,connected:()=>true,window:{
  vibefyWebLibrary:library,vibefyMatchBatch:async songs=>{
   searches++;assert.equal(songs.length,1);assert.equal(songs[0].id,other);return [{id:'12345678901'}];
  }
 },api:async(path,q,method)=>{
  if(path==='playlists')return {items:[{id:list.youtubeId}]};
  if(method==='POST'&&fail)throw Error('offline');
  return {items:[{contentDetails:{videoId:'abcdefghijk'}}]};
 }};
 vm.runInNewContext(code.slice(code.indexOf(' async function saveCopy('),code.indexOf(' async function removeVideo(')),context);
 await assert.rejects(context.saveCopy(list),/offline/);
 assert.equal(list.youtubeRecordings[other],'12345678901');
 fail=false;
 await context.saveCopy(list);
 assert.equal(searches,1);
});
