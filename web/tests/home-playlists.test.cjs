const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../public/player.js'),'utf8');
function page(collections){const nodes=new Map();const $=id=>{if(!nodes.has(id))nodes.set(id,{children:[],replaceChildren(...children){this.children=children;},dataset:{}});return nodes.get(id);};$('for-you').hidden=true;const c={$,window:{},state:{collections,likes:[]},tile:c=>({id:c.id}),renderRail(){}};vm.createContext(c);vm.runInContext(source.slice(source.indexOf('function isYouTubePlaylist'),source.indexOf('function openCollection')),c);return{c,$};}
test('opening a YouTube playlist keeps it in YouTube and hides an empty Vibefy section',()=>{const p=page([{id:'youtube:PLexample12345',youtubeId:'PLexample12345',tracks:[]}]);p.c.renderCollections();assert.equal(p.$('home-collections').children.length,0);assert.equal(p.$('vibefy-playlist-section').hidden,true);assert.equal(p.$('youtube-saved-playlists').children[0].id,'youtube:PLexample12345');assert.equal(p.$('youtube-library-section').hidden,false);});
test('a Vibefy playlist with a YouTube backup stays in Vibefy, without duplicate account tiles',()=>{const p=page([{id:'local:demo',youtubeId:'PLbackup12345',tracks:[]}]);const card={dataset:{playlistId:'PLbackup12345'},remove(){p.$('youtube-playlists').children=[];}};p.$('youtube-playlists').children=[card];p.c.renderCollections();assert.equal(p.$('home-collections').children.length,1);assert.equal(p.$('youtube-saved-playlists').children.length,0);assert.equal(p.$('youtube-library-section').hidden,true);assert.equal(p.$('vibefy-playlist-section').hidden,false);});
test('back from a playlist returns Home and empty legacy library routes resolve to Home',()=>{const events=[],nodes=new Map();const $=id=>{if(!nodes.has(id))nodes.set(id,{hidden:false,addEventListener(){},classList:{toggle(){}},value:''});return nodes.get(id);};const c={$,collection:()=>null,selectedCollection:null,location:{hash:'#library'},history:{pushState:(a,b,h)=>events.push(h)},document:{querySelectorAll:()=>[],body:{dataset:{}}},renderRail(){},renderCollection(){},window:{scrollTo(){}}};vm.createContext(c);vm.runInContext(source.slice(source.indexOf('function showPage('),source.indexOf('function openDialog(')),c);c.showPage('library');assert.equal(events.at(-1),'#home');assert.equal($('library-view').hidden,true);const start=source.indexOf("$('library-back').onclick=");vm.runInContext(source.slice(start,source.indexOf(";$('play-collection')",start)),c);$('library-back').onclick();assert.equal(events.at(-1),'#home');});

test('bulk playlist loading persists each completed playlist and renders the library once',()=>{
 const renders={home:0,playlist:0},saved=[];
 const context={
  reloadSong(){},lyricIndex(){},
  window:{},state:{collections:[]},BLANK:()=>({collections:[]}),
  normalizeLibrary:value=>value,persist(){saved.push(structuredClone(context.state.collections));},
  renderCollections(){renders.home++;},renderCollection(){renders.playlist++;},
  artwork(){},toast(){},renderTracks(){},start(){},lyricData(){},openCollection(){},
 };
 vm.createContext(context);
 const line=source.split('\n').find(value=>value.startsWith('window.vibefyWebLibrary='));
 vm.runInContext(line,context);
 const library=context.window.vibefyWebLibrary;
 for(let i=0;i<20;i++)library.save({id:'youtube:playlist'+i,tracks:[]},{deferRender:true});
 assert.equal(saved.length,20);
 assert.equal(saved.at(-1).length,20);
 assert.deepEqual(renders,{home:0,playlist:0});
 library.refreshHomeSections();
 assert.deepEqual(renders,{home:1,playlist:1});
 library.save({id:'local:manual',tracks:[]});
 assert.deepEqual(renders,{home:2,playlist:2});
});
