'use strict';
(() => {
 const native=window.vibefyNativeInfo?.offlineAudio===true&&window.VibefyMobile?.postMessage;
 if (!native&&(window.vibefyNativePlayback || !window.caches || !navigator.serviceWorker)) return;
 const button=document.getElementById('offline-playlist');
 const remove=document.getElementById('remove-offline-playlist');
 const options=document.getElementById('edit-playlist-dialog');
 const status=document.getElementById('edit-status');
 const cacheName='vibefy-offline-audio-v1';
 const limit=512*1024*1024;
 const route=id=>'/offline-audio/'+id;
 const key='vibefy-offline-audio-v1';
 let saved={};
 const requests=new Map();
 if(native)window.vibefyOfflineResult=(id,bytes,error)=>{
  const request=requests.get(id);
  if(!request)return;
  requests.delete(id);
  clearTimeout(request.timeout);
  if(error)request.reject(Error(error));else request.resolve(bytes);
 };
 function transfer(operation,hash){
  return new Promise((resolve,reject)=>{
   const id=crypto.randomUUID();
   const timeout=setTimeout(()=>{requests.delete(id);reject(Error('Offline audio request timed out.'));},90000);
   requests.set(id,{resolve,reject,timeout});
   window.VibefyMobile.postMessage(JSON.stringify({action:'offlineAudio',request:id,operation,hash}));
  });
 }
 try{saved=JSON.parse(localStorage.getItem(key)||'{}')||{};}catch{}
 window.vibefyOfflineUrl=track=>navigator.serviceWorker.controller&&/^[a-f0-9]{64}$/.test(track.audioId||'')&&
  Object.values(saved).some(ids=>Array.isArray(ids)&&ids.includes(track.audioId))?route(track.audioId):'';
 if(native)window.vibefyOffline={async clearAll(){
  const hashes=new Set(Object.values(saved).flat().filter(id=>typeof id==='string'&&/^[a-f0-9]{64}$/.test(id)));
  for(const hash of hashes)await transfer('remove',hash);
  saved={};
 }};
 button.hidden=false;
 function refresh(){
  const playlist=window.vibefyWebLibrary.selected();
  remove.hidden=!playlist||!Object.hasOwn(saved,playlist.id);
 }
 document.addEventListener('vibefy-collection-open',refresh);
 document.getElementById('edit-collection').addEventListener('click',refresh);
 remove.onclick=async()=>{
  const playlist=window.vibefyWebLibrary.selected();
  if(!playlist||!Object.hasOwn(saved,playlist.id))return;
  remove.disabled=true;
  try{
   const next={...saved};
   const removed=next[playlist.id];
   delete next[playlist.id];
   const retained=new Set(Object.values(next).flat());
   const cache=native?null:await caches.open(cacheName);
   for(const id of removed.filter(id=>!retained.has(id))){
    if(native)await transfer('remove',id);else await cache.delete(route(id));
   }
   localStorage.setItem(key,JSON.stringify(next));
   saved=next;
   status.textContent='Offline download removed.';
   refresh();
  }catch(error){status.textContent=error.message;}
  finally{remove.disabled=false;}
 };
 button.onclick=async()=>{
  const playlist=window.vibefyWebLibrary.selected();
  if(!playlist)return;
  button.disabled=true;
  try{
   if(!native&&!navigator.serviceWorker.controller)throw Error('Offline storage is still starting. Reload Vibefy and retry.');
   if(!playlist.tracks.length)throw Error('This playlist is empty.');
   const sources=new Map();
   for(const track of playlist.tracks){
    const url=window.vibefyAudioCatalog?.mediaUrl(track);
    if(url)sources.set(track.audioId,url);
   }
   if(!sources.size)throw Error('Offline playback requires audio added through the authorized catalog.');
   const cache=native?null:await caches.open(cacheName);
   let bytes=0;
   const downloads=[];
   for(const [id,url] of sources){
    const existing=native?await transfer('size',id):await cache.match(route(id));
    const meta=typeof existing==='object'&&existing||(!existing&&await fetch(url,{method:'HEAD',signal:AbortSignal.timeout(12000)}));
    const size=typeof existing==='number'&&existing>0?existing:meta?.ok?Number(meta.headers.get('Content-Length')):0;
    if(!Number.isSafeInteger(size)||size<=0)throw Error('Could not estimate the playlist size.');
    bytes+=size;
    if(bytes>limit)throw Error('This playlist exceeds the 512 MB offline limit.');
    if(!existing)downloads.push([id,url]);
   }
   const count=playlist.tracks.filter(track=>sources.has(track.audioId)).length;
   const message=count+' of '+playlist.tracks.length+' songs · '+(bytes/1048576).toFixed(1)+' MB';
   status.textContent=message;
   if(!confirm('Save offline? '+message))return;
   for(const [i,[id,url]] of downloads.entries()){
    status.textContent='Saving offline · '+(i+1)+' / '+downloads.length;
    if(native){await transfer('save',id);continue;}
    const response=await fetch(url,{signal:AbortSignal.timeout(60000)});
    if(response.status!==200||!response.headers.get('Content-Type')?.startsWith('audio/'))
     throw Error('An audio file could not be downloaded. Try again.');
    await cache.put(route(id),response);
   }
   const next={...saved,[playlist.id]:[...sources.keys()]};
   localStorage.setItem(key,JSON.stringify(next));
   saved=next;
   status.textContent='Saved offline · '+message;
   if(options.open)refresh();
  }catch(error){status.textContent=error.message;}
  finally{button.disabled=false;}
 };
})();
