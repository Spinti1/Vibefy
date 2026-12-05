const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');

test('installed shell serves the exact revision locally and keeps navigation fresh',async()=>{
 const stored=new Map(),network=[],origin='https://vibefy.example',events={};
 const key=input=>new URL(input.url||input,origin).pathname+new URL(input.url||input,origin).search;
 const cache={
  put:async(input,response)=>stored.set(key(input),response),
  addAll:async urls=>{for(const url of urls)stored.set(url,new Response(url));},
  match:async(input,options)=>{const k=key(input);return stored.get(k)||(options?.ignoreSearch&&[...stored].find(([s])=>s.split('?')[0]===k.split('?')[0])?.[1]);}
 };
 let offline=false;
 const fetch=async input=>{network.push(key(input));if(offline)throw Error('offline');return new Response('<script src="/player.js?v=art-1"></script>');};
 const context={self:{addEventListener:(name,fn)=>events[name]=fn,skipWaiting(){}},URL,Response,location:{origin},caches:{open:async()=>cache},fetch};
 vm.runInNewContext(fs.readFileSync(path.join(__dirname,'../public/sw.js'),'utf8'),context);
 let installed;events.install({waitUntil:p=>installed=p});await installed;
 assert.equal(stored.has('/player.js'),false);
 const get=url=>{let pending;events.fetch({request:new Request(origin+url),respondWith:p=>pending=p});return pending;};
 assert.equal(await (await get('/player.js?v=art-1')).text(),'/player.js?v=art-1');
 assert.deepEqual(network,['/web']);
 await get('/player.js?v=new');await get('/phone?jam=example');
 assert.deepEqual(network,['/web','/player.js?v=new','/phone?jam=example']);
 assert.equal(stored.has('/phone?jam=example'),false);
 offline=true;assert.equal((await get('/phone?jam=example')).status,200);
 assert.equal(get('/api/google-config'),undefined);
});
