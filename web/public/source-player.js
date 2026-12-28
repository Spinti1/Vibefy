'use strict';
// A single official widget owns playback. A superseded iframe must never
// resume after the user has selected another recording.
window.vibefySoundCloud=(()=>{
 let widget,frame,position=0,duration=0,paused=true,generation=0,ready,volume=80,timeout;
 function script(){
  if(!ready)ready=new Promise((resolve,reject)=>{
   const tag=document.createElement('script');
   tag.src='https://w.soundcloud.com/player/api.js';
   tag.onload=resolve;
   tag.onerror=()=>{ready=null;tag.remove();reject(Error('SoundCloud player could not load.'));};
   document.head.append(tag);
  });
  return ready;
 }
 const api={
  active:false,onUpdate:()=>{},onEnded:()=>{},onError:()=>{},
  setVolume(value){if(Number.isFinite(value)){volume=Math.round(Math.max(0,Math.min(100,value)));widget?.setVolume(volume);}},
  get paused(){return paused;},get currentTime(){return position;},get duration(){return duration;},
  set currentTime(v){if(Number.isFinite(v)){position=Math.max(0,v);widget?.seekTo(position*1000);}},
  pause(){paused=true;widget?.pause();},
  async play(){paused=false;widget?.play();},
  stop(){
   ++generation;api.active=false;clearTimeout(timeout);paused=true;
   widget?.pause();widget=null;frame?.remove();frame=null;position=duration=0;
  },
  async load(id,initialPaused=false,start=0){
   if(!/^sc:\d{1,20}$/.test(id))throw Error('Invalid SoundCloud track.');
   api.stop();api.active=true;paused=initialPaused;position=start;
   const ticket=generation,live=()=>ticket===generation&&api.active;
   const fail=()=>{if(live()){clearTimeout(timeout);paused=true;api.onError();if(live())api.stop();}};
   timeout=setTimeout(fail,15000);
   try{await script();}catch(e){if(live()){api.stop();throw e;}return;}
   if(!live())return;
   frame=document.createElement('iframe');frame.id='soundcloud-frame';frame.hidden=true;frame.tabIndex=-1;
   frame.title='Official SoundCloud player';frame.allow='autoplay';
   const target='https://api.soundcloud.com/tracks/'+id.slice(3);
   frame.src='https://w.soundcloud.com/player/?url='+encodeURIComponent(target)+'&auto_play=false';
   document.getElementById('youtube-frame').after(frame);
   const player=widget=SC.Widget(frame);
   const bind=(event,fn)=>{if(event)player.bind(event,data=>{if(live())fn(data);});};
   const events=SC.Widget.Events;
   bind(events.READY,()=>{
    clearTimeout(timeout);player.setVolume(volume);
    player.getDuration(v=>{if(live()){duration=v/1000;api.onUpdate();}});
    if(position>0)player.seekTo(position*1000);
    if(!paused)player.play();
   });
   bind(events.PLAY,()=>{if(paused){player.pause();return;}api.onUpdate();});
   bind(events.PAUSE,()=>{paused=true;api.onUpdate();});
   bind(events.PLAY_PROGRESS,e=>{position=e.currentPosition/1000;api.onUpdate();});
   bind(events.FINISH,()=>api.onEnded());
   bind(events.ERROR,fail);
  }
 };
 return api;
})();
