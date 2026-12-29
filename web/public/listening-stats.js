'use strict';
(() => {
 const byId=id=>document.getElementById(id);
 const account=window.vibefyYouTube;
 const dialog=byId('listening-stats-dialog');
 const status=byId('listening-stats-status');
 const home=byId('home-view');
 const visible=()=>!document.hidden&&!home.hidden;
 const field=(value,max)=>Array.from(String(value??'').replaceAll('\0','')).slice(0,max).join('');
 let play,version=account.sessionVersion,pending=[],sending,nextUpload=0;
 function currentAccount(){
  if(version!==account.sessionVersion){
   version=account.sessionVersion;
   play=undefined;
   pending=[];
   sending=undefined;nextUpload=0;
  }
  return account.connected;
 }
 function enqueue(){
  if(!play||play.seconds<1||pending.length>=120)return;
  const seconds=Math.min(60,Math.floor(play.seconds));
  play.seconds-=seconds;
  pending.push({...play.info,id:crypto.randomUUID(),seconds});
 }
 function flush(){
  if(sending)return sending;
  if(!pending.length)return Promise.resolve();
  const session=version;
  const task=(async()=>{
   while(currentAccount()&&version===session&&pending.length){
    // Reuse the same sample ID after timeouts, including a lost acknowledgement.
    await account.listeningStats(pending[0],session);
    if(version===session)pending.shift();
   }
  })().finally(()=>{if(sending===task)sending=undefined;});
  sending=task;
  return task;
 }
 function upload(){
  if(!pending.length||sending||Date.now()<nextUpload)return;
  nextUpload=Date.now()+60000;
  flush().then(()=>{if(visible())showStats(true);}).catch(()=>{});
 }
 window.vibefyListen=(track,playlist,position,paused,index)=>{
  if(!currentAccount())return;
  if(!track?.id){
   enqueue();play=undefined;upload();return;
  }
  if(!Number.isFinite(position))return;
  // Metadata refreshes may replace the object without starting a new play.
  if(!play||play.trackId!==track.id||play.index!==index){
   enqueue();
   const id=field(track.id,200);
   if(!id)return;
   play={trackId:track.id,index,seconds:0,position,paused,info:{
    play_id:crypto.randomUUID(),track_id:id,track:field(track.title,300)||id,
    artist:field(track.artist,300),playlist_id:field(playlist?.id,200),playlist:field(playlist?.title,200)
   }};
  }
  const delta=position-play.position;
  if(!paused&&!play.paused&&delta>0&&delta<=2.5)play.seconds+=delta;
  play.position=position;
  if(play.seconds>=60||(paused&&!play.paused))enqueue();
  play.paused=paused;
  upload();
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
  if(range==='wrapped'){
   const months=Array.from({length:12},(_,i)=>data.months?.[period.value+'-'+String(i+1).padStart(2,'0')]?.milliseconds||0);
   const peak=Math.max(...months);
   rows.push(['Active months',months.filter(Boolean).length]);
   if(peak){
    const labels='Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ');
    rows.push(['Peak month',labels[months.indexOf(peak)]]);
    const chart=document.createElement('div'),bars=document.createElement('dd'),caption=document.createElement('dt');
    caption.textContent='Jan – Dec';bars.className='year-bars';
    months.forEach((value,i)=>{
     const bar=document.createElement('span');
     bar.title=labels[i]+' · '+Math.round(value/60000)+' min';
     bar.style.height=(100*value/peak)+'%';bars.append(bar);
    });
    chart.append(caption,bars);metrics.append(chart);
   }
  }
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
  if(card.hidden||reading||document.hidden||(!force&&last&&Date.now()-last<15000))return;
  reading=true;const session=version;
  if(!last)summary.textContent='…';
  try{
   // Even if a write fails, read the account's latest successful totals.
   await flush().catch(()=>{});
   if(session!==account.sessionVersion||!account.connected)return;
   const data=await account.listeningStats(undefined,session);
   if(session!==account.sessionVersion||!account.connected)return;
   totals=data;paintStats();
   last=Date.now();
  }catch{if(session===account.sessionVersion&&!last)summary.textContent='Unavailable';}
  finally{reading=false;if(session!==account.sessionVersion)showStats(true);}
 }
 function refreshHome(){
  if(visible())showStats();
 }
 setInterval(()=>{if(visible())showStats();else upload();},60000);
 new MutationObserver(refreshHome).observe(home,{attributes:true,attributeFilter:['hidden']});
 window.addEventListener('focus',refreshHome);
 window.addEventListener('pageshow',refreshHome);
 window.addEventListener('online',()=>{
  if(!currentAccount())return;
  nextUpload=0;
  if(visible())showStats(true);else upload();
 });
 showStats();
 window.addEventListener('vibefy-account',()=>{
  if(version!==account.sessionVersion&&dialog.open)dialog.close();
  showStats();
 });
 function checkpoint(){
  if(!currentAccount())return;
  enqueue();
  if(pending.length)flush().catch(()=>{});
 }
 document.addEventListener('visibilitychange',()=>{
  if(document.hidden)checkpoint();else refreshHome();
 });
 window.addEventListener('pagehide',checkpoint);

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
