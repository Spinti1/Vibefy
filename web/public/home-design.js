'use strict';
(() => {
 const byId=id=>document.getElementById(id);
 const home=byId('home-view'), view=byId('view');
 const reduced=()=>window.vibefyPreferences?.reducedMotion||matchMedia('(prefers-reduced-motion: reduce)').matches;
 // Downsample the decoded artwork directly. No pixel readback, image fetch or
 // full-screen blur, even when a CDN disallows reading canvas data.
 const cover=byId('mini-cover');
 const layers=[0,1].map(()=>{
  const canvas=document.createElement('canvas');
  canvas.width=canvas.height=3;
  canvas.className='cover-wash';
  canvas.setAttribute('aria-hidden','true');
  view.before(canvas);
  return canvas;
 });
 let last='',front=0;
 function tint(){
  const src=cover.currentSrc||cover.src;
  if(!cover.naturalWidth||!src||src.endsWith('/assets/icon.png')){
   last='';layers.forEach(el=>el.classList.remove('lit'));return;
  }
  if(src===last)return;
  const canvas=layers[1-front],ctx=canvas.getContext('2d');
  if(!ctx)return;
  ctx.clearRect(0,0,3,3);
  ctx.drawImage(cover,0,0,3,3);
  layers[front].classList.remove('lit');
  canvas.classList.add('lit');
  front=1-front;last=src;
 }
 cover.addEventListener('load',tint);
 if(cover.complete)tint();
 let animation;
 const observer=new MutationObserver(changes=>{
  const target=changes.filter(change=>change.oldValue!==null).map(change=>change.target).find(el=>!el.hidden&&el.getClientRects().length);
  if(!target||reduced()||!target.animate)return;
  animation?.cancel();
  animation=target.animate([{opacity:.55,transform:'translateY(8px)'},{opacity:1,transform:'none'}],
   {duration:220,easing:'cubic-bezier(.2,.8,.2,1)'});
 });
 for(const id of ['home-view','library-view','search-view','collection-detail','library-collections']){
  const page=byId(id);
  if(page)observer.observe(page,{attributes:true,attributeFilter:['hidden'],attributeOldValue:true});
 }
 const key='vibefy-home-order-v1';
 const sections=new Map([
  ['library',['Overview',home.querySelector('.home-panels')]],
  ['vibefy',['Vibefy playlists',byId('vibefy-playlist-section')]],
  ['youtube',['YouTube',byId('youtube-library-section')]],
  ['juice',['JuiceVault',byId('juice-home-section')]]
 ]);
 const initial=[...sections.keys()];
 let order=initial.slice();
 try{
  const saved=JSON.parse(localStorage.getItem(key));
  if(Array.isArray(saved))order=[...new Set([...saved.filter(id=>sections.has(id)),...initial])];
 }catch{}
 const editor=document.createElement('div'),button=document.createElement('button');
 editor.className='home-arrange';editor.hidden=true;
 button.className='button small home-customize';button.textContent='Customize';
 button.setAttribute('aria-expanded','false');
 const heading=document.createElement('div');
 heading.className='home-title-row';
 const title=byId('home-greeting');
 title.before(heading);heading.append(title,button);heading.after(editor);
 function apply(save){
  const before=byId('hidden-section');
  for(const id of order)home.insertBefore(sections.get(id)[1],before);
  if(save)try{localStorage.setItem(key,JSON.stringify(order));}catch{}
 }
 if(order.join()!==initial.join())apply(false);
 const cards=['library','stats','accounts'];
 const panel=home.querySelector('.home-panels');
 const cardKey='vibefy-home-cards-v1';
 let cardOrder;
 try{
  const saved=JSON.parse(localStorage.getItem(cardKey));
  if(Array.isArray(saved)&&saved.length===3&&cards.every(id=>saved.includes(id)))cardOrder=saved;
 }catch{}
 function arrangeCards(){
  if(!cardOrder){
   panel.removeAttribute('data-custom-order');
   return;
  }
  panel.dataset.customOrder='true';
  const widths={library:'minmax(300px,1fr)',stats:'minmax(220px,296px)',accounts:'216px'};
  for(const [mode,ids] of [['all',cardOrder],['guest',cardOrder.filter(id=>id!=='stats')]]){
   panel.style.setProperty('--'+mode+'-areas','"'+ids.join(' ')+'"');
   panel.style.setProperty('--'+mode+'-width',ids.map(id=>widths[id]).join(' '));
   panel.style.setProperty('--'+mode+'-stack',ids.map(id=>'"'+id+'"').join(' '));
  }
 }
 arrangeCards();
 function group(title,ids,labels,commit){
  const heading=document.createElement('strong');
  heading.textContent=title;editor.append(heading);
  const rows=[];
  function move(from,to){
   if(from===to||to<0||to>=ids.length)return;
   const next=ids.slice();
   next.splice(to,0,...next.splice(from,1));
   commit(next);
   render();
   editor.querySelector('[data-grip="'+title+':'+ids[from]+'"]').focus({preventScroll:true});
  }
  ids.forEach((id,index)=>{
   const row=document.createElement('button');
   row.dataset.grip=title+':'+id;row.textContent=labels(id);row.className='section-grip';
   row.setAttribute('aria-label','Move '+row.textContent+' with drag or arrow keys');
   row.onkeydown=e=>{
    if(!['ArrowUp','ArrowDown'].includes(e.key))return;
    e.preventDefault();move(index,index+(e.key==='ArrowUp'?-1:1));
   };
   let start,to;
   row.onpointerdown=e=>{
    if(!e.isPrimary||e.button!==0)return;
    row.setPointerCapture(e.pointerId);start=e.clientY;to=index;
    row.classList.add('held');
   };
   row.onpointermove=e=>{
    if(!row.hasPointerCapture(e.pointerId))return;
    const dy=Math.max(-index*50,Math.min((ids.length-index-1)*50,e.clientY-start));
    to=Math.max(0,Math.min(ids.length-1,index+Math.round(dy/(row.offsetHeight+6))));
    row.style.transform='translateY('+dy+'px)';
    rows.forEach((item,i)=>item.classList.toggle('drop-here',i===to&&to!==index));
   };
   row.onpointerup=e=>{
    if(!row.hasPointerCapture(e.pointerId))return;
    if(to===index)render();else move(index,to);
   };
   row.onpointercancel=render;
   rows.push(row);editor.append(row);
  });
 }
 function render(){
  editor.replaceChildren();
  const ids=order.filter(id=>id!=='juice'||!sections.get(id)[1].hidden);
  group('Sections',ids,id=>sections.get(id)[0],next=>{
   order=order.map(id=>ids.includes(id)?next.shift():id);
   apply(true);
  });
  const guest=byId('stats-card').hidden;
  const defaults=matchMedia(guest?'(max-width:650px)':'(max-width:1180px)').matches?['stats','accounts','library']:cards;
  const visible=(cardOrder||defaults).filter(id=>id!=='stats'||!guest);
  group('Overview cards',visible,id=>({library:'Your music',stats:'Listening stats',accounts:'Accounts'})[id],next=>{
   cardOrder=(cardOrder||defaults).map(id=>visible.includes(id)?next.shift():id);
   try{localStorage.setItem(cardKey,JSON.stringify(cardOrder));}catch{}
   arrangeCards();
  });
  const reset=document.createElement('button');
  reset.className='text-button';reset.textContent='Reset order';
  reset.onclick=()=>{
   order=initial.slice();apply(true);cardOrder=null;
   try{localStorage.removeItem(cardKey);}catch{}
   arrangeCards();render();
  };
  editor.append(reset);
 }
 button.onclick=()=>{
  editor.hidden=!editor.hidden;
  button.textContent=editor.hidden?'Customize':'Done';
  button.setAttribute('aria-expanded',String(!editor.hidden));
  if(!editor.hidden)render();
 };
})();
