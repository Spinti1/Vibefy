'use strict';
const $ = id => document.getElementById(id);
let audio = window.vibefyNativePlayback || $('audio');
const embedded = window.vibefyEmbedded;
const nativeAudio=!!window.vibefyMobileAudio;
const useEmbedded = !nativeAudio;
let nativeAudioSequence=0,directAudioSequence=0,audioStarted=false;
document.documentElement.dataset.coverMode='true';
const soundcloud=window.vibefySoundCloud;
const media = {
 get paused(){return nativeAudio&&pendingAudioSeek&&!embedded.active&&!soundcloud.active?pendingAudioSeek.paused:soundcloud.active?soundcloud.paused:embedded.active?embedded.paused:audio.paused;},
 get currentTime(){return soundcloud.active?soundcloud.currentTime:embedded.active?embedded.currentTime:audio.currentTime;},
 set currentTime(v){if(soundcloud.active)soundcloud.currentTime=v;else if(embedded.active)embedded.currentTime=v;else audio.currentTime=v;},
 get duration(){return soundcloud.active?soundcloud.duration:embedded.active?embedded.duration:audio.duration;},
 play(){if(pendingAudioSeek&&!embedded.active&&!soundcloud.active){pendingAudioSeek.paused=false;if(!audio.getAttribute('src'))return Promise.resolve();}return soundcloud.active?soundcloud.play():embedded.active?embedded.play():audio.play();},
 pause(){if(pendingAudioSeek&&!embedded.active&&!soundcloud.active)pendingAudioSeek.paused=true;if(soundcloud.active)soundcloud.pause();else if(embedded.active)embedded.pause();audio.pause();}
};
const KEY = 'vibefy-web-v1';
const BLANK = () => ({likes: [], collections: [], eq: [0,0,0,0,0], eqEnabled: false});
let state = BLANK(), queue = [], index = -1, results = [], selectedCollection = null;
let searchController, searchSequence = 0, searchTimer, toastTimer, playbackTimer, lyricSequence = 0, lyricLines = [], lyricOffset = 0;
let activeOverlay = null, playbackError = false, loadedTrackId = null, pendingAudioSeek = null, activeLyric = -1, lyricScrollUntil = 0;
let lookupSequence = 0, lyricsTrack = null, renderedLyrics = null;
let searchHistory=[];try{searchHistory=JSON.parse(localStorage.getItem('vibefy-search-history')||'[]').filter(q=>typeof q==='string').slice(0,12);}catch{}
let shuffle = false, repeat = false;
const searchCache = new Map();
let queueOrder = null;
function playOrder(){return queueOrder || queue.map((_,i)=>i);}
function resetQueueOrder(){
 queueOrder=null;
 if(!shuffle || index<0)return;
 const next=queue.map((_,i)=>i).filter(i=>i!==index);
 for(let i=next.length-1;i>0;i--){
  const pick=Math.floor(Math.random()*(i+1));
  [next[i],next[pick]]=[next[pick],next[i]];
 }
 queueOrder=[index,...next];
}
function moveUpcoming(from,to){
 const order=playOrder();
 const first=order.indexOf(index)+1;
 if(!Number.isInteger(from)||!Number.isInteger(to)||from<first||from>=order.length||to<first||to>=order.length||from===to||globalThis.window?.vibefyJam?.active)return;
 if(globalThis.window?.vibefyDeviceSync?.command('move-upcoming',{from:order[from],to:order[to]}))return;
 order.splice(to,0,order.splice(from,1)[0]);
 queueOrder=order;
 refreshEmbeddedQueue();
 renderQueue(true);
 scheduleResumeSave();
}
function artwork(value) {
  try { const u = new URL(value); return u.protocol === 'https:' && (u.hostname === 'api.juicevault.xyz' || u.hostname.endsWith('.sndcdn.com') || ['i.ytimg.com','i.scdn.co','mosaic.scdn.co'].includes(u.hostname) || u.hostname.endsWith('.googleusercontent.com') || u.hostname.endsWith('.ggpht.com')) && !u.username && !u.password && !u.port ? u.href : '/assets/icon.png'; } catch { return '/assets/icon.png'; }
}
// Request a rendition of the same cover sized for the view.
function coverRendition(value,size=768){
 const src=artwork(value);
 if(src==='/assets/icon.png')return src;
 const url=new URL(src);
 if(url.search||url.hash)return src;
 if(url.hostname==='i.scdn.co' && /^\/image\/ab67616d0000(?:4851|1e02)[a-f0-9]{24}$/i.test(url.pathname)){
  url.pathname=url.pathname.replace(/^(\/image\/ab67616d0000)(?:4851|1e02)/i,(_,prefix)=>prefix+(size>300?'b273':'1e02'));
 }else if(/\.(?:googleusercontent|ggpht)\.com$/.test(url.hostname)){
  const sizing=/=(?:w(\d+)-h(\d+)|s(\d+))((?:-[a-z0-9]+)*)$/i.exec(url.pathname);
  if(sizing && Math.min(Number(sizing[1]||sizing[3]),Number(sizing[2]||sizing[3]))<size)
   url.pathname=url.pathname.slice(0,sizing.index)+'=w'+size+'-h'+size+sizing[4];
 }
 return url.href;
}
function displayPlayerCover(img, url, original){
 if(img.dataset.recordCover===url)return;
 img.dataset.recordCover=url;
 img.onerror=()=>{if(img.getAttribute('src')!==original && img.getAttribute('src')===url){img.src=original;return;}img.onerror=null;img.src='/assets/icon.png';};
 img.src=url;
}
function youtubeCredit(title,channel,channelId=''){
 const owner=String(channel||'').trim();
 const artist=owner.replace(/\s+-\s+Topic$|VEVO$/i,'').trim();
 const parts=String(title||'').match(/^(.{1,96}?)\s+[-–—]\s+(.+)$/u);
 const label=/^(?:official|lyrics|audio|video|remaster|live|remix|acoustic|visualizer|instrumental|feat\.|ft\.)(?:\s|$)/i;
 if(parts&&parts[2].trim().toLowerCase()===artist.toLowerCase())return {title:parts[1].trim(),artist,channelId};
 if(owner===artist&&parts&&/\p{L}/u.test(parts[1])&&!/[()[\]|:]/.test(parts[1])&&!label.test(parts[1])&&!label.test(parts[2])&&!/remaster/i.test(parts[2])){
  const credit=parts[1].trim();
  return {title:parts[2].trim(),artist:credit,channelId:credit.toLowerCase()===owner.toLowerCase()?channelId:''};
 }
 return {title,artist,channelId};
}
function normalizeTrack(t) {
  if (!t || (!/^scurl:https:\/\/soundcloud\.com\/[A-Za-z0-9_%~-]+\/[A-Za-z0-9_%~-]+$/.test(t.id||'')&&!/^(?:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22}|audio:[a-f0-9]{64}|sc:\d{1,20}|jv:[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12})$/.test(t.id))) return null;
  if(t.album==='YouTube'&&t.channelId&&!t.spotifyId&&!t.artistId)t={...t,...youtubeCredit(t.title,t.artist,t.channelId)};
  return {id:t.id,...(Array.isArray(t.alternatives)?{alternatives:[...new Set(t.alternatives.filter(v=>typeof v==='string'&&/^[A-Za-z0-9_-]{11}$/.test(v)&&v!==t.id&&!t.rejected?.includes?.(v)))].slice(0,2)}:{}),...(Array.isArray(t.rejected)?{rejected:t.rejected.filter(v=>typeof v==='string'&&/^[A-Za-z0-9_-]{11}$/.test(v)).slice(0,12)}:{}),...(/^[A-Za-z0-9_-]{11}$/.test(t.reloadId||"")&&/^(?:[A-Za-z0-9_-]{11}|spotify:[A-Za-z0-9]{22})$/.test(t.id)?{reloadId:t.reloadId}:{}),...(/^[a-f0-9]{64}$/.test(t.audioId||'')?{audioId:t.audioId}:t.id.startsWith('audio:')?{audioId:t.id.slice(6)}:{}),spotifyId:/^[A-Za-z0-9]{22}$/.test(t.spotifyId||'')?t.spotifyId:undefined,explicit:typeof t.explicit==='boolean'?t.explicit:undefined,artistId:/^UC[A-Za-z0-9_-]{22}$/.test(t.artistId||'')?t.artistId:'',title:String(t.title||'Untitled').slice(0,300),artist:String(t.artist||'').replace(/\s+-\s+Topic$/i,'').slice(0,300),channelId:/^UC[A-Za-z0-9_-]{22}$/.test(t.channelId||'')?t.channelId:'',album:String(t.album||'').slice(0,300),genre:String(t.genre||'').slice(0,80),duration:Number.isFinite(t.duration)?Math.max(0,Math.min(86400,t.duration)):0,image:artwork(t.image)};
}
function playlistCover(value){
 if(typeof value==='string'&&/^https:\/\/vibefy-neon\.vercel\.app\/api\/playlist-covers\/[a-f0-9]{48}$/.test(value))return value;
 return typeof value==='string'&&value.length<=100000&&/^data:image\/(?:webp|jpeg);base64,[A-Za-z0-9+/]+=*$/.test(value)?value:'';
}
function normalizeLibrary(value) {
  if (!value || !Array.isArray(value.likes) || !Array.isArray(value.collections)) throw new Error('Not a Vibefy library backup.');
  if(value.likes.length>10000||value.collections.length>100) throw new Error('This backup exceeds the library limit.');
  const clean=BLANK();clean.likes=value.likes.map(normalizeTrack).filter(Boolean);
  clean.collections=value.collections.filter(c=>c&&Array.isArray(c.tracks)).map(c=>({id:String(c.id||crypto.randomUUID()).slice(0,200),title:String(c.title||'Collection').slice(0,200),cover:playlistCover(c.cover)||undefined,spotifyExcluded:Array.isArray(c.spotifyExcluded)?c.spotifyExcluded.filter(id=>typeof id==='string'&&/^[A-Za-z0-9]{22}$/.test(id)).slice(0,10000):[],youtubeRecordings:Object.fromEntries(Object.entries(c.youtubeRecordings||{}).slice(0,10000).filter(([id,video])=>/^spotify:[A-Za-z0-9]{22}$/.test(id)&&typeof video==='string'&&/^[A-Za-z0-9_-]{11}$/.test(video))),youtubeCopyKey:/^[a-f0-9-]{36}$/.test(c.youtubeCopyKey||'')?c.youtubeCopyKey:undefined,youtubeCreating:c.youtubeCreating===true&&!!c.youtubeCopyKey,youtubeSync:c.youtubeSync&&Number.isInteger(c.youtubeSync.missing)&&c.youtubeSync.missing>=0?{missing:c.youtubeSync.missing,completed:c.youtubeSync.completed===true}:undefined,tracks:c.tracks.slice(0,10000).map(normalizeTrack).filter(Boolean),hidden:c.hidden===true,shared:c.shared&&/^[a-f0-9]{32}$/.test(c.shared.id||'')?{id:c.shared.id,revision:/^[a-f0-9]{64}$/.test(c.shared.revision||'')?c.shared.revision:'',follow:c.shared.follow===true}:undefined,created:Number(c.created)||0,youtubeId:/^[A-Za-z0-9_-]{10,200}$/.test(c.youtubeId||'')?c.youtubeId:undefined}));
  if(Array.isArray(value.eq)&&value.eq.length===5)clean.eq=value.eq.map(n=>Number.isFinite(n)?Math.max(-12,Math.min(12,n)):0);
  clean.eqEnabled=value.eqEnabled===true;return clean;
}
try{const saved=localStorage.getItem('vibefy-qr-reset-v1')||localStorage.getItem(KEY);if(saved)state=normalizeLibrary(JSON.parse(saved));if(localStorage.getItem('vibefy-qr-reset-v1')){localStorage.setItem(KEY,JSON.stringify(state));localStorage.removeItem('vibefy-qr-reset-v1');}}catch{ /* A damaged or disabled store must not prevent playback. */ }
function toast(message,tone='neutral'){
 const notice=$('toast'),dialog=[...document.querySelectorAll('dialog[open]')].reverse().find(item=>item.matches(':modal'));
 const parent=dialog||document.body;
 if(notice.parentNode!==parent)parent.append(notice);
 notice.textContent=message;notice.dataset.tone=tone;notice.hidden=false;
 clearTimeout(toastTimer);toastTimer=setTimeout(()=>{notice.hidden=true;},4500);
}
function persist(){try{localStorage.setItem(KEY,JSON.stringify(state));}catch{toast('Vibefy could not save this change. Export a backup in Settings.');}}
function text(tag, value, className){const n=document.createElement(tag);n.textContent=value;if(className)n.className=className;return n;}
function icon(label, symbol, action, className=''){const b=document.createElement('button');b.className='icon-button '+className;b.type='button';b.append(window.vibefyUI.icon({'♡':'heart','♥':'heart-filled','+':'plus','×':'x','•••':'ellipsis','list-plus':'list-plus','grip-vertical':'grip-vertical'}[symbol]||'music'));b.setAttribute('aria-label',label);b.title=label;b.addEventListener('click',action);return b;}
function current(){return queue[index]||null;}
function time(seconds){if(!Number.isFinite(seconds))return '0:00';return `${Math.floor(seconds/60)}:${String(Math.floor(seconds%60)).padStart(2,'0')}`;}
function songCount(n){return n+' '+(n===1?'song':'songs');}
function playlistDuration(seconds){const hours=Math.floor(seconds/3600),minutes=Math.floor(seconds%3600/60);return (hours?hours+' hr ':'')+minutes+' min';}
window.addEventListener('vibefy-youtube-ready',()=>showPage('home'));
function showPage(page,remember=true){closeInlinePanels();if(page==='library'&&!collection())page='home';if(remember){const hash='#'+page+(selectedCollection&&page==='library'?'/'+encodeURIComponent(selectedCollection):'');if(location.hash!==hash)history.pushState(null,'',hash);}for(const p of ['home','search','library'])$(p+'-view').hidden=p!==page;document.querySelectorAll('[data-page]').forEach(b=>b.classList.toggle('active',b.dataset.page===page));document.body.dataset.page=page;if(page==='home')window.vibefyTaste?.changed();if(page==='search'){const field=$('header-query').getClientRects().length?$('header-query'):$('query');field.focus();}renderRail();$('view').scrollTop=0;window.scrollTo({top:0});}
function phoneLayout(){return window.vibefyPhone===true||window.matchMedia?.('(max-width:900px)').matches===true;}
function revealPlayback(){if(!phoneLayout())openDialog('now');}
function closeInlinePanels(){
 for(const id of ['queue-dialog','edit-playlist-dialog'])$(id).hidden=true;
 document.querySelectorAll('[data-dialog="queue"],#edit-collection').forEach(b=>b.setAttribute('aria-expanded','false'));
}
function toggleInlineQueue(){
 const panel=$('queue-dialog'),full=$('now-dialog').open;
 const visible=!panel.hidden&&full===$('now-dialog').contains(panel);
 closeInlinePanels();
 if(visible)return;
 if(full)document.querySelector('#now-dialog .now-tools').after(panel);
 else $('view').prepend(panel);
 panel.hidden=false;
 document.querySelectorAll('[data-dialog="queue"]').forEach(b=>b.setAttribute('aria-expanded','true'));
 renderQueue(true,false);
 panel.scrollIntoView({block:'start'});
}
$('now-dialog').addEventListener('close',()=>{if($('now-dialog').contains($('queue-dialog')))closeInlinePanels();});
function openDialog(name){if(name==='queue')return toggleInlineQueue();activeOverlay=name;const d=$(name+'-dialog');if(!d)return;if(name==='lyrics'&&phoneLayout()){openDialog('now');return;}if(name==='lyrics')loadLyrics();if(((embedded.active||soundcloud.active)&&name==='lyrics')){showNowPanel(name);return;}if(name==='now'&&!current())return;if(name==='now'&&window.vibefyJam?.active){if(!d.open)d.show();return;}if(!d.open)d.showModal();}
document.querySelectorAll('[data-page]').forEach(b=>b.addEventListener('click',()=>showPage(b.dataset.page)));
document.querySelectorAll('[data-app-home]').forEach(b=>b.addEventListener('click',event=>{event.preventDefault();showPage('home');}));
document.querySelectorAll('[data-dialog]').forEach(b=>b.addEventListener('click',()=>openDialog(b.dataset.dialog)));
document.querySelectorAll('[data-close]').forEach(b=>b.addEventListener('click',()=>{if(b.closest('#queue-dialog,#edit-playlist-dialog'))closeInlinePanels();else if($('now-panel').contains(b))hideNowPanel();else b.closest('dialog').close();}));
function renderTracks(container, tracks, play, extra, source){container.trackObserver?.disconnect();container.trackObserver=null;container.replaceChildren();if(!tracks.length){container.append(text('p',container.id==='collection-tracks'?'No songs match this filter.':'Nothing here yet. Search for a song to get started.','empty-state'));return;}
 if (useEmbedded && !window.vibefyNativePlayback && (container.id === 'collection-tracks' || container.id === 'results') &&
     tracks.some(track => /^[\w-]{11}$/.test(track.id) || track.id.startsWith('spotify:'))) {
   embedded.prepare?.().catch(() => {});
 }
 // Keep the full playback order but create playlist rows as the listener approaches them.
 const paged=container.id==='collection-tracks' && (phoneLayout()||(tracks.length>300&&collection()?.archive)) && tracks.length>80 && 'IntersectionObserver' in window;
 const reorder=container.id==='collection-tracks' && source && !collection()?.shared?.follow &&
  $('playlist-sort').value==='original' && !$('playlist-filter').value.trim() && !window.vibefyJam?.active;
 let offset=0;
 function appendPage(){
 const startRow=offset;
 const fragment=document.createDocumentFragment(),end=paged?Math.min(Math.max(offset+60,container.keepRows||0),tracks.length):tracks.length;
 delete container.keepRows;
 for(;offset<end;offset++){const i=offset,t=tracks[i];const row=document.createElement('div');row.dataset.trackId=t.id;row.className='track-row'+(current()?.id===t.id?' current':'');const b=document.createElement('button');b.type='button';b.className='track-play';b.setAttribute('aria-label','Play '+t.title+' by '+t.artist);const img=document.createElement('img');img.alt='';img.loading='lazy';img.decoding='async';img.width=48;img.height=48;displayPlayerCover(img,coverRendition(t.image,144),artwork(t.image));const copy=text('span','','track-copy');const subtitle=container.id==='results'&&t.searchDetail?[t.artist,t.searchDetail].filter(Boolean).join(' · '):t.artist;
 const title=text('strong',t.title);
 if(container.id==='results'){
  const badge=text('span','','result-provider');
  const sc=t.id.startsWith('sc:')||t.id.startsWith('scurl:');
  badge.title=sc?'SoundCloud':'YouTube';
  badge.setAttribute('role','img');
  badge.setAttribute('aria-label',badge.title);
  badge.classList.add(sc?'provider-sc':'provider-yt');
  title.prepend(badge);
 }
 copy.append(title,text('small',subtitle));b.append(img,copy);b.addEventListener('click',()=>play(i));row.append(text('span',String(i+1),'track-number'),b,text('span',t.album||'—','track-album'),text('span',t.duration?time(t.duration):'—','track-duration'),icon(extra?'Remove queued song':'Add to queue',extra?'×':'+',()=>extra?extra(i):addQueue(t,source?collection()?.youtubeRecordings:null),'queue-add'));const options=icon('Song options','•••',e=>showOptions(e.currentTarget));
function showOptions(anchor,removeOnly=false,gesture=false){
 if(window.vibefyJam?.active){document.dispatchEvent(new CustomEvent('vibefy-song-options',{detail:t}));return;}
 document.dispatchEvent(new CustomEvent('vibefy-track-menu',{detail:{track:t,source,anchor,removeOnly,gesture,mix:container.id==='collection-tracks'&&!!collection()?.mix}}));
}
row.addEventListener('vibefy-hold-options',()=>showOptions(options,false,true));
row.addEventListener('vibefy-swipe-remove',()=>{if(container.id==='queue-tracks'&&extra&&!window.vibefyJam?.following){extra(i);return;}if(source&&!window.vibefyJam?.active)showOptions(options,true,true);});
row.append(options);row.addEventListener('contextmenu',e=>{e.preventDefault();showOptions(options);});fragment.append(row);}container.append(fragment);
 if(reorder)enableQueueDragging(container,0,(from,to)=>window.vibefyWebLibrary.moveSong(source,tracks[from],to-from),startRow);
 if(paged && offset<tracks.length){
  const observer=new IntersectionObserver(entries=>{
   if(container.trackObserver!==observer || !entries.some(entry=>entry.isIntersecting))return;
   observer.disconnect();container.trackObserver=null;appendPage();
  },{rootMargin:'500px 0px'});
  container.trackObserver=observer;observer.observe(container.lastElementChild);
 }
 }
 appendPage();
}
function renderResults(){
 const list=$('results');
 if(renderResults.previous===results && renderResults.kind===searchKind)return;
 renderResults.previous=results;
 renderResults.kind=searchKind;
 renderTracks(list,results,i=>start(results,i));
 if(results.length&&searchKind==='all')list.firstElementChild?.classList.add('search-top-recording');
}
function tile(c){const b=document.createElement('button');b.type='button';b.className='collection-tile';b.dataset.homeTile=c.id;const first=c.tracks.find(t=>t.image&&t.image!='/assets/icon.png');let art;if(c.cover||first){art=document.createElement('img');art.src=c.cover||artwork(first.image);art.alt='';art.loading='lazy';art.decoding='async';art.className='collection-art';if(c.mix)art.onerror=()=>{const next=window.vibefyTaste?.nextCover(c);if(!next){art.onerror=null;return;}art.src=next;};}else{art=text('span','','collection-art');art.append(window.vibefyUI.icon('music'));}b.append(art,text('strong',c.title),text('small',`${songCount(c.tracks.length)} · ${c.mix?'Made For You':isYouTubePlaylist(c)?'YouTube playlist':c.youtubeId?'YouTube copy':c.id.startsWith('local:')?'Made by you':'Imported playlist'}`));b.addEventListener('click',()=>openCollection(c.id));b.addEventListener('contextmenu',e=>{e.preventDefault();if(!phoneLayout()){openCollection(c.id);document.dispatchEvent(new CustomEvent('vibefy-playlist-menu',{detail:b}));}});return b;}
function isYouTubePlaylist(c){return c.id.startsWith('youtube:');}
function updateHomeSections(){$('vibefy-playlist-section').hidden=!$('home-collections').children.length&&$('for-you').hidden;$('youtube-library-section').hidden=!$('youtube-saved-playlists').children.length;}
function renderCollections(){$('home-backup-summary').textContent='File backup · '+state.collections.length+' playlists · '+(state.likes.length+state.collections.reduce((n,c)=>n+c.tracks.length,0))+' songs · Metadata only';const visible=state.collections.filter(c=>!c.hidden);$('home-collections').replaceChildren(...visible.filter(c=>!isYouTubePlaylist(c)).map(tile),...(window.vibefyTaste?.mixes?.()||[]).map(tile));$('youtube-saved-playlists').replaceChildren(...visible.filter(isYouTubePlaylist).map(tile));$('library-collections').replaceChildren(...visible.map(tile));const hidden=state.collections.filter(c=>c.hidden);$('hidden-section').hidden=!hidden.length;$('hidden-collections').replaceChildren(...hidden.map(tile));updateHomeSections();renderRail();}

