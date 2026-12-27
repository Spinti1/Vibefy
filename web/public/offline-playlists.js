'use strict';
(() => {
 const native=window.vibefyNativeInfo?.offlineAudio===true&&window.VibefyMobile?.postMessage;
 if (!native&&(window.vibefyNativePlayback || !window.caches || !navigator.serviceWorker)) return;
 const button=document.getElementById('offline-playlist');
 const remove=document.getElementById('remove-offline-playlist');
 const bridge=window.vibefyWebLibrary;
 const feedback=document.createElement('p');
 feedback.setAttribute('role','status');feedback.className='fine-print';feedback.hidden=true;
 document.getElementById('collection-tracks').before(feedback);
 const status={set textContent(message){
  feedback.hidden=false;feedback.textContent=message;
  document.getElementById('edit-status').textContent=message;
  if(document.getElementById('edit-playlist-dialog').hidden)bridge.toast(message);
 }};
 document.addEventListener('vibefy-collection-open',()=>{feedback.hidden=true;});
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
 function transfer(operation,hash,extra={}){
  return new Promise((resolve,reject)=>{
   const id=crypto.randomUUID();
   const timeout=setTimeout(()=>{requests.delete(id);reject(Error('Offline audio request timed out.'));},90000);
   requests.set(id,{resolve,reject,timeout});
   window.VibefyMobile.postMessage(JSON.stringify({action:'offlineAudio',request:id,operation,hash,...extra}));
  });
 }
 try{saved=JSON.parse(localStorage.getItem(key)||'{}')||{};}catch{}
 window.vibefyOfflineUrl=track=>navigator.serviceWorker?.controller&&/^[a-f0-9]{64}$/.test(track.audioId||'')&&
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
   if(playlist.tracks.some(t=>removed.includes(t.audioId)))bridge.save({...playlist,tracks:playlist.tracks.map(t=>
    removed.includes(t.audioId)&&!retained.has(t.audioId)&&!t.id.startsWith('audio:')?{...t,audioId:undefined}:t)});
   status.textContent='Offline download removed.';
   refresh();
  }catch(error){status.textContent=error.message;}
  finally{remove.disabled=false;}
 };

 const nameKey=value=>value.toLowerCase().replace(/[^\p{L}\p{N}]/gu,'');
 const picker=document.createElement('input');
 picker.type='file';picker.accept='audio/mpeg';picker.multiple=true;picker.hidden=true;feedback.after(picker);
 const local=document.createElement('button');local.className='button small';local.textContent='Choose MP3 files';
 local.hidden=true;picker.after(local);
 document.addEventListener('vibefy-collection-open',()=>{local.hidden=true;});
 local.onclick=()=>picker.click();
 async function storeFile(bytes,hash,cache){
  if(!native){
   await cache.put(route(hash),new Response(bytes,{headers:{'Content-Type':'audio/mpeg','Content-Length':String(bytes.byteLength)}}));
   return;
  }
  for(let offset=0;offset<bytes.byteLength;offset+=262144){
   const slice=bytes.subarray(offset,offset+262144);
   let binary='';
   for(let i=0;i<slice.length;i+=8192)binary+=String.fromCharCode(...slice.subarray(i,i+8192));
   await transfer('import',hash,{offset,total:bytes.byteLength,data:btoa(binary)});
  }
 }
 picker.onchange=async()=>{
  const files=Array.from(picker.files),list=bridge.selected();picker.value='';
  if(!list||!files.length)return;
  local.disabled=button.disabled=remove.disabled=true;
  const added=[];
  let cache;
  try{
   cache=native?null:await caches.open(cacheName);
   const names=new Map(),matches=new Map();
   for(const t of list.tracks){
    if(!/^(?:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22})$/.test(t.id))continue;
    for(const key of [nameKey(t.title),nameKey(t.artist+' '+t.title)]){
     if(key)names.set(key,names.has(key)&&names.get(key)!==t.id?null:t.id);
    }
   }
   for(const file of files){
    const id=names.get(nameKey(file.name.replace(/\.mp3$/i,'')));
    if(id&&/\.mp3$/i.test(file.name)&&file.size>0&&file.size<=24*1024*1024)matches.set(id,file);
   }
   if(!matches.size)throw Error('Use Artist - Title.mp3 or a unique Title.mp3, up to 24 MB each.');
   const bytes=Array.from(matches.values()).reduce((n,f)=>n+f.size,0);
   if(bytes>limit)throw Error('This selection exceeds 512 MB.');
   const description=matches.size+' of '+list.tracks.length+' songs · '+(bytes/1048576).toFixed(1)+' MB';
   if(!confirm('Save offline? '+description))return;
   const ids=new Map();
   for(const [id,file] of matches){
    feedback.textContent='Saving offline · '+(ids.size+1)+' / '+matches.size;
    // Reuse the exact bytes that were hashed. WebKit can fail to reopen a picker Blob.
    const audioBytes=new Uint8Array(await file.arrayBuffer());
    const digest=await crypto.subtle.digest('SHA-256',audioBytes);
    const hash=Array.from(new Uint8Array(digest),n=>n.toString(16).padStart(2,'0')).join('');
    if(!(native?await transfer('size',hash):await cache.match(route(hash)))){
     await storeFile(audioBytes,hash,cache);
     added.push(hash);
    }
    ids.set(id,hash);
   }
   const latest=bridge.collections().find(c=>c.id===list.id);
   if(!latest)throw Error('Playlist removed.');
   const next={...saved,[list.id]:[...new Set([...(saved[list.id]||[]),...ids.values()])]};
   localStorage.setItem(key,JSON.stringify(next));
   try{bridge.save({...latest,tracks:latest.tracks.map(t=>ids.has(t.id)?{...t,audioId:ids.get(t.id)}:t)});}
   catch(error){localStorage.setItem(key,JSON.stringify(saved));throw error;}
   saved=next;added.length=0;refresh();status.textContent='Saved offline · '+description;
  }catch(error){
   for(const hash of added)await (native?transfer('remove',hash):cache.delete(route(hash))).catch(()=>{});
   status.textContent=error.message;
  }finally{local.disabled=button.disabled=remove.disabled=false;}
 };
 button.onclick=async()=>{
  const playlist=window.vibefyWebLibrary.selected();
  if(!playlist)return;
  button.disabled=true;
  try{
   if(!native&&!navigator.serviceWorker.controller)throw Error('Offline storage is still starting. Reload Vibefy and retry.');
   if(!playlist.tracks.length)throw Error('This playlist is empty.');
   await window.vibefyAudioCatalog?.prepare?.(playlist);
   const latest=bridge.selected();if(latest?.id!==playlist.id)return;
   const sources=new Map();
   for(const track of latest.tracks){
    const url=window.vibefyAudioCatalog?.mediaUrl(track);
    if(url)sources.set(track.audioId,url);
   }
   if(!sources.size){
    if(native&&!window.vibefyNativeInfo.localMp3)throw Error('Update the Android app to import MP3 files.');
    local.hidden=false;
    status.textContent='No catalog audio. Choose your MP3s named Artist - Title.';
    local.scrollIntoView({block:'nearest'});return;
   }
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
   const count=latest.tracks.filter(track=>sources.has(track.audioId)).length;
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
   refresh();
  }catch(error){status.textContent=error.message;}
  finally{button.disabled=false;}
 };
})();
