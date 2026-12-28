const test=require("node:test");
const assert=require("node:assert/strict");
const vm=require("node:vm");
const fs=require("node:fs");
const path=require("node:path");
const source=fs.readFileSync(path.resolve(__dirname,"../public/for-you.js"),"utf8");
const next=()=>new Promise(resolve=>setImmediate(resolve));

function setup(){
 const handlers={}, requests=[], dom={};
 function node(){
  return {children:[],append(n){this.children.push(n)},replaceChildren(){this.children=[]},close(){this.open=false},showModal(){this.open=true}};
 }
 const document={getElementById:id=>dom[id]??=node(),createElement:node,addEventListener:(k,fn)=>handlers[k]=fn};
 const account={connected:true,sessionVersion:1,forYou:async(body,version)=>{
  requests.push({body,version});return {revision:42,prefs:{},mixes:[]};
 }};
 let time=0;
 const window={vibefyYouTube:account,vibefyWebLibrary:{},addEventListener:(k,fn)=>handlers[k]=fn};
 vm.runInNewContext(source,{window,document,Date:{now:()=>time},location:{hash:"#search"},crypto:require("node:crypto"),performance:{now:()=>time},setInterval:fn=>handlers.tick=fn});
 const track={id:"abcdefghijk",title:"Song",artist:"Artist"};
 return {window,handlers,requests,account,dom,track,advance(ms){time+=ms},step(pos){time+=1000;window.vibefyTaste.record(track,0,pos,false,200)}};
}

test("seek is not listening time and a manual skip reports the actual timestamp",async()=>{
 const x=setup();await next();
 for(const n of [0,1,2,130,131,132])x.step(n);
 x.window.vibefyTaste.skip();x.handlers.tick();await next();
 const e=x.requests[1].body.events[0];
 assert.equal(e.seconds,4);assert.equal(e.position,132);assert.equal(e.skip,true);assert.equal(e.search,true);
});

test("a Connect controller never sends another copy of the output play",async()=>{
 const x=setup();await next();x.window.vibefyDeviceSync={isOutput:()=>false};
 for(let i=0;i<20;i++)x.step(i);
 x.handlers.tick();await next();assert.equal(x.requests.length,1);
});

test("account change drops unsent events and ignores a late response",async()=>{
 const x=setup();await next();
 for(let i=0;i<20;i++)x.step(i);
 let finish;x.account.forYou=()=>new Promise(r=>finish=r);
 x.account.sessionVersion++;x.handlers['vibefy-account']();
 x.account.connected=false;x.handlers['vibefy-account']();
 finish({prefs:{},mixes:[]});await next();x.handlers.tick();await next();
 assert.equal(x.dom['for-you'].hidden,true);assert.equal(x.dom['for-you'].children.length,0);
 assert.equal(x.requests.length,1);
});

test("private listening suppresses track reports",async()=>{
 const x=setup();await next();
 x.account.sessionVersion++;
 x.account.forYou=async body=>{assert.equal(body.cmd,'read');return {prefs:{private:true}}};
 x.handlers['vibefy-account']();await next();
 for(let i=0;i<20;i++)x.step(i);
 x.window.vibefyTaste.skip();x.handlers.tick();await next();assert.equal(x.requests.length,1);
});

test('peer notifications are coalesced and only refresh a visible home',async()=>{
 const x=setup();await next();
 const calls=[];
 x.account.forYou=async body=>{calls.push(body);return {unchanged:true}};
 const first=x.dom['for-you'].children[0];
 for(let i=0;i<10;i++)x.window.vibefyTaste.changed();
 assert.equal(calls.length,0);
 x.advance(61000);x.handlers.tick();await next();
 assert.equal(calls.length,1);assert.equal(calls[0].known,42);
 assert.equal(first,x.dom['for-you'].children[0]);
 x.dom['home-view'].hidden=true;x.advance(400000);
 x.window.vibefyTaste.changed();x.handlers.tick();await next();
 assert.equal(calls.length,1);
 x.dom['home-view'].hidden=false;x.window.vibefyTaste.refresh();await next();
 assert.equal(calls.length,2);
});
test('a normal play reports at 30 seconds and an empty shelf retries without user action',async()=>{
 const x=setup();await next();
 for(let i=0;i<=31;i++)x.step(i);
 x.handlers.tick();await next();
 assert.equal(x.requests.at(-1).body.events[0].seconds,30);
 x.advance(300001);x.handlers.tick();await next();
 assert.equal(x.requests.at(-1).body.cmd,'read');
 assert.equal(x.requests.at(-1).body.known,undefined);
});

test('a budget delay pauses fast sync but keeps the six hour refresh',async()=>{
 const x=setup();await next();const calls=[];
 x.account.forYou=async body=>{calls.push(body);return {unchanged:true,retryAfter:21600}};
 x.advance(65000);x.window.vibefyTaste.changed();await next();
 x.advance(900000);x.window.vibefyTaste.changed();await next();
 assert.equal(calls.length,1);
 x.advance(21600000);x.handlers.tick();await next();
 assert.equal(calls.length,2);assert.equal(calls[1].known,undefined);
});

