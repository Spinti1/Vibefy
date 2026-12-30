'use strict';
(() => {
 const account=window.vibefyYouTube, library=window.vibefyWebLibrary;
 const home=document.getElementById('for-you'), dialog=document.getElementById('taste-dialog');
 if(!account||!library||!home||!dialog)return;
 const playlists=new Map();
 let version, data, current, pending=[], busy=false, loading=false, due=0, revision=0;
 let checkAt=0, allowedAt=0, dirty=false;
 const visible=()=>!document.hidden&&!document.getElementById('home-view')?.hidden&&!dialog.open;
 function changed(){
  dirty=true;
  if(visible())refresh();
 }
 function notify(){
  window.vibefyDeviceSync?.notifyTaste?.();
  changed();
 }
 function refresh(){
  if(!connected()||loading||!visible())return;
  const now=Date.now();
  if(now>=due)return load();
  if(data&&now>=allowedAt&&(dirty||now>=checkAt)){
   dirty=false;
   load({cmd:'read',known:data.revision??0});
  }
 }
 const connected=()=>account.connected&&version===account.sessionVersion;
 const active=()=>connected()&&data&&!data.prefs?.private&&!data.prefs?.disabled;
 const number=n=>Math.min(86400,Math.max(0,Math.floor(Number(n)||0)));
 function entry(t,kind,value=true){
  if(!t?.title||!/^(?:[\w-]{11}|spotify:[a-zA-Z0-9]{22})$/.test(t.id))return;
  return {id:crypto.randomUUID(),kind,song:t.id,image:/^https:\/\/(?:lh3\.googleusercontent\.com\/|i\.scdn\.co\/image\/)[\w=./-]+$/.test(t.image)&&t.image.length<=384?t.image:undefined,title:t.title.slice(0,300),
   artist:String(t.artist||'').slice(0,300),album:String(t.album||'').slice(0,300),
   genre:String(t.genre||'').slice(0,80),duration:number(t.duration),value};
 }
 async function flush(){
  if(!pending.length||busy||!connected()||loading)return;
  busy=true;
  const batch=pending.splice(0,12),v=version;
  try{
   const result=await account.forYou({cmd:'events',events:batch},v);
   if(v===version&&connected()&&!result.limited&&!result.prefs?.disabled&&
      batch.some(e=>e.kind!=='listen'||e.skip||e.seconds>=30))notify();
  }
  catch{if(v===version)pending=batch.concat(pending).slice(-64)}
  finally{busy=false}
 }
 function enqueue(e){
  if(!e)return;
  pending=pending.filter(p=>p.id!==e.id);
  pending.push({...e});if(pending.length>64)pending.shift();
 }
 function record(track,index,position,paused,duration){
  if(!active()||!Number.isFinite(position)||window.vibefyDeviceSync?.isOutput()===false){current=null;return}
  if(!current||current.track!==track||current.index!==index||position<2&&current.last>current.duration-2&&current.duration>10){
   if(current?.e.seconds)enqueue(current.e);
   current=null;
   const e=entry(track,'listen');if(!e)return;
   e.search=location.hash.startsWith('#search');
   current={track,index,e,last:position,elapsed:0,time:performance.now(),paused,duration};
  }
  const p=current, now=performance.now(), delta=position-p.last;
  if(!p.paused&&delta>0&&delta<=(now-p.time)/1000+1.5)p.elapsed+=delta;
  p.last=position;p.time=now;p.paused=paused;p.duration=duration;
  p.e.duration=number(duration)||p.e.duration;p.e.position=number(position);
  const old=p.e.seconds||0;p.e.seconds=number(p.elapsed);
  if(old<5&&p.e.seconds>=5||old<30&&p.e.seconds>=30||Math.floor(old/60)!==Math.floor(p.elapsed/60)||paused&&old!==p.e.seconds)enqueue(p.e);
 }
 function signal(t,kind,value){
  if(active()||kind==='hide'&&connected()){enqueue(entry(t,kind,value));void flush()}
 }
 window.vibefyTaste={record,signal,changed,refresh,
  mixes(){return connected()?[...playlists.values()]:[]},
  nextCover(mix){
   if(!mix.urls.length)return;
   mix.urls.shift();
   return mix.cover=mix.urls[0]||mixArtwork(mix.title);
  },
  playlist(id){return connected()?playlists.get(id):undefined},
  saveCopy(id){
   const mix=connected()&&playlists.get(id);
   if(!mix)return;
   try{library.save({id:'local:'+crypto.randomUUID(),title:mix.title,cover:mix.cover,created:Date.now(),tracks:mix.tracks.map(t=>({...t}))});library.toast('Playlist saved')}
   catch(e){library.toast(e.message)}
  },
  skip(){
  if(active()&&current&&current.e.seconds>0&&window.vibefyDeviceSync?.isOutput()!==false){
   enqueue({...current.e,skip:true});current=null;
  }
 }};
 function el(parent,tag,text,cls){
  const n=document.createElement(tag);if(cls)n.className=cls;
  if(text)n.textContent=text;parent.append(n);return n;
 }
 function button(parent,text,action,cls='taste-btn'){
  const b=el(parent,'button',text,cls);b.type='button';b.onclick=action;return b;
 }
 function open(name){
  dialog.replaceChildren();const bar=el(dialog,'div','','taste-bar');
  el(bar,'h2',name);button(bar,'Close',()=>dialog.close());
  if(!dialog.open)dialog.showModal();
 }
 function options(){
  open('Recommendation privacy');
  const prefs=data?.prefs||{};
  function check(label,field){
   const l=el(dialog,'label'),n=el(l,'input');n.type='checkbox';n.checked=!!prefs[field];l.append(label);return n;
  }
  const priv=check('Private listening','private'),disabled=check('Disable recommendations','disabled');
  button(dialog,'Save preferences',()=>load({cmd:'prefs',prefs:{private:priv.checked,disabled:disabled.checked}}));
  button(dialog,'Reset profile',()=>{if(confirm('Delete recommendation history and preferences? Your listening stats and playlists will stay.'))load({cmd:'reset'})});
  if(data?.recent?.length)el(dialog,'h3','Recent listening');
  for(const e of data?.recent||[]){
   const row=el(dialog,'div','','taste-bar');el(row,'span',e.title+' · '+e.artist);
   button(row,'Exclude',()=>load({cmd:'exclude',id:e.id}));
  }
 }
 function render(){
  const previous=new Map([...playlists.values()].map(c=>[c.title,c.id]));
  playlists.clear();
  const prefs=document.getElementById('recommendation-privacy');if(prefs){prefs.hidden=!connected()||!data;prefs.onclick=options;}
  home.replaceChildren();home.hidden=!connected();if(home.hidden){library.refreshMixes?.();return;}
  const bar=el(home,'div','','taste-bar');el(bar,'h2','Made For You');
  if(!data){library.refreshMixes?.();el(home,'small','Reconnecting…');return}
  if(data.prefs?.disabled){library.refreshMixes?.();return;}
  const tracks=(data.mixes||[]).flatMap(m=>m.tracks||[]);
  const enriched=library.fillMixArt?.(tracks)||tracks;
  let offset=0;
  for(const m of data.mixes||[]){
   if(m.tracks?.length){
    m.tracks=enriched.slice(offset,offset+m.tracks.length);
    offset+=m.tracks.length;
   }
   if(!m.tracks?.length)continue;
   const id=previous.get(m.name)||'mix:'+crypto.randomUUID();
   const urls=[...new Set(m.tracks.map(t=>library.art(t.image)).filter(u=>u&&u!=='/assets/icon.png'))];
   const mix={id,urls,title:m.name,tracks:m.tracks,mix:true,description:m.description,cover:urls[0]||mixArtwork(m.name)};
   playlists.set(id,mix);
  }
  library.refreshMixes?.();
 }
 function mixArtwork(title){
  const canvas=document.createElement('canvas');canvas.width=canvas.height=320;
  const ctx=canvas.getContext('2d'),hue=Array.from(title).reduce((h,c)=>(h*31+c.codePointAt(0))%360,0);
  const fill=ctx.createLinearGradient(0,0,320,300);
  fill.addColorStop(0,'hsl('+hue+',80%,60%)');fill.addColorStop(1,'hsl('+(hue+75)+',80%,17%)');
  ctx.fillStyle=fill;ctx.fillRect(0,0,320,320);ctx.lineWidth=7;ctx.strokeStyle='#ffffff88';
  for(let i=0;i<14;i++){ctx.beginPath();ctx.arc(245,68,34+i*14,0,Math.PI*2);ctx.stroke();}
  ctx.fillStyle='white';ctx.font='900 96px system-ui';ctx.fillText(title.split(' ').map(w=>w[0]).join('').slice(0,3),18,288,280);
  return canvas.toDataURL('image/jpeg',.86);
 }
 async function load(body={cmd:'read'}){
  if(!connected()||loading&&body.cmd==='read')return;
  // A preference change supersedes a slow background refresh.
  loading=true;dirty=false;const rev=++revision;
  try{
   const next=await account.forYou(body,version);
   if(rev!==revision||!connected())return;
   if(next.limited)throw Error();
   checkAt=Date.now()+300000;
   allowedAt=Date.now()+Math.max(60000,(next.retryAfter||0)*1000);
   if(next.unchanged){if(next.retryAfter)due=Math.max(due,allowedAt);return;}
   if(next.prefs?.private||next.prefs?.disabled){pending=[];current=null}
   if(body.cmd!=='read'){
    if(body.cmd==='exclude')pending=pending.filter(e=>e.id!==body.id);
    if(body.cmd==='reset')pending=[];
    current=null;dialog.close();window.vibefyDeviceSync?.notifyTaste?.();
   }
   data=next;due=Date.now()+Math.max((next.retryAfter||0)*1000,next.mixes?.length?Math.min(next.refreshAfter||21600,21600)*1000:300000);render();
  }catch{
   if(rev===revision){
    allowedAt=Date.now()+300000;
    if(!data||due<=Date.now())due=allowedAt;
    if(body.cmd!=='read')library.toast('Could not save your preferences');
    if(!data)render();
   }
  }finally{if(rev===revision)loading=false}
 }
 function accountChanged(){
  if(version!==account.sessionVersion||!account.connected){
   const wasMix=library.selected?.()?.mix || [...playlists.keys()].some(id=>location.hash==='#library/'+encodeURIComponent(id));
   playlists.clear();
   if(wasMix)library.open(null);
   revision++;loading=false;version=account.sessionVersion;data=current=null;pending=[];due=checkAt=allowedAt=0;dirty=false;
   home.replaceChildren();home.hidden=true;library.refreshMixes?.();dialog.close();dialog.replaceChildren();
  }
  if(connected()&&!data&&Date.now()>=due)load();else refresh();
 }
 setInterval(()=>{if(pending.length)flush();refresh()},30000);
 document.addEventListener('visibilitychange',()=>{
  if(document.hidden){if(current?.e.seconds)enqueue(current.e);flush()}else {dirty=true;accountChanged()}
 });
 window.addEventListener('vibefy-account',accountChanged);
 accountChanged();
})();
