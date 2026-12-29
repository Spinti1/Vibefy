'use strict';
const soundCloudMetadata=new Map();
window.vibefySources={
 async search(q,signal){
  if(q.length<2||q.length>160)return [];
  const key=q.toLowerCase(),hit=soundCloudMetadata.get(key);
  if(hit?.expires>Date.now())return hit.tracks;
  const response=await fetch('/api/soundcloud/search?q='+encodeURIComponent(q),{signal});
  if(!response.ok)throw Error('SoundCloud is unavailable.');
  const data=await response.json();
  const tracks=(data.tracks||[]).filter(t=>/^sc:\d{1,20}$/.test(t?.id));
  if(!tracks.length)return [];
  if(soundCloudMetadata.size>=8)soundCloudMetadata.delete(soundCloudMetadata.keys().next().value);
  soundCloudMetadata.set(key,{tracks,expires:Date.now()+120000});
  return tracks;
 }
};
