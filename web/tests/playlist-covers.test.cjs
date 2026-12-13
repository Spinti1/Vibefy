const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('web/public/playlist-covers.js','utf8');
const url='https://vibefy-neon.vercel.app/api/playlist-covers/'+'d'.repeat(48);
const settle=()=>new Promise(resolve=>setImmediate(resolve));

test('fresh install resolves account artwork and preserves QR artwork',async()=>{
 const lists=[{id:'youtube:PLtest'},{id:'local:liked:one'},{id:'shared:test',shared:{},cover:url}];
 const account={connected:true,sessionVersion:1,covers:async()=>({'youtube:PLtest':url,likes:url})};
 let writes=0,refresh;
 const bridge={collections:()=>lists,flush:()=>writes++,refreshHomeSections(){}};
 const window={vibefyYouTube:account,vibefyWebLibrary:bridge,addEventListener(){}};
 vm.runInNewContext(source,{window,document:{addEventListener(){}},setInterval:fn=>refresh=fn});
 await settle();
 assert.deepEqual(lists.map(c=>c.cover),[url,url,url]);
 assert.equal(writes,1);
 account.sessionVersion++;
 account.covers=async()=>({});
 await refresh();
 assert.deepEqual(lists.map(c=>c.cover),[undefined,undefined,url]);
});

test('QR metadata stores only a Vibefy cover URL',async()=>{
 const {cleanPlaylist}=await import('../../jam-relay/src/playlist-share.mjs');
 const list={title:'List',tracks:[],cover:url};
 assert.equal(cleanPlaylist(list).cover,url);
 for(const cover of ['data:image/jpeg;base64,abc','file:///private',url+'?test',url.replace('vercel.app','vercel.app.invalid')]){
  assert.equal(cleanPlaylist({...list,cover}).cover,undefined);
 }
});
