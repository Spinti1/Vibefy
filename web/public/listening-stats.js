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
 byId('open-stats').onclick=async()=>{
  const list=byId('listening-stats-results');
  list.replaceChildren();
  dialog.showModal();
  if(!currentAccount()){
   status.textContent='Connect YouTube to see your private listening stats.';
   return;
  }
  status.textContent='Loading listening stats…';
  const session=version;
  try{
   enqueue();
   await flush();
   const data=await account.listeningStats(undefined,session);
   if(!dialog.open||session!==account.sessionVersion)return;
   const minutes=Math.floor(data.seconds/60);
   for(const [name,value] of [
    ['Time listened',Math.floor(minutes/60)+' hr '+minutes%60+' min'],
    ['Most played playlist',data.playlist||'No playlist plays yet'],
    ['Most played song',data.track||'No songs played yet'],
    ['Most played artist',data.artist||'—'],
    ['Plays',data.plays],['Unique songs',data.songs],['Playlists listened to',data.playlists??'—']
   ]){
    const term=document.createElement('dt'),description=document.createElement('dd');
    const card=document.createElement("div");card.className="stat-metric";term.textContent=name;description.textContent=value;card.append(term,description);list.append(card);
   }
   status.textContent='';
  }catch(error){if(dialog.open&&session===account.sessionVersion)status.textContent=error.message;}
 };
 window.addEventListener('vibefy-account',()=>{
  if(version!==account.sessionVersion&&dialog.open)dialog.close();
  currentAccount();
 });
 document.addEventListener('visibilitychange',()=>{
  if(document.visibilityState!=='hidden'||!currentAccount())return;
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
