'use strict';
// Shared desktop/browser protocol. Cloudflare relays metadata, never audio or account tokens.
(() => {
 const $=id=>document.getElementById(id), BASE=location.origin+'/api/jam',DIRECT='https://vibefy-jam.pex-am.workers.dev';
 const origins=new Set(['https://usevibefy.online','https://www.usevibefy.online','https://vibefy-neon.vercel.app']);const inviteOrigin='https://vibefy-neon.vercel.app';
 let socket,host=false,token=null,code='',timer,retryTimer,connectTimer,attempt=0,stopping=true,rtt=0,lastPing=0,usingDirect=false,welcomed=false,listeners=null;
 const state=window.vibefyJam={active:false,host:false,code:'',following:false,queue:[],sharedControls:false};
 const valid=c=>/^[A-HJ-NP-Z2-9]{12}$/.test(c);
 const bridge=()=>window.vibefyPlayerBridge;
 const status=s=>{$('jam-status').textContent=s;};
 const notify=s=>{const note=$('jam-notice');if(note){note.textContent=s;note.hidden=false;}window.vibefyWebLibrary?.toast(s);};
 function controls(active){$('jam-host').disabled=active;$('jam-join').disabled=active;$('jam-leave').hidden=!active;const indicator=$('jam-indicator');if(indicator)indicator.hidden=!active;}
 function parse(raw){let c=raw.trim();if(c.includes('://')){const u=new URL(c);if(!origins.has(u.origin)||u.username||u.password||!['/app','/web','/phone'].includes(u.pathname))throw Error();c=u.searchParams.get('jam')||'';}c=c.replace(/[- ]/g,'').toUpperCase();if(!valid(c))throw Error();return c;}
 const uuid=/^[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}$/;
 function remote(t){if(!t||typeof t.uri!=='string')return null;let id,image=t.cover_url||t.art_url||'';if(/^vibefy:youtube:[A-Za-z0-9_-]{11}$/.test(t.uri)){id=t.uri.slice(15);image=image||`https://i.ytimg.com/vi/${id}/hqdefault.jpg`;}else if(t.uri.startsWith('vibefy:juicevault:')&&uuid.test(t.uri.slice(18))){id='jv:'+t.uri.slice(18);image=image||'https://api.juicevault.xyz/cdn/music/covers/'+t.uri.slice(18);}else return null;return {id,title:t.title,artist:(t.artists||[]).map(a=>a.name).join(', '),album:t.album_name||t.album,duration:(t.duration_ms||0)/1000,image};}
 function local(t){if(!t)return null;let uri;if(/^[A-Za-z0-9_-]{11}$/.test(t.id))uri='vibefy:youtube:'+t.id;else if(t.id?.startsWith('jv:')&&uuid.test(t.id.slice(3)))uri='vibefy:juicevault:'+t.id.slice(3);else return null;return {uri,title:t.title,artists:[{name:t.artist||''}],album:t.album||'',duration_ms:Math.round((t.duration||0)*1000),cover_url:t.image||null};}
 function send(p){if(socket?.readyState===WebSocket.OPEN){const s=JSON.stringify(p);if(s.length<=23000)socket.send(s);}}
 function broadcast(){if(!host)return;const s=bridge().snapshot(),t=local(s.track);let queue=(bridge().queue?.()||[]).map(local).filter(Boolean);const p={type:'state',snapshot:t?{track:t,position_ms:Math.min(86400000,Math.max(0,Math.round(s.position*1000))),playing:!s.paused}:null,queue};while(JSON.stringify(p).length>23000&&queue.length)queue.pop();send(p);}
 let pendingSeek=null,pendingPlaying=null,lastRemoteQueue=null;
 function followState(t,s){const now=Date.now();if(pendingSeek&&(pendingSeek.uri!==s.track.uri||now-pendingSeek.at>6000||Math.abs(s.position_ms/1000-(pendingSeek.position+(s.playing?(now-pendingSeek.at)/1000:0)))<2))pendingSeek=null;if(pendingPlaying&&(pendingPlaying.uri!==s.track.uri||now-pendingPlaying.at>6000||s.playing===pendingPlaying.playing))pendingPlaying=null;if(pendingSeek||pendingPlaying)return;bridge().follow(t,(s.position_ms+(s.playing?rtt:0))/1000,!s.playing);}
 function leave(announce=true){lastRemoteQueue=null;pendingSeek=null;pendingPlaying=null;stopping=true;clearInterval(timer);clearTimeout(retryTimer);clearTimeout(connectTimer);if(host)send({type:'end'});socket?.close();socket=null;listeners=null;const followed=state.following;host=false;token=null;state.following=false;state.active=false;state.host=false;state.code='';window.vibefyJamRoom?.activate(false);state.queue=[];state.sharedControls=false;if(followed)bridge()?.followMode(false);controls(false);$('jam-invite-row').hidden=true;const note=$('jam-notice');if(note)note.hidden=true;if(announce)status('Session ended.');if(announce||followed||state.wasStarting){state.wasStarting=false;window.vibefyDeviceSync?.resumeAfterJam();}}
 function connect(){
  if(stopping)return;
  clearTimeout(connectTimer);welcomed=false;
  let ws;try{ws=socket=new WebSocket((usingDirect?DIRECT:BASE).replace(/^http/,'ws')+'/rooms/'+code);}catch{leave(false);status('This browser could not open Jam. Try again in a standard browser.');return;}
  connectTimer=setTimeout(()=>{if(ws===socket&&!welcomed){status('Connection timed out · retrying…');ws.close();}},12000);
  ws.onopen=()=>{if(ws===socket&&!stopping)send({type:'hello',protocol:2,host_token:token,name:window.vibefyNativeInfo?.platform==='ios'?'Vibefy iPhone':window.vibefyNativeInfo?.platform==='android'?'Vibefy Android':'Vibefy browser',shared_controls:true});};
  ws.onmessage=e=>{if(ws!==socket||typeof e.data!=='string'||e.data.length>64000)return;let p;try{p=JSON.parse(e.data);}catch{return;}if(!p||typeof p!=='object')return;
   if(p.type==='welcome'){clearTimeout(connectTimer);const first=!state.following;welcomed=true;attempt=0;state.active=true;state.host=host;state.code=code;window.vibefyJamRoom?.activate(true);state.following=!host;if(!host)bridge().followMode(true);status(host?'Hosting · code '+code.match(/.{4}/g).join('-'):'Joined session · waiting for the host');if(!host&&first)notify('Joined the Jam. Press Play if your browser asks.');clearInterval(timer);timer=setInterval(()=>{broadcast();if(Date.now()-lastPing>10000){lastPing=Date.now();send({type:'ping',echo:lastPing});}},1000);broadcast();return;}
   if(p.type==='pong'&&p.echo===lastPing){rtt=Math.min(1500,Math.max(0,(Date.now()-lastPing)/2));return;}
   if(p.type==='state'){
    const count=Math.min(24,Math.max(0,Number(p.listeners)||0));
    if(listeners!==null&&count>listeners)notify(count-listeners===1?'A listener joined your Jam.':`${count-listeners} listeners joined your Jam.`);
    listeners=count;
    const controlsChanged=state.sharedControls!==(p.shared_controls===true);
    state.sharedControls=p.shared_controls===true;
    const rows=Array.isArray(p.queue)?p.queue.slice(0,100):[],key=JSON.stringify(rows);
    const queueChanged=lastRemoteQueue!==key;
    if(queueChanged){lastRemoteQueue=key;state.queue=rows.map(remote).filter(Boolean);}
    if(!host&&(queueChanged||controlsChanged))bridge().refreshQueue?.();
    const s=p.snapshot,t=remote(s?.track);
    window.vibefyJamRoom?.update({...p,track:t,queue:state.queue});
    if(host){status(`Hosting · ${count} listeners · code ${code.match(/.{4}/g).join('-')}`);return;}
    if(!s||!t){status('Joined session · waiting for a YouTube or JuiceVault recording…');bridge().pause?.();return;}
    if(typeof s.playing!=='boolean'||!Number.isFinite(s.position_ms)||s.position_ms<0||s.position_ms>86400000)return;
    status(s.playing?'Joined session · following host · press Play if needed':'Joined session · host paused');followState(t,s);return;
   }
   if(p.type==='add'&&host){const t=remote(p.track);if(t)bridge().enqueue(t);broadcast();return;}
   if(p.type==='control'&&host){if(bridge().control?.(p))broadcast();return;}
   if(p.type==='notice'||p.type==='error'){if(p.type==='error'){pendingSeek=null;pendingPlaying=null;}const message=String(p.message||'Jam notification').slice(0,200);status(message);notify(message);}
  };
  ws.onclose=e=>{if(ws!==socket||stopping)return;clearTimeout(connectTimer);clearInterval(timer);if(!welcomed&&!usingDirect&&![1000,1008].includes(e.code)){usingDirect=true;status('Reconnecting to Jam…');retryTimer=setTimeout(connect,500);return;}if(e.code===1000||e.code===1008||++attempt>5){leave(false);status('Jam ended or expired. You can start or join another session.');notify('Jam disconnected. Open Listen Together to reconnect.');return;}status('Connection interrupted · reconnecting…');retryTimer=setTimeout(connect,Math.min(15000,attempt*2000));};
  ws.onerror=()=>status('Jam connection unavailable. Retrying…');
 }
 async function pauseConnectForJam(){
  controls(true);
  if(await window.vibefyDeviceSync.pauseForJam())return true;
  controls(false);status('Could not switch from Vibefy Connect. Try again.');return false;
 }
 $('jam-host').onclick=async()=>{leave(false);if(window.vibefyDeviceSync&&!await pauseConnectForJam())return;state.wasStarting=true;controls(true);status('Creating session…');try{usingDirect=false;welcomed=false;let res;try{res=await fetch(BASE+'/rooms',{method:'POST',signal:AbortSignal.timeout(12000)});}catch{}if(!res||res.status===429||res.status>=500){usingDirect=true;res=await fetch(DIRECT+'/rooms',{method:'POST',signal:AbortSignal.timeout(12000)});}if(!res.ok)throw Error('Cannot create a Jam right now. Try again later.');const p=await res.json();code=parse(p.code);if(!/^[a-f0-9]{64}$/.test(p.host_token))throw Error('Invalid Jam response');token=p.host_token;host=true;stopping=false;attempt=0;$('jam-invite').value=inviteOrigin+'/web?jam='+code;$('jam-invite-row').hidden=false;connect();}catch(e){leave(false);status(e.message);}};
 $('jam-join').onclick=async()=>{let next;try{next=parse($('jam-code').value);}catch{return status('Paste a Vibefy invitation link or its 12-character code.');}leave(false);if(window.vibefyDeviceSync&&!await pauseConnectForJam())return;state.wasStarting=true;controls(true);code=next;usingDirect=false;welcomed=false;stopping=false;attempt=0;controls(true);status('Connecting…');connect();};
 $('jam-leave').onclick=()=>leave();
 async function copyInvite(onlyCode){
  if(!host||!valid(code))return;
  const input=$('jam-invite'),invite=input.value;
  try{
   await navigator.clipboard.writeText(onlyCode?code:invite);
   status(onlyCode?'Code copied':'Link copied');
  }catch{
   input.focus();input.select();
   if(onlyCode)input.setSelectionRange(invite.length-code.length,invite.length);
   status(onlyCode?'Copy the selected code.':'Copy the selected link.');
  }
 }
 $('jam-copy').onclick=()=>copyInvite(false);
 if($('jam-copy-code'))$('jam-copy-code').onclick=()=>copyInvite(true);
 state.leave=leave;state.changed=broadcast;
 state.join=invite=>{let next;try{next=parse(invite);}catch{return false;}if(state.active&&code===next)return true;$('jam-code').value=next;$('jam-join').onclick();return true;};
 state.addMany=tracks=>{if(!state.following||socket?.readyState!==WebSocket.OPEN)return 0;const items=tracks.map(local).filter(Boolean).slice(0,40);while(items.length&&JSON.stringify({type:'add_many',tracks:items}).length>23000)items.pop();if(items.length)send({type:'add_many',tracks:items});return items.length;};
 state.add=t=>{if(!state.following||socket?.readyState!==WebSocket.OPEN)return false;const track=local(t);if(!track)return false;send({type:'add',track});return true;};
 state.seek=(id,seconds)=>{const t=local({id});if(!state.following||!state.sharedControls||!t||!Number.isFinite(seconds)||seconds<0||seconds>86400||socket?.readyState!==WebSocket.OPEN)return false;pendingSeek={uri:t.uri,position:seconds,at:Date.now()};send({type:'control',action:'seek',uri:t.uri,position_ms:Math.round(seconds*1000)});return true;};
 state.setPlaying=(id,playing)=>{const t=local({id});if(!state.following||!state.sharedControls||!t||typeof playing!=='boolean'||socket?.readyState!==WebSocket.OPEN)return false;pendingPlaying={uri:t.uri,playing,at:Date.now()};send({type:'control',action:'set_playing',uri:t.uri,playing});return true;};
 state.playQueue=index=>{const track=local(state.queue[index]);if(host&&state.active&&track&&bridge().control?.({action:'play_queue',index,uri:track.uri})){broadcast();return true;}if(!state.following||!state.sharedControls||!Number.isInteger(index)||index<0||!track||socket?.readyState!==WebSocket.OPEN)return false;send({type:'control',action:'play_queue',index,uri:track.uri});return true;};
 const invite=new URLSearchParams(location.search).get('jam');if(invite&&valid(invite)){$('jam-code').value=invite;status('Invitation ready. Press Join to connect.');document.querySelector('[data-dialog="jam"]').click();}
 window.addEventListener('pagehide',()=>leave(false));
})();
