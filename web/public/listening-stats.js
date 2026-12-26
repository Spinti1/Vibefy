'use strict';
(() => {
 const byId=id=>document.getElementById(id);
 const account=window.vibefyYouTube;
 const dialog=byId('listening-stats-dialog');
 const status=byId('listening-stats-status');
 let play,version=account.sessionVersion, pending=[], sending;
 function currentAccount(){
  if(version!==account.sessionVersion){
   version=account.sessionVersion;
   play=undefined;
   pending=[];
  }
  return account.connected;
 }
 function enqueue(){
  if(!play||play.seconds<1)return;
  const seconds=Math.min(60,Math.floor(play.seconds));
  play.seconds-=seconds;
  if(pending.length<120)pending.push({...play.info,id:crypto.randomUUID(),seconds});
 }
 function flush(){
  if(sending)return sending;
  const session=version;
  sending=(async()=>{
   while(currentAccount()&&version===session&&pending.length){
    await account.listeningStats(pending[0],session);
    if(version===session)pending.shift();
   }
  })().finally(()=>{sending=undefined;});
  return sending;
 }
 let nextUpload=0;
 window.vibefyListen=(track,playlist,position,paused,index)=>{
  if(!currentAccount()||!track||!Number.isFinite(position))return;
  if(!play||play.track!==track||play.index!==index){
   if(play?.seconds>=1)enqueue();
   play={track,index,seconds:0,position,paused,info:{
    play_id:crypto.randomUUID(),track_id:track.id,track:track.title,
    artist:track.artist||'',playlist_id:playlist?.id||'',playlist:playlist?.title||''
   }};
  }
  const delta=position-play.position;
  if(!paused&&!play.paused&&delta>0&&delta<=2.5)play.seconds+=delta;
  play.position=position;
  play.paused=paused;
  if(play.seconds>=60)enqueue();
  if(pending.length&&Date.now()>=nextUpload){
   nextUpload=Date.now()+60000;
   flush().catch(()=>{});
  }
 };
 let reading=false,last=0,displayVersion;
 const card=byId('stats-card'),summary=byId('stats-summary'),metrics=byId('home-metrics');
 let totals, range='all', selected='';
 const ranges=byId('stats-ranges'),period=byId('stats-period');
 function paintStats(){
  if(!totals)return;
  const data=totals, size=range==='month'?7:4;
  const current=new Date().toISOString().slice(0,size);
  const keys=Object.keys(data.months||{}).filter(k=>/^\d{4}-(0[1-9]|1[0-2])$/.test(k));
  for(const button of ranges.querySelectorAll('button')){
   button.setAttribute('aria-pressed',String(button.dataset.range===range));
   button.disabled=!data.months&&button.dataset.range!=='all';
  }
  period.hidden=range==='all';
  let seconds=data.seconds,plays=data.plays;
  if(range!=='all'){
   const choices=[...new Set([current,...keys.map(k=>k.slice(0,size))])].sort().reverse();
   if(!choices.includes(selected)||selected===current)selected='';
   period.replaceChildren(...choices.map(k=>new Option(k+' UTC',k)));
   period.value=selected||current;
   seconds=plays=0;
   for(const k of keys)if(k.startsWith(period.value)){
    seconds+=data.months[k].milliseconds/1000;plays+=data.months[k].plays;
   }
  }
  const minutes=Math.floor(seconds/60);
  summary.textContent=Math.floor(minutes/60)+' h  '+minutes%60+' min';
  metrics.replaceChildren();
  const rows=[['Plays',plays]];
  if(range==='all')rows.push(['Songs',data.songs],['Playlists',data.playlists],['Song',data.track],['Artist',data.artist],['Playlist',data.playlist]);
  for(const [label,value] of rows){
   const row=document.createElement('div'),dt=document.createElement('dt'),dd=document.createElement('dd');
   dt.textContent=label;dd.textContent=dd.title=String(value??'—');
   row.append(dt,dd);metrics.append(row);
  }
 }
 ranges.addEventListener('click',e=>{
  if(!e.target.dataset.range)return;
  range=e.target.dataset.range;selected='';paintStats();
 });
 period.addEventListener('change',()=>{selected=period.value;paintStats();});
 async function showStats(force=false){
  const changed=displayVersion!==account.sessionVersion;
  displayVersion=account.sessionVersion;
  card.hidden=!currentAccount();
  if(card.hidden||changed){totals=null;range='all';selected='';period.replaceChildren();period.hidden=true;metrics.replaceChildren();summary.textContent='';last=0;}
  if(card.hidden||reading||document.hidden||(!force&&last&&Date.now()-last<300000))return;
  reading=true;const session=version;
  if(!last)summary.textContent='…';
  try{
   await flush();
   const data=await account.listeningStats(undefined,session);
   if(session!==account.sessionVersion||!account.connected)return;
   totals=data;paintStats();
   last=Date.now();
  }catch{if(session===account.sessionVersion&&!last)summary.textContent='Unavailable';}
  finally{reading=false;if(session!==account.sessionVersion)showStats(true);}
 }
 setInterval(()=>{if(!byId('home-view').hidden)showStats();},60000);
 showStats();
 window.addEventListener('vibefy-account',()=>{
  if(version!==account.sessionVersion&&dialog.open)dialog.close();
  showStats();
 });
 document.addEventListener('visibilitychange',()=>{
  if(document.visibilityState!=='hidden'){showStats();return;}
  if(!currentAccount())return;
  enqueue();
  if(pending.length)flush().catch(()=>{});
 });

 const link=new URLSearchParams(location.hash.slice(1));
 const device=link.get('stats-link'),channel=link.get('channel');
 if(/^[0-9a-f]{64}$/.test(device||'') && /^(?:@[^\s:]{1,149}|UC[A-Za-z0-9_-]{22})$/.test(channel||'')){
  history.replaceState(null,'',location.pathname+location.search);
  const controls=document.createElement('div'),label=document.createElement('p');
  const connect=document.createElement('button'),confirm=document.createElement('button');
  controls.className='setting-actions';
  label.textContent='Link listening stats with Vibefy Desktop for '+channel+'.';
  connect.type='button';connect.className='button small';connect.textContent='Connect YouTube';
  confirm.type='button';confirm.className='button primary small';confirm.textContent='Link desktop stats';
  controls.append(connect,confirm);
  status.before(label,controls);
  const updateLink=()=>{connect.hidden=account.connected;confirm.disabled=!account.connected;};
  connect.onclick=()=>{dialog.close();byId('header-connect').click();};
  confirm.onclick=async()=>{
   confirm.disabled=true;
   try{
    await account.linkStatsDevice(device,channel);
    status.textContent='Linked. Return to Vibefy Desktop to see your combined statistics.';
    controls.remove();label.remove();
   }catch(error){status.textContent=error.message;updateLink();}
  };
  const refreshLink=()=>{
   updateLink();
   if(controls.isConnected && account.connected && !document.querySelector('dialog[open]'))dialog.showModal();
  };
  window.addEventListener('vibefy-account',refreshLink);
  window.addEventListener('vibefy-youtube-ready',refreshLink);
  updateLink();
  dialog.showModal();
 }
})();