test('a saved like signals the peer, which reads its own account revision',async()=>{
 const pc=setup(), phone=setup();await next();
 pc.advance(65000);phone.advance(65000);
 pc.window.vibefyDeviceSync={notifyTaste:()=>phone.window.vibefyTaste.changed()};
 pc.window.vibefyTaste.signal(pc.track,'like',true);
 await next();await next();
 assert.equal(pc.requests[1].body.cmd,'events');
 assert.equal(phone.requests[1].body.known,42);
 assert.equal(phone.requests[1].body.events,undefined);
});
test('a failed revision check preserves existing cards and backs off',async()=>{
 const x=setup();await next();const first=x.dom['for-you'].children[0];
 let count=0;x.account.forYou=async()=>{count++;throw Error('offline')};
 x.advance(65000);x.window.vibefyTaste.changed();await next();
 x.advance(90000);x.window.vibefyTaste.changed();await next();
 assert.equal(count,1);assert.equal(x.dom['for-you'].children[0],first);
});

test('Made For You lives in Vibefy playlists with automatic mixes and privacy checkboxes only',async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../public/app.html'),'utf8');
 assert.match(html,/id="vibefy-playlist-section"[^]*?id="for-you"[^]*?id="home-collections"/);
 assert.doesNotMatch(html,/id="open-stats"/);
 assert.match(html,/id="stats-card"/);
 assert.equal(html.split('id="for-you"').length,2);
 const x=setup();await next();
 const bar=x.dom['for-you'].children[0];
 assert.equal(bar.children.length,1);
 x.dom['recommendation-privacy'].onclick();
 const fields=x.dom['taste-dialog'].children.filter(n=>n.children?.[0]?.type);
 assert.deepEqual(fields.map(n=>n.children[0].type),['checkbox','checkbox']);
 assert.doesNotMatch(source,/Favourite artists|Choose favourite/);
});

test('a mix opens in the library without persisting it and a copy is independent',async()=>{
 const x=setup();await next();
 const library=x.window.vibefyWebLibrary;
 let opened,copy;
 Object.assign(library,{art:url=>url,open:id=>opened=id,save:c=>copy=c,toast:()=>{}});
 x.account.sessionVersion++;
 x.account.forYou=async()=>({prefs:{},mixes:[{name:'On Repeat',tracks:[x.track,{...x.track,id:'lmnopqrstuv',image:'https://i.scdn.co/album'}],updated:'today'}]});
 x.handlers['vibefy-account']();await next();
 assert.equal(x.window.vibefyTaste.mixes().length,1);
 library.open(x.window.vibefyTaste.mixes()[0].id);
 assert.match(opened,/^mix:/);
 assert.ok(!x.dom['taste-dialog'].open);
 const taste=x.window.vibefyTaste,mix=taste.playlist(opened);
 assert.equal(mix.title,'On Repeat');
 assert.equal(mix.cover,'https://i.scdn.co/album');
 assert.equal(mix.tracks[0].id,x.track.id);
 assert.equal(copy,undefined);
 taste.saveCopy(opened);
 assert.match(copy.id,/^local:/);
 copy.tracks[0].title='Changed';
 assert.equal(mix.tracks[0].title,'Song');
 x.account.connected=false;
 x.handlers['vibefy-account']();
 assert.equal(taste.playlist(opened),undefined);
});

test('mix detail uses the standard playlist controls and plays the displayed order',()=>{
 const player=fs.readFileSync(path.resolve(__dirname,'../public/player.js'),'utf8');
 const nodes=new Map();
 function $(id){
  if(!nodes.has(id))nodes.set(id,{classList:{toggle(){}},before(){},value:''});
  return nodes.get(id);
 }
 const mix={id:'mix:1',mix:true,title:'Daily Mix',tracks:[
  {title:'Zulu',artist:'Singer',duration:30,image:'cover'},
  {title:'Alpha',artist:'Singer',duration:60}
 ]};
 let play,played,rows;
 const c={$,window:{vibefyTaste:{playlist:id=>id===mix.id?mix:null}},state:{collections:[]},
  renderRail(){},selectedCollection:mix.id,artwork:x=>x,songCount:String,playlistDuration:String,
  renderTracks:(box,list,fn)=>{rows=list;play=fn},start:(list,i)=>played=list[i]};
 vm.createContext(c);
 vm.runInContext(player.slice(player.indexOf('function playlistView('),player.indexOf("$('library-filter').oninput="))+
   player.slice(player.indexOf('function collection()'),player.indexOf("$('library-back').onclick=")),c);
 $('playlist-sort').value='title';
 c.renderCollection();
 assert.equal($('collection-title').textContent,mix.title);
 assert.equal($('collection-cover').src,'cover');
 assert.match($('collection-subtitle').textContent,/Made For You/);
 assert.equal($('edit-collection').hidden,true);
 assert.equal($('save-mix-copy').hidden,false);
 assert.equal(rows[0].title,'Alpha');
 play(0);assert.equal(played.title,'Alpha');
 $('playlist-filter').value='Zulu';c.renderPlaylistTracks();
 assert.equal(rows.length,1);play(0);assert.equal(played.title,'Zulu');
});
