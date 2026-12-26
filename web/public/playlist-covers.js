'use strict';
(()=>{
 const account=window.vibefyYouTube, bridge=window.vibefyWebLibrary;
 if(!account||!bridge)return;
 let serial=Promise.resolve(),last=0,version,dirty=true,known={};
 const remote=c=>c.youtubeId?'youtube:'+c.youtubeId:null;
 const key=c=>c.id.startsWith('local:liked:')?'likes':c.id.startsWith('public-youtube:')?c.id.slice(7):c.id;
 const hosted=value=>typeof value==='string'&&/^https:\/\/vibefy-neon\.vercel\.app\/api\/playlist-covers\/[a-f0-9]{48}$/.test(value);
 async function refresh(change,expected){
  if(expected!==account.sessionVersion)throw Error("Account changed.");
  if(!account.connected){if(change)throw Error('Connect Google to sync covers.');return;}
  const session=account.sessionVersion;
  if(!change&&(document.hidden||!bridge.collections().length||(!dirty&&version===session&&Date.now()-last<90000)))return;
  dirty=false;
  try{
   // A QR snapshot can reference an existing cover owned by this account.
   // Resolve only within the authenticated index, never trust source IDs from QR.
   if(change?.collection){
    const c=change.collection;
    const entries=version===session?known:await account.covers({},session);
    const original=c.shared&&hosted(c.cover)&&Object.keys(entries).find(k=>entries[k]===c.cover);
    const playlist=original||(!entries[key(c)]&&entries[remote(c)]?remote(c):key(c));
    change={playlist,image:change.image};
   }
   let index=await account.covers(change||{},session);
   for(const c of bridge.collections()){
    if(remote(c)&&index[key(c)]&&!index[remote(c)]){
     try{index=await account.covers({bind:key(c),remote:remote(c)},session);}
     catch{dirty=true;break;}
    }
   }
   if(session!==account.sessionVersion||!account.connected)throw Error('Account changed.');
   if(change?.image&&!hosted(index[change.playlist]))throw Error('Server did not confirm the cover.');
   const previous=version===session?known:{};
   version=session;last=Date.now();known=index;
   let modified=false;
   for(const c of bridge.collections()){
    const ownerKey=c.shared&&hosted(c.cover)&&Object.keys(previous).find(k=>previous[k]===c.cover);
    const url=index[key(c)]||index[remote(c)]||(ownerKey&&index[ownerKey]);
    if(hosted(url)&&url!==c.cover){
     c.cover=url;modified=true;
    }else if(!url&&hosted(c.cover)&&(!c.shared||ownerKey)){
     delete c.cover;modified=true;
    }
   }
   if(modified){bridge.flush();bridge.refreshHomeSections();}
  }catch(error){dirty=true;throw error;}
 }
 function schedule(change){
  const session=account.sessionVersion;
  const job=serial.then(()=>refresh(change,session));
  serial=job.catch(()=>{});
  return job;
 }
 const check=()=>schedule().catch(()=>{});
 window.vibefyCovers={
  async change(c,image){
   await schedule({collection:c,image});
  },
  updated(){dirty=true;clearTimeout(timer);timer=setTimeout(check,1200);}
 };
 let timer;
 window.addEventListener('vibefy-account',check);
 window.addEventListener('focus',check);
 document.addEventListener('visibilitychange',check);
 setInterval(check,30000);
 check();
})();
