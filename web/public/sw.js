const CACHE='vibefy-shell-127';
async function offlineAudio(request){
 const cache=await caches.open('vibefy-offline-audio-v1');
 const file=await cache.match(request.url);
 if(!file)return new Response(null,{status:404});
 const mime=file.headers.get('Content-Type')||'audio/mpeg';
 const headers={'Content-Type':mime,'Accept-Ranges':'bytes'};
 const range=request.headers.get('Range');
 if(!range)return new Response(file.body,{headers:{...headers,'Content-Length':file.headers.get('Content-Length')}});
 const match=/^bytes=(\d*)-(\d*)$/.exec(range);
 const blob=await file.blob(),size=blob.size;
 const start=match?.[1]?Number(match[1]):Math.max(0,size-Number(match?.[2]));
 const end=match?.[1]&&match[2]?Math.min(size-1,Number(match[2])):size-1;
 if(!match||!Number.isSafeInteger(start)||start<0||start>end||start>=size)
  return new Response(null,{status:416,headers:{'Content-Range':'bytes */'+size}});
 return new Response(blob.slice(start,end+1,mime),{status:206,headers:{...headers,
  'Content-Range':'bytes '+start+'-'+end+'/'+size,'Content-Length':String(end-start+1)}});
}
const SHELL=['/mobile-media.js','/phone-gestures.js','/phone-player.js','/phone-player.css','/offline-playlists.js','/listening-stats.js','/unreleased-world.js','/audio-catalog.js','/browser-sessions.js','/browser-audio-session.js','/native-playback.js','/phone-experience.js','/phone-experience.css','/install-app.js','/install-app.css','/web','/app','/phone','/device.js','/youtube-account.js','/web-library.js','/playlist-share.js','/playlist-scanner.js','/mobile-mods.js','/mobile.css','/web.css','/workspace.css','/native-ui.css','/jam-player.css','/jam-room.css','/jam-room.js','/native-ui.js','/web-settings.js','/assets/ui-icons.svg','/player.js','/jam.js','/source-player.js','/embedded-player.js','/player.css','/style.css','/assets/icon.png','/manifest.webmanifest'];
self.addEventListener('install',e=>e.waitUntil(caches.open(CACHE).then(c=>c.addAll(SHELL)).then(()=>self.skipWaiting())));
self.addEventListener('activate',e=>e.waitUntil(caches.keys().then(keys=>Promise.all(keys.filter(k=>k.startsWith('vibefy-shell-')&&k!==CACHE).map(k=>caches.delete(k)))).then(()=>self.clients.claim())));
self.addEventListener('fetch',e=>{const u=new URL(e.request.url);if(e.request.method!=='GET'||u.origin!==location.origin||u.pathname.startsWith('/api/'))return;if(/^\/offline-audio\/[a-f0-9]{64}$/.test(u.pathname)){e.respondWith(offlineAudio(e.request));return;}if(SHELL.includes(u.pathname))e.respondWith(fetch(e.request).then(r=>{if(r.ok){const copy=r.clone();caches.open(CACHE).then(c=>c.put(e.request,copy))}return r}).catch(()=>caches.match(e.request,{ignoreSearch:true}).then(r=>r||Response.error())))});
