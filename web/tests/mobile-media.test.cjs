const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const source=fs.readFileSync(path.join(__dirname,'../public/mobile-media.js'),'utf8');
function phone(data={},agent='iPhone'){
 const urls=[],storage=new Map(Object.entries(data)),elements=new Map(),images=[],signals=[];
 const window=new EventTarget();
 function element(id){
  if(!elements.has(id))elements.set(id,Object.assign(new EventTarget(),{classList:{add(){},remove(){}},getAttribute(name){return this[name];}}));
  return elements.get(id);
 }
 const document={getElementById:element,createElement:()=>({getContext:()=>({drawImage(){}}),toDataURL:()=>'data:image/jpeg;base64,QQ=='})};
 class Image {constructor(){images.push(this);this.naturalWidth=512;this.naturalHeight=512;}}
 const localStorage={getItem:k=>storage.get(k)??null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)};
 const fetch=async(url,{signal})=>{
  urls.push(url);signals.push(signal);
  return new Response(new Uint8Array([1,2,3]),{headers:{'content-type':'audio/mpeg','content-length':url.endsWith('large')?'9000000':'3'}});
 };
 vm.runInNewContext(source,{URL,Blob,AbortController,fetch,window,navigator:{userAgent:agent,connection:{}},document,localStorage,Image,requestAnimationFrame:cb=>cb()});
 return {api:window.vibefyMobileMedia,urls,storage,element,images,signals};
}
test('restoring the exact mobile track draws its saved cover with the image host offline',()=>{
 const p=phone();p.api.cover('track-a','https://i.scdn.co/image/a');p.images[0].onload();
 const reopened=phone(Object.fromEntries(p.storage));reopened.api.cover('track-a','/assets/icon.png');
 assert.match(reopened.element('mini-cover').src,/^data:image\/jpeg/);
 assert.equal(reopened.element('now-cover').src,reopened.element('mini-cover').src);
 reopened.api.cover('track-b','/assets/icon.png');
 assert.equal(reopened.element('mini-cover').src,'/assets/icon.png');
});
test('iPhone prepares at most two catalogue files, drops large files and supplies seekable audio for a prepared skip',async()=>{
 const p=phone();p.api.warm(['a','large','c']);
 await new Promise(resolve=>setImmediate(resolve));
 assert.deepEqual(p.urls,['a','large']);
 assert.equal(p.signals[1].aborted,true);
 const src=p.api.prepared('a');assert.match(src,/^blob:/);
 assert.deepEqual([...new Uint8Array(await (await fetch(src)).arrayBuffer())],[1,2,3]);
 URL.revokeObjectURL(src);assert.equal(p.api.prepared('large'),'');
 const android=phone({},'Android');android.api.warm(['a']);assert.deepEqual(android.urls,[]);
});

test('cached phone thumbnail appears immediately, then upgrades to the online cover of the same recording',()=>{
 const small='https://lh3.googleusercontent.com/art=w60-h60',large='https://lh3.googleusercontent.com/art=w768-h768';
 const cache='data:image/jpeg;base64,QQ==';
 const p=phone({'vibefy-last-cover-v1':JSON.stringify({id:'one',url:large,image:cache})});
 p.api.cover('one',small,large);
 assert.equal(p.element('now-cover').src,cache);
 assert.equal(p.images[0].src,large);
 p.images[0].onload();
 assert.equal(p.element('now-cover').src,large);
 const fallback=phone();
 fallback.api.cover('one',small,large);fallback.images[0].onerror();
 assert.equal(fallback.images[0].src,small);
 fallback.images[0].onload();assert.equal(fallback.element('now-cover').src,small);
});

test('known CDN renditions retain the album identity and use smaller images in track lists',()=>{
 const player=fs.readFileSync(path.join(__dirname,'../public/player.js'),'utf8');
 const c=vm.createContext({URL});
 vm.runInContext(player.slice(player.indexOf('function artwork('),player.indexOf('function normalizeTrack(')),c);
 const id='197fc499df23a7957415dffe',base='https://i.scdn.co/image/ab67616d0000';
 assert.equal(c.coverRendition(base+'4851'+id,144),base+'1e02'+id);
 assert.equal(c.coverRendition(base+'1e02'+id),base+'b273'+id);
 const google='https://lh3.googleusercontent.com/a=w60-h60-l90-rj';
 assert.equal(c.coverRendition(google),google.replace('w60-h60','w768-h768'));
 assert.equal(c.coverRendition(google,144),google.replace('w60-h60','w144-h144'));
 for(const untouched of [google+'?signature=a',google.replace('60-h60','1024-h1024'),'https://api.juicevault.xyz/cdn/art.jpg']){
  assert.equal(c.coverRendition(untouched),untouched);
 }
});