function openCollection(id){selectedCollection=id;$('playlist-filter').value='';$('playlist-sort').value='original';showPage('library');renderCollection();document.dispatchEvent(new Event('vibefy-collection-open'));}
function renderRail(){const q=$('library-filter').value.trim().toLocaleLowerCase();const items=state.collections.filter(c=>!c.hidden).filter(c=>c.title.toLocaleLowerCase().includes(q));const box=$('rail-playlists');box.replaceChildren();for(const c of items){const b=text('button','','rail-playlist');b.classList.toggle('selected',selectedCollection===c.id&&!$('library-view').hidden);const img=new Image();img.src=c.cover||artwork(c.tracks.find(t=>t.image&&t.image!=='/assets/icon.png')?.image);img.alt='';img.loading='lazy';img.decoding='async';const copy=text('span','');copy.append(text('strong',c.title),text('small',songCount(c.tracks.length)));b.append(img,copy);b.onclick=()=>openCollection(c.id);b.oncontextmenu=e=>{e.preventDefault();openCollection(c.id);$('edit-collection').click();};box.append(b);}}
function playlistView(tracks,query,sort){const q=query.trim().toLocaleLowerCase();const filtered=tracks.map((track,index)=>({track,index})).filter(({track:t})=>!q||(t.title+' '+t.artist+' '+t.album).toLocaleLowerCase().includes(q));if(sort!=='original')filtered.sort((a,b)=>sort==='duration'?a.track.duration-b.track.duration:String(a.track[sort]||'').localeCompare(String(b.track[sort]||''))||a.index-b.index);return filtered;}
function renderPlaylistTracks(){const c=collection();if(!c)return;const view=playlistView(c.tracks,$('playlist-filter').value,$('playlist-sort').value);$('playlist-count').textContent=view.length===c.tracks.length?'':view.length+' of '+songCount(c.tracks.length);renderTracks($('collection-tracks'),view.map(v=>v.track),i=>start(view.map(v=>v.track),i,c),undefined,c.archive||c.mix?undefined:c.id);if(!c.tracks.length)$('collection-tracks').replaceChildren(text('p',c.archive?'No songs in this category yet.':'This playlist is empty. Search for a song, then use its options to add it here.','empty-state'));}
$('library-filter').oninput=renderRail;$('playlist-filter').oninput=renderPlaylistTracks;$('playlist-sort').onchange=renderPlaylistTracks;
$('navigate-back').onclick=()=>history.back();$('navigate-forward').onclick=()=>history.forward();
function collection(){return window.vibefyTaste?.playlist?.(selectedCollection) || window.vibefyJuiceCatalog?.get(selectedCollection) || state.collections.find(c=>c.id===selectedCollection);}
function renderCollection(){const c=collection();$('collection-detail').hidden=!c;$('library-collections').hidden=!!c;$('library-back').hidden=!c;$('library-view').classList.toggle('playlist-open',!!c);renderRail();if(!c)return;$('collection-title').textContent=c.title;$('collection-cover').src=c.cover||artwork(c.tracks.find(t=>t.image&&t.image!=='/assets/icon.png')?.image);const seconds=c.tracks.reduce((n,t)=>n+(t.duration||0),0);$('collection-subtitle').textContent=songCount(c.tracks.length)+(seconds?' · '+playlistDuration(seconds):'')+' · '+(c.mix?'Made For You':c.archive?'JuiceVault':isYouTubePlaylist(c)?'YouTube playlist':c.youtubeId?'YouTube copy':'Saved in this device');$('edit-collection').hidden=!!(c.archive||c.mix);$('remove-collection').hidden=!!(c.archive||c.mix);
 let saveCopy=$('save-mix-copy');
 if(c.mix&&!saveCopy){
  saveCopy=text('button','Save copy','button small');
  saveCopy.id='save-mix-copy';saveCopy.type='button';
  saveCopy.onclick=()=>window.vibefyTaste.saveCopy(collection()?.id);
  $('edit-collection').before(saveCopy);
 }
 if(saveCopy)saveCopy.hidden=!c.mix;
 $('play-collection').disabled=!c.tracks.length;$('queue-collection').disabled=!c.tracks.length;renderPlaylistTracks();}
