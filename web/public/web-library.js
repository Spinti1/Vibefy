'use strict';
// Browser-owned metadata library. Account grants and audio are never serialized.
(() => {
 const $=id=>document.getElementById(id);let actionTrack,source='juicevault',juiceToken='',juiceUser='',juiceGeneration=0,juiceSaved=Promise.resolve();
 const bridge=window.vibefyWebLibrary;
 $('create-name').oninput=()=>{$('create-preview').textContent=$('create-name').value.trim()||'Your next playlist';};
 $('create-form').onsubmit=async e=>{e.preventDefault();const button=e.submitter;button.disabled=true;const title=$('create-name').value.trim();if(!title){button.disabled=false;return;}const c={id:'local:'+crypto.randomUUID(),title,tracks:[],created:Date.now()};try{if($('create-youtube').checked&&!window.vibefyYouTube.connected)throw Error('Connect YouTube from Home first, or create a local playlist.');bridge.save(c);if($('create-youtube').checked){$('create-status').textContent='Saving your YouTube copy…';await window.vibefyYouTube.save(c);}$('create-dialog').close();$('create-name').value='';bridge.open(c.id);}catch(error){$('create-status').textContent=error.message+' Your local playlist is preserved.';}finally{button.disabled=false;}};
 function showPlaylistDetails(){const c=bridge.selected();if(!c||c.archive||c.mix||c.id==='likes')return;$('rename-playlist').value=c.title;$('rename-playlist').disabled=c.shared?.follow===true;$('rename-form').hidden=!!c.shared?.follow;window.vibefyUI.labelIcon($('hide-playlist'),c.hidden?'eye':'eye-off',c.hidden?'Show playlist':'Hide playlist');$('copy-to-youtube').hidden=false;window.vibefyUI.labelIcon($('copy-to-youtube'),'youtube',c.youtubeId?'Sync YouTube copy':'Save a YouTube copy');$('edit-status').textContent='';const panel=$('edit-playlist-dialog'),visible=!panel.hidden;
  closeInlinePanels();if(visible)return;
  $('collection-tracks').before(panel);panel.hidden=false;
  $('edit-collection').setAttribute('aria-expanded','true');
  panel.scrollIntoView({block:'nearest'});}
 function showPlaylistMenu(anchor){
  const c=bridge.selected();
  if(!c||c.archive||c.mix||c.id==='likes')return;
  const items=[
   ['Edit details','pencil',showPlaylistDetails],
   [c.hidden?'Show playlist':'Hide playlist','eye',()=>$('hide-playlist').click()],
   [c.youtubeId?'Update YouTube copy':'Save a YouTube copy','youtube',()=>$('copy-to-youtube').click()],
   ...(c.youtubeId&&window.vibefyYouTube?.connected?[['Delete from YouTube','trash-2',async()=>{
    if(!confirm('Permanently delete this playlist from YouTube?'))return;
    try{await window.vibefyYouTube.removePlaylist(c.youtubeId);const latest=bridge.collections().find(p=>p.id===c.id);if(latest?.youtubeId===c.youtubeId)bridge.save({...latest,youtubeId:undefined});bridge.toast('Playlist deleted from YouTube. Local copy kept.');}catch(error){bridge.toast(error.message);}
   }]]:[]),
   ['Remove local copy','trash-2',()=>$('remove-collection').click()]
  ];
  if(!$('offline-playlist').hidden)items.splice(2,0,['Download offline','download',()=>{$('offline-playlist').click();}]);
  if(!$('remove-offline-playlist').hidden)items.splice(3,0,['Remove download','trash-2',()=>$('remove-offline-playlist').click()]);
  showMenu(anchor,items);
 }
 $('edit-collection').onclick=event=>event.isTrusted?showPlaylistMenu(event.currentTarget):showPlaylistDetails();
 document.addEventListener('vibefy-playlist-menu',event=>showPlaylistMenu(event.detail));

 $('rename-form').onsubmit=async e=>{e.preventDefault();const c=bridge.selected();if(!c)return;if(c.shared?.follow){$('edit-status').textContent='Turn off Keep updated to edit this phone copy. Your desktop playlist stays unchanged.';return;}const title=$('rename-playlist').value.trim();if(!title)return;e.submitter.disabled=true;try{if(c.youtubeId){$('edit-status').textContent='Updating your YouTube copy…';await window.vibefyYouTube.rename(c.youtubeId,title);}c.title=title;bridge.save(c);closeInlinePanels();}catch(error){$('edit-status').textContent=error.message;}finally{e.submitter.disabled=false;}};
 $('playlist-cover-file').onchange=async event=>{
  const input=event.target,file=input.files[0],collection=bridge.selected();
  input.value='';
  if(!file||!collection)return;
  const status=$('edit-status');
  try{
   if(file.size>12*1024*1024)throw Error('Choose an image smaller than 12 MB.');
   const bitmap=new Image();
   const objectURL=URL.createObjectURL(file);
   try{
    bitmap.src=objectURL;
    await bitmap.decode();
   }catch{
    // Some WebKit builds reject blob URLs for images from the file picker.
    if(!['image/jpeg','image/png','image/webp'].includes(file.type))throw Error('Choose a JPG, PNG or WebP image.');
    const data=await new Promise((resolve,reject)=>{
     const reader=new FileReader();
     reader.onload=()=>resolve(reader.result);
     reader.onerror=()=>reject(Error('Could not read the selected image.'));
     reader.readAsDataURL(file);
    });
    await new Promise((resolve,reject)=>{
     bitmap.onload=resolve;
     bitmap.onerror=()=>reject(Error('Choose a valid image.'));
     bitmap.src=data;
    });
   }finally{URL.revokeObjectURL(objectURL);}
   if(!bitmap.width||!bitmap.height)throw Error('Choose a valid image.');
   const canvas=document.createElement('canvas');
   canvas.width=canvas.height=window.vibefyYouTube?.connected?384:256;
   const size=Math.min(bitmap.width,bitmap.height);
   canvas.getContext('2d').drawImage(bitmap,(bitmap.width-size)/2,(bitmap.height-size)/2,size,size,0,0,canvas.width,canvas.height);

   if(window.vibefyYouTube?.connected && window.vibefyCovers){
    status.textContent='Saving cover…';
    await window.vibefyCovers.change(collection,canvas.toDataURL('image/jpeg',.9).split(',')[1]);
    status.textContent='Cover saved to your account.';
    return;
   }
   let cover=canvas.toDataURL('image/webp',.76);
   if(!cover.startsWith('data:image/webp;'))cover=canvas.toDataURL('image/jpeg',.76);
   if(cover.length>100000)throw Error('Could not save this cover. Try a smaller image.');
   const latest=bridge.collections().find(item=>item.id===collection.id);
   if(!latest)return;
   bridge.save({...latest,cover});
   status.textContent='Playlist cover saved on this device.';
  }catch(error){status.textContent=error.message;}
 };
 $('clear-playlist-cover').onclick=async()=>{
  const collection=bridge.selected();
  if(collection&&window.vibefyYouTube?.connected&&window.vibefyCovers){
   try{await window.vibefyCovers.change(collection,null);}
   catch(error){$('edit-status').textContent=error.message;return;}
  }
  if(collection){bridge.save({...collection,cover:undefined});$('edit-status').textContent='Playlist cover removed.';}
 };
 $('hide-playlist').onclick=()=>{const c=bridge.selected();if(c){c.hidden=!c.hidden;bridge.save(c);closeInlinePanels();bridge.open(null);}};
 $('toggle-hidden').onclick=()=>{$('hidden-collections').hidden=!$('hidden-collections').hidden;window.vibefyUI.labelIcon($('toggle-hidden'),$('hidden-collections').hidden?'eye':'eye-off',$('hidden-collections').hidden?'Show hidden playlists':'Hide hidden playlists');};
 $('copy-to-youtube').onclick=async()=>{const c=bridge.selected();if(!c)return;$('copy-to-youtube').disabled=true;try{if(!window.vibefyYouTube.connected)throw Error('Connect YouTube from Home first.');$('edit-status').textContent='Syncing your YouTube copy…';await window.vibefyYouTube.save(c);$('edit-status').textContent='YouTube copy synced.';bridge.toast('YouTube copy synced.');}catch(e){$('edit-status').textContent=e.message+' Your complete local playlist is safe. Retry to check the YouTube copy and continue.';bridge.toast(e.message);}finally{$('copy-to-youtube').disabled=false;}};
 document.addEventListener('vibefy-song-options',e=>{actionTrack=e.detail;if(window.vibefyJam?.active){window.vibefyJamRoom?.songOptions(actionTrack);return;}$('track-action-title').textContent=actionTrack.title;$('track-action-artist').textContent=actionTrack.artist;$('track-action-status').textContent='';const select=$('target-playlist');select.replaceChildren();for(const c of bridge.collections().filter(c=>!c.shared?.follow)){const option=document.createElement('option');option.value=c.id;option.textContent=c.title;select.append(option);}$('add-to-playlist').disabled=!select.options.length;$('remove-from-playlist').hidden=true;$('track-actions-dialog').showModal();});
 $('add-to-playlist').onclick=async()=>{if(window.vibefyJam?.active)return bridge.toast('Use the shared Jam queue during this session.');const c=bridge.collections().find(c=>c.id===$('target-playlist').value);if(!c||!actionTrack)return;$('add-to-playlist').disabled=true;try{if(c.tracks.length>=10000)throw Error('This playlist is full.');if(!c.tracks.some(t=>t.id===actionTrack.id)){c.tracks.push(actionTrack);bridge.save(c);window.vibefyTaste?.signal(actionTrack,"add",true);if(c.youtubeId){$('track-action-status').textContent='Saved locally. Updating YouTube…';await window.vibefyYouTube.add(c.youtubeId,actionTrack);}}$('track-action-status').textContent='Song saved to '+c.title+'.';}catch(e){$('track-action-status').textContent=e.message+' Your local change is preserved.';}finally{$('add-to-playlist').disabled=false;}};
 const menu=$('direct-actions');
 const removing=new Set();
 function closeMenu(){if(menu.matches(':popover-open'))menu.hidePopover();}
 function showMenu(anchor, entries, gesture=false){
  closeMenu();
  const host=anchor.closest?.('dialog[open]')||document.body;
  if(host&&host!==menu.parentElement)host.append(menu);
  menu.popover=gesture?'manual':'auto';menu.replaceChildren();
  for(const [label,icon,run] of entries){
   const button=document.createElement('button');button.type='button';
   window.vibefyUI.labelIcon(button,icon,label);
   button.onclick=()=>{closeMenu();run();};menu.append(button);
  }
  menu.showPopover();
  const rect=anchor.getBoundingClientRect(),size=menu.getBoundingClientRect();
  menu.style.left=Math.max(8,Math.min(innerWidth-size.width-8,rect.right-size.width))+'px';
  menu.style.top=Math.max(8,rect.bottom+size.height+8<=innerHeight?rect.bottom+5:rect.top-size.height-5)+'px';
  menu.firstElementChild?.focus({preventScroll:true});
 }
 // A long press opens before the finger lifts. Native light-dismiss would close it on that same release.
 document.addEventListener('pointerdown',e=>{
  if(menu.popover==='manual' && menu.matches(':popover-open') && !menu.contains(e.target))closeMenu();
 },true);
 document.addEventListener('keydown',e=>{
  if(e.key==='Escape' && menu.popover==='manual' && menu.matches(':popover-open')){e.preventDefault();closeMenu();}
 });
 window.addEventListener('resize',closeMenu);
 document.addEventListener('scroll',event=>{if(event.target!==menu)closeMenu();},true);
 function requestSongOptions(track){
  document.dispatchEvent(new CustomEvent('vibefy-song-options',{detail:track}));
 }
 async function removeSong(source,track,remotely){
  if(removing.has(source))return;
  const collection=bridge.collections().find(c=>c.id===source);
  if(!collection || collection.shared?.follow || !collection.tracks.some(t=>t.id===track.id))return;
  const youtubeId=collection.youtubeId || (source.startsWith('youtube:')?source.slice(8):'');
  removing.add(source);
  try{
   if(remotely && youtubeId){
    const video=/^[A-Za-z0-9_-]{11}$/.test(track.id)?track.id:collection.youtubeRecordings?.[track.id];
    if(!video)throw Error('The exact recording in the YouTube copy could not be verified.');
    await window.vibefyYouTube.removeVideo(youtubeId,video);
   }
   const latest=bridge.collections().find(c=>c.id===source);
   if(latest && !latest.shared?.follow){
    const removed=latest.tracks.filter(t=>t.id===track.id);
    const spotifyExcluded=new Set(latest.spotifyExcluded);
    if(source.startsWith('spotify:'))for(const item of removed){
     const spotifyId=item.spotifyId || /^spotify:([A-Za-z0-9]{22})$/.exec(item.id)?.[1];
     if(spotifyId)spotifyExcluded.add(spotifyId);
    }
    bridge.save({...latest,spotifyExcluded:[...spotifyExcluded],tracks:latest.tracks.filter(t=>t.id!==track.id)});
   }
   bridge.toast(remotely?'Song removed from YouTube and Vibefy.':'Song removed from this Vibefy playlist.');
  }catch(error){bridge.toast(error.message+' The Vibefy copy was kept.');}
  finally{removing.delete(source);}
 }
 bridge.moveSong=moveSong;
 async function moveSong(source,track,step){
  if(removing.has(source)){bridge.toast('Wait for the playlist update to finish.');return;}
  if(!Number.isInteger(step)||step===0)return;
  const c=bridge.collections().find(item=>item.id===source),from=c?.tracks.indexOf(track)??-1,to=from+step;
  if(!c||c.shared?.follow||from<0||to<0||to>=c.tracks.length)return;
  const anchor=c.tracks[to], youtubeId=c.youtubeId||(source.startsWith('youtube:')?source.slice(8):'');
  removing.add(source);
  try{
   if(youtubeId){
    const video=t=>/^[A-Za-z0-9_-]{11}$/.test(t.id)?t.id:c.youtubeRecordings?.[t.id];
    const song=video(track),neighbor=video(anchor);
    if(!song||!neighbor)throw Error('Both songs must be available in the YouTube copy.');
    bridge.toast('Updating playlist order on YouTube…');
    await window.vibefyYouTube.moveVideo(youtubeId,song,neighbor,step>0);
   }
   const latest=bridge.collections().find(item=>item.id===source);
   if(latest?.tracks[from]!==track||latest?.tracks[to]!==anchor)throw Error('The playlist changed. Reopen it to check the order.');
   const tracks=[...latest.tracks];
   tracks.splice(to,0,tracks.splice(from,1)[0]);
   const list=$('collection-tracks');
   if(list&&bridge.selected?.()?.id===source)list.keepRows=list.children.length;
   bridge.save({...latest,tracks});
   bridge.toast(youtubeId?'Playlist order updated on YouTube.':'Playlist order updated.');
   return true;
  }catch(error){bridge.toast(error.message);}
  finally{removing.delete(source);}
 }
 document.addEventListener('vibefy-track-menu',event=>{
  const {track,source,anchor,removeOnly,gesture}=event.detail;
  const c=source && bridge.collections().find(item=>item.id===source);
  const items=[
   ['Add to playlist','list-plus',()=>requestSongOptions(track)],
   ['Add to queue','list-music',()=>window.vibefyPlayerBridge.addQueue(track,c?.youtubeRecordings)],
  ];
  if(event.detail.mix)items.push(['Not interested','minus',()=>{window.vibefyTaste.signal(track,'hide',true);bridge.toast('Not interested')}]);
  if(c&&!track.audioId&&/^(?:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22})$/.test(track.id))
   items.push(['Report wrong match & retry','refresh-cw',()=>bridge.reloadSong(c,track,true)]);
  if(c)items.push(['Reload song','refresh-cw',()=>bridge.reloadSong(c,track)]);
  if(track.artistId || /^[A-Za-z0-9_-]{11}$/.test(track.id)){
   items.push(['View artist','user',()=>{actionTrack=track;$('view-artist').click();}]);
  }
  if(c&&!c.shared?.follow){
   const index=c.tracks.indexOf(track);
   if(index>0)items.push(['Move up in playlist','chevron-up',()=>moveSong(source,track,-1)]);
   if(index>=0&&index+1<c.tracks.length)items.push(['Move down in playlist','chevron-down',()=>moveSong(source,track,1)]);
  }
  const firstRemoval=items.length;
  if(c && !c.shared?.follow){
   if((c.youtubeId || source.startsWith('youtube:')) && window.vibefyYouTube.connected){
    items.push(['Remove from YouTube and Vibefy','minus',()=>removeSong(source,track,true)]);
   }
   if(!c.youtubeCopyKey || !window.vibefyYouTube.connected || !/^[A-Za-z0-9_-]{11}$/.test(track.id)&&!c.youtubeRecordings?.[track.id])
    items.push([c.youtubeId || /^(spotify|youtube):/.test(source)?'Remove from Vibefy copy':'Remove from playlist','minus',()=>removeSong(source,track,false)]);
  }
  if(removeOnly && items.length===firstRemoval){bridge.toast("This playlist cannot be edited.");return;}
  showMenu(anchor,removeOnly?items.slice(firstRemoval):items,gesture);
 });
 const publicPlaylistId=/^(?:PL|OLAK5uy_|RDCLAK5uy_|RDAMPL|RDAMVM)[A-Za-z0-9_-]{8,180}$/;
 const albumId=/^MPREb_[A-Za-z0-9_-]{5,100}$/;
 const pendingAlbums=new Set();
 async function addAlbum(album,target){
  const key=JSON.stringify([album.id,target]);
  if(pendingAlbums.has(key))return;
  pendingAlbums.add(key);
  try{
   bridge.toast('Loading album…');
   const data=await loadCatalogue('albums',album.id);
   if(data.limited)throw Error('Incomplete album. Nothing was added.');
   const list=target===null?{id:'local:'+crypto.randomUUID(),title:album.title,created:Date.now(),tracks:[]}:
    bridge.collections().find(c=>c.id===target&&!c.shared?.follow&&!c.hidden);
   if(!list)throw Error('Playlist no longer available.');
   const seen=new Set(list.tracks.map(t=>t.id)),fresh=[];
   for(const track of data.tracks){
    if(!track?.id||seen.has(track.id))continue;
    fresh.push(track);
    seen.add(track.id);
   }
   if(!fresh.length)return bridge.toast(data.tracks.length?'No new songs to add.':'Album unavailable.');
   if(list.tracks.length+fresh.length>10000)throw Error('Not enough room in this playlist.');
   bridge.save({...list,tracks:[...list.tracks,...fresh]});
   bridge.toast('Added '+fresh.length+' to '+list.title+' in Vibefy.'+(data.omitted?' '+data.omitted+' unavailable.':''));
  }catch(error){bridge.toast(error.message);}
  finally{pendingAlbums.delete(key);}
 }
 function albumMenu(anchor,album){
  if(window.vibefyJam?.active||!albumId.test(album.id))return;
  showMenu(anchor,[['Add album to playlist','list-plus',()=>{
   const entries=bridge.collections().filter(c=>!c.shared?.follow&&!c.hidden)
    .map(c=>[c.title,'list-music',()=>addAlbum(album,c.id)]);
   showMenu(anchor,[['Create playlist from album','list-plus',()=>addAlbum(album,null)],...entries]);
  }]]);
 }
 const savedPublicPlaylist=id=>bridge.collections().find(p=>p.id==='public-youtube:'+id||p.id==='youtube:'+id||p.youtubeId===id);
 const savingPublicPlaylists=new Map();
 async function loadCatalogue(kind,id,signal=AbortSignal.timeout(30000)){
  const playlist=kind==='playlists';
  if(!(playlist?publicPlaylistId:albumId).test(id))throw Error('Invalid collection.');
  const response=await fetch('/api/'+(playlist?'playlist':'album')+'?id='+encodeURIComponent(id),{signal});
  const data=await response.json();
  if(!response.ok)throw Error(data.detail||'This collection could not be loaded.');
  if(!Array.isArray(data.tracks))throw Error('The catalogue returned an invalid track list.');
  return data;
 }
 async function savePublicPlaylist(item,preview){
  const existing=savedPublicPlaylist(item.id);
  if(existing)return existing;
  if(savingPublicPlaylists.has(item.id))return savingPublicPlaylists.get(item.id);
  const pending=(async()=>{
   const data=preview||await loadCatalogue('playlists',item.id);
   if(!data.tracks.length)throw Error('This playlist has no available songs.');
   const existing=savedPublicPlaylist(item.id);
   if(existing)return existing;
   const playlist={id:'public-youtube:'+item.id,title:data.title||item.title,tracks:data.tracks,created:Date.now()};
   bridge.save(playlist);
   document.dispatchEvent(new CustomEvent('vibefy-public-playlist-saved',{detail:item.id}));
   bridge.toast('Saved to your library · '+data.tracks.length+' songs'+(data.limited?' · First 500 loaded':''));
   return playlist;
  })();
  savingPublicPlaylists.set(item.id,pending);
  try{return await pending;}finally{savingPublicPlaylists.delete(item.id);}
 }
 document.addEventListener('vibefy-album-menu',event=>albumMenu(event.detail.anchor,event.detail.album));
 document.addEventListener('vibefy-save-public-playlist',async event=>{
  const {item,button}=event.detail;
  if(!publicPlaylistId.test(item.id))return;
  const existing=savedPublicPlaylist(item.id);
  if(existing){bridge.open(existing.id);return;}
  button.disabled=true;button.textContent='Saving…';
  try{await savePublicPlaylist(item);}
  catch(error){bridge.toast(error.message);}
  finally{
   const saved=Boolean(savedPublicPlaylist(item.id));
   button.disabled=false;button.textContent=saved?'Open saved':'Save playlist';
   button.setAttribute('aria-label',(saved?'Open saved ':'Save ')+item.title);
  }
 });
 const catalogue=$('catalogue-dialog');
 let catalogueRequest;
 document.addEventListener('close',event=>{if(event.target===catalogue&&!catalogue?.open)catalogueRequest?.abort();},true);
 document.addEventListener('vibefy-open-catalogue',async event=>{
  const {kind,item}=event.detail;
  const playlist=kind==='playlists';
  if(!catalogue||!(playlist?publicPlaylistId:albumId).test(item.id))return;
  catalogueRequest?.abort();
  const controller=new AbortController();catalogueRequest=controller;
  const timeout=setTimeout(()=>controller.abort(),30000);
  const status=$('catalogue-status'),tracks=$('catalogue-tracks'),save=$('catalogue-save'),play=$('catalogue-play');
  const updateSave=()=>{
   save.disabled=false;
   save.textContent=savedPublicPlaylist(item.id)?'Open saved playlist':'Save playlist';
  };
  $('catalogue-title').textContent=item.title;
  $('catalogue-credit').textContent=item.subtitle||(playlist?'YouTube Music playlist':'Album');
  $('catalogue-cover').src=bridge.art(item.image);
  tracks.replaceChildren();play.hidden=true;save.hidden=true;
  status.textContent='Loading songs…';
  if(!catalogue.open)catalogue.showModal();
  try{
   const data=await loadCatalogue(kind,item.id,controller.signal);
   if(catalogueRequest!==controller||!catalogue.open)return;
   $('catalogue-title').textContent=data.title||item.title;
   $('catalogue-cover').src=bridge.art(data.image||item.image);
   if(data.artist)$('catalogue-credit').textContent=data.artist;
   const songs=data.tracks;
   status.textContent=songs.length?songs.length+' songs'+(data.limited?' · First 500 loaded':'')+(data.omitted?' · '+data.omitted+' unavailable':''):'No songs are available.';
   if(!songs.length)return;
   const start=index=>{bridge.play(songs,index);catalogue.close();};
   bridge.renderTracks(tracks,songs,start,null);
   play.hidden=false;play.onclick=()=>start(0);
   if(playlist){
    save.hidden=false;updateSave();
    save.onclick=async()=>{
     const existing=savedPublicPlaylist(item.id);
     if(existing){catalogue.close();bridge.open(existing.id);return;}
     save.disabled=true;save.textContent='Saving…';
     try{await savePublicPlaylist(item,data);}
     catch(error){bridge.toast(error.message);}
     finally{if(catalogueRequest===controller)updateSave();}
    };
   }
  }catch(error){
   if(catalogueRequest===controller&&catalogue.open)status.textContent=error.name==='AbortError'?'Loading timed out. Try again.':error.message;
  }finally{clearTimeout(timeout);}
 });
 function showImportIssues(issues){
  const dialog=document.createElement('dialog'), title=document.createElement('h2'), list=document.createElement('ol'), done=document.createElement('button');
  title.textContent='Skipped songs ('+issues.length+')';done.textContent='Done';done.className='button primary';
  for(const name of issues){const item=document.createElement('li');item.textContent=name;list.append(item);}
  done.onclick=()=>dialog.close();dialog.addEventListener('close',()=>dialog.remove(),{once:true});
  dialog.append(title,list,done);document.body.append(dialog);dialog.showModal();
 }
 let importing=false;
 for(const platform of ['spotify','youtube','soundcloud'])$('import-'+platform+'-form').onsubmit=e=>{
  e.preventDefault();return importPlaylist(platform,e.submitter||e.currentTarget.querySelector('button'));
 };
 async function importPlaylist(platform,button){
  if(importing)return;
  importing=true;
  const status=$(platform+'-import-status');
  button.disabled=true;let url;
  try{url=new URL($(platform+'-playlist-url').value);if(url.protocol!=='https:'||url.username||url.password||url.port)throw Error('Use an HTTPS playlist link.');let title,tracks,id,unmatched=0,importIssues=[];
   if(platform==='youtube'){
    if(!['www.youtube.com','youtube.com','music.youtube.com'].includes(url.hostname))throw Error('Use a YouTube playlist link.');id=url.searchParams.get('list');if(!id||!/^[A-Za-z0-9_-]{10,200}$/.test(id))throw Error('This link has no valid playlist ID.');status.textContent='Reading playlist…';const r=await fetch('/api/playlist?id='+encodeURIComponent(id),{signal:AbortSignal.timeout(30000)});const data=await r.json();if(!r.ok)throw Error(data.detail||'Import failed.');title=data.title;tracks=data.tracks;if(!tracks?.length)throw Error('This playlist has no supported public music recordings. Connect Google to import your own playlists.');id='youtube:'+id;
   }else if(platform==='soundcloud'){
    const match=url.pathname.match(/^\/([\w-]+)\/sets\/([\w-]+)\/?$/);
    if(!['soundcloud.com','www.soundcloud.com','m.soundcloud.com'].includes(url.hostname)||!match||url.searchParams.has('secret_token'))
     throw Error('Use a public soundcloud.com/artist/sets/playlist link.');
    id='soundcloud:'+match[1]+':'+match[2];
    status.textContent='Reading SoundCloud playlist…';
    const canonical='https://soundcloud.com/'+match[1]+'/sets/'+match[2];
    const response=await fetch('/api/import/soundcloud?url='+encodeURIComponent(canonical),{signal:AbortSignal.timeout(30000)});
    const data=await response.json();
    if(!response.ok)throw Error(data.detail||'SoundCloud import unavailable.');
    title=data.title;
    tracks=data.tracks.filter(t=>/^sc:\d{1,20}$/.test(t?.id));
    if(!tracks.length)throw Error('No public tracks found.');
    unmatched=data.skipped||0;
   }else{
    const m=url.pathname.match(/^\/(?:intl-[a-zA-Z-]+\/)?playlist\/([A-Za-z0-9]{22})\/?$/);if(url.hostname!=='open.spotify.com'||!m)throw Error('Use an open.spotify.com/playlist/… link. Only public playlists can be imported.');id='spotify:'+m[1];const sourceTracks=[], skipped=[];let offset=0;do{status.textContent='Reading Spotify playlist · '+sourceTracks.length+' songs';const r=await fetch('/api/import/spotify?id='+m[1]+'&offset='+offset,{signal:AbortSignal.timeout(30000)});const data=await r.json();if(!r.ok)throw Error(data.detail||'Spotify import unavailable.');if(data.total>10000||!Array.isArray(data.tracks))throw Error('This playlist exceeds the supported browser import size.');title=data.title;sourceTracks.push(...data.tracks);skipped.push(...(data.skipped||[]));if(data.next!==null&&(!Number.isInteger(data.next)||data.next<=offset||data.next>20000))throw Error('Spotify returned an incomplete playlist.');offset=data.next;}while(offset!==null);
    const matches = new Map();
    const key = song => JSON.stringify([song.id, song.title, song.artist, song.duration, song.explicit]);
    const unique = [...new Map(sourceTracks.map(song => [key(song), song])).values()];
    for (let offset = 0; offset < unique.length; offset += 3) {
     const songs = unique.slice(offset, offset + 3);
     status.textContent = 'Matching on YouTube Music · ' + offset + ' / ' + unique.length;
     const data = await window.vibefyMatchBatch(songs).catch(()=>[]);
     songs.forEach((song, i) => matches.set(key(song), data[i]));
    }
    tracks = sourceTracks.flatMap(song => {
     const match = matches.get(key(song));
     if (!match) { skipped.push(song.title); return []; }
     const spotifyId = song.id?.split(':').pop();
     const sameCredit=match.artist?.toLowerCase()===song.artist?.toLowerCase();
     return [{...match, title:song.title, artist:song.artist, spotifyId,
       artistId:sameCredit?match.artistId:'',channelId:sameCredit?match.channelId:''}];
    });
    unmatched=skipped.length;
    if(skipped.length)importIssues=skipped;
    if(!tracks.length){if(importIssues.length)showImportIssues(importIssues);throw Error('No songs could be imported.');}
   }
   const previous = bridge.collections().find(item => item.id === id);
   const saved={...previous,id,title,tracks,created:previous?.created || Date.now()};
   if(platform==='spotify'){
    saved.youtubeRecordings=Object.fromEntries(tracks
      .filter(t=>/^[A-Za-z0-9]{22}$/.test(t.spotifyId||'')&&/^[A-Za-z0-9_-]{11}$/.test(t.id))
      .map(t=>['spotify:'+t.spotifyId,t.id]));
   }
   bridge.save(saved);
   $('import-'+platform+'-dialog').close();
   status.textContent='';
   bridge.open(id);
   bridge.toast(tracks.length+' songs imported'+(unmatched?' · '+unmatched+' skipped':''));
   if(importIssues.length)showImportIssues(importIssues);
  }catch(e){status.textContent=e.name==='TimeoutError'?'Import timed out. Try again.':e.message;}finally{button.disabled=false;importing=false;}
 }
 window.vibefySourceSearch=(provider)=>{if(provider!=='juicevault')return;source=provider;$('source-site').href='https://juicevault.xyz';$('source-title').textContent='JuiceVault search';$('source-account').hidden=false;$('source-account-label').textContent=juiceToken?'JuiceVault connected':'Connect JuiceVault';$('source-results').replaceChildren();$('source-status').textContent='';$('source-dialog').showModal();};
 function openJuiceAccount(){if(!$('juice-account-dialog').open)$('juice-account-dialog').showModal();}
 $('source-account').onclick=openJuiceAccount;$('juice-home-account').onclick=openJuiceAccount;
 function juiceHome(){const enabled=window.vibefyBrowserMods?.juicevault===true;$('juice-home-section').hidden=!enabled;$('source-account-label').textContent=juiceToken?'JuiceVault connected':'Connect JuiceVault';$('juice-home-status').textContent=juiceToken?'Connected · '+juiceUser+' · Open a playlist to listen.':'';}
 function forgetJuice(){juiceGeneration++;juiceSaved=juiceSaved.catch(()=>{}).then(()=>window.vibefyBrowserSessions?.juicevault.clear()).catch(()=>{});juiceToken='';juiceUser='';$('juice-playlists').replaceChildren();$('juice-status').textContent='Disconnected. Local imports are preserved.';$('juice-logout').hidden=true;$('juice-login-form').hidden=false;juiceHome();}
 window.vibefyJuice={track:juiceTrack,get connected(){return Boolean(juiceToken);},forget:forgetJuice};window.addEventListener('vibefy-mods',juiceHome);juiceHome();
 const request=async(path,method='GET',body)=>{const r=await fetch('https://vibefy-jam.pex-am.workers.dev/juice/'+path,{method,credentials:'omit',headers:{...(body?{'Content-Type':'application/json'}:{}),...(juiceToken?{'Authorization':'Bearer '+juiceToken}:{})},body:body?JSON.stringify(body):undefined,signal:AbortSignal.timeout(20000)});const data=await r.json();if(!r.ok)throw Error(data.detail||data.error||'JuiceVault could not answer.');return data;};
 function juiceTrack(t){return {id:'jv:'+t.id,title:t.title,artist:t.artist||'Juice WRLD',album:t.album||'JuiceVault',image:t.cover?.startsWith('/cdn/')?'https://api.juicevault.xyz'+t.cover:t.cover,duration:Number(t.duration)||String(t.length||'').split(':').reduce((a,n)=>a*60+Number(n),0)};}
 $('source-form').onsubmit=async e=>{e.preventDefault();const q=$('source-query').value.trim();if(q.length<2)return;const button=e.submitter;button.disabled=true;$('source-status').textContent='Searching…';try{const data=await request('search?q='+encodeURIComponent(q));const tracks=(data.results||[]).map(juiceTrack);bridge.renderTracks($('source-results'),tracks,i=>{bridge.play(tracks,i);},null);$('source-status').textContent=tracks.length+' songs';}catch(e){$('source-status').textContent=e.message;}finally{button.disabled=false;}};
 async function loadJuiceLibrary(){const ticket=juiceGeneration;const list=await request('playlists?username='+encodeURIComponent(juiceUser));if(ticket!==juiceGeneration)return;const box=$('juice-playlists');box.replaceChildren();const unique=new Map([...(list.data||[]),...(list.collaborated||[])].filter(p=>/^[0-9a-f-]{36}$/i.test(p._id)).map(p=>[p._id,p]));for(const p of unique.values()){const b=document.createElement('button');b.className='collection-tile';b.dataset.homeTile=p._id;b.type='button';const img=new Image();img.src=bridge.art(p.cover);img.alt='';img.className='collection-art';img.loading='lazy';const title=document.createElement('strong');title.textContent=p.name||'JuiceVault playlist';const note=document.createElement('small');note.textContent='JuiceVault · Open playlist';b.append(img,title,note);b.onclick=async()=>{b.disabled=true;try{const data=await request('playlist?id='+encodeURIComponent(p._id));const songs=data.data?.songs||data.songs||data.data?.tracks||[];const id='juicevault:'+p._id;bridge.save({id,title:p.name,tracks:songs.map(s=>juiceTrack(s.song||s))});bridge.open(id);bridge.toast('Playlist ready');}catch(e){bridge.toast(e.message);}finally{b.disabled=false;}};box.append(b);}}
 async function restoreJuice(){const ticket=juiceGeneration,store=window.vibefyBrowserSessions?.juicevault;if(!store)return;let saved;try{saved=await store.read();}catch{$('juice-status').textContent='Saved account could not be read. Your playlists are preserved.';return;}if(ticket!==juiceGeneration||juiceToken||!saved)return;if(saved.version!==1||typeof saved.access_token!=='string'||!saved.access_token||saved.access_token.length>8192||typeof saved.username!=='string'||saved.username.length>256)return;juiceToken=saved.access_token;juiceUser=saved.username;$('juice-name').value=juiceUser;$('juice-status').textContent='Connected · '+juiceUser;$('juice-logout').hidden=false;$('juice-login-form').hidden=true;juiceHome();try{await loadJuiceLibrary();}catch(error){if(ticket===juiceGeneration)$('juice-status').textContent='Account saved · '+error.message;}}
 $('juice-login-form').onsubmit=async e=>{e.preventDefault();const ticket=++juiceGeneration;e.submitter.disabled=true;try{const name=$('juice-name').value.trim();const data=await request('login','POST',{username:name,password:$('juice-password').value});if(ticket!==juiceGeneration)return;if(typeof data.accessToken!=='string'||!data.accessToken||data.accessToken.length>8192)throw Error('JuiceVault returned an invalid session.');juiceToken=data.accessToken;juiceUser=name;$('juice-password').value='';$('juice-status').textContent='Connected · '+name;$('juice-logout').hidden=false;$('juice-login-form').hidden=true;juiceHome();let saveError=false;const store=window.vibefyBrowserSessions?.juicevault;if(store){juiceSaved=juiceSaved.catch(()=>{}).then(()=>store.write({version:1,access_token:juiceToken,username:juiceUser}));await juiceSaved.catch(()=>{saveError=true;});}else saveError=true;await loadJuiceLibrary();if(saveError)bridge.toast('Connected for this visit. Account storage could not save the session.');$('juice-account-dialog').close();if($('source-dialog').open)$('source-dialog').close();window.dispatchEvent(new Event('vibefy-youtube-ready'));}catch(e){$('juice-status').textContent=e.message;}finally{$('juice-password').value='';e.submitter.disabled=false;}};
 $('juice-logout').onclick=forgetJuice;restoreJuice();
 document.addEventListener('vibefy-song-options',()=>{$('view-artist').hidden=!actionTrack?.artistId&&!/^[A-Za-z0-9_-]{11}$/.test(actionTrack?.id||'');});
 document.addEventListener('vibefy-open-artist',event=>{const a=event.detail;if(!a||(!/^UC[A-Za-z0-9_-]{22}$/.test(a.id||'')&&!/^[A-Za-z0-9_-]{11}$/.test(a.videoId||'')))return;actionTrack={id:a.videoId,artistId:a.id,artist:a.name};$('view-artist').onclick();});
 let artistRequest=0;
 $('view-artist').onclick=async()=>{if(!actionTrack)return;const requested={...actionTrack},seq=++artistRequest;$('track-actions-dialog').close();$('artist-dialog').showModal();$('artist-name').textContent=actionTrack.artist;$('artist-status').textContent='Loading artist…';$('artist-tracks').replaceChildren();$('artist-albums').replaceChildren();$('artist-bio').textContent='';try{let artistId=requested.artistId;if(!artistId){const response=await fetch('/api/recording-artist?id='+encodeURIComponent(requested.id),{signal:AbortSignal.timeout(20000)});const found=await response.json();if(!response.ok||!/^UC[A-Za-z0-9_-]{22}$/.test(found.id||''))throw Error(found.detail||'No artist profile is available for this recording.');artistId=found.id;}if(seq!==artistRequest)return;const r=await fetch('/api/artist?id='+artistId,{signal:AbortSignal.timeout(30000)});const data=await r.json();if(!r.ok)throw Error(data.detail||'Artist unavailable.');if(seq!==artistRequest)return;$('artist-name').textContent=data.name;$('artist-cover').src=bridge.art(data.image);$('artist-bio').textContent=data.description;bridge.renderTracks($('artist-tracks'),data.tracks,i=>bridge.play(data.tracks,i),null);for(const album of data.albums){const b=document.createElement('button');b.className='collection-tile';const img=new Image();img.src=bridge.art(album.image);img.className='collection-art';img.alt='';const label=document.createElement('strong');label.textContent=album.title;b.append(img,label);b.oncontextmenu=event=>{event.preventDefault();albumMenu(b,album);};b.onclick=async()=>{b.disabled=true;try{const r=await fetch('/api/album?id='+encodeURIComponent(album.id),{signal:AbortSignal.timeout(30000)});const data=await r.json();if(!r.ok)throw Error('Album unavailable.');bridge.renderTracks($('artist-tracks'),data.tracks,i=>bridge.play(data.tracks,i),null);$('artist-status').textContent=data.title;}catch(e){$('artist-status').textContent=e.message;}finally{b.disabled=false;}};$('artist-albums').append(b);}$('artist-status').textContent='Songs and albums by this artist.';}catch(e){if(seq===artistRequest)$('artist-status').textContent=e.message;}};
})();
