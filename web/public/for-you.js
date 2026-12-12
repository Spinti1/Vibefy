'use strict';
(() => {
 const account=window.vibefyYouTube, library=window.vibefyWebLibrary;
 const home=document.getElementById('for-you'), dialog=document.getElementById('taste-dialog');
 if(!account||!library||!home||!dialog)return;
 let version, data, current, pending=[], busy=false, loading=false, due=0, revision=0;
 const connected=()=>account.connected&&version===account.sessionVersion;
 const active=()=>connected()&&data&&!data.prefs?.private&&!data.prefs?.disabled;
 const number=n=>Math.min(86400,Math.max(0,Math.floor(Number(n)||0)));
 function entry(t,kind,value=true){
  if(!t?.title||!/^(?:[\w-]{11}|spotify:[a-zA-Z0-9]{22})$/.test(t.id))return;
  return {id:crypto.randomUUID(),kind,song:t.id,title:t.title.slice(0,300),
   artist:String(t.artist||'').slice(0,300),album:String(t.album||'').slice(0,300),
   genre:String(t.genre||'').slice(0,80),duration:number(t.duration),value};
 }
 async function flush(){
  if(!pending.length||busy||!connected()||loading)return;
  busy=true;
  const batch=pending.splice(0,12),v=version;
  try{await account.forYou({cmd:'events',events:batch},v)}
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
  if(old<5&&p.e.seconds>=5||Math.floor(old/60)!==Math.floor(p.elapsed/60)||paused&&old!==p.e.seconds)enqueue(p.e);
 }
 function signal(t,kind,value){
  if(active()||kind==='hide'&&connected()){enqueue(entry(t,kind,value));void flush()}
 }
 window.vibefyTaste={record,signal,skip(){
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
  open('Tune your mixes');
  const prefs=data?.prefs||{};
  function input(label,field){
   const l=el(dialog,'label',label),n=el(l,'input');n.value=(prefs[field]||[]).join(', ');
   n.maxLength=300;
   return ()=>n.value.split(',').map(s=>s.trim()).filter(Boolean).slice(0,6);
  }
  const artists=input('Favourite artists · separate with commas','artists'),genres=input('Genres','genres');
  function check(label,field){
   const l=el(dialog,'label'),n=el(l,'input');n.type='checkbox';n.checked=!!prefs[field];l.append(label);return n;
  }
  const priv=check('Private listening','private'),disabled=check('Disable recommendations','disabled');
  button(dialog,'Save preferences',()=>load({cmd:'prefs',prefs:{artists:artists(),genres:genres(),private:priv.checked,disabled:disabled.checked}}));
  button(dialog,'Reset profile',()=>{if(confirm('Delete recommendation history and preferences? Your listening stats and playlists will stay.'))load({cmd:'reset'})});
  if(data?.recent?.length)el(dialog,'h3','Recent listening');
  for(const e of data?.recent||[]){
   const row=el(dialog,'div','','taste-bar');el(row,'span',e.title+' · '+e.artist);
   button(row,'Exclude',()=>load({cmd:'exclude',id:e.id}));
  }
 }
 function detail(m){
  open(m.name);
  const play=(tracks,index=0)=>{dialog.close();library.play(tracks,index)};
  const bar=el(dialog,'div','','taste-controls');
  button(bar,'Play',()=>play(m.tracks));
  button(bar,'Shuffle',()=>{
   const t=m.tracks.slice();for(let i=t.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[t[i],t[j]]=[t[j],t[i]]}play(t);
  });
  button(bar,'Queue',()=>{for(const t of m.tracks)window.vibefyPlayerBridge.addQueue(t);dialog.close()});
  button(bar,'Save copy',()=>{
   try{library.save({id:'local:'+crypto.randomUUID(),title:m.name,created:Date.now(),tracks:m.tracks});dialog.close();library.toast('Playlist saved')}
   catch(e){library.toast(e.message)}
  });
  m.tracks.forEach((t,i)=>{
   const row=el(dialog,'div','','taste-bar');
   button(row,t.title+' · '+t.artist,()=>play(m.tracks,i),'taste-song');
   button(row,'Not interested',async()=>{
    try{await account.forYou({cmd:'events',events:[entry(t,'hide')]},version);dialog.close();load()}
    catch{library.toast('Could not update your preferences')}
   });
  });
 }
 function render(){
  home.replaceChildren();home.hidden=!connected();if(home.hidden)return;
  const bar=el(home,'div','','taste-bar');el(bar,'h2','Made For You');
  if(!data){button(bar,'Retry',()=>load());return}
  button(bar,'Tune mixes',options);
  if(data.prefs?.disabled)return;
  const cards=el(home,'div','','taste-cards');
  if(!data.mixes?.length)button(cards,'Choose favourite artists and genres',options);
  for(const m of data.mixes||[]){
   const b=button(cards,'',()=>detail(m),'taste-card');
   const art=el(b,'div','','taste-cover'),url=m.tracks.find(t=>t.image)?.image;
   if(url){const img=el(art,'img');img.alt='';img.loading='lazy';img.src=library.art(url);img.onerror=()=>img.remove()}
   el(art,'strong',m.name);el(b,'span',m.description);el(b,'small',m.tracks.length+' songs · '+m.updated);
  }
 }
 async function load(body={cmd:'read'}){
  if(!connected()||loading)return;
  loading=true;const rev=++revision;
  try{
   const next=await account.forYou(body,version);
   if(rev!==revision||!connected())return;
   if(next.limited)throw Error();
   if(body.cmd!=='read'){
    if(body.cmd==='exclude')pending=pending.filter(e=>e.id!==body.id);
    if(body.cmd==='reset'||next.prefs?.private||next.prefs?.disabled)pending=[];
    current=null;dialog.close();
   }
   data=next;due=Date.now()+21600000;render();
  }catch{
   if(rev===revision){due=Date.now()+300000;if(body.cmd!=='read')library.toast('Could not save your preferences');render()}
  }finally{if(rev===revision)loading=false}
 }
 function accountChanged(){
  if(version!==account.sessionVersion||!account.connected){
   revision++;loading=false;version=account.sessionVersion;data=current=null;pending=[];due=0;
   home.replaceChildren();home.hidden=true;dialog.close();dialog.replaceChildren();
  }
  if(connected()&&Date.now()>=due)load();
 }
 setInterval(()=>{if(pending.length)flush();if(!document.hidden&&Date.now()>=due&&connected()&&!dialog.open)load()},30000);
 document.addEventListener('visibilitychange',()=>{
  if(document.hidden){if(current?.e.seconds)enqueue(current.e);flush()}else accountChanged();
 });
 window.addEventListener('vibefy-account',accountChanged);
 accountChanged();
})();