$('library-back').onclick=()=>{selectedCollection=null;showPage('home');renderCollection();};$('play-collection').onclick=()=>{const c=collection();if(c?.tracks.length){const view=playlistView(c.tracks,$('playlist-filter').value,$('playlist-sort').value).map(v=>v.track);if(view.length)start(view,0,c);}};$('queue-collection').onclick=()=>{
 const c=collection();
 if(!c?.tracks.length)return;
 const tracks=playlistView(c.tracks,$('playlist-filter').value,$('playlist-sort').value).map(row=>playbackCopy(row.track,c.youtubeRecordings));
 if(window.vibefyJam?.following){
  const count=window.vibefyJam.addMany(tracks);
  toast(count?('Sent '+count+' of '+tracks.length+' songs to the Jam host.'):'No supported songs could be queued.');
  return;
 }
 if(window.vibefyDeviceSync?.command('add-many',{tracks}))return;
 const accepted=tracks.slice(0,Math.max(0,10000-queue.length));
 if(!accepted.length)return toast('The queue is full.');
 const first=queue.length;
 queue.push(...accepted);
 if(queueOrder)queueOrder.push(...accepted.map((_,i)=>first+i));
 if(index<0){index=0;loadCurrent();}
 else {refreshEmbeddedQueue();renderQueue();}
 scheduleResumeSave();toast('Added '+accepted.length+' songs to queue.');
};$('remove-collection').onclick=()=>{if(!confirm('Remove this imported collection from this device?'))return;state.collections=state.collections.filter(c=>c.id!==selectedCollection);selectedCollection=null;persist();renderCollections();renderCollection();};
let searchKind='all',lastSearchQuery='';
const searchFilters=text('div','','search-filters');searchFilters.setAttribute('aria-label','Search categories');
function addSearchFilter(kind,label){const b=text('button',label,'button small');b.type='button';b.dataset.kind=kind;b.setAttribute('aria-pressed',String(kind==='all'));b.onclick=()=>{if(searchKind===kind)return;searchKind=kind;for(const button of searchFilters.children)button.setAttribute('aria-pressed',String(button===b));if(lastSearchQuery)search(lastSearchQuery);};searchFilters.append(b);}
for(const [kind,label] of [['all','All'],['songs','Songs'],['artists','Artists'],['albums','Albums'],['playlists','Playlists']])addSearchFilter(kind,label);
$('search-form').after(searchFilters);
const artistResults=text('div','','search-artist-results');artistResults.id='search-artists';$('results').before(artistResults);
function renderSearchArtists(artists){artistResults.replaceChildren();for(const artist of artists||[]){if(!/^UC[A-Za-z0-9_-]{22}$/.test(artist.id)||typeof artist.name!=='string')continue;const b=text('button','','search-artist');b.type='button';const image=new Image();image.src=artwork(artist.image);image.alt='';image.loading='lazy';image.decoding='async';const copy=text('span');copy.append(text('strong',artist.name),text('small','Artist · View songs and albums'));b.append(image,copy);b.onclick=()=>document.dispatchEvent(new CustomEvent('vibefy-open-artist',{detail:artist}));artistResults.append(b);}}
const searchCollections = text('div','','search-collections');
$('results').before(searchCollections);
function renderSearchCollections(data={}){
 searchCollections.replaceChildren();
 let displayed=0;
 for(const [kind, label, pattern] of [
  ['albums','Albums',/^MPREb_[A-Za-z0-9_-]{5,100}$/],
  ['playlists','Playlists',/^(?:PL|OLAK5uy_|RDCLAK5uy_|RDAMPL|RDAMVM)[A-Za-z0-9_-]{8,180}$/]
 ]){
  const items=(data[kind]||[]).filter(item=>pattern.test(item?.id||'')&&typeof item.title==='string');
  if(!items.length)continue;
  const shelf=text('section','','search-collection-section');
  shelf.append(text('h3',label));
  const rows=text('div','','search-collection-results');
  for(const item of items.slice(0,searchKind==='all'?4:40)){
   const row=text('article','','search-collection-card');
   const open=text('button','','search-entity-open');open.type='button';
   const image=new Image();image.src=artwork(item.image);image.alt='';image.loading='lazy';image.decoding='async';
   const copy=text('span','','search-entity-copy');
   copy.append(text('strong',item.title));
   if(item.subtitle)copy.append(text('small',item.subtitle));
   open.append(image,copy);
   open.onclick=()=>document.dispatchEvent(new CustomEvent('vibefy-open-catalogue',{detail:{kind,item}}));
   row.append(open);
   if(kind==='albums')open.oncontextmenu=event=>{
    event.preventDefault();
    document.dispatchEvent(new CustomEvent('vibefy-album-menu',{detail:{anchor:open,album:item}}));
   };
   if(kind==='playlists'){
    const saved=window.vibefyWebLibrary?.collections().some(playlist=>playlist.id==='public-youtube:'+item.id||playlist.id==='youtube:'+item.id||playlist.youtubeId===item.id);
    const save=text('button',saved?'Open saved':'Save playlist','button small search-playlist-save');
    save.type='button';save.dataset.playlistId=item.id;save.dataset.playlistTitle=item.title;
    save.setAttribute('aria-label',(saved?'Open saved ':'Save ')+item.title);
    save.onclick=()=>document.dispatchEvent(new CustomEvent('vibefy-save-public-playlist',{detail:{item,button:save}}));
    row.append(save);
   }
   rows.append(row);
   displayed++;
  }
  shelf.append(rows);
  searchCollections.append(shelf);
 }
 return displayed;
}
document.addEventListener('vibefy-public-playlist-saved',event=>{
 for(const button of searchCollections.querySelectorAll('.search-playlist-save')){
  if(button.dataset.playlistId!==event.detail)continue;
  button.textContent='Open saved';
  button.setAttribute('aria-label','Open saved '+button.dataset.playlistTitle);
 }
});
const recordingVersions=new Set([
 'Audio','Official audio','Official music video','Live','Remix','Acoustic','Lyrics',
 'Cover','Instrumental','Karaoke','Sped up','Slowed',
]);
const compactViews=new Intl.NumberFormat(undefined,{notation:'compact',maximumFractionDigits:1});
function recordingDetail(track){
 const version=recordingVersions.has(track.version)?track.version:'';
 const views=Number.isSafeInteger(track.views)&&track.views>0?compactViews.format(track.views)+' views':'';
 const album=typeof track.album==='string'?track.album.slice(0,300):'';
 return [version,album,views].filter(Boolean).join(' · ');
}
function personalizeResults(tracks){
 const likes=typeof state==='undefined'?[]:state.likes;
 if(!likes?.length)return tracks;
 const favorite=new Set(likes.map(track=>track.id));
 const groups=new Map();
 return tracks.map((track,index)=>{
  const key=Array.isArray(track.rankGroup)?track.rankGroup.join('/'):index;
  if(!groups.has(key))groups.set(key,index);
  return {track,group:groups.get(key)};
 }).sort((a,b)=>a.group-b.group||Number(favorite.has(b.track.id))-Number(favorite.has(a.track.id)))
   .map(entry=>entry.track);
}
async function search(q){
 q=q.trim();lastSearchQuery=q;$('header-query').value=q;$('query').value=q;
 clearTimeout(searchTimer);searchController?.abort();
 const seq=++searchSequence,kind=searchKind;
 results=[];renderResults();renderSearchArtists([]);renderSearchCollections();$('results').hidden=true;
 if(!q){$('search-status').textContent='';return;}
 $('search-status').textContent='Searching…';
 const controller=new AbortController();searchController=controller;
 const timeout=setTimeout(()=>controller.abort(),25000);
 let main=[],extra=[],other=0,settled=0,success=0;
 const cloud=q.length>=2&&q.length<=160&&(kind==='all'||kind==='songs')&&window.vibefySources?.search;
 const tasks=[];
 function show(){
  if(seq!==searchSequence)return;
  results=[];
  let index=0;
  main.forEach(track=>{
   results.push(track);
   if(index<extra.length)results.push(extra[index++]);
  });
  results.push(...extra.slice(index));
  renderResults();$('results-heading').textContent='Songs';$('results').hidden=!results.length;
  const count=other+results.length;
  if(count)$('search-status').textContent=count+' results';
  else if(settled===tasks.length)$('search-status').textContent=success?'No results found. Try the song title and artist, or another category.':controller.signal.aborted?'Search timed out. Try again.':'Search is temporarily unavailable.';
 }
 tasks.push(async()=>{
  const key=kind+':'+q.toLowerCase(),hit=searchCache.get(key);
  let data=hit&&Date.now()-hit.at<120000?hit.data:null;
  if(!data){
   const r=await fetch('/api/search?q='+encodeURIComponent(q)+'&kind='+(kind==='youtube'?'all':kind),{signal:controller.signal});
   if(!r.ok)throw Error();
   data=await r.json();if(seq!==searchSequence)return;
   searchCache.set(key,{data,at:Date.now()});if(searchCache.size>8)searchCache.delete(searchCache.keys().next().value);
  }
  main=personalizeResults(data.tracks||[]).map(t=>{const track=normalizeTrack(t);return track&&{...track,searchDetail:recordingDetail(t)};}).filter(Boolean);
  renderSearchArtists(data.artists);
  other=renderSearchCollections(data)+artistResults.children.length;
 });
 if(cloud)tasks.push(async()=>{
  const tracks=await window.vibefySources.search(q,controller.signal);
  extra=tracks.map(normalizeTrack).filter(Boolean);
 });
 if(!tasks.length){clearTimeout(timeout);$('search-status').textContent='Enter at least two characters.';return;}
 await Promise.all(tasks.map(async task=>{try{await task();success++;}catch{}finally{settled++;show();}}));
 clearTimeout(timeout);
}
// Live search waits for typing to stop; only submitted queries enter history.
$('clear-history').onclick=()=>{searchHistory=[];try{localStorage.removeItem('vibefy-search-history');}catch{}renderHistory();$('settings-status').textContent='Search history cleared.';};
function renderHistory(){let box=$('search-history');if(!box){box=text('div','','search-history');box.id='search-history';$('search-form').after(box);}box.replaceChildren(...searchHistory.map(q=>{const b=text('button',q);b.onclick=()=>{$('query').value=q;search(q);};return b;}));}renderHistory();
function scheduleSearch(event){
 const field=event.target;
 clearTimeout(searchTimer);
 if(event.isComposing || !field.value.trim())return;
 const query=field.value.trim();
 searchTimer=setTimeout(()=>{
  if(document.activeElement!==field || field.value.trim()!==query)return;
  showPage('search');
  search(query);
 },1500);
}
for(const id of ['header-query','query','home-query']){
 $(id).addEventListener('input',scheduleSearch);
 $(id).addEventListener('compositionend',scheduleSearch);
}
document.querySelectorAll('.search-form:not(#source-form)').forEach(form=>form.addEventListener('submit',e=>{e.preventDefault();const q=String(new FormData(form).get('q')||'');$('query').value=q;showPage('search');if(String(q).trim()){searchHistory=[String(q).trim(),...searchHistory.filter(x=>x!==String(q).trim())].slice(0,12);try{localStorage.setItem('vibefy-search-history',JSON.stringify(searchHistory));}catch{}renderHistory();}search(q);}));
// Embedded providers and cross-origin audio must stay on the original media
// element. Attaching a Web Audio graph can silence the next remote track.
function applyEq(){
 window.vibefyNativePlayback?.equalizer?.(state.eqEnabled,state.eq);
}
let playingCollection=null,resumePosition=0;
let pendingResumeSave;
function scheduleResumeSave(){
 if(pendingResumeSave!==undefined)return;
 pendingResumeSave=setTimeout(rememberPlayingQueue,0);
}
function rememberPlayingQueue(){
 clearTimeout(pendingResumeSave);pendingResumeSave=undefined;
 if(window.vibefyPreferences?.rememberQueue===false || index<0)return;
 const first=Math.max(0, Math.min(index-100,queue.length-1000));
 const snapshot=JSON.stringify({queue:queue.slice(first,first+1000),index:index-first,order:queueOrder?.filter(n=>n>=first&&n<first+1000).map(n=>n-first),shuffle,position:window.vibefyNativePlayback?audio.currentTime:0,collection:playingCollection?.id});
 try{
  sessionStorage.setItem('vibefy-resume',snapshot);
  if(phoneLayout() && (!window.vibefyMobileShell || !localStorage.getItem('vibefy-mobile-resume-v1')))localStorage.setItem('vibefy-mobile-resume-v1',snapshot);
 }catch{}
}
function playbackCopy(track,recordings){
 if(track.reloadId&&!track.rejected?.includes(track.reloadId))return applyReload({...track});
 const video=recordings?.[track.id];
 if(!track.audioId&&!track.rejected?.includes(video)&&/^spotify:[A-Za-z0-9]{22}$/.test(track.id)&&/^[A-Za-z0-9_-]{11}$/.test(video||'')){
  return {...track,spotifyId:track.id.slice(8),id:video};
 }
 return track;
}
function start(tracks,at,from=null){
 const recordings=from?.youtubeRecordings;
 const fromIndex=Math.max(0,at-100);
 if(window.vibefyDeviceSync?.active()&&window.vibefyDeviceSync.command('start',{
   queue:tracks.slice(fromIndex,fromIndex+500).map(t=>playbackCopy(t,recordings)),index:at-fromIndex,shuffle
 }))return;if(window.vibefyJam?.following){const song=tracks[at];return toast(song&&window.vibefyJam.add(song)?'Added to the shared queue.':'This source cannot be queued, or Jam is reconnecting.');}if(!tracks.length)return;resumePosition=0;playingCollection=from;queue=tracks.slice(0,10000).map(t=>normalizeTrack(playbackCopy(t,recordings))).filter(Boolean);
 index=Math.max(0,Math.min(queue.length-1,at));resetQueueOrder();loadCurrent();}
