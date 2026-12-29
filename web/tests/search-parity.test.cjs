const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../public/player.js'),'utf8');
test('live search waits 1.5 seconds and replaces the previous timer while typing',()=>{
 const input={value:'Dem'},calls=[],timers=new Map();
 let next=0;
 const context={document:{activeElement:input},searchTimer:null,
  setTimeout:(task,ms)=>{assert.equal(ms,1500);timers.set(++next,task);return next;},
  clearTimeout:id=>timers.delete(id),showPage:value=>calls.push(value),search:value=>calls.push(value)};
 vm.createContext(context);
 vm.runInContext(source.slice(source.indexOf('function scheduleSearch('),source.indexOf("for(const id of ['header-query','query','home-query'])")),context);
 context.scheduleSearch({target:input});
 input.value='Demo';
 context.scheduleSearch({target:input});
 assert.equal(timers.size,1);
 assert.deepEqual(calls,[]);
 timers.get(next)();
 assert.deepEqual(calls,['search','Demo']);
});
function page(){const nodes=new Map(),requests=[],events=[];function node(id){if(!nodes.has(id))nodes.set(id,{children:[],value:'',dataset:{},setAttribute(k,v){this[k]=v;},append(...x){this.children.push(...x);},replaceChildren(...x){this.children=x;},after(){},before(){}});return nodes.get(id);}
const c={$:node,text:(tag,content,cls)=>Object.assign(node(Symbol()),{textContent:content,className:cls}),Image:function(){return{}},window:{vibefyWebLibrary:{collections:()=>[]}},document:{dispatchEvent:e=>events.push(e),addEventListener(){}},CustomEvent:class{constructor(type,options){this.type=type;this.detail=options.detail;}},artwork:x=>x,searchCache:new Map(),searchSequence:0,searchTimer:null,searchController:null,results:[],renderResults(){},normalizeTrack:t=>t,AbortController,clearTimeout(){},setTimeout:()=>1,Date,encodeURIComponent,fetch:(url,{signal})=>new Promise(resolve=>requests.push({url,signal,resolve}))};
vm.createContext(c);vm.runInContext(source.slice(source.indexOf("let searchKind='all'"),source.indexOf('// Live search waits')),c);return{c,nodes,node,requests,events};}
function answer(r,tracks,artists=[],collections={}){r.resolve({ok:true,json:async()=>({tracks,artists,...collections})});}
test('search waits for submission, preserves artist cards and reuses a category-specific cache',async()=>{const p=page();assert.equal(p.requests.length,0);const pending=p.c.search('Example');answer(p.requests[0],[{id:'abcdefghijk'}],[{id:'UC'+'a'.repeat(22),name:'Example Band'}]);await pending;const artists=p.node('results').children;const artistBox=[...p.nodes.values()].find(n=>n.id==='search-artists');assert.equal(artistBox.children.length,1);artistBox.children[0].onclick();assert.equal(p.events[0].type,'vibefy-open-artist');await p.c.search('Example');assert.equal(p.requests.length,1);});
test('older search responses cannot overwrite newer results',async()=>{const p=page();const first=p.c.search('first'),second=p.c.search('second');assert.equal(p.requests[0].signal.aborted,true);answer(p.requests[1],[{id:'bbbbbbbbbbb'}]);await second;answer(p.requests[0],[{id:'aaaaaaaaaaa'}]);await first;assert.equal(p.c.results[0].id,'bbbbbbbbbbb');assert.equal(p.node('search-status').textContent,'1 results');});
test('recording versions and views stay visible under audio results without a Videos filter',async()=>{
 const p=page();
 assert.deepEqual(p.node('search-form').children,[]);
 const filters=[...p.nodes.values()].find(node=>node.className==='search-filters');
 assert.deepEqual(filters.children.map(button=>button.dataset.kind),['all','songs','artists','albums','playlists']);
 const pending=p.c.search('Example');
 answer(p.requests[0],[{id:'abcdefghijk',version:'Official music video',views:1200000}]);
 await pending;
 assert.match(p.c.results[0].searchDetail,/^Official music video · .+ views$/);
 assert.equal(p.node('results-heading').textContent,'Songs');
});

