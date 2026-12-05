import test from 'node:test';
import assert from 'node:assert/strict';
import {juice,searchQuery,rankResults} from '../src/juice.mjs';
const id='12345678-1234-1234-1234-123456789abc';
const reply=(data,status=200)=>Response.json(data,{status});
test('catalogue queries remove the artist prefix but keep song words and version results',()=>{
  assert.equal(searchQuery('Juice WRLD - Robbery'),'Robbery');
  assert.equal(searchQuery('Juice Man'),'Juice Man');
  const rows=[{id,title:'Robbery (Remix)'},{id:id.replace('12345678','22345678'),title:'Robbery'},{id:id.replace('12345678','32345678'),title:'Alias from catalogue'}];
  assert.deepEqual(rankResults('Robbery',rows).map(t=>t.title),['Robbery','Robbery (Remix)','Alias from catalogue']);
});
test('search uses only the fixed public API and caches bounded metadata without account headers',async()=>{
  const calls=[],fetcher=async(url,options)=>{calls.push({url,options});return Response.json({results:[{id,title:'Synthetic exact song'}]});};
  const req=new Request('https://relay.test/juice/search?q=Juice%20WRLD%20Synthetic%20exact%20song',{headers:{Authorization:'Bearer private.token'}});
  for(let i=0;i<2;i++){const response=await juice(req,reply,fetcher);assert.equal(response.status,200);assert.equal((await response.json()).count,1);}
  assert.equal(calls.length,1);assert.equal(calls[0].url,'https://api.juicevault.xyz/music/search?q=Synthetic+exact+song');assert.equal(calls[0].options.headers.Authorization,undefined);
});
test('unknown operations, invalid identifiers and arbitrary upstream URLs never issue a fetch',async()=>{
  let calls=0;const fetcher=async()=>{calls++;throw Error();};
  for(const path of ['https://evil.test','playlist?id=../private','playlists?username=','search?q=a']){const result=await juice(new Request('https://relay.test/juice/'+path),reply,fetcher);assert.ok(result.status>=400);}
  assert.equal(calls,0);
});
test('upstream rate limits remain errors, never unlimited retries or cached failures',async()=>{
  let calls=0;const fetcher=async()=>{calls++;return new Response('Busy',{status:429});};
  const response=await juice(new Request('https://relay.test/juice/search?q=synthetic+rate+case'),reply,fetcher);
  assert.equal(response.status,429);assert.equal(calls,1);
});
test('private playlist sessions are forwarded to the fixed endpoint and never returned',async()=>{
  let seen;const fetcher=async(url,options)=>{seen={url,options};return Response.json({data:{songs:[]}});};
  const response=await juice(new Request('https://relay.test/juice/playlist?id='+id,{headers:{Authorization:'Bearer private.token'}}),reply,fetcher);
  assert.equal(response.status,200);assert.equal(seen.url,'https://api.juicevault.xyz/user/playlists/'+id);assert.equal(seen.options.headers.Authorization,'Bearer private.token');assert.doesNotMatch(await response.text(),/private.token/);
});