function embeddedQueue(){
  const ios=/iPhone|iPad|iPod/.test(navigator.userAgent||'') ||
    (navigator.platform==='MacIntel' && navigator.maxTouchPoints>1);
  if((!ios && !/Android/i.test(navigator.userAgent||'')) || queue.length<2 || window.vibefyJam?.active || window.vibefyPreferences?.autoNext===false) return;
  const playable = track => track && /^[A-Za-z0-9_-]{11}$/.test(track.id) && !window.vibefyAudioCatalog?.mediaUrl(track);
  if(!playable(queue[index])) return;
  // Preserve other sources in the app's queue. The iframe can only own
  // the uninterrupted YouTube portion surrounding the current track.
  const order=playOrder(), start=order.indexOf(index);
  let first=start,last=start;
  while(start-first<8 && first>0&&playable(queue[order[first-1]]))first--;
  while(last-start<24 && last+1<order.length&&playable(queue[order[last+1]]))last++;
  if(first===last)return;
  const indices=order.slice(first,last+1), partial=indices.length!==order.length;
  return {indices,ids:indices.map(i=>queue[i].id),start:start-first,repeat:repeat&&!partial,
    previousOutside:partial&&(first>0||repeat),nextOutside:partial&&(last+1<queue.length||repeat)};
}
function clearUpcoming(){
  const kept=playOrder().slice(0,playOrder().indexOf(index)+1);
  queue=kept.map(i=>queue[i]);
  index=queue.length-1;
  queueOrder=null;
  refreshEmbeddedQueue();
  renderQueue();
}
function refreshEmbeddedQueue(){
  if(!embedded.active||!embedded.loadQueue)return;
  const track=current(),order=embeddedQueue();
  if(!track||(!order&&!embedded.queueOrder))return;
  const paused=media.paused,position=media.currentTime;
  embedded.loadQueue(track.id,paused,position,false,order).catch(error=>{
    if(current()===track&&embedded.active)toast('Queue saved. The player will retry on the next track.');
  });
}
// Direct audio only. The native service owns Android transitions and its media session.
let overlap=null;
// Adopt the already playing element instead of tearing it down and seeking
// through the beginning of a second copy of the same stream.
const audioEvents=[];
function onAudio(type,handler){
 audioEvents.push([type,handler]);
 audio.addEventListener(type,handler);
}
function keepOverlap(t){
 if(!overlap||overlap.failed||overlap.next!==t||!overlap.audible)return false;
 const {incoming,timer}=overlap;
 if(incoming.paused||incoming.ended||incoming.error||incoming.readyState<3)return false;
 clearInterval(timer);overlap=null;
 const old=audio;
 for(const [type,fn] of audioEvents)old.removeEventListener(type,fn);
 incoming.id=old.id;old.removeAttribute('id');
 old.replaceWith(incoming);audio=incoming;
 window.vibefyBindAudioSession?.(audio);
 window.vibefyMobileMedia?.bindAudio?.(audio);
 for(const [type,fn] of audioEvents)audio.addEventListener(type,fn);
 audio.volume=preferredVolume/100;
 old.removeAttribute('src');old.load();
 return true;
}
function cancelOverlap(){
 if(!overlap)return;
 const {incoming,timer}=overlap;overlap=null;clearInterval(timer);
 incoming.pause();incoming.removeAttribute('src');incoming.load();
 audio.volume=preferredVolume/100;
}
function blendNext(){
 if(audio.ended)return;
 const fade=window.vibefyPreferences?.crossfade;
 if(!fade||embedded.active||soundcloud.active||!current()||audio.paused||audio.seeking||audio.readyState<3||
    window.vibefyPreferences.autoNext===false||window.vibefyJam?.active||navigator.connection?.saveData||
    !Number.isFinite(audio.duration)||audio.duration<=0){cancelOverlap();return;}
 const left=audio.duration-audio.currentTime,span=Math.min(fade,audio.duration/3);
 if(left>span+2){cancelOverlap();return;}
 const order=playOrder(),at=order.indexOf(index);
 const next=at<0?null:queue[order[at+1]??(repeat?order[0]:-1)];
 if(overlap&&overlap.next!==next)cancelOverlap();
 if(!next||next===current()){cancelOverlap();return;}
 if(!overlap){
  if(left<.5)return;
  const url=window.vibefyOfflineUrl?.(next)||window.vibefyAudioCatalog?.mediaUrl(next)||
    (next.id.startsWith('jv:')?'https://api.juicevault.xyz/music/stream/'+next.id.slice(3):null);
  if(!url)return;
  const incoming=new Audio();
  incoming.volume=0;
  if(incoming.volume!==0)return;
  overlap={incoming,next,timer:setInterval(blendNext,50)};
  incoming.preload='auto';incoming.src=url;
 }
 const currentMix=overlap,{incoming}=currentMix;
 if(incoming.error||incoming.ended||incoming.duration<=span||currentMix.failed||
    (currentMix.audible&&(incoming.paused||incoming.readyState<3))){
  currentMix.failed=true;
  incoming.pause();audio.volume=preferredVolume/100;return;
 }
 if(left<=span&&!currentMix.started&&incoming.readyState>=3){
  currentMix.started=true;
  incoming.play().catch(()=>{currentMix.failed=true});
 }
 if(currentMix.started&&!incoming.paused&&incoming.readyState>=3){
  currentMix.audible=incoming.currentTime>0;
  const progress=Math.max(0,Math.min(1,incoming.currentTime/Math.max(.01,left+incoming.currentTime)));
  const gain=progress*progress*(3-2*progress);
  incoming.volume=Math.sqrt(gain)*preferredVolume/100;
  audio.volume=Math.sqrt(1-gain)*preferredVolume/100;
 } else audio.volume=preferredVolume/100;
}
if(!window.vibefyNativePlayback){

 for(const event of ['pause','seeking','error','waiting'])onAudio(event,()=>{if(!audio.ended)cancelOverlap()});
 window.addEventListener('vibefy-preferences',cancelOverlap);
}
function beginJuiceAudio(t,paused,position,sourceUrl){const ticket=++directAudioSequence;audioStarted=false;playbackError=false;clearTimeout(playbackTimer);if(embedded.active)embedded.pause();embedded.active=false;if(soundcloud.active)soundcloud.pause();soundcloud.active=false;pendingAudioSeek={id:t.id,position,paused};const src=(sourceUrl&&window.vibefyMobileMedia?.prepared(sourceUrl))||sourceUrl||'https://api.juicevault.xyz/music/stream/'+t.id.slice(3);if(paused)audio.pause();audio.preload='metadata';audio.src=src;if(!paused)audio.play().catch(error=>{if(ticket===directAudioSequence&&current()?.id===t.id&&audio.getAttribute('src')===src)audioPlayFailed(error);});}
const recoveredTracks=new WeakSet(), recoveringTracks=new WeakSet();
const playbackMatches = new Map();
async function resolvePlaybackTrack(track){
  const key=JSON.stringify([track.id,track.title,track.artist,track.duration,track.explicit,track.rejected]);
  const now=Date.now();
  for(const [id,value] of playbackMatches)if(value.until<=now)playbackMatches.delete(id);
  const previous=playbackMatches.get(key);
  if(previous && previous.until>Date.now())return {...await previous.promise};
  const entry={until:Date.now()+15*60*1000,promise:lookupPlaybackTrack(track)};
  playbackMatches.set(key,entry);
  if(playbackMatches.size>128)playbackMatches.delete(playbackMatches.keys().next().value);
  try{return {...await entry.promise};}
  catch(error){if(playbackMatches.get(key)===entry)playbackMatches.delete(key);throw error;}
}
function applyReload(song){
 if(!song.reloadId||song.audioId)return song;
 if(song.id.startsWith('spotify:'))song.spotifyId=song.id.slice(8);
 song.id=song.reloadId;
 return song;
}
const reloading=new Set();
async function reloadSong(list,track,report=false){
 if(reloading.has(list.id))return;
 reloading.add(list.id);
 let sent,session,rejected=[];
 toast(report?'Checking another recording…':'Reloading song…');
 try{
  const activeTrack=report&&playingCollection?.id===list.id?current():null;
  const resolved=activeTrack?.spotifyId&&'spotify:'+activeTrack.spotifyId===track.id&&/^[A-Za-z0-9_-]{11}$/.test(activeTrack.id);
  const previous=resolved?activeTrack.id:track.reloadId||list.youtubeRecordings?.[track.id]||track.id;
  const catalog=!track.audioId&&(/^[A-Za-z0-9_-]{11}$/.test(track.id)||track.id.startsWith('spotify:'));
  if(report){
   const account=window.vibefyYouTube;
   if(!account?.connected)throw Error('Connect Google to report a match. Reload song works locally.');
   if(!catalog||!/^[A-Za-z0-9_-]{11}$/.test(previous))throw Error('Play the song once before reporting.');
   session=account.sessionVersion;
   rejected=[...new Set([previous,...(track.rejected||[])])].slice(0,12);
   sent=account.reportMatch(track,previous,session).then(()=>true,()=>false);
  }
  const found=catalog?await lookupPlaybackTrack(track,true,previous,rejected):track;
  if(report&&(session!==window.vibefyYouTube.sessionVersion||rejected.includes(found.id)))throw Error('No verified alternative yet.');
  const latest=state.collections.find(c=>c.id===list.id);
  const at=latest?.tracks.indexOf(track)??-1;
  if(at<0)throw Error('Playlist changed. Original song kept.');
  const credited=track.artist&&!/^(?:YouTube|Artist unavailable)$/i.test(track.artist);
  const updated={...track,...(report?{rejected}:{}),artist:credited?track.artist:found.artist,artistId:credited?track.artistId:found.artistId,
    album:found.album||track.album,image:found.image&&found.image!=='/assets/icon.png'?found.image:track.image,
    ...(catalog?{reloadId:found.id,alternatives:found.alternatives||[]}:{})};
  const tracks=latest.tracks.slice();tracks[at]=updated;
  window.vibefyWebLibrary.save({...latest,tracks});
  const replacement=applyReload(normalizeTrack(updated));
  lyricRequests.delete(lyricKey(track));lyricRequests.delete(lyricKey(replacement));
  void lyricData(replacement,true).catch(()=>{});
  if(playingCollection?.id===list.id&&!window.vibefyJam?.active){
   const active=current();
   for(let i=0;i<queue.length;i++){
    const item=queue[i];
    if(item.id!==previous&&item.id!==track.id&&(!item.spotifyId||'spotify:'+item.spotifyId!==track.id))continue;
    queue[i]={...replacement};
   }
   if(active!==current())loadCurrent(media.paused,media.currentTime||0);
   else renderQueue(true);
  }
  toast(sent?(await sent?'Reported · Alternative saved':'Alternative saved · Report not sent'):'Song refreshed');
 }catch(error){toast(sent?(await sent?'Reported · ':'Report not sent · ')+error.message:error.message);}
 finally{reloading.delete(list.id);}
}
async function lookupPlaybackTrack(track,refresh=false,previous='',rejected=[]){
  const soundcloudLink=track.id.startsWith('scurl:');
  const url=soundcloudLink?'/api/soundcloud/resolve?url='+encodeURIComponent(track.id.slice(6)):'/api/match';
  const signal=AbortSignal.timeout(25000);
  const metadata={title:track.title,artist:track.artist,duration:track.duration,explicit:track.explicit};
  const started=Date.now();
  if(track.rejected?.length)metadata.rejected=track.rejected;
  if(refresh){if(rejected.length)metadata.rejected=rejected;metadata.refresh=true;if(/^[A-Za-z0-9_-]{11}$/.test(previous))metadata.previous=previous;}
  const request=soundcloudLink?{signal}:{
    method:'POST',headers:{'Content-Type':'application/json'},signal,
    body:JSON.stringify(metadata)
  };
  let response=await fetch(soundcloudLink?url:url+'/v2',request).catch(()=>null);
  if(!soundcloudLink&&(response?.status===404||response?.status===405))response=await fetch(url,request).catch(()=>null);
  if(response?.status===429)throw Error('Recording lookup is busy. Wait a moment, then try again.');
  let data=response?.ok?await response.json().catch(()=>null):null;
  if(!refresh&&!data?.track&&!soundcloudLink&&window.vibefyYouTube?.connected&&(!response||response.ok||response.status>=500)){
    try{
      const candidates=await window.vibefyYouTube.recordingCandidates(track);
      if(candidates.length){
        const fallback=await fetch(url,{...request,signal:AbortSignal.timeout(12000),
          body:JSON.stringify({...metadata,candidates})});
        if(fallback.ok)data=await fallback.json();
      }
    }catch{/* Keep the original result when the account lookup is unavailable. */}
  }
  if(!data)throw Error('Recording lookup is temporarily unavailable. Please try again.');
  window.vibefyMatchTiming={lookupMs:Date.now()-started,serverMs:data.track?.matchMs??null};
  const match=normalizeTrack(data.track);
  if(!match||metadata.rejected?.includes(match.id))throw Error('No matching recording is available for this song.');
  if(refresh)return match;
  if(!soundcloudLink){
    match.spotifyId=track.id.slice(8);
    if(metadata.rejected)match.rejected=metadata.rejected;
    match.title=track.title||match.title;
    if(track.artist&&match.artist?.toLowerCase()!==track.artist.toLowerCase()){
      match.artistId=track.artistId||'';match.channelId='';
    }
    match.artist=track.artist||match.artist;
    match.album=track.album||match.album;
  }
  if(!soundcloudLink&&track.image&&track.image!=='/assets/icon.png')match.image=track.image;
  return match;
}
function loadCurrent(initialPaused=false,initialPosition=0,fromMediaSession=false,lookupMs=0){
 let t=current();cancelOverlap();if(!t)return;
 if(soundcloud.active)soundcloud.stop?.();
window.vibefyDiagnostics?.record('Load');const lookup=++lookupSequence;const timing=window.vibefyPlaybackTiming=initialPaused?null:{started:Date.now(),ticket:lookup,lookupMs};scheduleResumeSave();audio.expectTrack?.(t.id);const catalogUrl=!window.vibefyNativePlayback&&(window.vibefyOfflineUrl?.(t)||window.vibefyAudioCatalog?.mediaUrl(t));const nativeCatalog=window.vibefyNativeInfo?.offlineAudio&&/^[a-f0-9]{64}$/.test(t.audioId||'');if(t.id.startsWith('audio:')&&!catalogUrl&&!nativeCatalog){media.pause();return playbackFailed('The audio catalog is unavailable on this device.');}if(!catalogUrl&&!nativeCatalog&&(t.id.startsWith('spotify:')||t.id.startsWith('scurl:'))){clearTimeout(playbackTimer);directAudioSequence++;audio.pause();embedded.pause();embedded.active=false;soundcloud.pause();soundcloud.active=false;loadedTrackId=null;pendingAudioSeek=null;playbackError=false;$('youtube-frame').hidden=true;$('now-cover').hidden=false;$('playback-status').textContent='Finding this recording…';updateNow();resolvePlaybackTrack(t).then(match=>{if(current()!==t||lookup!==lookupSequence)return;queue[index]=match;loadCurrent(initialPaused,initialPosition,fromMediaSession,timing?Date.now()-timing.started:0);}).catch(error=>{if(current()===t&&lookup===lookupSequence)playbackFailed(error.message);});return;}if(window.vibefyNativePlayback&&(nativeCatalog||/^[A-Za-z0-9_-]{11}$/.test(t.id)||t.id.startsWith('jv:'))){loadedTrackId=t.id;playbackError=false;pendingAudioSeek=null;if(!$('now-panel').contains?.($('lyrics-content')))hideNowPanel();embedded.pause();embedded.active=false;soundcloud.pause();soundcloud.active=false;$('youtube-frame').hidden=true;$('now-cover').hidden=false;$('embed-notice').hidden=true;try{audio.loadQueue(queue,index,initialPaused,initialPosition,false,window.vibefyJam?.following?false:repeat,playOrder());updateNow();renderResults();renderQueue();setTimeout(()=>{if(current()?.id===t.id)probeLyrics(t);},350);}catch(error){playbackFailed(error.message);}return;}const directAudio=!!catalogUrl||t.id.startsWith('jv:');if(directAudio)beginJuiceAudio(t,initialPaused,initialPosition,catalogUrl);else{directAudioSequence++;audioStarted=false;}loadedTrackId=t.id;setTimeout(()=>{if(current()?.id===t.id)probeLyrics(t);},350);if(!$('now-panel').contains?.($('lyrics-content')))hideNowPanel();for(const dialog of document.querySelectorAll('dialog[open]'))if(dialog.id!=='gesture-guide'&&dialog.id!=='now-dialog'&&dialog.id!=='lyrics-dialog'&&!window.vibefyJam?.active)dialog.close();soundcloud.pause();soundcloud.active=false;const scFrame=$('soundcloud-frame');if(scFrame)scFrame.hidden=true;clearTimeout(playbackTimer);playbackError=false;if(!directAudio){audio.pause();audio.removeAttribute('src');audio.load();pendingAudioSeek=null;embedded.pause();}if(t.id.startsWith('sc:')){embedded.active=false;$('now-cover').hidden=false;$('youtube-frame').hidden=true;$('embed-notice').hidden=true;revealPlayback();updateNow();soundcloud.load(t.id,initialPaused,initialPosition).catch(e=>{if(lookup===lookupSequence&&current()===t)playbackFailed(e.message);});return;}if(directAudio){embedded.active=false;$('youtube-frame').hidden=true;$('now-cover').hidden=false;$('embed-notice').hidden=true;revealPlayback();updateNow();$('playback-status').textContent=initialPaused?'Host paused':'Loading audio…';renderResults();renderQueue();return;}if(nativeAudio){embedded.active=false;$('youtube-frame').hidden=true;$('now-cover').hidden=false;$('embed-notice').hidden=true;pendingAudioSeek={id:t.id,position:initialPosition,paused:initialPaused};const ticket=++nativeAudioSequence;audio.preload='metadata';revealPlayback();updateNow();$('playback-status').textContent=initialPaused?'Paused':'Loading audio…';renderResults();renderQueue();window.vibefyMobileAudio.resolve(t.id).then(url=>{if(current()!==t||ticket!==nativeAudioSequence)return;audio.src=url;audio.load();if(!pendingAudioSeek?.paused)audio.play().catch(audioPlayFailed);}).catch(e=>{if(current()===t&&ticket===nativeAudioSequence){pendingAudioSeek=null;playbackFailed(e.message);}});if('mediaSession'in navigator&&typeof MediaMetadata!=='undefined')navigator.mediaSession.metadata=new MediaMetadata({title:t.title,artist:t.artist,album:t.album,artwork:[{src:coverRendition(t.image),sizes:'512x512',type:'image/jpeg'}]});return;}if(useEmbedded){embedded.active=true;$('now-cover').hidden=false;$('youtube-frame').hidden=false;$('embed-notice').hidden=false;revealPlayback();updateNow();$('playback-status').textContent='Loading music…';const order=embedded.loadQueue&&embeddedQueue();prepareNextAudio();const loading=order?embedded.loadQueue(t.id,initialPaused,initialPosition,fromMediaSession,order):embedded.load(t.id,initialPaused,initialPosition,fromMediaSession);loading.catch(e=>{if(current()===t&&embedded.active)playbackFailed(e.message);});renderResults();renderQueue();return;}audio.src='/api/audio/'+encodeURIComponent(t.id);audio.load();updateNow();$('playback-status').textContent='Loading audio…';audio.play().catch(()=>{if(audio.error)playbackFailed();else $('playback-status').textContent='Press Play to start audio.';});playbackTimer=setTimeout(()=>{if(audio.readyState<2){audio.pause();audio.removeAttribute('src');audio.load();playbackFailed('This recording took too long to load. Try another song.');}},30000);if('mediaSession' in navigator&&typeof MediaMetadata!=='undefined'){navigator.mediaSession.metadata=new MediaMetadata({title:t.title,artist:t.artist,album:t.album,artwork:[{src:coverRendition(t.image),sizes:'512x512',type:'image/jpeg'}]});}renderResults();renderQueue();}
function audioPlayFailed(error){if(error?.name==='AbortError')return;if(error?.name==='NotAllowedError'){if(pendingAudioSeek)pendingAudioSeek.paused=true;$('playback-status').textContent='Press Play once to start audio.';updatePlay();return;}playbackFailed('This audio source is unavailable or restricted.');}
function playbackFailed(message='This recording is unavailable from the web player. Try another song.'){
window.vibefyDiagnostics?.record('Unavailable',current()?.id);clearTimeout(playbackTimer);playbackError=true;pendingAudioSeek=null;audio.pause();selectLyricsTrack(null);$('playback-status').textContent=message;toast(message,'error');updatePlay();
 const failed=current(),order=playOrder(),next=order[order.indexOf(index)+1],ticket=lookupSequence;
 if(failed&&next!==undefined&&!window.vibefyJam?.active&&window.vibefyPreferences?.autoNext!==false){
  setTimeout(()=>{if(ticket===lookupSequence&&current()===failed&&playbackError){index=next;loadCurrent();}},0);
 }
}
function syncTransport(){
 const t=current(), jam=window.vibefyJam;
 const position=queueOrder?queueOrder.indexOf(index):index;
 const wraps=repeat&&queue.length>1;
 const phone=phoneLayout();
 const previous=!!t&&!jam?.following&&(!phone||position>0||wraps);
 const next=!!t&&(jam?.following ? jam.sharedControls&&jam.queue?.length>0 : (!phone||position+1<queue.length||wraps));
 for(const id of ['previous','mini-previous'])$(id).disabled=!previous;
 for(const id of ['next','mini-next'])$(id).disabled=!next;
}
function updateNow(){const t=current();selectLyricsTrack(!playbackError&&t&&!/^(spotify|scurl):/.test(t.id)?t:null);$('mini-player').hidden=false;$('mini-player').classList.toggle('empty',!t);$('mini-play').disabled=!t;syncTransport();$('open-now').disabled=!t;if(!t){$('mini-title').textContent='Choose a song';$('mini-artist').textContent='Search music or open a playlist';$('mini-cover').src='/assets/icon.png';$('mini-seek').disabled=true;return;}$('open-source').hidden=!/^[A-Za-z0-9_-]{11}$/.test(t.id);if(!$('open-source').hidden)$('open-source').href='https://www.youtube.com/watch?v='+t.id;for(const name of ['mini','now']){$(name+'-title').textContent=t.title;$(name+'-artist').textContent=t.artist;if(!window.vibefyMobileMedia)displayPlayerCover($(name+'-cover'),name==='now'?coverRendition(t.image):artwork(t.image),artwork(t.image));}window.vibefyMobileMedia?.cover(t.id,artwork(t.image),coverRendition(t.image));if(!window.vibefyNativePlayback&&'mediaSession'in navigator&&typeof MediaMetadata!=='undefined')navigator.mediaSession.metadata=new MediaMetadata({title:t.title,artist:t.artist,album:t.album,artwork:[{src:coverRendition(t.image),sizes:'512x512'}]});updatePlay();}
function showQuality(){
 const label=$('now-quality');
 if(!label)return;
 const t=current(), source=soundcloud.active?'SoundCloud':embedded.active?'YouTube':t?.id?.startsWith('jv:')?'JuiceVault':/^[a-zA-Z0-9_-]{11}$/.test(t?.id||'')?'YouTube':'';
 const format=embedded.active||soundcloud.active?'':window.vibefyNativePlayback?.qualityFor?.(t?.id);
 const value=t?[source,format].filter(Boolean).join(' · '):'';
 label.hidden=!value;
 if(label.textContent!==value)label.textContent=value;
}
document.addEventListener('vibefy-quality',showQuality);
document.addEventListener('vibefy-playback',showQuality);
function updatePlay(){
 const paused=window.vibefyDeviceSync?.remoteTransport()?.paused??media.paused;const id=current()?.id;if(updatePlay.lastId!==id){updatePlay.lastId=id;document.querySelectorAll('.track-row').forEach(row=>row.classList.toggle('current',row.dataset.trackId===id));}document.dispatchEvent(new Event('vibefy-playback'));for(const id of ['mini-play','now-play']){const name=paused?'play-filled':'pause-filled';if($(id).dataset.playbackIcon!==name){window.vibefyUI.setIcon($(id),name);$(id).dataset.playbackIcon=name;}$(id).setAttribute('aria-label',paused?'Play':'Pause');}if(!window.vibefyNativePlayback&&'mediaSession'in navigator)navigator.mediaSession.playbackState=paused||(!embedded.active&&!soundcloud.active&&!audioStarted)?'paused':'playing';}
