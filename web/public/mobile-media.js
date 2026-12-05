'use strict';

(() => {
  const ios = /iPhone|iPad|iPod/.test(navigator.userAgent) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  if (!ios && !window.vibefyPhone && !window.vibefyNativeInfo && !/Android/i.test(navigator.userAgent)) return;
  const images = ['mini-cover','now-cover'].map(id => document.getElementById(id));
  const placeholder = '/assets/icon.png', key = 'vibefy-last-cover-v1';
  let saved, request, pendingImage;
  try {
    const data = JSON.parse(localStorage.getItem(key));
    if (typeof data?.image === 'string' && data.image.length < 240000 &&
        /^data:image\/(webp|jpeg);base64,/.test(data.image)) saved = data;
  } catch {}
  function display(src) {
    for (const img of images) if (img.getAttribute('src') !== src) img.src = src;
  }
  function cover(id,original,url=original) {
    const remember = window.vibefyPreferences?.rememberQueue !== false;
    const cached = remember && saved?.id === id ? saved : null;
    if (request?.id === id && request.url === url && !request.failed) return;
    if (request?.id === id && request.url === url && Date.now() - request.failed < 30000) return;
    const previousId=request?.id;
    const item = request = {id,url,original};
    if(previousId!==id){
      const title=document.getElementById('mini-title');
      title.classList.remove('phone-track-change');
      // Restart the short transition even on consecutive rapid skips without forcing layout.
      requestAnimationFrame(()=>{if(request===item)requestAnimationFrame(()=>{
        if(request===item)title.classList.add('phone-track-change');
      });});
    }
    if (pendingImage) {pendingImage.onload=null;pendingImage.onerror=null;pendingImage=null;}
    if (cached) display(cached.image);
    else display(placeholder);
    if (url === placeholder) return;
    const image = pendingImage = new Image();
    image.crossOrigin = 'anonymous';
    image.onload = () => {
      if (request !== item) return;
      pendingImage=null;
      // Use the ordinary full-size cover while online. Save a small screen-sized fallback.
      display(image.src);
      if (window.vibefyPreferences?.rememberQueue === false) return;
      try {
        const canvas=document.createElement('canvas'), scale=Math.min(1,640/Math.max(image.naturalWidth,image.naturalHeight));
        canvas.width=Math.max(1,Math.round(image.naturalWidth*scale));
        canvas.height=Math.max(1,Math.round(image.naturalHeight*scale));
        canvas.getContext('2d').drawImage(image,0,0,canvas.width,canvas.height);
        let thumb=canvas.toDataURL('image/jpeg',.87);
        if(thumb.length>=240000)thumb=canvas.toDataURL('image/jpeg',.72);
        if(thumb.length<240000){saved={id,url,image:thumb};localStorage.setItem(key,JSON.stringify(saved));}
      } catch {}
    };
    image.onerror = () => {
      if(request!==item)return;
      if(image.src!==original && original!==placeholder){image.src=original;return;}
      pendingImage=null;item.failed=Date.now();
      // Some artwork hosts allow display but disallow reading pixels for offline storage.
      if(!cached)display(url);
    };
    image.src=url;
  }
  for(const img of images)img.addEventListener('error',()=>{
    if(request && img.getAttribute('src')===request.url && request.original!==request.url){
      img.src=request.original;return;
    }
    const fallback=request?.id===saved?.id && saved ? saved.image : placeholder;
    if(img.getAttribute('src')!==fallback)img.src=fallback;
  });
  window.addEventListener('online',()=>{if(request?.failed){const {id,url,original}=request;request=null;cover(id,original,url);}});
  window.addEventListener('vibefy-preferences',()=>{
    if(window.vibefyPreferences?.rememberQueue===false){saved=null;try{localStorage.removeItem(key);}catch{}}
  });

  // Only app catalogue audio with a bounded response can enter this in-memory lookahead.
  const limit=4*1024*1024, pool=new Map();
  let activeUrl;
  async function buffer(url,item) {
    try {
      const response=await fetch(url,{signal:item.controller.signal,credentials:'omit'});
      const size=Number(response.headers.get('content-length')), type=response.headers.get('content-type')||'';
      if(!response.ok || !(size>0 && size<=limit) || !/^audio\//i.test(type) || !response.body){item.controller.abort();return;}
      const reader=response.body.getReader(), chunks=[];
      let bytes=0;
      while(true){
        const {value,done}=await reader.read();
        if(done)break;
        bytes+=value.length;
        if(bytes>limit){item.controller.abort();return;}
        chunks.push(value);
      }
      if(bytes===size && pool.get(url)===item)item.blob=new Blob(chunks,{type});
    } catch { /* Regular streaming remains available. */ }
  }
  function warm(urls) {
    const wanted=ios && !navigator.connection?.saveData ? [...new Set(urls)].slice(0,2) : [];
    for(const [url,item] of pool)if(!wanted.includes(url)){item.controller.abort();pool.delete(url);}
    for(const url of wanted)if(!pool.has(url)){
      const item={controller:new AbortController()};pool.set(url,item);buffer(url,item);
    }
  }
  function prepared(url) {
    const blob=pool.get(url)?.blob;
    if(!blob){pool.get(url)?.controller.abort();pool.delete(url);return '';}
    if(activeUrl)URL.revokeObjectURL(activeUrl);
    activeUrl=URL.createObjectURL(blob);
    pool.delete(url);
    return activeUrl;
  }
  document.getElementById('audio').addEventListener('loadstart',()=>{
    if(activeUrl && document.getElementById('audio').getAttribute('src')!==activeUrl){URL.revokeObjectURL(activeUrl);activeUrl=null;}
  });
  window.vibefyMobileMedia={ios,cover,warm,prepared};
})();
