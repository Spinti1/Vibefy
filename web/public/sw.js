const CACHE='vibefy-shell-196';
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
const SHELL=['/audio-sources.js','/juice-catalog.js','/mobile-shell.js','/mobile-navigation.js','/mobile-update-notice.js','/playlist-covers.js','/for-you.js','/home-design.js','/for-you.css','/device-sync.js','/mobile-media.js','/phone-gestures.js','/phone-player.js','/phone-player.css','/offline-playlists.js','/listening-stats.js','/unreleased-world.js','/audio-catalog.js','/browser-sessions.js','/browser-audio-session.js','/native-playback.js','/phone-experience.js','/phone-experience.css','/install-app.js','/install-app.css','/web','/app','/phone','/device.js','/youtube-account.js','/web-library.js','/playlist-share.js','/playlist-scanner.js','/mobile-mods.js','/mobile.css','/web.css','/workspace.css','/native-ui.css','/jam-player.css','/jam-room.css','/jam-room.js','/native-ui.js','/web-settings.js','/assets/ui-icons.svg','/player.js','/jam.js','/source-player.js','/embedded-player.js','/player.css','/style.css','/assets/icon.png','/manifest.webmanifest'];
const playerRoutes=new Set(['/web','/app','/phone']);
async function installShell(){
 const cache=await caches.open(CACHE);
 const page=await fetch('/web',{cache:'reload'});
 if(!page.ok)throw Error('Cannot cache the player');
 const html=await page.clone().text();
 const assets=new Map(SHELL.filter(path=>!playerRoutes.has(path)).map(path=>[path,path]));
 for(const match of html.matchAll(/(?:src|href)="(\/[\w./-]+)\?v=([\w.-]+)"/g)){
  if(assets.has(match[1]))assets.set(match[1],match[1]+'?v='+match[2]);
 }
 await cache.addAll([...assets.values()]);
 await Promise.all([...playerRoutes].map(path=>cache.put(path,page.clone())));
 await self.skipWaiting();
}
self.addEventListener('install',event=>event.waitUntil(installShell()));
self.addEventListener('activate',event=>event.waitUntil(caches.keys().then(keys=>Promise.all(keys.filter(k=>k.startsWith('vibefy-shell-')&&k!==CACHE).map(k=>caches.delete(k)))).then(()=>self.clients.claim())));
async function fromShell(request,url){
 const cache=await caches.open(CACHE);
 if(!playerRoutes.has(url.pathname)&&/^\?v=[\w.-]+$/.test(url.search)){
  const stored=await cache.match(request);
  if(stored)return stored;
 }
 try{
  return await fetch(request);
 }catch{
  return (await cache.match(url.pathname,{ignoreSearch:true}))||Response.error();
 }
}
self.addEventListener('fetch',event=>{
 const request=event.request,url=new URL(request.url);
 if(request.method!=='GET'||url.origin!==location.origin)return;
 if(/^\/offline-audio\/[a-f0-9]{64}$/.test(url.pathname)){
  event.respondWith(offlineAudio(request));
 }else if(SHELL.includes(url.pathname)){
  event.respondWith(fromShell(request,url));
 }
});