async function playPause(){if(window.vibefyDeviceSync?.toggle())return;if(window.vibefyNativePlayback&&!window.vibefySoundCloud?.active){try{await audio.waitForState(); }catch(error){toast(error.message);return;}}if(!current())return;if(!window.vibefyJam?.following&&(playbackError||/^(spotify|scurl):/.test(current().id))){loadCurrent();return;}if(window.vibefyJam?.following){if(!window.vibefyJam.setPlaying(current().id,media.paused))return toast('Shared playback is unavailable.');if(media.paused)media.play().catch(()=>{$('playback-status').textContent='Press Play once to join the music.';});else media.pause();updatePlay();return;}if(soundcloud.active){revealPlayback();if(soundcloud.paused)soundcloud.play();else soundcloud.pause();return;}if(embedded.active){revealPlayback();if(embedded.paused)embedded.play();else embedded.pause();return;}if(nativeAudio&&pendingAudioSeek&&!audio.getAttribute('src')){pendingAudioSeek.paused=!pendingAudioSeek.paused;$('playback-status').textContent=pendingAudioSeek.paused?'Paused':'Loading audio…';updatePlay();return;}if(media.paused){if(!audio.getAttribute('src')){const position=resumePosition;resumePosition=0;loadCurrent(false,position);}else media.play().catch(audioPlayFailed);}else media.pause();}
function smartPicks(queue,collections,mixes,likes){
 const key=s=>String(s||'').trim().toLowerCase();
 const credit=t=>key(t.artist)+'|'+key(t.title);
 const ids=new Set(queue.map(t=>t.id)), songs=new Set(queue.map(credit));
 const artists=new Set(queue.slice(-30).map(t=>key(t.artist)).filter(Boolean));
 const original=new Set(ids), ranked=[];
 for(const list of [...mixes,...collections,{tracks:likes}]){
  if(list.hidden||!list.tracks?.length)continue;
  const shared=list.tracks.some(t=>original.has(t.id)||artists.has(key(t.artist)));
  if(!shared)continue;
  for(const t of list.tracks){
   if(!t.id||ids.has(t.id)||songs.has(credit(t))||t.id.startsWith('jv:'))continue;
   const related=artists.has(key(t.artist));
   if(list.tracks===likes&&!related)continue;
   ranked.push({t,score:(related?2:0)+(list.mix?1:0)});
   ids.add(t.id);songs.add(credit(t));
   if(ranked.length>=256)break;
  }
  if(ranked.length>=256)break;
 }
 const used=new Set(), picks=[], rest=[];
 for(const {t} of ranked.sort((a,b)=>b.score-a.score)){
  const artist=key(t.artist);
  (used.has(artist)?rest:picks).push(t);
  used.add(artist);
 }
 return withLibraryArt(picks.concat(rest).slice(0,12),collections,likes,mixes);
}
function withLibraryArt(selected,collections,likes,mixes=[]){
 const credit=t=>[t.artist,t.title].map(s=>String(s||'').trim().toLowerCase()).join('|');
 const missing=new Set(selected.filter(t=>!t.image||artwork(t.image)==='/assets/icon.png'));
 if(!missing.size)return selected;
 const idsNeeded=new Set([...missing].map(t=>t.id)),credits=new Set([...missing].filter(t=>t.artist).map(credit));
 const byId=new Map(),byCredit=new Map();
 for(const list of [...collections,{tracks:likes},...mixes]){
  if(list.hidden)continue;
  for(const t of list.tracks||[]){
   if(!t.image||(!idsNeeded.has(t.id)&&!credits.has(credit(t)))||artwork(t.image)==='/assets/icon.png')continue;
   byId.set(t.id,t.image);byCredit.set(credit(t),t.image);
  }
 }
 return selected.map(t=>missing.has(t)?{...t,image:byId.get(t.id)||byCredit.get(credit(t))||t.image}:t);
}
function continueSmartQueue(){
 if(window.vibefyPreferences?.smartQueue===false||window.vibefyPreferences?.autoNext===false||
    window.vibefyJam?.active||window.vibefyDeviceSync?.active?.()||
    playingCollection?.id==='vibefy:smart-queue'||current()?.id.startsWith('jv:'))return false;
 const tracks=smartPicks(queue,state.collections,window.vibefyTaste?.mixes?.()||[],state.likes).map(normalizeTrack).filter(Boolean);
 if(!tracks.length)return false;
 start(tracks,0,{id:'vibefy:smart-queue',title:'Smart Queue'});
 return true;
}
function advance(delta=1,fromMediaSession=false,skipBack=false,nativeEnded=false,transition=null,natural=false){if(window.vibefyDeviceSync?.command(delta>0?'next':'previous'))return;if(window.vibefyJam?.following){if(delta>0)toast(window.vibefyJam.playQueue(0)?'Starting the next shared song…':'The shared queue is empty or unavailable.');return;}if(!queue.length)return;const nativeOrder=playOrder(), destination=nativeOrder.indexOf(index)+delta;const nativeIndex=repeat?nativeOrder[(destination+nativeOrder.length)%nativeOrder.length]:nativeOrder[destination];if(!nativeEnded&&window.vibefyNativePlayback&&!window.vibefySoundCloud?.active&&loadedTrackId===current()?.id&&audio.canMoveTo?.(nativeIndex)){if(delta>0)audio.next();else audio.previous();return;}if(delta<0&&!fromMediaSession&&!skipBack&&media.currentTime>3){seekTo(0);return;}if(embedded.move?.(delta))return;const order=playOrder(), next=order.indexOf(index)+delta;if((next>=order.length||next<0)&&!repeat){if(natural&&delta>0&&continueSmartQueue())return;media.pause();updatePlay();return;}index=order[(next+order.length)%order.length];if(natural&&transition?.next===current()&&keepOverlap(current())){
 ++lookupSequence;++directAudioSequence;pendingAudioSeek=null;playbackError=false;audioStarted=true;
 clearTimeout(playbackTimer);$('playback-status').textContent='';
 scheduleResumeSave();updateNow();renderResults();renderQueue();updatePosition();updatePlay();prepareNextAudio();
 return;
}
loadCurrent(false,transition?.next===current()?transition.position:0,fromMediaSession);}
function addQueue(t,recordings){t=playbackCopy(t,recordings);if(window.vibefyDeviceSync?.command('add',{track:t}))return;if(window.vibefyJam?.following){return toast(window.vibefyJam.add(t)?"Song sent to the Jam host":"Jam is reconnecting. Try again.");}if(queue.length>=10000)return toast('The queue is full.');queue.push(t);queueOrder?.push(queue.length-1);if(index<0){index=0;loadCurrent();}else refreshEmbeddedQueue();renderQueue();toast('Added to queue');}
function renderQueue(force=false,syncNative=true){syncTransport();if(syncNative&&window.vibefyNativePlayback&&!window.vibefySoundCloud?.active&&loadedTrackId===current()?.id&&!window.vibefyJam?.following)audio.syncQueue(queue,index,false,repeat,playOrder());const visible=force||$('queue-tracks').getClientRects().length>0;if(window.vibefyJam?.following){if(!visible)return;renderTracks($('queue-tracks'),window.vibefyJam.queue||[],i=>toast(window.vibefyJam.playQueue(i)?'Starting this song for everyone…':'The shared queue changed. Try again.'),()=>toast('Only the host can remove queued songs.'));return;}if(!visible)return;const order=playOrder(), base=order.indexOf(index)+1;const upcoming=order.slice(base);renderTracks($('queue-tracks'),upcoming.map(i=>queue[i]),i=>{if(phoneLayout())closeInlinePanels();if(window.vibefyDeviceSync?.command('select',{index:upcoming[i]}))return;index=upcoming[i];loadCurrent();},i=>{const removed=upcoming[i];if(window.vibefyDeviceSync?.command('remove',{index:removed}))return;queue.splice(removed,1);if(removed<index)index--;if(queueOrder)queueOrder=queueOrder.filter(n=>n!==removed).map(n=>n>removed?n-1:n);refreshEmbeddedQueue();scheduleResumeSave();renderQueue();
 });
 if(!window.vibefyJam?.active)enableQueueDragging($('queue-tracks'),base);
}

function enableQueueDragging(list,base,movePlaylist=null,startRow=0){
 const rows=movePlaylist?list.getElementsByClassName('track-row'):list.querySelectorAll('.track-row');
 if(rows.length<2)return;
 let drag=null;
 function move(from,to,keyboard=false){
  if(movePlaylist){
   const focused=document.activeElement;
   movePlaylist(from,to).then(ok=>{
    if(ok&&keyboard&&!focused.isConnected)list.querySelectorAll('.queue-handle')[to]?.focus();
   });
   return;
  }
  const top=list.scrollTop;
  moveUpcoming(base+from,base+to);
  list.scrollTop=top;
  if(keyboard)list.querySelectorAll('.queue-handle')[to]?.focus({preventScroll:true});
 }
 function clear(){
  if(!drag)return;
  cancelAnimationFrame(drag.frame);
  rows[drag.from]?.classList.remove('queue-dragging');
  rows[drag.to]?.classList.remove('queue-insert-above','queue-insert-below');
  drag=null;
 }
 function point(y){
  let low=0,high=rows.length-1;
  while(low<high){
   const mid=(low+high)>>1,box=rows[mid].getBoundingClientRect();
   if(y<box.bottom)high=mid;else low=mid+1;
  }
  return low;
 }
 function update(){
  if(!drag||!rows[drag.from].isConnected){clear();return;}
  const scroller=drag.scroller;
  const box=scroller===document.scrollingElement?{top:0,bottom:innerHeight}:scroller.getBoundingClientRect();
  const top=Math.max(0,box.top),bottom=Math.min(innerHeight,box.bottom);
  if(drag.y<top+(movePlaylist?80:32))scroller.scrollTop-=10;
  else if(drag.y>bottom-(movePlaylist?135:32))scroller.scrollTop+=10;
  const target=point(drag.y);
  if(target!==drag.to){
   rows[drag.to].classList.remove('queue-insert-above','queue-insert-below');
   drag.to=target;
   if(target!==drag.from)rows[target].classList.add(target<drag.from?'queue-insert-above':'queue-insert-below');
  }
  drag.frame=requestAnimationFrame(update);
 }
 for(let from=startRow;from<rows.length;from++){
  const row=rows[from];
  const handle=icon('Reorder '+row.querySelector('strong').textContent,'grip-vertical',()=>{},'queue-handle');
  handle.title='Drag to reorder · Arrow keys while focused';
  handle.onpointerdown=e=>{
   if(e.button!==0||drag||window.vibefyJam?.active)return;
   handle.setPointerCapture(e.pointerId);
   let scroller=list;
   if(movePlaylist){
    while(scroller&&!/^(auto|scroll)$/.test(getComputedStyle(scroller).overflowY))scroller=scroller.parentElement;
    scroller ||= document.scrollingElement;
   }
   drag={from,to:from,y:e.clientY,start:e.clientY,pointer:e.pointerId,scroller};
  };
  handle.onpointermove=e=>{
   if(drag?.pointer!==e.pointerId)return;
   drag.y=e.clientY;
   if(drag.frame===undefined&&Math.abs(drag.y-drag.start)>5){
    row.classList.add('queue-dragging');update();
   }
  };
  handle.onpointerup=e=>{
   if(drag?.pointer!==e.pointerId)return;
   const to=drag.frame===undefined?from:point(e.clientY);
   clear();
   if(to!==from)move(from,to);
  };
  handle.onpointercancel=handle.onlostpointercapture=clear;
  handle.onkeydown=e=>{
   if(!['ArrowUp','ArrowDown'].includes(e.key))return;
   e.preventDefault();
   const to=from+(e.key==='ArrowUp'?-1:1);
   if(to<0||to>=rows.length)return;
   move(from,to,true);
  };
  if(movePlaylist)row.prepend(handle);else row.append(handle);
 }
}

