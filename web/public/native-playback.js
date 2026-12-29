'use strict';
// Android Media3 owns audio, notification controls and queue advancement.
(() => {
 if(!window.vibefyNativeInfo?.backgroundAudio||!window.VibefyMobile?.postMessage)return;
 const listeners=new EventTarget();let state={paused:true,position:0,duration:0,ready:false},source='',expectedTrack='',generation=0,signature='',queueIndices=[],volume=.8,forceTrack=false,receivedState=false,pendingSync=null,deferredSync=null;
 const stateWaiters=new Set();
 function send(command,fields={}){window.VibefyMobile.postMessage(JSON.stringify({action:'nativeMedia',command,...fields}));}
 const emit=type=>listeners.dispatchEvent(new Event(type));
 const supported=t=>t&&(window.vibefyNativeInfo.offlineAudio&&/^[a-f0-9]{64}$/.test(t.audioId||'')&&/^(?:audio:|spotify:)/.test(t.id||'')||/^(?:[A-Za-z0-9_-]{11}|jv:[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12})$/.test(t.id||''));
 const orderKey=(tracks,order)=>JSON.stringify(order.map(i=>[i,tracks[i].id,tracks[i].audioId||'']));
 // Media3 cannot play the web widget. End the native segment at that
 // boundary so the page receives 'ended' instead of skipping over a song.
 let segmented=false;
 function segment(tracks,order,index){
  const widget=i=>/^sc(?:url)?:/.test(tracks[i]?.id);
  const at=order.indexOf(index);
  let lo=at,hi=at;
  while(lo>0&&!widget(order[lo-1]))lo--;
  while(hi+1<order.length&&!widget(order[hi+1]))hi++;
  const split=at>=0&&(lo>0||hi+1<order.length);
  const indices=(split?order.slice(lo,hi+1):order).filter(i=>supported(tracks[i]));
  return {indices,split};
 }
 const api={
  equalizer:(enabled,bands)=>send('equalizer',{enabled,bands}),
  qualityFor:id=>id&&state.id===id?state.quality||'':'',
  addEventListener:(...args)=>listeners.addEventListener(...args),
  get paused(){return state.paused;},get currentTime(){return state.position||0;},
  set currentTime(value){if(!Number.isFinite(value))return;state.position=Math.max(0,Math.min(86400,value));send('seek',{position:Math.round(state.position*1000)});},
  get duration(){return state.duration||0;},get readyState(){return state.ready?4:1;},get error(){return state.error||null;},
  getAttribute:key=>key==='src'?source:null,
  removeAttribute:key=>{if(key==='src'){source='';signature='';pendingSync=null;deferredSync=null;send('clear');}},load(){},
  play(){state.paused=false;send('play');emit('playing');return Promise.resolve();},
  pause(){state.paused=true;send('pause');emit('pause');},
  get volume(){return volume;},set volume(value){if(Number.isFinite(value)){volume=Math.max(0,Math.min(1,value));send('volume',{value:volume});}},
  waitForState(){
   if(receivedState)return Promise.resolve();
   return new Promise((resolve,reject)=>{
    const done=()=>{clearTimeout(timer);resolve();};
    const timer=setTimeout(()=>{stateWaiters.delete(done);reject(Error('Android player is not ready. Try again.'));},3000);
    stateWaiters.add(done);
    send('state');
   });
  },
  expectTrack:id=>{expectedTrack=id;},
  snapshot:()=>({...state}),
  refresh:()=>send('state'),
  loadQueue(tracks,index,paused,position,shuffle,repeat,order=tracks.map((_,i)=>i)){
   if(tracks.length>10000||!supported(tracks[index]))throw Error('This recording is unavailable to native audio.');
   pendingSync=null;deferredSync=null;
   const part=segment(tracks,order,index);
   queueIndices=part.indices;segmented=part.split;
   const playable=queueIndices.map(i=>tracks[i]);
   source=tracks[index].id;expectedTrack='';signature=orderKey(tracks,order);state={id:source,index,position,duration:tracks[index].duration||0,paused,ready:false,nativeIndex:queueIndices.indexOf(index)};generation++;
   send('queue',{tracks:playable,index:queueIndices.indexOf(index),paused,position:Math.round(position*1000),shuffle,repeat:repeat&&!segmented,generation,autoNext:!window.vibefyJam?.following&&window.vibefyPreferences?.autoNext!==false});emit(paused?'pause':'waiting');
  },
  restoreOrder(tracks,order){
   // Media3 indexes refer to the playable shuffle order, not the playlist rows.
   // Rebuild this map after WebView recreation, including duplicate recordings.
   if(signature||!state.id)return state.index;
   const candidate=order.find(i=>tracks[i]?.id===state.id);
   const {indices,split}=segment(tracks,order,candidate);
   const mapped=indices[state.nativeIndex];
   if(indices.length!==state.count||tracks[mapped]?.id!==state.id)return state.index;
   queueIndices=indices;segmented=split;
   state.index=mapped;
   return mapped;
  },
  adoptQueue(tracks,order,replaced){
   if(replaced||!signature)signature=orderKey(tracks,order);
  },
  syncQueue(tracks,index,shuffle,repeat,order=tracks.map((_,i)=>i)){
   if(!source)return;
   const next=orderKey(tracks,order);
   // A recreated WebView may know only the current item. The service still owns its full queue.
   if(!signature){signature=next;return;}
   if(!supported(tracks[index]))return;
   if(pendingSync){
    deferredSync={id:tracks[index].id,args:[tracks.slice(),index,shuffle,repeat,order.slice()]};
    return;
   }
   if(signature===next)return;
   if(!window.vibefyNativeInfo.preservePlaybackOnQueueSync){api.loadQueue(tracks,index,state.paused,state.position,shuffle,repeat,order);return;}
   const {indices,split}=segment(tracks,order,index);
   pendingSync={indices,split,signature:next,generation:generation+1};
   const request=pendingSync;
   setTimeout(()=>{
    if(pendingSync===request){pendingSync=null;deferredSync=null;}
   },3000);
   send('queue',{tracks:indices.map(i=>tracks[i]),index:indices.indexOf(index),paused:state.paused,
    position:Math.round(state.position*1000),shuffle,repeat:repeat&&!split,generation:pendingSync.generation,
    preservePlayback:true,expectedNativeIndex:state.nativeIndex,autoNext:!window.vibefyJam?.following&&window.vibefyPreferences?.autoNext!==false});
  },
  modes:(shuffle,repeat)=>send('modes',{shuffle,repeat:repeat&&!(pendingSync?.split??segmented)}),
  canMoveTo:index=>queueIndices.includes(index),
  next:()=>send('next'),previous:()=>send('previous'),resync:()=>{forceTrack=true;send('state');},
 };
 window.vibefyNativePlayback=api;
 window.vibefyNativePlaybackState=next=>{
  if(!next||(next.generation<generation&&!(next.generation===0&&next.error&&!next.id)))return;
  // Pause acknowledgement comes from Media3 even when the current recording failed
  // or its metadata does not match the recording selected in the web interface.
  if(next.paused===true&&next.playing===false&&Number.isFinite(next.position)){
   document.dispatchEvent(new CustomEvent('vibefy-native-paused',{detail:{position:next.position}}));
  }
  if(next.id&&expectedTrack&&next.id!==expectedTrack)return;if(next.id===expectedTrack)expectedTrack='';
  if(pendingSync&&next.queueRejected===pendingSync.generation){
   pendingSync=null;deferredSync=null;
  }
  if(pendingSync&&next.generation===pendingSync.generation){
   queueIndices=pendingSync.indices;segmented=pendingSync.split;
   signature=pendingSync.signature;
   pendingSync=null;
  }else if(pendingSync&&next.id&&next.id!==state.id){pendingSync=null;deferredSync=null;}
  receivedState=true;
  for(const done of stateWaiters)done();
  stateWaiters.clear();
  generation=Math.max(generation,next.generation||0);
  const old=state;state={...state,...next,nativeIndex:next.index??state.nativeIndex,index:queueIndices[next.index]??next.index??state.index};if(next.id)source=next.id;
  else if(next.id===''&&!pendingSync){
   source='';signature='';queueIndices=[];
  }
  if(old.quality!==state.quality)document.dispatchEvent(new Event('vibefy-quality'));
  if(next.error){if(old.error!==next.error)emit('error');return;}
  if(forceTrack||old.id!==state.id||old.index!==state.index){forceTrack=false;document.dispatchEvent(new CustomEvent('vibefy-native-track',{detail:state}));}
  if(state.ready&&(!old.ready||old.id!==state.id||old.duration!==state.duration))emit('loadedmetadata');
  if(old.paused!==state.paused||old.playing!==state.playing)emit(state.paused?'pause':state.playing?'playing':'waiting');
  // The service advances itself, including when JavaScript is suspended.
  if(next.ended&&!old.ended)emit('ended');
  document.dispatchEvent(new CustomEvent('vibefy-native-state',{detail:state}));
  emit('timeupdate');
  if(!pendingSync&&deferredSync){
   const request=deferredSync;
   deferredSync=null;
   if(request.id===state.id)api.syncQueue(...request.args);
  }
 };
 send('state');
})();
