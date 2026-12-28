const assert=require('node:assert/strict');
const test=require('node:test');
const fs=require('node:fs');
const path=require('node:path');
const vm=require('node:vm');
const source=file=>fs.readFileSync(path.join(__dirname,'../public/'+file+'.js'),'utf8');
const yt={id:'abcdefghijk',artist:'Example - Topic',title:'Song',duration:211};
const sc={id:'sc:1234',artist:'Example',title:'Song',duration:212};
test('Spotify import is link-only and independent of SoundCloud',()=>{
 const html=fs.readFileSync(path.join(__dirname,'../public/app.html'),'utf8');
 assert.match(html,/id="import-spotify-form"/);
 assert.doesNotMatch(html,/spotify-(connect|disconnect|transfer|lists)/);
 assert.match(source('web-library'),/\/api\/import\/spotify/);
 for(const file of ['web-library','mobile-shell','mobile-connect','audio-sources','browser-sessions']){
  assert.doesNotMatch(source(file),/vibefySpotifyTransfer|vibefyMobileSpotify|accounts\.spotify\.com|api\.spotify\.com/);
 }
});
test('changing player before SoundCloud is ready invalidates the old callback',async()=>{
 const window={},callbacks=[],commands=[];
 const document={createElement:()=>({remove(){}}),getElementById:()=>({after(){}}),head:{append(s){s.onload()}}};
 const SC={Widget:()=>({bind(k,cb){callbacks.push(cb)},play(){commands.push('play')},pause(){},getDuration(){},setVolume(){},seekTo(n){commands.push(n)}})};
 SC.Widget.Events={READY:'ready'};
 vm.runInNewContext(source('source-player'),{window,document,SC,clearTimeout,setTimeout});
 const api=window.vibefySoundCloud;
 await api.load('sc:1');await api.load('sc:2',true,32);
 callbacks[0]();callbacks[1]();api.stop();
 assert.deepEqual(commands,[32000]);
});

test('standalone SoundCloud searches work without combined playback or account access',async()=>{
 const requests=[],window={};
 const fetch=async path=>{
  requests.push(path);
  return {ok:true,json:async()=>path.includes('config')?{soundcloud:false}:{tracks:[yt,sc]}};
 };
 vm.runInNewContext(source('audio-sources'),{window,fetch,document:{getElementById:()=>null}});
 const rows=await window.vibefySources.search('one & two');
 assert.equal(rows.length,1);assert.equal(rows[0].id,sc.id);
 assert.deepEqual(requests,['/api/soundcloud/search?q=one%20%26%20two']);
 assert.deepEqual(Object.keys(window.vibefySources),['search']);
});
test('a public Spotify share link imports once, no login, preserves existing metadata and closes the dialog',async()=>{
 const code=source('web-library'),nodes={},calls=[],key='b'.repeat(22),song='a'.repeat(22);
 let closed=false,saved,opened;
 const $=name=>nodes[name]??={};
 $('import-spotify-dialog').close=()=>{closed=true};
 const context={$,URL,AbortSignal,window:{vibefyMatchBatch:async()=>[yt]},
  bridge:{save:data=>{saved=data},collections:()=>[{id:'spotify:'+key,created:7}],open:id=>{opened=id},toast(){}},
  fetch:async url=>{
   calls.push(url);
   return {ok:true,json:async()=>({title:'Mine',total:1,next:null,
    tracks:[{id:'spotify:track:'+song,title:'Song',artist:'Example'}]})};
  }};
 vm.runInNewContext(code.slice(code.indexOf('let importing=false;'),code.indexOf('window.vibefySourceSearch=')),context);
 const submit=()=> $('import-spotify-form').onsubmit({preventDefault(){},submitter:{}});
 $('spotify-playlist-url').value='https://open.spotify.com.evil.test/playlist/'+key;
 await submit();
 assert.equal(calls.length,0);
 $('spotify-playlist-url').value='https://open.spotify.com/intl-ro/playlist/'+key+'?si=example';
 await submit();
 assert.deepEqual(calls,['/api/import/spotify?id='+key+'&offset=0']);
 assert.equal(opened,'spotify:'+key);
 assert.equal(closed,true);
 assert.equal(saved.created,7);
 assert.equal(saved.tracks[0].artist,'Example');
 assert.equal(saved.youtubeRecordings['spotify:'+song],yt.id);
});

test('Windows uses the native player without a SoundCloud WebView or alternate-source probes',()=>{
 const rust=file=>fs.readFileSync(path.join(__dirname,'../../src/'+file+'.rs'),'utf8');
 assert.match(rust('backend'),/music::soundcloud_results/);
 assert.doesNotMatch(rust('player')+rust('youtube_browser')+rust('backend'),/sc-widget:|soundcloud_window|audio_sources::|soundcloud-widget/);
 assert.doesNotMatch(source('player'),/vibefySources\??\.(choose|warm|find|pair|observed)/);
});