for(const id of ['mini-play','now-play'])$(id).onclick=playPause;for(const id of ['mini-next','next'])$(id).onclick=()=>{window.vibefyTaste?.skip();advance()};$('previous').onclick=()=>advance(-1,false,phoneLayout());$('mini-previous').onclick=()=>advance(-1,false,phoneLayout());$('mini-expand').onclick=()=>openDialog('now');$('open-now').onclick=event=>{
 const t=current();
 if(event.target===$('mini-artist')&&t&&(t.artistId||/^[A-Za-z0-9_-]{11}$/.test(t.id))){
  document.dispatchEvent(new CustomEvent('vibefy-open-artist',{detail:{id:t.artistId,videoId:t.id,name:t.artist}}));
 }else openDialog('now');
};$('now-add').onclick=()=>{if(current()&&!window.vibefyJam?.active)document.dispatchEvent(new CustomEvent('vibefy-song-options',{detail:current()}));};$('clear-queue').onclick=clearUpcoming;$('shuffle').onclick=()=>{const order=queue.map((_,i)=>i);if(!shuffle){for(let i=order.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[order[i],order[j]]=[order[j],order[i]];}}if(window.vibefyDeviceSync?.command('modes',{shuffle:!shuffle,repeat,order}))return;shuffle=!shuffle;resetQueueOrder();$('shuffle').setAttribute('aria-pressed',shuffle);audio.modes?.(false,repeat);refreshEmbeddedQueue();renderQueue();};$('repeat').onclick=()=>{if(window.vibefyDeviceSync?.command('modes',{shuffle,repeat:!repeat,order:playOrder()}))return;repeat=!repeat;$('repeat').setAttribute('aria-pressed',repeat);audio.modes?.(false,repeat);embedded.setRepeat?.(repeat);};
const nativePreparation=new WeakSet();
function preloadDepth(connection){
 if(connection?.saveData)return 0;
 if(['slow-2g','2g'].includes(connection?.effectiveType))return 1;
 return connection?.effectiveType==='4g' && connection.downlink>=8 ? 3 : 2;
}
async function prepareNativeUpcoming(){
 if(window.vibefyJam?.active||navigator.connection?.saveData||window.vibefyPreferences?.autoNext===false)return;
 const preparing=queue;
 const order=playOrder(),at=order.indexOf(index);
 if(at<0)return;
 const pending=order.slice(at+1,at+1+preloadDepth(navigator.connection)).filter(n=>/^(spotify|scurl):/.test(queue[n]?.id)&&!audio.canMoveTo(n));
 await Promise.allSettled(pending.map(async n=>{
  const original=preparing[n];
  if(nativePreparation.has(original))return;
  nativePreparation.add(original);
  try{
   const match=await resolvePlaybackTrack(original);
   if(queue!==preparing||n===index||queue[n]!==original||window.vibefyJam?.active)return;
   queue[n]=match;
   if(loadedTrackId===current()?.id)renderQueue();
  }finally{nativePreparation.delete(original);}
 }));
}
function prepareNextAudio(){
 if(window.vibefyNativePlayback){void prepareNativeUpcoming();return;}
 const mobile=window.vibefyMobileMedia;
 if(!mobile?.ios&&!window.vibefyNativePlayback)return;
 const urls=[];
 if(!window.vibefyJam?.active && window.vibefyPreferences?.autoNext!==false){
  const order=playOrder(),at=order.indexOf(index);
  for(const n of order.slice(at+1,at+1+preloadDepth(navigator.connection))){
   const t=queue[n],url=window.vibefyAudioCatalog?.mediaUrl(t);
   if(url && !window.vibefyOfflineUrl?.(t))urls.push(url);
   if(/^(spotify|scurl):/.test(t.id) && !url && !document.hidden && !navigator.connection?.saveData){
    const preparing=queue;
    resolvePlaybackTrack(t).then(match=>{
     if(queue!==preparing||queue[n]!==t||n===index)return;
     queue[n]=match;
     if(window.vibefyNativePlayback&&loadedTrackId===current()?.id&&!audio.canMoveTo(n))renderQueue();
    }).catch(()=>{});
   }
  }
 }
 mobile?.warm(urls);
}
for(const [event,code] of [['playing','Playing'],['pause','Paused'],['waiting','Buffering'],['ended','Ended']])onAudio(event,()=>window.vibefyDiagnostics?.record(code));
onAudio('playing',()=>{const timing=window.vibefyPlaybackTiming;if(timing?.ticket===lookupSequence&&timing.readyMs==null&&!embedded.active&&!soundcloud.active){timing.readyMs=Date.now()-timing.started;}prepareNextAudio();audioStarted=true;clearTimeout(playbackTimer);$('playback-status').textContent='';updatePlay();});onAudio('pause',()=>{audioStarted=false;if(window.vibefyNativePlayback)scheduleResumeSave();updatePlay();});onAudio('ended',()=>{const transition=overlap&&!overlap.failed?{next:overlap.next,position:overlap.incoming.currentTime}:null;const previousOverlap=overlap;try{if(window.vibefyPreferences?.autoNext!==false&&(!window.vibefyNativePlayback||!window.vibefyJam?.following))advance(1,true,false,!!window.vibefyNativePlayback,transition,true);else updatePlay();}finally{if(previousOverlap&&previousOverlap===overlap)cancelOverlap();}});onAudio('error',()=>{if(!audio.getAttribute('src')||embedded.active||soundcloud.active)return;if(window.vibefyNativePlayback){window.vibefyDiagnostics?.record('Native error',current()?.id);$('playback-status').textContent='This recording is unavailable.';updatePlay();return;}playbackFailed();});onAudio('waiting',()=>{audioStarted=false;$('playback-status').textContent='Buffering…';updatePlay();});onAudio('loadedmetadata',()=>{$('duration').textContent=time(media.duration);$('seek').max=Number.isFinite(media.duration)?media.duration:100;if(pendingAudioSeek?.id===current()?.id&&!embedded.active&&!soundcloud.active){const pending=pendingAudioSeek;pendingAudioSeek=null;if(pending.position>0)audio.currentTime=Math.max(0,Math.min(audio.duration||86400,pending.position));if(pending.paused)audio.pause();else if(audio.paused)audio.play().catch(audioPlayFailed);}});
let seekingSlider=false,optimisticSeek=null;
function shownPosition(){const pending=window.vibefyDeviceSync?.seekPreview?.();if(pending!==null&&pending!==undefined)return pending;const remote=window.vibefyDeviceSync?.remoteTransport();if(remote)return remote.position;if(pendingAudioSeek&&pendingAudioSeek.id===current()?.id&&!embedded.active&&!soundcloud.active)return pendingAudioSeek.position;const actual=media.currentTime;if(optimisticSeek&&optimisticSeek.id===current()?.id&&Date.now()-optimisticSeek.at<2000){const expected=optimisticSeek.position+(media.paused?0:(Date.now()-optimisticSeek.at)/1000);if(Math.abs(actual-expected)>.35)return expected;}optimisticSeek=null;return actual;}
// Lines are sorted once when loaded. Normal playback stays on the current line,
// while seeks find the last timestamp at or before the new position.
function lyricIndex(lines,position,current){
 if(current>=0 && lines[current].at<=position && (current+1===lines.length || lines[current+1].at>position))return current;
 let lo=0,hi=lines.length;
 while(lo<hi){const mid=(lo+hi)>>>1;if(lines[mid].at<=position)lo=mid+1;else hi=mid;}
 return lo-1;
}
function updatePosition(){
 const track=current(),clock=media.currentTime;
 window.vibefyTaste?.record(track,index,clock,media.paused||playbackError,media.duration);
 window.vibefyListen?.(track,playingCollection,clock,media.paused||playbackError,index);
 if(document.hidden && window.vibefyNativePlayback)return;
 const remote=window.vibefyDeviceSync?.remoteTransport();
 const reported=remote ? track?.duration : media.duration,duration=Number.isFinite(reported)&&reported>0?reported:(track?.duration||0);
 if(!remote && window.vibefyDeviceSync?.isOutput?.() && track && track.id===loadedTrackId && !pendingAudioSeek && !playbackError &&
    !media.paused && clock>0 && !seekingSlider && !window.vibefyNativePlayback){
  window.vibefyDeviceSync?.reportBrowserClock?.(index,track.id,reported,clock);
 }
 const seek=$('seek'),mini=$('mini-seek');
 const position=seekingSlider?Number(seek.value):shownPosition();
 const elapsed=time(position),total=time(duration),fraction=duration?position/duration:0;
 for(const [id,value] of [['position',elapsed],['mini-position',elapsed],['duration',total],['mini-duration',total]]){
  const label=$(id);if(label.textContent!==value)label.textContent=value;
 }
 for(const slider of [seek,mini]){
  if(Number(slider.max)!==(duration||100))slider.max=duration||100;
  if(!seekingSlider)slider.value=position;
  slider.style?.setProperty('--progress',Math.max(0,Math.min(100,fraction*100))+'%');
 }
 $('mini-progress').value=fraction;
 mini.disabled=!duration;
 if(lyricLines.length){
  const next=lyricIndex(lyricLines,position+lyricOffset,activeLyric);
  if(next!==activeLyric){
   const rows=$('lyrics-content').children;
   const previous=rows[activeLyric],line=rows[next];activeLyric=next;
   previous?.classList.remove('current');previous?.removeAttribute('aria-current');
   if(line){
    line.classList.add('current');line.setAttribute('aria-current','true');
    if(Date.now()>lyricScrollUntil&&!document.hidden&&($('lyrics-dialog').open||!$('now-panel').hidden))
     line.scrollIntoView({block:'center',behavior:window.vibefyPreferences?.reducedMotion?'instant':'smooth'});
   }
  }
 }
 if(!window.vibefyNativePlayback&&navigator.mediaSession?.setPositionState&&duration>0)
  try{navigator.mediaSession.setPositionState({duration,playbackRate:1,position:Math.min(position,duration)});}catch{}
 document.dispatchEvent(new Event('vibefy-playback'));
}
onAudio('timeupdate',updatePosition);
if(!window.vibefyNativePlayback) onAudio('timeupdate',()=>{if(!overlap&&window.vibefyPreferences?.crossfade)blendNext()});
// Only native HTML audio exposes a reliable clock here. Leave device and Jam
// ownership, OS audio focus and embedded-player permissions untouched.
if(!window.vibefyNativePlayback){
 let check, retried=-1;
 const stopCheck=()=>clearTimeout(check);
 function watchAudio(){
  stopCheck();
  const ticket=lookupSequence, t=current(), at=audio.currentTime;
  if(!t||audio.paused||audio.ended||embedded.active||soundcloud.active)return;
  check=setTimeout(()=>{
   if(ticket!==lookupSequence||current()!==t||audio.paused||audio.ended||embedded.active||soundcloud.active)return;
   if(document.hidden||audio.seeking||audio.currentTime!==at||navigator.onLine===false||
      window.vibefyJam?.active||window.vibefyDeviceSync?.active())return watchAudio();
   if(retried===ticket)return playbackFailed('Playback stopped responding.');
   retried=ticket;
   window.vibefyDiagnostics?.record('Buffering',t.id);
   pendingAudioSeek={id:t.id,position:at,paused:false};
   audio.load();
   watchAudio();
  },20000);
 }
 for(const event of ['playing','waiting','seeked'])onAudio(event,watchAudio);
 onAudio('ended',()=>{if(!audio.ended)queueMicrotask(watchAudio)});
 for(const event of ['pause','ended','error'])onAudio(event,stopCheck);
}
function seekTo(seconds){
 if(window.vibefyDeviceSync?.command('seek',{position:seconds})){updatePosition();return;}
  const track = current();
  if (!Number.isFinite(seconds) || !track) return;
  const streamDuration = media.duration;
  const duration = Number.isFinite(streamDuration) && streamDuration > 0 ? streamDuration : track.duration;
  seconds = Math.max(0, Math.min(duration > 0 ? duration : 86400, seconds));
  if (window.vibefyJam?.following && !window.vibefyJam.seek(track.id, seconds)) return toast('Shared seeking is unavailable.');
  optimisticSeek = {id: track.id, position: seconds, at: Date.now()};
  if (pendingAudioSeek?.id === track.id) pendingAudioSeek.position = seconds;
  else if (embedded.active || streamDuration > 0) media.currentTime = seconds;
  updatePosition();
  window.vibefyJam?.changed?.();
}
for(const id of ['seek','mini-seek']){$(id).oninput=()=>{seekingSlider=true;const value=Number($(id).value);$('position').textContent=$('mini-position').textContent=time(value);if(id==='seek')$('mini-seek').value=value;else $('seek').value=value;const duration=Number($(id).max);$('mini-progress').value=duration?value/duration:0;for(const name of ['seek','mini-seek'])$(name).style?.setProperty('--progress',Math.max(0,Math.min(100,duration?value/duration*100:0))+'%');document.dispatchEvent(new Event('vibefy-playback'));};$(id).onchange=()=>{seekingSlider=false;seekTo(Number($(id).value));};$(id).addEventListener('pointercancel',()=>{seekingSlider=false;updatePosition();});$(id).addEventListener('blur',()=>{if(seekingSlider){seekingSlider=false;updatePosition();}});}
function registerMediaSessionActions(){
  const session = navigator.mediaSession;
  if (window.vibefyNativePlayback || !session) return;
  const seekRelative = (direction, details) => {
    const offset = Number.isFinite(details.seekOffset) && details.seekOffset > 0 ? details.seekOffset : 10;
    seekTo(shownPosition() + direction * offset);
  };
  const handlers = {
    play: () => { if (media.paused) playPause(); },
    pause: () => {
      if (window.vibefyDeviceSync?.command('pause') || !current()) return;
      if (window.vibefyJam?.following) {
        if (!media.paused) playPause();
      } else {
        media.pause();
        updatePlay();
      }
    },
    stop: () => handlers.pause(),
    previoustrack: () => advance(-1, true),
    nexttrack: () => {window.vibefyTaste?.skip();advance(1,true)},
    seekbackward: (details = {}) => seekRelative(-1, details),
    seekforward: (details = {}) => seekRelative(1, details),
    seekto: (details = {}) => {
      if (Number.isFinite(details.seekTime)) seekTo(details.seekTime);
    }
  };
  for (const [action, handler] of Object.entries(handlers)) {
    try { session.setActionHandler(action, handler); } catch { /* Some browsers omit individual actions. */ }
  }
}
registerMediaSessionActions();
const lyricRequests=new Map();
function lyricKey(t){return JSON.stringify([t.id,t.title,t.artist,t.duration||0]);}
function lyricData(t,refresh=false){
 const key=lyricKey(t),held=lyricRequests.get(key);
 if(held&&held.until>Date.now())return held.promise;
 const params=new URLSearchParams({title:t.title,artist:t.artist,id:/^[A-Za-z0-9_-]{11}$/.test(t.id)?t.id:'',duration:Math.round(t.duration||0)});
 if(refresh)params.set("refresh","true");
 const entry={until:Date.now()+120000};
 entry.promise=fetch('/api/lyrics?'+params,{signal:AbortSignal.timeout(20000)}).then(async r=>{
  const data=await r.json();if(!r.ok)throw Error(data.detail||'Lyrics unavailable.');
  entry.data=data;return data;
 }).catch(error=>{if(lyricRequests.get(key)===entry)lyricRequests.delete(key);throw error;});
 lyricRequests.set(key,entry);while(lyricRequests.size>48)lyricRequests.delete(lyricRequests.keys().next().value);return entry.promise;
}
async function probeLyrics(t){
 if(lyricsTrack!==t)return;
 try{
  const data=await lyricData(t);
  if(lyricsTrack!==t)return;
  const missing=data.complete!==false&&!String(data.plain||'').trim()&&!String(data.synced||'').trim();
  for(const b of document.querySelectorAll('[data-dialog="lyrics"]'))b.hidden=missing;
 }catch{/* A transport failure does not establish missing lyrics. */}
}
function selectLyricsTrack(t){
 if(lyricsTrack===t)return;
 lyricsTrack=t;renderedLyrics=null;lyricSequence++;lyricLines=[];activeLyric=-1;lyricScrollUntil=0;$('lyrics-follow').hidden=true;
 $('lyrics-title').textContent=t?.title||'Lyrics';$('lyrics-artist').textContent=t?.artist||'';$('lyrics-art').src=artwork(t?.image);
 $('lyric-provider').textContent='';
 const content=$('lyrics-content');
 if(t)content.replaceChildren();else content.replaceChildren(text('p','Lyrics are unavailable for this recording.','lyrics-state'));
 for(const b of document.querySelectorAll('[data-dialog="lyrics"]'))b.hidden=!t;
 if(t&&($('lyrics-dialog').open||$('now-panel').contains($('lyrics-content'))))loadLyrics();
}
async function loadLyrics(){
 const t=lyricsTrack;
 if(!t||t===renderedLyrics)return;
 const seq=++lyricSequence,entry=lyricRequests.get(lyricKey(t));
 const cached=entry&&entry.until>Date.now()?entry.data:null;
 if(!cached)$('lyrics-content').replaceChildren(text('p','Finding lyrics…','lyrics-state'));
 try{const data=cached||await lyricData(t);if(seq!==lyricSequence||lyricsTrack!==t||current()!==t)return;
 renderedLyrics=t;
 $('lyric-provider').textContent=data.source||'';const content=$('lyrics-content');content.replaceChildren();
 if(data.synced){for(const line of data.synced.split('\n')){const m=line.match(/^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/);if(m)lyricLines.push({at:Number(m[1])*60+Number(m[2]),text:m[3]});}
 lyricLines.sort((a,b)=>a.at-b.at);
 for(const line of lyricLines){const b=text('button',line.text||'♪','lyric-line');b.title='Jump to this line';b.onclick=()=>seekTo(line.at-lyricOffset);content.append(b);}updatePosition();}
 else{for(const line of String(data.plain||'Lyrics are unavailable for this recording.').split('\n'))content.append(text('p',line||' ','lyric-plain'));}
 }catch(e){if(seq===lyricSequence&&lyricsTrack===t&&current()===t){$('lyric-provider').textContent='';$('lyrics-content').replaceChildren(text('p',e.message,'lyrics-state'));}}
}
function pauseLyricFollow(){
 if(!lyricLines.length)return;
 lyricScrollUntil=Infinity;
 $('lyrics-follow').hidden=false;
}
for(const event of ['wheel','touchmove'])$('lyrics-content').addEventListener(event,pauseLyricFollow,{passive:true});
$('lyrics-content').addEventListener('keydown',e=>{if(['PageDown','PageUp','ArrowDown','ArrowUp','Home','End'].includes(e.key))pauseLyricFollow();});
$('lyrics-content').addEventListener('pointerdown',e=>{if(e.target===$('lyrics-content'))pauseLyricFollow();});
$('lyrics-follow').onclick=()=>{
 lyricScrollUntil=0;$('lyrics-follow').hidden=true;
 const line=lyricIndex(lyricLines,shownPosition()+lyricOffset,activeLyric);
 $('lyrics-content').children[Math.max(0,line)]?.scrollIntoView({block:'center',behavior:'instant'});
};
$('lyric-offset').oninput=()=>{lyricOffset=Number($('lyric-offset').value);$('offset-label').textContent=lyricOffset+'s';};
const frequencies=['60 Hz','230 Hz','910 Hz','3.6 kHz','14 kHz'];frequencies.forEach((freq,i)=>{const label=document.createElement('label');label.className='eq-band';const input=document.createElement('input');input.type='range';input.min=-12;input.max=12;input.step=1;input.value=state.eq[i];input.setAttribute('aria-label',freq);const output=text('output',state.eq[i]+' dB');input.oninput=()=>{state.eq[i]=Number(input.value);output.textContent=input.value+' dB';applyEq();persist();};label.append(text('span',freq),input,output);$('eq-bands').append(label);});$('eq-enabled').checked=state.eqEnabled;$('eq-enabled').onchange=()=>{state.eqEnabled=$('eq-enabled').checked;applyEq();persist();};$('eq-reset').onclick=()=>{state.eq=[0,0,0,0,0];document.querySelectorAll('.eq-band').forEach(label=>{label.querySelector('input').value=0;label.querySelector('output').textContent='0 dB';});applyEq();persist();};
$('export-library').onclick=()=>{const uri=URL.createObjectURL(new Blob([JSON.stringify(state,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=uri;a.download='vibefy-library.json';a.click();setTimeout(()=>URL.revokeObjectURL(uri),1000);};
$('restore-library').onchange=async e=>{const file=e.target.files[0];if(!file)return;try{if(file.size>8*1024*1024)throw Error('This backup is too large.');const clean=normalizeLibrary(JSON.parse(await file.text()));const existing=new Set(state.collections.map(c=>c.id)),merged=[...state.collections,...clean.collections.filter(c=>!existing.has(c.id))],likes=[...state.likes,...clean.likes.filter(t=>!state.likes.some(x=>x.id===t.id))];if(merged.length>100||likes.length>10000)throw Error('This backup would exceed the library limit. Your existing library is unchanged.');state.collections=merged;state.likes=likes;persist();renderCollections();renderCollection();toast('Playlists restored. Existing playlists were preserved.');}catch(error){toast(error.message);}finally{e.target.value='';}};
renderCollections();renderCollection();if('serviceWorker'in navigator)navigator.serviceWorker.register('/sw.js').catch(()=>{});

embedded.onTrack=next=>{
  const song=queue[next];
  if(!song||index===next)return;
  index=next;
  loadedTrackId=song.id;
  playbackError=false;
  optimisticSeek=null;
  scheduleResumeSave();
  updateNow();
  renderQueue();
  prepareNextAudio();
  probeLyrics(song);
};
window.addEventListener('pagehide',()=>{if(pendingResumeSave!==undefined)rememberPlayingQueue();});
window.addEventListener('vibefy-preferences',()=>{
  if(window.vibefyPreferences?.autoNext===false)refreshEmbeddedQueue();
});
embedded.onUpdate=()=>{if(embedded.active){
 const timing=window.vibefyPlaybackTiming;
 if(timing?.ticket===lookupSequence&&timing.readyMs==null&&!embedded.paused&&media.currentTime>0){
  timing.readyMs=Date.now()-timing.started;
 }
 $('duration').textContent=time(media.duration);$('seek').max=media.duration||100;if(media.duration>0&&!playbackError)$('playback-status').textContent=embedded.paused?'Paused':'';updatePlay();updatePosition();}};
embedded.onBlocked=()=>{$('playback-status').textContent='Tap Play to start playback in this device.';updatePlay();};
embedded.onEnded=()=>{if(window.vibefyPreferences?.autoNext!==false)advance(1,true,false,false,null,true);else updatePlay();};embedded.onError=async message=>{
 const t=current(), ticket=lookupSequence, slot=index, list=queue;
 if(recoveringTracks.has(t))return;
 if(!t?.spotifyId||!embedded.active||window.vibefyJam?.active||window.vibefyDeviceSync?.active()||
    message?.includes('verify')||recoveredTracks.has(t))return playbackFailed(message);
 recoveringTracks.add(t);
 recoveredTracks.add(t);
 const position=Number(media.currentTime)||0;
 const valid=()=>ticket===lookupSequence&&list===queue&&index===slot&&current()===t&&embedded.active;
 try{
  const blocked=[...new Set([t.id,...(t.rejected||[])])].slice(0,12);
  const reserves=(t.alternatives||[]).filter(id=>/^[A-Za-z0-9_-]{11}$/.test(id)&&!blocked.includes(id));
  const alternative=reserves.length?{id:reserves[0],alternatives:reserves.slice(1)}:
    await lookupPlaybackTrack(t,true,t.id,blocked);
  if(!valid())return;
  if(window.vibefyJam?.active||window.vibefyDeviceSync?.active()||alternative.id===t.id)return playbackFailed(message);
  const replacement={...t,id:alternative.id,alternatives:alternative.alternatives||[]};
  if(!reserves.length||!replacement.alternatives.length)recoveredTracks.add(replacement);
  queue[index]=replacement;
  loadCurrent(!embedded.wantsPlayback,position);
 }catch{if(valid())playbackFailed(message);}
 finally{recoveringTracks.delete(t);}
};
document.addEventListener('visibilitychange', () => {
  if (!document.hidden && current()) {
    updatePlay();
    updatePosition();
  }
});
$('now-dialog').addEventListener('close',()=>{if(embedded.active&&!phoneLayout()&&!window.vibefyJam?.active)embedded.pause();});
for(const name of ['lyrics','queue','equalizer','jam'])$(name+'-dialog').addEventListener('close',()=>{if(embedded.active&&!phoneLayout()&&!window.vibefyJam?.active)openDialog('now');});

let progressSample;
function checkEmbeddedProgress(now){
 if(document.hidden||!embedded.active||!embedded.wantsPlayback||embedded.paused||
    navigator.onLine===false||window.vibefyJam?.active||window.vibefyDeviceSync?.active()){
  progressSample=null;
  return;
 }
 const song=current(), at=embedded.currentTime;
 if(!song||song!==progressSample?.song||progressSample?.at!==at||now-progressSample.last>2500){
  progressSample={song,at,start:now,last:now};
  return;
 }
 progressSample.last=now;
 if(now-progressSample.start>20000 && song.spotifyId && !recoveredTracks.has(song)){
  progressSample=null;
  embedded.onError('Playback stopped responding.');
 }
}
setInterval(()=>{
 checkEmbeddedProgress(performance.now());
 if((embedded.active||soundcloud.active||window.vibefyDeviceSync?.remoteTransport())&&!document.hidden)updatePosition();
},500);

if(window.vibefyNativePlayback?.equalizer && $('open-playback-eq')){
 $('open-playback-eq').hidden=false;
 $('open-playback-eq').onclick=()=>openDialog('equalizer');
 $('equalizer-dialog').append(text('p','Applies to direct audio. Embedded players control their own sound.','fine-print'));
 applyEq();
}

window.vibefyPlayerBridge={
 async confirmDeviceOutputStopped(){
  const native = window.vibefyNativePlayback && !embedded.active && !soundcloud.active;
  const confirmation = native ? new Promise((resolve,reject)=>{
   const onPaused = event => {
    clearTimeout(timeout);
    document.removeEventListener('vibefy-native-paused',onPaused);
    resolve(event.detail.position);
   };
   const timeout=setTimeout(()=>{
    document.removeEventListener('vibefy-native-paused',onPaused);
    reject(Error('Android player did not confirm pause.'));
   },3500);
   document.addEventListener('vibefy-native-paused',onPaused);
  }) : null;
  this.suspendDeviceOutput();
  if(confirmation)return confirmation;
  for(let attempt=0;attempt<30;attempt++){
   if(media.paused)return media.currentTime;
   await new Promise(resolve=>setTimeout(resolve,100));
  }
  throw Error('Player did not confirm pause.');
 },
 suspendDeviceOutput(){
  lookupSequence++;directAudioSequence++;nativeAudioSequence++;
  if(pendingAudioSeek)pendingAudioSeek.paused=true;
  media.pause();
 },
 deviceQueue:()=>index>=0&&queue.length<=500 ? {queue,index,position:shownPosition(),paused:media.paused} : null,
 deviceOutputCheckpoint(){
  const native = window.vibefyNativePlayback?.snapshot?.();
  const at = Number.isInteger(native?.index) && queue[native.index]?.id === native.id ? native.index : index;
  const item = queue[at];
  if (!item) return null;
  const fromNative = item.id === native?.id && !embedded.active && !soundcloud.active;
  return { id:item.spotifyId?'spotify:'+item.spotifyId:item.id, index:at,
    position:fromNative?native.position:media.currentTime,
    paused:fromNative?native.paused||native.ended:media.paused };
 },
 deviceTrackId:(at,recording)=>queue[at]?.id===recording&&queue[at].spotifyId ? 'spotify:'+queue[at].spotifyId : recording,
 applyDeviceSession(state,previous,device,serverTime){
  if(previous?.revision===state.revision)return;
  const oldTrack=current();
  const oldIndex=index;
  const previousTrack=previous?.queue[previous.index];
  const listed=state.queue[state.index];
  const queueChanged=!previous || state.queue!==previous.queue && (
    state.queueVersion===undefined || state.queueVersion!==previous.queueVersion);
  const orderChanged=queueChanged||JSON.stringify(state.order)!==JSON.stringify(previous?.order);
  if(queueChanged){
   queue=state.queue.map((track, at)=>{
    const earlier=queue[at];
    const normalized=normalizeTrack(track)||track;
    const same=previous?.queue[at]?.id===track.id;
    if(same&&earlier && (earlier.id===track.id||'spotify:'+earlier.spotifyId===track.id)){
     // Preserve the playable ID and local artwork when a shared Spotify
     // reference has already been resolved on this device.
     Object.assign(earlier,{...normalized,id:earlier.id,spotifyId:earlier.spotifyId||normalized.spotifyId,
       duration:normalized.duration||earlier.duration,
       image:normalized.image==='/assets/icon.png'?earlier.image:normalized.image});
     return earlier;
    }
    return normalized;
   });
  }
  index=state.index;
  queueOrder=state.order;
  shuffle=state.shuffle;
  repeat=state.repeat;
  $('shuffle').setAttribute('aria-pressed',String(shuffle));
  $('repeat').setAttribute('aria-pressed',String(repeat));
  if(preferredVolume!==state.volume&&!volumeEditing)setVolume(state.volume);
  if(state.handoff?.device===device && previous?.handoff?.device!==device &&
     current()?.id.startsWith('spotify:')&&!navigator.connection?.saveData){
   void resolvePlaybackTrack(current()).catch(()=>{});
  }
  const trackChanged=previousTrack?.id!==listed?.id||oldIndex!==index;
  if(state.output!==device||!current()){
   if(previous?.output===device||!previous){
    lookupSequence++;directAudioSequence++;nativeAudioSequence++;pendingAudioSeek=null;
    media.pause();
   }
   if(trackChanged||queueChanged||previous?.output!==state.output)updateNow();
   else { updatePlay(); updatePosition(); }
   if(orderChanged||trackChanged)renderQueue(false,false);
   return;
  }
  const position=state.position+(state.playing?Math.max(0,serverTime-state.updatedAt)/1000:0);
  const native=window.vibefyNativePlayback?.snapshot?.();
  const nativeOnTrack=previous?.output===device&&Number.isInteger(native?.index)&&native.index===index&&
    native.id===current()?.id&&loadedTrackId===native.id&&native.ready;
  if(!nativeOnTrack&&(previous?.output!==device||trackChanged&&oldTrack?.id!==current()?.id||
     previous?.index!==state.index&&previous?.queue.length===state.queue.length)){
   loadCurrent(!state.playing,position);
  }else{
   if(previous?.seekVersion!==state.seekVersion){
    optimisticSeek={id:current().id,position,at:Date.now()};
    if(pendingAudioSeek?.id===current().id)pendingAudioSeek.position=position;
    else if(loadedTrackId===current().id)media.currentTime=position;
   }
   if(previous?.playing!==state.playing||previous?.handoff?.interrupted){
    if(pendingAudioSeek?.id===current().id)pendingAudioSeek.paused=!state.playing;
    if(!state.playing&&!media.paused)media.pause();
    if(state.playing&&media.paused&&loadedTrackId===current().id)media.play().catch(audioPlayFailed);
   }
   if(orderChanged||trackChanged){updateNow();renderQueue();}
   else {updatePlay();updatePosition();}
  }
 },
 seek:seekTo,addQueue,
 pause:()=>media.pause(),
 refreshQueue:()=>renderQueue(),
 queue:()=>{const order=playOrder();return order.slice(order.indexOf(index)+1,order.indexOf(index)+41).map(i=>queue[i]);},
 enqueue:raw=>{const t=normalizeTrack(raw);if(t&&queue.length<10000){queue.push(t);queueOrder?.push(queue.length-1);renderQueue();}},
 snapshot:()=>({track:current(),position:shownPosition(),paused:media.paused,lyricsEligible:lyricsTrack===current()&&!!lyricsTrack}),
 followMode:active=>{for(const id of ['next','mini-next','previous','mini-previous','shuffle','repeat','clear-queue'])$(id).disabled=active;if(!active)media.pause();},
 control:packet=>{const t=current(),uri=t?.id?.startsWith('jv:')?'vibefy:juicevault:'+t.id.slice(3):'vibefy:youtube:'+t?.id;if(packet.action==='set_playing'&&packet.uri===uri&&typeof packet.playing==='boolean'){if(packet.playing)media.play().catch(()=>{$('playback-status').textContent='Press Play once to resume the shared track.';});else media.pause();updatePlay();return true;}if(packet.action==='seek'&&packet.uri===uri&&Number.isInteger(packet.position_ms)&&packet.position_ms>=0&&packet.position_ms<=86400000){media.currentTime=Math.min(media.duration||86400,packet.position_ms/1000);return true;}if(packet.action==='play_queue'&&Number.isInteger(packet.index)&&packet.index>=0&&packet.index<40){const targets=queue.slice(index+1,index+41).map((t,i)=>({track:t,index:index+1+i})).filter(v=>/^[A-Za-z0-9_-]{11}$/.test(v.track.id)||v.track.id.startsWith('jv:')),target=targets[packet.index],targetUri=target?.track.id.startsWith('jv:')?'vibefy:juicevault:'+target.track.id.slice(3):'vibefy:youtube:'+target?.track.id;if(target&&targetUri===packet.uri){index=target.index;loadCurrent();return true;}}return false;},
 follow:(raw,position,paused)=>{const t=normalizeTrack(raw);if(!t)return;if(current()?.id!==t.id||loadedTrackId!==t.id){queue=[t];queueOrder=null;index=0;loadCurrent(paused,position);}else if(t.image&&t.image!==current().image){Object.assign(current(),t);updateNow();}if(seekingSlider)return;if(pendingAudioSeek?.id===t.id){pendingAudioSeek.position=position;pendingAudioSeek.paused=paused;}if(media.duration>0&&Math.abs(media.currentTime-position)>(paused ? 0.15 : 3))media.currentTime=Math.max(0,Math.min(media.duration,position));if(paused&&!media.paused)media.pause();else if(!paused&&media.paused&&(!embedded.active||activeOverlay==='now')&&(!document.hidden||window.vibefyNativePlayback)&&!pendingAudioSeek)media.play().catch(()=>{$('playback-status').textContent='Press Play once to join the music.';});}
};

window.vibefyLibraryBridge={
 find:(title,artist)=>{const q=(String(title)+' '+String(artist)).slice(0,160);$('query').value=q;showPage('search');search(q);},
 peek:()=>queue[index+1]||null,
 next:()=>{if(window.vibefyJam?.following)return toast('The host controls this Jam.');advance();},
 import:()=>openDialog('import')
};

let nowPanelOrigin=null;function hideNowPanel(){if(nowPanelOrigin){while($('now-panel').firstChild)nowPanelOrigin.append($('now-panel').firstChild);nowPanelOrigin=null;}$('now-panel').hidden=true;}function showNowPanel(name){hideNowPanel();nowPanelOrigin=$(name+'-dialog');while(nowPanelOrigin.firstChild)$('now-panel').append(nowPanelOrigin.firstChild);$('now-panel').hidden=false;activeOverlay='now';if(!$('now-dialog').open)$('now-dialog').showModal();}
soundcloud.onError=()=>{if(soundcloud.active)playbackFailed("SoundCloud playback unavailable.");};
soundcloud.onUpdate=()=>{if(soundcloud.active){$('duration').textContent=time(media.duration);$('seek').max=media.duration||100;updatePlay();updatePosition();}};soundcloud.onEnded=()=>{if(window.vibefyPreferences?.autoNext!==false)advance(1,true,false,false,null,true);else updatePlay();};
window.vibefyWebLibrary={fillMixArt:tracks=>withLibraryArt(tracks,state.collections,state.likes),reloadSong,lyricIndex,flush: persist,refreshMixes:renderCollections,refreshHomeSections:()=>{renderCollections();renderCollection();},art:artwork,toast,renderTracks,play:start,lyrics:lyricData,addSongs:()=>{showPage('search');},shufflePlaylist:()=>{const c=collection();if(!c?.tracks.length)return;const tracks=playlistView(c.tracks,$('playlist-filter').value,$('playlist-sort').value).map(v=>v.track);if(!tracks.length)return;if(!window.vibefyJam?.following){shuffle=true;$('shuffle').setAttribute('aria-pressed','true');}start(tracks,Math.floor(Math.random()*tracks.length),c);},collections:()=>state.collections,selected:()=>collection(),open:openCollection,save:(c,options={})=>{const clean=normalizeLibrary({...BLANK(),collections:[c]}).collections[0];if(!clean)throw Error('Invalid playlist.');const at=state.collections.findIndex(p=>p.id===clean.id);if(at<0){window.vibefyCovers?.updated();if(state.collections.length>=100)throw Error('The library limit is 100 playlists. Export a backup to make space.');state.collections.push(clean);}else state.collections[at]=clean;if(!options.deferPersist)persist();if(!options.deferRender){renderCollections();renderCollection();}}};
window.addEventListener('popstate',()=>{const [page,id]=location.hash.slice(1).split('/');selectedCollection=id?decodeURIComponent(id):null;showPage(['home','search','library'].includes(page)?page:'home',false);renderCollection();});
try{const last=JSON.parse(sessionStorage.getItem('vibefy-resume')||(phoneLayout()&&localStorage.getItem('vibefy-mobile-resume-v1'))||'null');if(window.vibefyPreferences?.rememberQueue!==false&&last&&Array.isArray(last.queue)){queue=last.queue.slice(0,1000).map(normalizeTrack).filter(Boolean);index=Math.max(0,Math.min(queue.length-1,Number(last.index)||0));if(Array.isArray(last.order)&&last.order.length===queue.length&&new Set(last.order).size===queue.length&&last.order.every(n=>Number.isInteger(n)&&n>=0&&n<queue.length))queueOrder=last.order;shuffle=last.shuffle===true;$('shuffle').setAttribute('aria-pressed',String(shuffle));resumePosition=Number.isFinite(last.position)?Math.max(0,last.position):0;playingCollection=state.collections.find(c=>c.id===last.collection)||null;updateNow();}}catch{}

{const [page,id]=location.hash.slice(1).split('/');if(['home','search','library'].includes(page)){try{selectedCollection=id?decodeURIComponent(id):null;}catch{selectedCollection=null;}showPage(page,false);renderCollection();}}

updateNow();

let preferredVolume=80,lastAudibleVolume=80;try{const stored=localStorage.getItem('vibefy-web-volume');if(stored!==null&&Number.isFinite(Number(stored)))preferredVolume=Math.max(0,Math.min(100,Number(stored)));}catch{}
function setVolume(value){if(!Number.isFinite(value))return;preferredVolume=Math.round(Math.max(0,Math.min(100,value)));if(preferredVolume>0)lastAudibleVolume=preferredVolume;audio.volume=preferredVolume/100;embedded.setVolume(preferredVolume);soundcloud.setVolume(preferredVolume);$('volume').value=preferredVolume;const readout=$('jam-volume-value');if(readout)readout.textContent=preferredVolume+'%';window.vibefyUI.setIcon($('volume-toggle'),preferredVolume===0?'volume-x':'volume-2');$('volume-toggle').setAttribute('aria-label',preferredVolume===0?'Unmute':'Mute');$('volume-toggle').title=preferredVolume===0?'Unmute':'Mute';try{localStorage.setItem('vibefy-web-volume',String(preferredVolume));}catch{}}
let volumeEditing=false, volumeCommit;
function commitVolume() {
 if(volumeCommit!==undefined)clearTimeout(volumeCommit);
 volumeCommit=undefined;
 volumeEditing=false;
 const volume=Number($('volume').value);
 window.vibefyDeviceSync?.command('volume',{volume});
 setVolume(volume);
}
$('volume').oninput=()=>{
 const volume=Number($('volume').value);
 if(!window.vibefyDeviceSync?.active?.()){setVolume(volume);return;}
 volumeEditing=true;
 const readout=$('jam-volume-value');if(readout)readout.textContent=volume+'%';
 if(window.vibefyDeviceSync?.isOutput()!==false)setVolume(volume);
 clearTimeout(volumeCommit);
 volumeCommit=setTimeout(commitVolume,120);
};
$('volume').onchange=commitVolume;
$('volume').onblur=()=>{if(volumeEditing)commitVolume();};
$('volume-toggle').onclick=()=>{
 const volume=preferredVolume===0?lastAudibleVolume:0;
 window.vibefyDeviceSync?.command('volume',{volume});setVolume(volume);
};
setVolume(preferredVolume);

if(window.vibefyNativePlayback){
 document.addEventListener('vibefy-native-track',event=>{
  const data=event.detail;
  if(!data?.id||window.vibefyDeviceSync?.isOutput()===false)return;
  const previous=current();
  const restoredIndex=audio.restoreOrder?.(queue,playOrder())??data.index;
  let nextIndex=Number.isInteger(restoredIndex)&&queue[restoredIndex]?.id===data.id ? restoredIndex : queue.findIndex(t=>t.id===data.id);
  const missingFromPage=nextIndex<0;
  if(missingFromPage){
   const saved=state.likes.find(t=>t.id===data.id)||state.collections.find(c=>c.tracks.some(t=>t.id===data.id))?.tracks.find(t=>t.id===data.id);
   const t=normalizeTrack({...saved,...data,image:artwork(data.image)==='/assets/icon.png'?saved?.image:data.image});
   if(!t)return;
   queue=[t];queueOrder=null;nextIndex=0;
  }
  const moved=index!==nextIndex;
  index=nextIndex;loadedTrackId=data.id;resumePosition=0;
  audio.adoptQueue(queue,playOrder(),missingFromPage);
  const track=current(),nativeImage=artwork(data.image);
  const newCover=track.image==='/assets/icon.png'&&nativeImage!=='/assets/icon.png';
  if(newCover)track.image=nativeImage;
  if(previous?.id!==data.id)window.vibefyDiagnostics?.record('Native track');
  if(moved || previous?.id!==data.id || newCover){
   scheduleResumeSave();playbackError=false;
   if(!$('now-panel').contains($('lyrics-content')))hideNowPanel();
   updateNow();renderQueue(false,false);probeLyrics(track);
   if(previous?.id!==data.id)void prepareNativeUpcoming();
  }else updatePlay();
 });
 audio.resync();
}
// Liked songs use the same local metadata store and YouTube copy writer as playlists.
let likedOwner=null,likeBusy=false;
const likeButton=document.createElement('button');
likeButton.type='button';likeButton.className='icon-button';likeButton.id='like-current';
$('now-title').insertAdjacentElement('afterend',likeButton);
function renderLikeButton(){
 const track=current(),list=state.collections.find(c=>c.id===(likedOwner?.id||'local:liked:guest'));
 const saved=!!track&&!!list?.tracks.some(t=>t.id===track.id);
 const icon=saved?'heart-filled':'heart';
 if(likeButton.dataset.icon!==icon){window.vibefyUI.setIcon(likeButton,icon);likeButton.dataset.icon=icon;}
 likeButton.hidden=!track;
 likeButton.setAttribute('aria-label',saved?'Remove from Liked Songs':'Save to Liked Songs');
 likeButton.setAttribute('aria-pressed',String(saved));likeButton.disabled=!track||likeBusy;
 likeButton.style.color=saved?'var(--accent)':'';
}
async function togglePersonalLike(track){
 if(!track||likeBusy)return;
 likeBusy=true;renderLikeButton();
 try{
  const account=window.vibefyYouTube;
  if(account?.connected&&!likedOwner)likedOwner=await account.likedPlaylist();
  const id=likedOwner?.id||'local:liked:guest';
  let list=state.collections.find(c=>c.id===id)||{id,title:'Vibefy liked songs',tracks:likedOwner?.tracks||[],created:Date.now(),youtubeId:likedOwner?.remote};
  const removing=list.tracks.some(t=>t.id===track.id);
  if(removing&&list.youtubeId){
   const video=list.youtubeRecordings?.[track.id]||track.id;
   if(/^[A-Za-z0-9_-]{11}$/.test(video))await account.removeVideo(list.youtubeId,video);
  }
  list={...list,tracks:removing?list.tracks.filter(t=>t.id!==track.id):[...list.tracks,track]};
  window.vibefyWebLibrary.save(list);window.vibefyTaste?.signal(track,"like",!removing);
  toast(removing?'Removed from Liked Songs':'Saved to Liked Songs');
  if(account?.connected)await account.save(list);
  else toast('Saved on this device. Connect YouTube to keep a YouTube copy.');
 }catch(error){toast(error.message);}
 finally{likeBusy=false;renderLikeButton();}
}
likeButton.onclick=()=>togglePersonalLike(current());
document.addEventListener('vibefy-playback',renderLikeButton);
let likedRestore=null,likedAccountEpoch=0;
window.addEventListener('vibefy-account',()=>{
 if(!window.vibefyYouTube?.connected){likedAccountEpoch++;likedOwner=null;renderLikeButton();return;}
 if(likedOwner||likedRestore)return;
 const epoch=likedAccountEpoch;
 likedRestore=window.vibefyYouTube.likedPlaylist().then(owner=>{
  if(epoch!==likedAccountEpoch||!owner)return;
  likedOwner=owner;
  if(owner.remote){
   const previous=state.collections.find(c=>c.id===owner.id);
   const tracks=[...owner.tracks,...(previous?.tracks||[]).filter(t=>!owner.tracks.some(remote=>remote.id===t.id))];
   window.vibefyWebLibrary.save({...previous,id:owner.id,title:'Vibefy liked songs',youtubeId:owner.remote,tracks});
  }
  renderLikeButton();
 }).catch(()=>{}).finally(()=>{likedRestore=null;});
});
renderLikeButton();
window.vibefyLikes={toggle:togglePersonalLike,has:track=>!!state.collections.find(c=>c.id===(likedOwner?.id||'local:liked:guest'))?.tracks.some(t=>t.id===track.id)};
