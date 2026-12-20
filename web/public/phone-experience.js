'use strict';
// Phone layout uses the same library and playback actions as the full player.
(() => {
 const $=id=>document.getElementById(id),bridge=window.vibefyWebLibrary;
 const phone=matchMedia('(max-width: 900px)');
 const playerFrame=$('youtube-frame');function mountPlayer(){if(phone.matches&&playerFrame.parentElement!==document.body){document.body.append(playerFrame);playerFrame.classList.add('persistent-phone-player');}}mountPlayer();phone.addEventListener('change',mountPlayer);
 for(const event of ['gesturestart','gesturechange'])document.addEventListener(event,e=>{if(phone.matches)e.preventDefault();},{passive:false});
 document.addEventListener('contextmenu',event=>{if(phone.matches&&event.target.closest?.('.collection-tile,.rail-playlist')){event.preventDefault();event.stopImmediatePropagation();}},true);
 function node(tag,copy,cls){const el=document.createElement(tag);if(copy)el.textContent=copy;if(cls)el.className=cls;return el;}
 function action(label,icon,run){const b=node('button',null,'phone-action');b.type='button';b.setAttribute('aria-label',label);window.vibefyUI.labelIcon(b,icon,label);b.onclick=run;return b;}
 const actions=node('div',null,'phone-playlist-shortcuts');
 const add=action('Add songs','plus',()=>bridge.addSongs());
 const edit=action('Edit details','pencil',()=>$('edit-collection').click());
 actions.append(add,edit);$('playlist-count').before(actions);
 const shuffle=action('Shuffle','shuffle',()=>bridge.shufflePlaylist());shuffle.id='playlist-shuffle';
 $('play-collection').before(shuffle);
 const remove=action('Remove local copy','trash-2',()=>{$('edit-playlist-dialog').close();$('remove-collection').click();});
 remove.classList.add('phone-remove');$('edit-playlist-dialog').append(remove);
 function playlist(){const c=bridge.selected();actions.hidden=!!(c?.archive||c?.mix);add.hidden=!!c?.shared?.follow;shuffle.disabled=!c?.tracks?.length;edit.disabled=!!c?.shared?.follow;}
 document.addEventListener('vibefy-collection-open',playlist);window.addEventListener('popstate',playlist);playlist();

 const extras=node('div',null,'phone-now-extras');
 const preview=node('section',null,'phone-lyrics-preview');preview.hidden=true;
 preview.append(node('h3','Lyrics'));
 const lines=node('div',null,'phone-preview-lines');
 lines.tabIndex=0;
 lines.setAttribute('aria-label','Song lyrics');
 const follow=node('button','Back to current line','button small lyric-follow');follow.type='button';follow.hidden=true;
 preview.append(follow,lines,node('p','Lyrics timing may vary with the playback engine.','phone-lyrics-note'));
 const artist=action('View artist','user',()=>{const t=window.vibefyPlayerBridge.snapshot().track;if(t?.artistId||/^[A-Za-z0-9_-]{11}$/.test(t?.id||''))document.dispatchEvent(new CustomEvent('vibefy-open-artist',{detail:{id:t.artistId,name:t.artist,videoId:t.id}}));});artist.hidden=true;
 extras.append(preview,artist);$('now-dialog').append(extras);
 const artistName=$('now-artist');artistName.setAttribute('role','button');artistName.tabIndex=0;artistName.onclick=()=>{if(!artist.hidden)artist.onclick();};artistName.addEventListener('keydown',event=>{if(event.key==='Enter'||event.key===' '){event.preventDefault();artistName.onclick();}});
 let trackId=null,lyricTrack=null,request=0,words=[],active=-1,manualUntil=0;
 const dialog=$('now-dialog');
 function parse(data){
  const timed=String(data.synced||'').split('\n').flatMap(line=>{
   const match=line.match(/^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/);
   return match&&match[3].trim()?[{at:Number(match[1])*60+Number(match[2]),text:match[3]}]:[];
  }).sort((a,b)=>a.at-b.at);
  return timed.length?timed:String(data.plain||'').split('\n').filter(line=>line.trim()).map(text=>({at:null,text}));
 }
 function holdScroll(){if(words.length&&words[0].at!==null){manualUntil=Infinity;follow.hidden=false;}}
 follow.onclick=()=>{manualUntil=0;follow.hidden=true;paint(window.vibefyPlayerBridge.snapshot().position,true);};
 for(const event of ['touchmove','wheel'])lines.addEventListener(event,holdScroll,{passive:true});
 lines.addEventListener('keydown',e=>{if(['PageDown','PageUp','ArrowDown','ArrowUp','Home','End'].includes(e.key))holdScroll();});
 function paint(position,returnToLine=false){
  if(!words.length||words[0].at===null)return;
  const next=bridge.lyricIndex(words,position,active);
  if(active===next&&!returnToLine)return;
  if(active>=0){lines.children[active].classList.remove('current');lines.children[active].removeAttribute('aria-current');}
  active=next;
  if(active<0){if(returnToLine)lines.scrollTop=0;return;}
  const row=lines.children[active];
  row.classList.add('current');row.setAttribute('aria-current','true');
  if(Date.now()>manualUntil&&dialog.open&&lines.scrollTo){
   const top=row.getBoundingClientRect().top-lines.getBoundingClientRect().top+lines.scrollTop;
   lines.scrollTo({top:Math.max(0,top-lines.clientHeight*.35),behavior:window.vibefyPreferences?.reducedMotion?'instant':'smooth'});
  }
 }
 function playback(){
  if(!phone.matches||document.hidden)return;
  const snapshot=window.vibefyPlayerBridge.snapshot(),t=snapshot.track;
  if(t?.id!==trackId){trackId=t?.id;artist.hidden=!t?.artistId&&!/^[A-Za-z0-9_-]{11}$/.test(t?.id||'');artistName.tabIndex=artist.hidden?-1:0;artistName.setAttribute('aria-disabled',String(artist.hidden));if(t)artist.querySelector('span').textContent='Explore '+t.artist;}
  const next=dialog.open&&snapshot.lyricsEligible!==false?t:null;
  if(next===lyricTrack){paint(snapshot.position);return;}
  lyricTrack=next;
  const seq=++request;
  words=[];active=-1;manualUntil=0;follow.hidden=true;lines.scrollTop=0;preview.hidden=!next;lines.replaceChildren();
  if(!next)return;
  lines.append(node('p','Finding lyrics…','lyrics-state'));
  bridge.lyrics(t).then(data=>{
   if(seq!==request)return;
   words=parse(data);
   lines.replaceChildren(...(words.length?words.map(line=>node('p',line.text)):[node('p','Lyrics are unavailable for this recording.','lyrics-state')]));
   paint(window.vibefyPlayerBridge.snapshot().position);
  }).catch(()=>{if(seq===request)lines.replaceChildren(node('p','Lyrics are temporarily unavailable.','lyrics-state'));});
 }
 new MutationObserver(playback).observe(dialog,{attributes:true,attributeFilter:['open']});
 document.addEventListener('vibefy-playback',playback);document.addEventListener('visibilitychange',playback);phone.addEventListener('change',playback);playback();
})();
