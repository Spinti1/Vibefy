'use strict';
(() => {
 const root=document.getElementById('juice-catalog');
 const library=window.vibefyWebLibrary;
 if(!root||!library||!window.vibefyJuice)return;
 const sections=[
  ['all','All songs','list-music'],['sessions','Sessions','clock'],
  ['stem','Stems','audio-lines'],['cut','Cut Files','layout-list'],
  ['freestyle','Freestyles','mic'],['released','Released','play-filled'],
  ['instrumental','Instrumentals','music'],['acapella','Acapellas','user'],
  ['remaster','Remasters','refresh-cw']
 ];
 const prefix='juice-catalog:', uuid=/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i;
 const active=()=>window.vibefyBrowserMods?.juicevault===true;
 let lists=new Map(),loaded=0,pending,controller,selection=0;
 function index(rows){
  const groups=new Map(sections.map(([key,title])=>[prefix+key,{
   id:prefix+key,title,tracks:[],archive:true
  }]));
  const seen=new Set();
  for(const row of rows){
   if(typeof row?.id!=='string'||!uuid.test(row.id)||typeof row.title!=='string'||!row.title.trim())continue;
   const id=row.id.toLowerCase();
   if(seen.has(id))continue;
   seen.add(id);
   const song=window.vibefyJuice.track({...row,id});
   groups.get(prefix+'all').tracks.push(song);
   if(row.is_session_edit===true)groups.get(prefix+'sessions').tracks.push(song);
   if(row.category!=='all'&&row.category!=='sessions')groups.get(prefix+row.category)?.tracks.push(song);
  }
  if(!seen.size)throw Error('JuiceVault returned no playable tracks.');
  return groups;
 }
 async function load(signal){
  const response=await fetch('https://api.juicevault.xyz/music/list',{
   credentials:'omit',redirect:'error',headers:{Accept:'application/json'},signal
  });
  if(!response.ok)throw Error('JuiceVault could not load the catalog. Try again shortly.');
  const limit=8*1024*1024;
  if(Number(response.headers.get('Content-Length'))>limit)throw Error('JuiceVault index too large.');
  const reader=response.body.getReader(),decoder=new TextDecoder();
  let bytes=0,body='';
  try{
   for(;;){
    const {value,done}=await reader.read();
    if(done)break;
    bytes+=value.byteLength;
    if(bytes>limit)throw Error('JuiceVault index too large.');
    body+=decoder.decode(value,{stream:true});
   }
  }finally{await reader.cancel();}
  const {songs}=JSON.parse(body+decoder.decode());
  if(!Array.isArray(songs)||songs.length>20000)throw Error('Invalid JuiceVault index.');
  const groups=index(songs);
  if(signal.aborted||!active())return;
  lists=groups;loaded=Date.now();render();
 }
 async function open(id,button){
  const ticket=++selection,origin=location.hash;
  if(!active())return;
  if(!loaded||Date.now()-loaded>=1800000){
   if(!pending){
    const request=new AbortController();
    controller=request;
    const timeout=setTimeout(()=>request.abort(),20000);
    pending=load(request.signal).finally(()=>{
     clearTimeout(timeout);
     if(controller===request){pending=null;controller=null;}
    });
   }
   button?.setAttribute('aria-busy','true');
   try{await pending;}
   catch{
    if(ticket!==selection||!active())return;
    library.toast(lists.has(id)?'Showing the last JuiceVault catalog.':'Could not load JuiceVault. Try again.');
   }finally{button?.removeAttribute('aria-busy');}
  }
  if(ticket===selection&&origin===location.hash&&active()&&lists.has(id))library.open(id);
 }
 function render(){
  root.replaceChildren();
  if(!active()){
   ++selection;controller?.abort();controller=pending=null;
   lists.clear();loaded=0;
   return;
  }
  for(const [key,title,icon] of sections){
   const id=prefix+key,list=lists.get(id);
   const button=document.createElement('button');
   button.type='button';button.className='juice-category';button.dataset.homeTile=id;
   const image=list?.tracks.find(t=>t.image)?.image;
   if(image){
    const img=document.createElement('img');img.alt='';img.loading='lazy';img.src=library.art(image);
    img.onerror=()=>img.replaceWith(window.vibefyUI.icon(icon));button.append(img);
   }else button.append(window.vibefyUI.icon(icon));
   const label=document.createElement('span');label.textContent=title;
   if(list){
    const count=document.createElement('small');count.textContent=list.tracks.length.toLocaleString()+' songs';label.append(count);
   }
   button.append(label);button.onclick=()=>open(id,button);root.append(button);
  }
 }
 window.vibefyJuiceCatalog={get:id=>active()?lists.get(id):undefined};
 window.addEventListener('vibefy-mods',()=>{
  const wasOpen=library.selected()?.archive;
  render();
  if(!active()&&(wasOpen||location.hash.includes('juice-catalog')))library.open(null);
 });
 function restore(){
  ++selection;
  if(!active()||!location.hash.startsWith('#library/juice-catalog'))return;
  let id;try{id=decodeURIComponent(location.hash.slice(9));}catch{return;}
  if(!lists.has(id)&&sections.some(([key])=>id===prefix+key))void open(id);
 }
 window.addEventListener('popstate',restore);
 render();restore();
})();
