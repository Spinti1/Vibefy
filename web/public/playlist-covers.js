'use strict';
(()=>{
 const account=window.vibefyYouTube, bridge=window.vibefyWebLibrary;
 if(!account||!bridge)return;
 let busy=false,last=0,version,dirty=true,known={};
 const remote=c=>c.youtubeId?'youtube:'+c.youtubeId:null;
 const key=c=>c.id.startsWith('local:liked:')?'likes':c.id.startsWith('public-youtube:')?c.id.slice(7):c.id;
 const hosted=value=>typeof value==='string'&&/^https:\/\/vibefy-neon\.vercel\.app\/api\/playlist-covers\/[a-f0-9]{48}$/.test(value);
 async function refresh(change){
  if(busy){if(change)throw Error('Cover sync in progress. Try again.');return;}
  if(!account.connected){if(change)throw Error('Connect Google to sync covers.');return;}
  const session=account.sessionVersion;
  if(!change&&(document.hidden||!bridge.collections().length||(!dirty&&version===session&&Date.now()-last<300000)))return;
  busy=true;
  try{
   version=session;last=Date.now();dirty=false;
   let index=await account.covers(change||{},session);
   for(const c of bridge.collections()){
    if(remote(c)&&index[key(c)]&&!index[remote(c)]){
     index=await account.covers({bind:key(c),remote:remote(c)},session);
    }
   }
   if(session!==account.sessionVersion||!account.connected)throw Error('Account changed.');
   known=index;
   let modified=false;
   for(const c of bridge.collections()){
    const url=index[key(c)]||index[remote(c)];
    if(hosted(url)&&url!==c.cover){
     c.cover=url;modified=true;
    }else if(!url&&hosted(c.cover)&&!c.shared){
     delete c.cover;modified=true;
    }
   }
   if(modified){bridge.flush();bridge.refreshHomeSections();}
  }finally{busy=false;}
 }
 const check=()=>refresh().catch(()=>{});
 window.vibefyCovers={
  async change(c,image){
   const playlist=version===account.sessionVersion&&!known[key(c)]&&known[remote(c)]?remote(c):key(c);
   await refresh({playlist,image});
  },
  updated(){dirty=true;clearTimeout(timer);timer=setTimeout(check,1200);}
 };
 let timer;
 window.addEventListener('focus',check);
 document.addEventListener('visibilitychange',check);
 setInterval(check,30000);
 check();
})();
