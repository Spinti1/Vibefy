'use strict';
(() => {
 const make=(tag,copy,cls)=>{const el=document.createElement(tag);el.textContent=copy;if(cls)el.className=cls;return el;};
 const button=(copy,run)=>{const el=make('button',copy,'button small');el.type='button';el.onclick=run;return el;};
 const section=make('section','','unreleased-home');
 const open=button('Unreleased World',show);
 window.vibefyUI.labelIcon(open,'list-music','Unreleased World');
 section.append(open);
 document.getElementById('juice-home-section').before(section);
 function visibility(){
  section.hidden=!window.vibefyBrowserMods?.unreleased;
  if(section.hidden&&dialog.open)dialog.close();
 }
 window.addEventListener('vibefy-mods',visibility);

 const dialog=make('dialog','','unreleased-catalogue');
 const title=make('h2','Unreleased World');title.id='unreleased-title';
 dialog.setAttribute('aria-labelledby',title.id);
 const close=button('Close',()=>dialog.close());
 window.vibefyUI.setIcon(close,'x');close.className='icon-button';close.setAttribute('aria-label','Close');
 const header=make('div','','dialog-header');header.append(title,close);
 const filters=make('div','','setting-actions');
 const back=button('Back',goBack);
 window.vibefyUI.labelIcon(back,'arrow-left','Back');
 const trackTab=button('Recent tracks',()=>setView('tracks'));
 const artistTab=button('Artists',()=>setView('artists'));
 const search=make('input','','unreleased-search');search.type='search';search.placeholder='Filter catalogue';search.setAttribute('aria-label','Filter catalogue');search.maxLength=100;
 filters.append(back,trackTab,artistTab,search);
 const status=make('p','','fine-print');status.setAttribute('role','status');
 const list=make('ul','','unreleased-list');
 const more=button('Show more',()=>{limit+=40;render();});
 const retry=button('Retry',()=>load(true));retry.hidden=true;
 dialog.append(header,filters,status,list,more,retry);document.body.append(dialog);
 let data=null,view='tracks',limit=40,loading=false,loadedAt=0;
 let detail=null,detailRequest=0;
 const trail=[],details=new Map();
 function setView(next){view=next;search.value='';limit=40;render();}
 search.oninput=()=>{limit=40;render();};
 function show(){if(!dialog.open)dialog.showModal();if(detail)render();else load();}
 function goBack(){
  detailRequest++;detail=trail.pop()??null;search.value='';limit=40;render();
 }
 function entryPath(row){
  if(row.path)return row.path;
  if(!row.url)return '';
  try{
   const url=new URL(row.url);
   return url.origin==='https://www.unreleased.world'?url.pathname.replace(/^\/+|\/+$/g,''):'';
  }catch{return '';}
 }
 async function openDetail(path){
  if(!/^[a-z0-9_-]{1,100}(?:\/[a-z0-9_-]{1,100})?$/i.test(path))return;
  const request=++detailRequest;
  try{
   let next=details.get(path);
   if(!next){
    status.textContent='Loading catalogue…';
    const response=await fetch('/api/unreleased-world/'+path,{signal:AbortSignal.timeout(18000)});
    if(!response.ok)throw Error();
    next=await response.json();
    if(!Array.isArray(next.albums)||!Array.isArray(next.tracks))throw Error();
    if(details.size>=24)details.delete(details.keys().next().value);
    details.set(path,next);
   }
   if(request!==detailRequest)return;
   trail.push(detail);detail=next;search.value='';limit=40;render();
  }catch{if(request===detailRequest)status.textContent='Catalogue unavailable. Try again shortly.';}
 }
 function time(duration){
  const parsed=/^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$/.exec(duration||'');
  if(!parsed)return '';
  const seconds=3600*(Number(parsed[1])||0)+60*(Number(parsed[2])||0)+(Number(parsed[3])||0);
  return seconds?Math.floor(seconds/60)+':'+String(seconds%60).padStart(2,'0'):'';
 }
 function render(){
  title.textContent=detail?.title||'Unreleased World';
  back.hidden=!detail;
  trackTab.hidden=artistTab.hidden=!!detail;
  trackTab.setAttribute('aria-pressed',String(view==='tracks'));
  artistTab.setAttribute('aria-pressed',String(view==='artists'));
  more.hidden=true;
  if(!data)return;
  const query=search.value.trim().toLocaleLowerCase();
  const rows=detail?[...detail.albums,...detail.tracks]:data[view];
  const matches=rows.filter(row=>[row.title,row.artist,row.name].some(part=>part?.toLocaleLowerCase().includes(query)));
  list.replaceChildren(...matches.slice(0,limit).map(row=>{
   const item=make('li','',''),path=entryPath(row);
   const link=path?button('',()=>openDetail(path)):make('div','','');
   link.className='unreleased-row';
   const art=make('span','','unreleased-cover');
   const cover=row.image||detail?.image;
   if(cover){const image=new Image();image.src=cover;image.alt='';image.loading='lazy';image.onerror=()=>art.replaceChildren(window.vibefyUI.icon('music'));art.append(image);}
   else art.append(window.vibefyUI.icon('music'));
   const copy=make('span','','unreleased-copy');
   const detail=row.artist??(row.trackCount==null?'':`${row.trackCount.toLocaleString()} tracks`);
   copy.append(make('strong',row.title||row.name),make('small',detail));
   link.append(art,copy);
   if(path)link.append(window.vibefyUI.icon('chevron-right'));
   else if(row.duration)link.append(make('small',time(row.duration)));
   item.append(link);return item;
  }));
  more.hidden=matches.length<=limit;
  status.textContent=matches.length
   ? (detail&&!detail.albums.length?'Audio playback is unavailable for this tracklist.':'')
   : query?'No matches.':'No tracks are available.';
 }
 async function load(force=false){
  if(loading)return;
  if(!force&&data&&Date.now()-loadedAt<300000){render();return;}
  loading=true;retry.hidden=true;
  if(!data)status.textContent='Loading catalogue…';
  try{
   const response=await fetch('/api/unreleased-world',{signal:AbortSignal.timeout(24000)});
   if(!response.ok)throw Error();
   const next=await response.json();
   if(!Array.isArray(next.artists)||!Array.isArray(next.tracks))throw Error();
   data=next;loadedAt=Date.now();render();
  }catch{
   status.textContent='Catalogue unavailable. Try again shortly.';retry.hidden=false;
  }finally{loading=false;}
 }
 visibility();
})();
