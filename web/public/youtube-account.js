'use strict';
// Native refresh credentials stay in Keychain/Keystore; never in browser storage or backups.
(() => {
 const $=id=>document.getElementById(id),readScope='https://www.googleapis.com/auth/youtube.readonly',writeScope='https://www.googleapis.com/auth/youtube.force-ssl',identityScope='openid profile';
 let client,token='',expires=0,writable=false,pending,expiryTimer,loading=false,initializing,displayName='',generation=0,grantedScopes='',restored=false,restoreAttempt;
 let refreshToken='',renewing,renewRetryAt=0;
 let sessionWrites=Promise.resolve(),sessionSaveFailed=false,sessionReadFailed=false;
 const storage=()=>window.vibefyMobileSession||window.vibefyBrowserSessions?.google;
 function persist(){if(!storage()||!connected())return Promise.resolve();const record={version:1,access_token:token,expires_at:expires,scope:grantedScopes,display_name:displayName,...(refreshToken?{refresh_token:refreshToken}:{})};sessionWrites=sessionWrites.catch(()=>{}).then(()=>storage().write(record)).then(()=>{sessionSaveFailed=false;},error=>{sessionSaveFailed=true;throw error;});return sessionWrites;}
 function clearStored(){if(storage())sessionWrites=sessionWrites.catch(()=>{}).then(()=>storage().clear()).catch(()=>{});}
 function validRefresh(value){return typeof value==='string'&&value.length>0&&value.length<=4096;}
 function applyGrant(record){if(!record||record.version!==1||typeof record.access_token!=='string'||record.access_token.length<1||record.access_token.length>8192||typeof record.expires_at!=='number'||!Number.isFinite(record.expires_at)||record.expires_at<=0||record.expires_at>Date.now()+86400000||(!validRefresh(record.refresh_token)&&record.expires_at<=Date.now()+5000)||!String(record.scope||'').split(' ').includes(readScope))return false;token=record.access_token;expires=record.expires_at;refreshToken=validRefresh(record.refresh_token)?record.refresh_token:'';grantedScopes=String(record.scope);writable=grantedScopes.split(' ').includes(writeScope);displayName=String(record.display_name||'').slice(0,256);armExpiry();return true;}
 function armExpiry(){clearTimeout(expiryTimer);expiryTimer=setTimeout(()=>{if(refreshToken)renewAccess().catch(error=>{status(error.message);});else{update();status('Google access needs renewal. Connect again to refresh your YouTube library. Your playlists are preserved.');}},Math.max(1000,expires-Date.now()-(refreshToken?Math.min(60000,Math.max(0,(expires-Date.now())/2)):0)));}
 async function renewAccess(force=false){
  if(renewing)return renewing;if(!refreshToken)throw Error('Connect YouTube again to renew your access.');
  if(!force&&Date.now()<renewRetryAt)throw Error('Your account is saved. Google is temporarily unavailable; retry shortly.');
  const ticket=generation,credential=refreshToken;renewRetryAt=Date.now()+30000;
  renewing=(async()=>{try{
   const response=await fetch('/api/google-session/refresh',{method:'POST',headers:{'Content-Type':'application/json','X-Vibefy-Auth':'1'},body:JSON.stringify({refresh_token:credential}),signal:AbortSignal.timeout(20000)});
   const data=await response.json();if(ticket!==generation)return;
   if(response.status===401&&data.error==='invalid_grant'){disconnect();throw Error('Google access was revoked. Connect again to restore access. Your playlists are preserved.');}
   if(!response.ok)throw Error('Your account is saved. Google is temporarily unavailable; retry shortly.');
   const ttl=Number(data.expires_in);if(typeof data.access_token!=='string'||!data.access_token||data.access_token.length>8192||!Number.isFinite(ttl)||ttl<=5||ttl>86400)throw Error('Google could not renew access. Your account is saved; retry shortly.');
   token=data.access_token;expires=Date.now()+(ttl-5)*1000;if(validRefresh(data.refresh_token))refreshToken=data.refresh_token;
   renewRetryAt=0;armExpiry();await persist().catch(()=>{});update();
  }catch(error){if(ticket===generation&&refreshToken){clearTimeout(expiryTimer);expiryTimer=setTimeout(()=>renewAccess().catch(e=>status(e.message)),30000);}throw error;}})().finally(()=>{renewing=null;});return renewing;
 }
 async function ensureAccess(){if(refreshToken&&expires<=Date.now()+5000)await renewAccess();if(!token||expires<=Date.now())throw Error('Connect YouTube again to renew your access.');}
 function restore(){if(!storage()||restored)return Promise.resolve();if(restoreAttempt)return restoreAttempt;const ticket=generation;restoreAttempt=(async()=>{let record;try{record=await storage().read();}catch{sessionReadFailed=true;status('Saved account could not be read. Your playlists are safe; try restarting Vibefy.');return;}restored=true;if(ticket!==generation||pending||connected())return;if(!applyGrant(record)){if(record)clearStored();return;}update();try{await refresh();}catch(error){status(error.message);}})().finally(()=>{restoreAttempt=null;});return restoreAttempt;}

 const connected=()=>!!token&&(Date.now()<expires||!!refreshToken);
 const status=message=>{$('youtube-status').textContent=message;if(connected())$('home-account-status').textContent=message;};
 function update(){
  const active=connected(),upgrade=active&&window.vibefyNativeInfo?.renewableSession&&!refreshToken;
  for(const name of ['header']){const button=$(name+'-connect');button.disabled=loading;button.classList.toggle('connected',active);button.setAttribute('aria-label',active?'YouTube connected. Open account':loading?'Connecting YouTube':'Connect YouTube');$(name+'-connect-label').textContent=loading?'Connecting…':active?'YouTube connected':'Connect YouTube';}
  $('google-connect').disabled=loading||!client;$('google-connect').hidden=active&&!upgrade;$('google-connect-label').textContent=loading?'Connecting…':upgrade?'Keep me signed in':'Continue to Google';
  $('google-disconnect').hidden=!active;$('youtube-refresh').hidden=!active;$('youtube-refresh').disabled=loading;
  $('account-identity').textContent=active?(displayName||'YouTube connected'):'Not connected';
  $('home-account-status').textContent=loading?'Finish connecting in the Google window…':'';
  window.dispatchEvent(new Event('vibefy-account'));
 }
 function disconnect(){generation++;clearStored();clearTimeout(expiryTimer);token='';refreshToken='';renewRetryAt=0;expires=0;writable=false;displayName='';grantedScopes='';accountPlaylists=[];renderPicker();window.vibefyWebLibrary.refreshHomeSections?.();status('Disconnected. Your imported and local playlists are preserved.');update();}
 function finishJob(error,response,job=pending){
  if(!job||pending!==job)return;pending=null;clearTimeout(job.timer);
  if(error){window.vibefyMobileCancelAuth?.();job.reject(error);return;}
  if(!response?.access_token||response.error){job.reject(Error('Google access was not granted. You can still use Vibefy as a guest.'));return;}
  if(!String(response.scope||'').split(' ').includes(readScope)){job.reject(Error('YouTube playlist permission was not granted. Your local library is unchanged.'));return;}
  generation++;refreshToken=validRefresh(response.refresh_token)?response.refresh_token:'';renewRetryAt=0;grantedScopes=String(response.scope||'');token=response.access_token;expires=Date.now()+Math.max(1,Number(response.expires_in||3600)-5)*1000;writable=String(response.scope||'').split(' ').includes(writeScope);
  armExpiry();persist().catch(()=>status('Connected for this session. Secure storage could not save the account; try connecting again.'));
  if(job.write&&!writable)job.reject(Error('Permission to save YouTube playlists was not granted. Your local playlist is safe.'));else job.resolve(response);
 }
 function authorize(write=false){return new Promise((resolve,reject)=>{
  if(!client)return reject(Error('Google connection is still loading. Retry in a moment.'));if(pending)return reject(Error('Finish the open Google window first.'));
  const job={resolve,reject,write};pending=job;job.timer=setTimeout(()=>finishJob(Error('Google did not finish connecting. Close the popup and try again.'),null,job),90000);
  if(window.vibefyMobileAuthorize){clearTimeout(job.timer);job.timer=setTimeout(()=>finishJob(Error('Connection expired. Try again.'),null,job),310000);window.vibefyMobileAuthorize(write).then(r=>finishJob(null,r,job),e=>finishJob(e,null,job));return;}
  if(window.vibefyMobileShell||window.VibefyMobile||window.webkit?.messageHandlers?.vibefyMobile){finishJob(Error('The app connection could not initialize. Restart Vibefy or install the latest mobile update.'),null,job);return;}
  if(client.renewable&&window.vibefyBrowserSessions&&google.accounts.oauth2.initCodeClient){
   try{const oauth=google.accounts.oauth2.initCodeClient({client_id:client.client_id,scope:write?identityScope+' '+readScope+' '+writeScope:identityScope+' '+readScope,include_granted_scopes:false,ux_mode:'popup',callback:async grant=>{
    if(pending!==job)return;if(grant.error||!grant.code){finishJob(Error('Google access was not granted.'),null,job);return;}
    try{const response=await fetch('/api/google-session/exchange',{method:'POST',headers:{'Content-Type':'application/json','X-Vibefy-Auth':'1'},body:JSON.stringify({code:grant.code}),signal:AbortSignal.timeout(20000)});const data=await response.json();if(!response.ok)throw Error(data.error==='offline_access_required'?'Google did not grant renewable access. Connect again and approve the requested access.':'Google could not finish connecting. Please retry.');finishJob(null,data,job);}catch(error){finishJob(error,null,job);}
   },error_callback:()=>finishJob(Error('Google sign-in was closed or blocked. Allow the popup and try again.'),null,job)});oauth.requestCode();}catch{finishJob(Error('Google could not open. Allow popups for Vibefy and try again.'),null,job);}return;
  }
  try{const oauth=google.accounts.oauth2.initTokenClient({client_id:client.client_id,scope:readScope,include_granted_scopes:false,callback:response=>finishJob(null,response,job),error_callback:()=>finishJob(Error('Google sign-in was closed or blocked. Allow the popup and try again.'),null,job)});oauth.requestAccessToken({scope:write?readScope+' '+writeScope:identityScope+' '+readScope,include_granted_scopes:false,prompt:''});}catch{finishJob(Error('Google could not open. Allow popups for Vibefy and try again.'),null,job);}
 });}
 async function api(path,query={},method='GET',body){
  await ensureAccess();const ticket=generation,url=new URL('https://www.googleapis.com/youtube/v3/'+path);for(const [k,v]of Object.entries(query))url.searchParams.set(k,v);
  let sentToken;const request=()=>{sentToken=token;return fetch(url,{method,headers:{Authorization:'Bearer '+token,...(body?{'Content-Type':'application/json'}:{})},body:body?JSON.stringify(body):undefined,signal:AbortSignal.timeout(15000)});};
  let r=await request();
  if(r.status===401&&refreshToken){if(sentToken===token)await renewAccess(true);if(ticket!==generation)throw Error('Connection changed. Retry this action.');r=await request();}
  if(r.status===401){expires=0;update();throw Error(refreshToken?'Google could not authorize this request. Your account is saved; retry shortly.':'Google access needs renewal. Connect again. Your playlists are preserved.');}if(!r.ok){
   if(path==='playlistItems'&&method==='PUT'&&r.status===400){
    const failure=await r.json().catch(()=>({}));
    if(failure.error?.errors?.some(entry=>entry.reason==='manualSortRequired'))throw Error("Set this playlist's ordering to Manual in YouTube, then try again.");
   }
   const error=Error(r.status===403?'YouTube could not authorize this action. Check Google account access or try again later.':r.status===429?'YouTube is limiting requests. Try again later.':'YouTube could not complete the request. Try again.');error.status=r.status;throw error;}return r.status===204?{}:r.json();
 }
 async function recordingCandidates(track){
  if(!connected())return [];
  const ticket=generation, videoId=/^[A-Za-z0-9_-]{11}$/;
  const results=await api('search',{part:'snippet',type:'video',videoEmbeddable:'true',
   maxResults:8,q:(track.title+' '+track.artist).slice(0,160)});
  if(ticket!==generation)throw Error('YouTube account changed. Try again.');
  const ids=[...new Set((results.items||[]).map(item=>item.id?.videoId).filter(id=>videoId.test(id||'')))].slice(0,8);
  if(!ids.length)return [];
  const recordings=await api('videos',{part:'snippet,contentDetails,status',id:ids.join(',')});
  if(ticket!==generation)throw Error('YouTube account changed. Try again.');
  return (recordings.items||[]).flatMap(item=>{
   const snippet=item.snippet, duration=/^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$/.exec(item.contentDetails?.duration||'');
   if(!ids.includes(item.id)||!item.status?.embeddable||!duration||!snippet?.title||!snippet.channelTitle)return [];
   const artist=snippet.channelTitle.replace(/\s+-\s+Topic$|VEVO$/i,'').trim();
   let title=snippet.title.replace(/\s*(?:\(|\[)\s*(?:official\s+(?:music\s+)?(?:video|audio)|(?:official\s+)?lyrics?)\s*(?:\)|\])\s*$/i,'');
   const separator=title.indexOf(' - ');
   if(separator>0&&title.slice(0,separator).trim().toLowerCase()===artist.toLowerCase())title=title.slice(separator+3);
   return [{id:item.id,title:title.slice(0,300),artist:artist.slice(0,300),
    duration:Number(duration[1]||0)*3600+Number(duration[2]||0)*60+Number(duration[3]||0),
    image:'https://i.ytimg.com/vi/'+item.id+'/hqdefault.jpg'}];
  }).filter(item=>item.duration>0&&item.duration<=86400&&item.title);
 }
 function importedCredits(){
  const credits=new Map();
  for(const list of window.vibefyWebLibrary.collections()){
   for(const t of list.tracks||[]){
    if(t.spotifyId&&t.artist&&t.title)credits.set(t.id,t);
   }
  }
  return credits;
 }
 async function playlistTracks(id,credits=importedCredits()){
  const tracks=[],pages=new Set();let page='';
  do{const data=await api('playlistItems',{part:'snippet,contentDetails',playlistId:id,maxResults:50,...(page?{pageToken:page}:{})});for(const i of data.items||[]){const s=i.snippet||{},video=i.contentDetails?.videoId;if(!/^[A-Za-z0-9_-]{11}$/.test(video)||['Private video','Deleted video'].includes(s.title))continue;const known=credits.get(video);tracks.push({id:video,...(known?{artist:known.artist,title:known.title,artistId:known.artistId,spotifyId:known.spotifyId}:youtubeCredit(s.title,s.videoOwnerChannelTitle,s.videoOwnerChannelId)),album:'YouTube',duration:0,image:s.thumbnails?.medium?.url||''});}page=data.nextPageToken||'';if(page&&(pages.has(page)||tracks.length>=10000))throw Error('The complete YouTube playlist could not load. Your saved copy is unchanged.');pages.add(page);}while(page);
  return tracks;
 }
 let accountPlaylists=[];
 function renderPicker(){
  const box=$('youtube-playlists'), saved=new Set(window.vibefyWebLibrary.collections().map(c=>c.id));
  box.replaceChildren();
  for(const p of accountPlaylists){
   const label=document.createElement('label'),input=document.createElement('input');
   input.type='checkbox';input.value=p.id;
   label.append(input,document.createTextNode(' '+(p.snippet?.title||'YouTube playlist')+(saved.has('youtube:'+p.id)?' · Imported':'')));
   box.append(label);
  }
  $('youtube-import-selected').hidden=!accountPlaylists.length;
 }
 async function refresh(){
  const ticket=generation, playlists=[], pages=new Set();let page='';
  status('Loading your YouTube playlists…');
  do{
   const data=await api('playlists',{part:'snippet,contentDetails',mine:'true',maxResults:50,...(page?{pageToken:page}:{})});
   if(ticket!==generation)return;
   playlists.push(...(data.items||[]));page=data.nextPageToken||'';
   if(page&&pages.has(page))throw Error('YouTube repeated a library page. Try again.');
   pages.add(page);
  }while(page&&pages.size<200);
  accountPlaylists=playlists;renderPicker();
  status(playlists.length?'Choose playlists to add to Home.':'No playlists found in this YouTube account.');
 }
 $('youtube-import-selected').onclick=async()=>{
  const selected=new Set([...$('youtube-playlists').querySelectorAll('input:checked')].map(input=>input.value));
  if(!selected.size){status('Select at least one playlist.');return;}
  const ticket=generation, button=$('youtube-import-selected'), failed=[];let saved=0;
  button.disabled=true;
  try{
   const credits=importedCredits();
   for(const p of accountPlaylists.filter(p=>selected.has(p.id))){
    status('Importing '+(p.snippet?.title||'playlist')+'…');
    try{
     const tracks=await playlistTracks(p.id,credits);
     if(ticket!==generation)return;
     const id='youtube:'+p.id, previous=window.vibefyWebLibrary.collections().find(c=>c.id===id);
     window.vibefyWebLibrary.save({...previous,id,title:p.snippet?.title||'YouTube playlist',cover:previous?.cover||p.snippet?.thumbnails?.medium?.url,tracks,youtubeId:p.id},{deferRender:true});window.vibefyCovers?.updated();
     saved++;
    }catch(error){failed.push((p.snippet?.title||p.id)+': '+error.message);}
   }
   if(ticket!==generation)return;
   window.vibefyWebLibrary.refreshHomeSections();
   renderPicker();
   status(saved+' playlists imported.'+(failed.length?' Could not import: '+failed.join('; '):''));
  }finally{button.disabled=false;}
 };
 async function connect(){
  if((connected()&&!(window.vibefyNativeInfo?.renewableSession&&!refreshToken))||!client){if(!$('account-dialog').open)$('account-dialog').showModal();return;}if(loading)return;if(!$('account-dialog').open)$('account-dialog').showModal();loading=true;status('Finish connecting in the Google window…');update();
  try{const response=await authorize();if(String(response.scope||'').split(' ').includes('openid')){try{const r=await fetch('https://openidconnect.googleapis.com/v1/userinfo',{headers:{Authorization:'Bearer '+token},signal:AbortSignal.timeout(10000)});if(r.ok){const profile=await r.json();displayName=String(profile.name||'YouTube connected');}}catch{ /* Playlist access remains usable without profile metadata. */ }}await persist().catch(()=>{});update();await refresh();window.dispatchEvent(new Event('vibefy-youtube-ready'));}catch(error){status(error.message);}finally{loading=false;update();if(sessionSaveFailed)status('Connected, but secure storage could not save the account. Reopening may require connecting again.');}
 }
 $('google-connect').onclick=connect;
 // Show the testing and permission explanation before opening Google's consent window.
 $('header-connect').onclick=()=>{if(!$('account-dialog').open)$('account-dialog').showModal();if(connected()&&!accountPlaylists.length&&!loading)refresh().catch(e=>status(e.message));};
 $('account-dialog').addEventListener('close',()=>{if(pending&&!connected())finishJob(Error('Connection cancelled. Connect again when you are ready.'));});
 $('google-disconnect').onclick=()=>{if(token&&window.google?.accounts?.oauth2)google.accounts.oauth2.revoke(token,()=>{});disconnect();};
 $('youtube-refresh').onclick=async()=>{if(!connected())return connect();if(loading)return;loading=true;update();try{await refresh(true);}catch(error){status(error.message);}finally{loading=false;update();}};
 window.vibefyMatchBatch=async songs=>{
  const body=JSON.stringify({songs});
  for(let attempt=0;attempt<3;attempt++){
   const response=await fetch('/api/match/batch',{method:'POST',headers:{'Content-Type':'application/json'},
    body,signal:AbortSignal.timeout(35000)});
   if(attempt<2&&(response.status===429||response.status===503)){
    const delay=Number(response.headers.get('Retry-After'))||2;
    await new Promise(resolve=>setTimeout(resolve,1000*Math.max(1,Math.min(60,delay))));
    continue;
   }
   const data=await response.json();
   if(!response.ok||!Array.isArray(data.tracks)||data.tracks.length!==songs.length)
    throw Error(typeof data.detail==='string'?data.detail:'Recording lookup is temporarily unavailable.');
   return data.tracks;
  }
 };
 const saves=new Map();
 async function recoverCreation(collection){
  const marker='Vibefy copy: '+collection.youtubeCopyKey,found=[];const pages=new Set();let page='';
  for(let n=0;n<200;n++){
   const data=await api('playlists',{part:'snippet',mine:true,maxResults:50,...(page?{pageToken:page}:{})});
   if(!Array.isArray(data.items))throw Error('YouTube did not confirm the previous creation. Retry shortly.');
   for(const p of data.items)if(String(p.snippet?.description||'').split('\n').includes(marker))found.push(p.id);
   page=data.nextPageToken||'';
   if(!page){if(found.length!==1)throw Error(found.length?'Several YouTube copies were found. Check YouTube before retrying.':'YouTube has not confirmed the previous creation. Check your account and retry shortly.');return found[0];}
   if(pages.has(page))throw Error('YouTube repeated a library page. Retry shortly.');pages.add(page);
  }
  throw Error('The complete YouTube library could not load. Retry shortly.');
 }
 async function saveCopy(collection){
  if(!writable||!connected())await authorize(true);
  const ticket=generation;let id=collection.youtubeId;
  if(id){
   let absent=false;
   try{const data=await api('playlists',{part:'id',id});if(!Array.isArray(data.items))throw Error('YouTube did not confirm the existing copy. Retry sync.');absent=!data.items.some(p=>p.id===id);}
   catch(error){if(error.status!==404)throw error;absent=true;}
   if(ticket!==generation)throw Error('YouTube account changed. Retry sync.');
   if(absent){delete collection.youtubeId;delete collection.youtubeSync;window.vibefyWebLibrary.save(collection);id='';status('The previous YouTube copy was removed. Creating your copy again…');}
  }
  if(!id){
   if(collection.youtubeCreating){id=await recoverCreation(collection);}
   else{
    collection.youtubeCopyKey ||= crypto.randomUUID();collection.youtubeCreating=true;window.vibefyWebLibrary.save(collection);
    let created;
    try{created=await api('playlists',{part:'snippet,status'},'POST',{snippet:{title:collection.title,description:'Created with Vibefy.\nVibefy copy: '+collection.youtubeCopyKey},status:{privacyStatus:'unlisted'}});}
    catch(error){if(error.status>=400&&error.status<500&&error.status!==408){delete collection.youtubeCreating;window.vibefyWebLibrary.save(collection);}throw error;}
    if(!created.id)throw Error('YouTube did not confirm playlist creation. Retry to check the existing copy.');id=created.id;
   }
   if(ticket!==generation)throw Error('YouTube account changed. Retry sync.');
   collection.youtubeId=id;delete collection.youtubeCreating;window.vibefyWebLibrary.save(collection);window.vibefyCovers?.updated();
  }
  const present=new Set();let page='';const pages=new Set();
  do{const data=await api('playlistItems',{part:'contentDetails',playlistId:id,maxResults:50,...(page?{pageToken:page}:{})});for(const item of data.items||[])if(item.contentDetails?.videoId)present.add(item.contentDetails.videoId);page=data.nextPageToken||'';if(page&&pages.has(page))throw Error('YouTube repeated a playlist page. Retry sync.');pages.add(page);}while(page);
  let missing=0;
  const recordings={...collection.youtubeRecordings};
  let dirty=false;
  const checkpoint=()=>{
   if(!dirty||ticket!==generation)return;
   collection.youtubeRecordings=recordings;
   const library=window.vibefyWebLibrary;
   const latest=library.collections?.().find(c=>c.id===collection.id);
   if(latest)library.save({...latest,youtubeRecordings:recordings},{deferRender:true});
   dirty=false;
  };
  try{
  for(let offset=0;offset<collection.tracks.length;offset+=3){
   const tracks=collection.tracks.slice(offset,offset+3);
   const pending=tracks.filter(track=>track.id.startsWith('spotify:')&&!/^[A-Za-z0-9_-]{11}$/.test(recordings[track.id]||''));
   const matched=pending.length?await window.vibefyMatchBatch(pending):[];
   if(ticket!==generation)throw Error('YouTube account changed. Retry sync.');
   pending.forEach((track,i)=>{
    const video=matched[i]?.id;
    if(/^[A-Za-z0-9_-]{11}$/.test(video||'')){recordings[track.id]=video;dirty=true;}
   });
   if(offset%48===45)checkpoint();
   for(const track of tracks){
   if(ticket!==generation)throw Error('YouTube account changed. Retry sync.');
   const video=track.id.startsWith('spotify:')?recordings[track.id]:track.id;
   if(!/^[A-Za-z0-9_-]{11}$/.test(video||'')){missing++;continue;}

   if(present.has(video))continue;
   // On an uncertain write, stop. The next sync reads YouTube before retrying.
   await api('playlistItems',{part:'snippet'},'POST',{snippet:{playlistId:id,resourceId:{kind:'youtube#video',videoId:video}}});present.add(video);
  }
  }
  }catch(error){checkpoint();throw error;}
  collection.youtubeRecordings=recordings;
  collection.youtubeSync={missing,completed:missing===0};window.vibefyWebLibrary.save(collection);
  if(missing)throw Error(`${missing} songs could not be matched to YouTube. The other songs were saved; retry sync to check the remaining songs.`);
  return id;
 }
 async function removeVideo(playlistId,video){
  if(!/^[A-Za-z0-9_-]{10,200}$/.test(playlistId)||!/^[A-Za-z0-9_-]{11}$/.test(video))throw Error('Invalid playlist item.');
  if(!writable||!connected())await authorize(true);
  const scope=generation,ids=new Set(),pages=new Set();
  let page='';
  do{
   if(scope!==generation)throw Error('YouTube account changed. Try again.');
   const data=await api('playlistItems',{part:'contentDetails',playlistId,videoId:video,maxResults:50,...(page?{pageToken:page}:{})});
   if(!Array.isArray(data.items))throw Error('Could not verify the YouTube playlist.');
   for(const item of data.items)if(item.contentDetails?.videoId===video){
    if(typeof item.id!=='string'||!item.id||item.id.length>1024)throw Error('Could not verify the YouTube playlist item.');
    ids.add(item.id);
   }
   page=data.nextPageToken||'';
   if(page&&(pages.has(page)||pages.size>=400))throw Error('Could not verify the complete YouTube playlist.');
   pages.add(page);
  }while(page);
  for(const id of ids){
   if(scope!==generation)throw Error('YouTube account changed. Try again.');
   try{await api('playlistItems',{id},'DELETE');}catch(error){if(error.status!==404)throw error;}
  }
 }
 async function deviceTicket(){
  await ensureAccess();
  if(!connected())throw Error('Connect YouTube first.');
  const result=await fetch('https://vibefy-jam.pex-am.workers.dev/devices/ticket',{method:'POST',headers:{Authorization:'Bearer '+token},signal:AbortSignal.timeout(10000)});
  if(!result.ok)throw Error('Device sync is unavailable. Check your Google connection and try again.');
  return (await result.json()).ticket;
 }
 window.vibefyYouTube={deviceTicket,forget:disconnect,get connected(){return connected();},get sessionRevision(){return generation;},connect,recordingCandidates,removeVideo,
  async moveVideo(playlistId,song,anchor,down){
   if(!writable||!connected())await authorize(true);
   const ticket=generation, found=new Map(), pages=new Set();let page='';
   do {
    const data=await api('playlistItems',{playlistId,part:'snippet,contentDetails',maxResults:50,...(page?{pageToken:page}:{})});
    if(ticket!==generation)throw Error('YouTube account changed. Try again.');
    if(!Array.isArray(data.items))throw Error('Could not verify the YouTube playlist.');
    for(const row of data.items){
     const video=row.contentDetails?.videoId;
     if(video!==song&&video!==anchor)continue;
     if(found.has(video))throw Error('A song appears more than once in YouTube. Move it there to choose the exact copy.');
     if(!row.id||!Number.isInteger(row.snippet?.position)||row.snippet.position<0)throw Error('Could not verify song position in YouTube.');
     found.set(video,row);
    }
    page=data.nextPageToken||'';
    if(page&&(pages.has(page)||pages.size>=400))throw Error('Could not verify the complete YouTube playlist.');
    pages.add(page);
   }while(page);
   const row=found.get(song), target=found.get(anchor);
   if(!row||!target||song===anchor)throw Error('Both songs must be available in the YouTube playlist to move them together.');
   const from=row.snippet.position, adjacent=target.snippet.position;
   const position=down?adjacent+Number(from>adjacent):adjacent-Number(from<adjacent);
   if(position===from)return;
   const result=await api('playlistItems',{part:'snippet'},'PUT',{id:row.id,snippet:{playlistId,position,resourceId:{kind:'youtube#video',videoId:song}}});
   if(ticket!==generation)throw Error('YouTube account changed. Refresh the playlist.');
   if(result.id!==row.id||result.snippet?.position!==position)throw Error('YouTube did not confirm the new song position.');
  },
  async removePlaylist(id){
   if(!writable||!connected())await authorize(true);
   const ticket=generation, pages=new Set();let page='',owned=false;
   do {
    const data=await api('playlists',{mine:'true',part:'id',maxResults:50,...(page?{pageToken:page}:{})});
    if(ticket!==generation)throw Error('YouTube account changed. Try again.');
    owned=(data.items||[]).some(item=>item.id===id);
    page=data.nextPageToken||'';if(page&&pages.has(page))break;pages.add(page);
   }while(!owned&&page&&pages.size<200);
   if(!owned)throw Error('Only the owner can delete this YouTube playlist.');
   await api('playlists',{id},'DELETE');
   accountPlaylists=accountPlaylists.filter(p=>p.id!==id);renderPicker();
  },get sessionVersion(){return generation;},
 async reportMatch(track,video,version=generation){
   await ensureAccess();
   if(version!==generation)throw Error('Account changed');
   const body={title:track.title,artist:track.artist||'',video,platform:window.vibefyNativeInfo?.platform==='android'?'android':'web'};
   const r=await fetch('/api/match-feedback',{method:'POST',headers:{Authorization:'Bearer '+token,'Content-Type':'application/json'},body:JSON.stringify(body),signal:AbortSignal.timeout(10000)});
   if(!r.ok||version!==generation||!(await r.json()).saved)throw Error('Report not sent.');
 },
 async covers(body,version=generation){
   await ensureAccess();
   if(version!==generation)throw Error('Account changed');
   const r=await fetch('/api/playlist-covers',{method:'POST',headers:{Authorization:'Bearer '+token,'Content-Type':'application/json'},body:JSON.stringify(body),signal:AbortSignal.timeout(20000)});
   const data=await r.json();
   if(!r.ok||version!==generation)throw Error(data.detail||'Could not sync playlist covers.');
   return data;
 },
 async forYou(body,version=generation){
   await ensureAccess();
   if(version!==generation)throw Error('Account changed');
   const r=await fetch('/api/for-you',{method:'POST',headers:{Authorization:'Bearer '+token,'Content-Type':'application/json'},body:JSON.stringify(body)});
   const data=await r.json();
   if(!r.ok||version!==generation)throw Error('Recommendations unavailable');
   return data;
 },
 async listeningStats(sample,version=generation){
  await ensureAccess();
  const check=()=>{if(version!==generation||!connected())throw Error("The connected account changed.");};
  const request=()=>{
   check();
   return fetch("/api/listening-stats",{
    method:sample?"POST":"GET",body:sample?JSON.stringify(sample):undefined,
    headers:{Authorization:"Bearer "+token,"Content-Type":"application/json"},
    cache:'no-store',keepalive:!!sample,signal:AbortSignal.timeout(15000)
   });
  };
  const sentToken=token;
  let r=await request();
  check();
  if(r.status===401&&refreshToken){
   if(sentToken===token)await renewAccess(true);
   r=await request();
  }
  const data=await r.json();
  check();
  if(!r.ok)throw Error(data.detail||"Listening stats are unavailable.");
  return data;
 },
 async linkStatsDevice(device,channel,version=generation){
  await ensureAccess();
  if(version!==generation)throw Error('The connected account changed.');
  const r=await fetch('/api/listening-stats/device',{method:'POST',headers:{
   Authorization:'Bearer '+token,'Content-Type':'application/json'
  },body:JSON.stringify({device,channel}),signal:AbortSignal.timeout(15000)});
  const data=await r.json();
  if(version!==generation)throw Error('The connected account changed.');
  if(!r.ok)throw Error(data.detail||'Could not link Vibefy Desktop.');
 },
  async likedPlaylist(){
   if(!connected())return null;
   const ticket=generation;
   const channel=await api('channels',{part:'id',mine:true});
   const owner=channel.items?.[0]?.id;
   if(!owner)throw Error('Could not identify your YouTube account.');
   let page='',remote;
   const pages=new Set();
   do{
    const data=await api('playlists',{part:'snippet',mine:true,maxResults:50,...(page?{pageToken:page}:{})});
    if(ticket!==generation)throw Error('YouTube account changed. Try again.');
    if(!Array.isArray(data.items))throw Error('Could not load your YouTube playlists.');
    remote=data.items.find(p=>p.snippet?.title==='Vibefy liked songs')?.id||remote;
    page=data.nextPageToken||'';
    if(page&&pages.has(page))throw Error('Could not load the complete YouTube library.');
    pages.add(page);
   }while(page&&!remote);
   const tracks=remote?await playlistTracks(remote):[];
   if(ticket!==generation)throw Error('YouTube account changed. Try again.');
   return {id:'local:liked:'+owner,remote,tracks};
  },
  save(collection){const key=collection.id;if(saves.has(key))return saves.get(key);const task=saveCopy(collection).finally(()=>saves.delete(key));saves.set(key,task);return task;},
  async add(id,track){if(!/^[A-Za-z0-9_-]{11}$/.test(track.id))return;if(!writable||!connected())await authorize(true);await api('playlistItems',{part:'snippet'},'POST',{snippet:{playlistId:id,resourceId:{kind:'youtube#video',videoId:track.id}}});},
  async rename(id,title){if(!writable||!connected())await authorize(true);const data=await api('playlists',{part:'snippet',id});const p=data.items?.[0];if(!p)throw Error('This playlist is unavailable.');await api('playlists',{part:'snippet'},'PUT',{id,snippet:{title,description:p.snippet.description||'',...(p.snippet.defaultLanguage?{defaultLanguage:p.snippet.defaultLanguage}:{})}});}
 };
 function unavailable(){if(connected()){update();$('header-connect').disabled=false;status('YouTube connected. Your library could not refresh; check your connection.');return;}status('Google connection could not load. Retry below, or continue with local playlists.');for(const id of ['header-connect'])$(id).disabled=false;$('google-connect').hidden=false;$('google-connect').disabled=false;$('google-connect-label').textContent='Retry connection';$('google-connect').onclick=()=>initialize();}
 function initialize(){
  if(initializing)return initializing;
  const restoreTask=restore();
  initializing=(async()=>{ $('google-connect').disabled=true;status('Preparing Google connection…');const r=await fetch('/api/google-config',{signal:AbortSignal.timeout(10000)});if(!r.ok)throw Error();const data=await r.json();if(!data.clientId)throw Error('Google connection is unavailable.');
   if(!window.vibefyMobileAuthorize&&!window.google?.accounts?.oauth2)await new Promise((resolve,reject)=>{const script=document.createElement('script');script.src='https://accounts.google.com/gsi/client';const timer=setTimeout(()=>{script.remove();reject(Error('Google connection timed out.'));},10000);script.onload=()=>{clearTimeout(timer);resolve();};script.onerror=()=>{clearTimeout(timer);script.remove();reject(Error('Google connection could not load.'));};document.head.append(script);});
   client={client_id:data.clientId,renewable:data.renewable===true};$('google-connect').onclick=connect;update();status('');await restoreTask;if(sessionReadFailed)status('Saved account could not be read. Your playlists are safe; try restarting Vibefy.');
  })().catch(async()=>{await restoreTask;unavailable();}).finally(()=>{initializing=null;});return initializing;
 }
 window.addEventListener?.('pageshow',()=>{if(refreshToken&&expires<=Date.now()+60000)renewAccess().catch(e=>status(e.message));});
 document.addEventListener?.('visibilitychange',()=>{if(document.visibilityState==='visible'&&refreshToken&&expires<=Date.now()+60000)renewAccess().catch(e=>status(e.message));});
 update();initialize();
})();