test('album and public playlist results open the right detail and expose a direct save action',async()=>{
 const p=page(),pending=p.c.search('Example');
 const album={id:'MPREb_example',title:'Example album'};
 const playlist={id:'PLexample12345',title:'Example playlist'};
 answer(p.requests[0],[],[],{albums:[album],playlists:[playlist]});
 await pending;
 const shelves=[...p.nodes.values()].find(n=>n.className==='search-collections').children;
 assert.equal(shelves.length,2);
 assert.equal(p.node('results').hidden,true);
 const albumRow=shelves[0].children[1].children[0];
 const playlistRow=shelves[1].children[1].children[0];
 albumRow.children[0].onclick();
 playlistRow.children[0].onclick();
 playlistRow.children[1].onclick();
 assert.deepEqual(p.events.map(e=>e.type),['vibefy-open-catalogue','vibefy-open-catalogue','vibefy-save-public-playlist']);
 assert.equal(p.events[0].detail.kind,'albums');
 assert.equal(p.events[2].detail.item.id,playlist.id);
 albumRow.children[0].oncontextmenu({preventDefault(){}});
 assert.equal(p.events[3].type,'vibefy-album-menu');
 assert.equal(p.events[3].detail.album.id,album.id);
});
test('public playlist save shares an in-flight request, preserves existing copies, and permits retry',async()=>{
 const library=fs.readFileSync(path.join(__dirname,'../public/web-library.js'),'utf8');
 const playlists=[],requests=[],messages=[];
 const bridge={collections:()=>playlists,save:playlist=>playlists.push(playlist),toast:message=>messages.push(message)};
 const context={bridge,AbortSignal,document:{dispatchEvent(){},addEventListener(){}},CustomEvent:class{},
  fetch:async url=>{
   requests.push(url);
   if(requests.length===1)return {ok:false,json:async()=>({detail:'Try again.'})};
   return {ok:true,json:async()=>({title:'Catalogued playlist',tracks:[{id:'abcdefghijk'}]})};
  }};
 vm.createContext(context);
 vm.runInContext(library.slice(library.indexOf(' const publicPlaylistId='),library.indexOf(" document.addEventListener('vibefy-save-public-playlist'")),context);
 const item={id:'PLexample12345',title:'Example'};
 await assert.rejects(context.savePublicPlaylist(item),/Try again/);
 const [first,second]=await Promise.all([context.savePublicPlaylist(item),context.savePublicPlaylist(item)]);
 assert.equal(first,second);
 assert.equal(requests.length,2);
 assert.equal(playlists.length,1);
 assert.equal(first.id,'public-youtube:'+item.id);
 assert.equal(first.youtubeId,undefined);
 assert.equal(messages.length,1);
 playlists.push({id:'local:existing',youtubeId:'PLexisting123456'});
 assert.equal((await context.savePublicPlaylist({id:'PLexisting123456'})).id,'local:existing');
 assert.equal(requests.length,2);
});

test('adding an album keeps order, skips duplicates and leaves incomplete albums unsaved',async()=>{
 const library=fs.readFileSync(path.join(__dirname,'../public/web-library.js'),'utf8');
 let list={id:'local:test',title:'Test',tracks:[{id:'abcdefghijk'}]},writes=0,limited=false;
 const bridge={collections:()=>[list],save:value=>{writes++;list=value;},toast(){}};
 const context={bridge,AbortSignal,document:{addEventListener(){}},fetch:async()=>({ok:true,json:async()=>({
  limited,tracks:['abcdefghijk','bcdefghijkl','bcdefghijkl','cdefghijklm'].map(id=>({id}))
 })})};
 vm.createContext(context);
 vm.runInContext(library.slice(library.indexOf(' const publicPlaylistId='),library.indexOf(" document.addEventListener('vibefy-save-public-playlist'")),context);
 const album={id:'MPREb_example',title:'Album'};
 limited=true;
 await context.addAlbum(album,list.id);
 assert.equal(writes,0);
 limited=false;
 await Promise.all([context.addAlbum(album,list.id),context.addAlbum(album,list.id)]);
 await context.addAlbum(album,list.id);
 assert.equal(writes,1);
 assert.deepEqual(Array.from(list.tracks,t=>t.id),['abcdefghijk','bcdefghijkl','cdefghijklm']);
});

test('All blends both sources and preserves the SoundCloud ID',async()=>{
 const p=page(),seen=[];
 p.c.window.vibefySources={enabled:false,search:async q=>{seen.push(q);return [{id:'sc:32',artist:'Example',title:'One'}]}};
 const filters=[...p.nodes.values()].find(n=>n.className==='search-filters');
 assert.ok(!filters.children.some(b=>b.dataset.kind==='soundcloud'));
 const pending=p.c.search('Artist One');
 answer(p.requests[0],[{id:'abcdefghijk'},{id:'01234567890'},{id:'abcdefghijl'}]);
 await pending;
 assert.deepEqual(seen,['Artist One']);
 assert.deepEqual(Array.from(p.c.results,t=>t.id),['abcdefghijk','sc:32','01234567890','abcdefghijl']);
});

test('a late SoundCloud reply cannot replace a newer search', async()=>{
 const p=page();
 let finish;
 p.c.window.vibefySources={search:q=>q==='old'?new Promise(resolve=>{finish=resolve}):Promise.reject(Error('offline'))};
 const first=p.c.search('old');
 answer(p.requests[0],[{id:'abcdefghijk'}]);
 const second=p.c.search('new');
 answer(p.requests[1],[{id:'bbbbbbbbbbb'}]);
 await second;
 finish([{id:'sc:32'}]);
 await first;
 assert.deepEqual(Array.from(p.c.results,t=>t.id),['bbbbbbbbbbb']);
});

test('SoundCloud results survive a YouTube outage and album searches skip SoundCloud',async()=>{
 const p=page(),seen=[];
 p.c.window.vibefySources={search:async q=>{seen.push(q);return [{id:'sc:32'}]}};
 const first=p.c.search('test');
 p.requests[0].resolve({ok:false});
 await first;
 assert.equal(p.c.results[0].id,'sc:32');
 vm.runInContext("searchKind='albums'",p.c);
 const second=p.c.search('test');
 answer(p.requests[1],[]);
 await second;
 assert.deepEqual(seen,['test']);
});
