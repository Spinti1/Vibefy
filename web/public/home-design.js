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
 let last='',front=0,revision=0;
 async function tint(){
  const generation=++revision;
  const src=cover.currentSrc||cover.src;
  if(!cover.naturalWidth||!src||src.endsWith('/assets/icon.png')){
   last='';layers.forEach(el=>el.classList.remove('lit'));return;
  }
  if(src===last)return;
  // WebKit can fire load before the bitmap is ready to paint. Ignore a late
  // decode after a skip, including when a previous URL gets reused.
  if(cover.decode){
   try{await cover.decode();}catch{return;}
   if(generation!==revision||src!==(cover.currentSrc||cover.src))return;
  }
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
 const panel=home.querySelector('.home-panels');
 const sections=new Map([
  ['library',panel],['vibefy',byId('vibefy-playlist-section')],
  ['youtube',byId('youtube-library-section')],['juice',byId('juice-home-section')]
 ]);
 const cards=new Map([
  ['library',panel.querySelector('.welcome-card')],['stats',byId('stats-card')],
  ['accounts',panel.querySelector('.home-accounts')]
 ]);
 const key='vibefy-home-order-v1',cardKey='vibefy-home-cards-v1';
 const heading=document.createElement('div'),title=byId('home-greeting');
 heading.className='home-title-row';
 title.before(heading);heading.append(title);

 function readOrder(name){
  try{
   const saved=JSON.parse(localStorage.getItem(name));
   if(Array.isArray(saved))return [...new Set(saved.filter(id=>typeof id==='string'))];
  }catch{}
  return [];
 }
 function save(name,ids){
  try{localStorage.setItem(name,JSON.stringify(ids));}catch{}
 }
 const initial=[...sections.keys()];
 let order=[...new Set([...readOrder(key).filter(id=>sections.has(id)),...initial])];
 let cardOrder=readOrder(cardKey);
 if(cardOrder.length!==cards.size||!cardOrder.every(id=>cards.has(id)))cardOrder=null;
 function applySections(){
  // Leave search, Jam and hidden playlists in their original slots.
  const slots=[...home.children].filter(node=>[...sections.values()].includes(node)).map(node=>{
   const marker=document.createComment('');
   node.replaceWith(marker);return marker;
  });
  slots.forEach((slot,i)=>slot.replaceWith(sections.get(order[i])));
 }
 if(order.join()!==initial.join())applySections();
 function arrangeCards(){
  if(!cardOrder)return;
  panel.dataset.customOrder='true';
  const widths={library:'minmax(320px,1fr)',stats:'minmax(238px,296px)',accounts:'216px'};
  for(const [mode,ids] of [['all',cardOrder],['guest',cardOrder.filter(id=>id!=='stats')]]){
   panel.style.setProperty('--'+mode+'-areas','"'+ids.join(' ')+'"');
   panel.style.setProperty('--'+mode+'-width',ids.map(id=>mode==='guest'?(id==='library'?'minmax(0,1fr)':'194px'):widths[id]).join(' '));
   panel.style.setProperty('--'+mode+'-stack',ids.map(id=>'"'+id+'"').join(' '));
  }
  const [a,b,c]=cardOrder;
  panel.style.setProperty('--tablet-areas','"'+a+' '+b+'" "'+c+' '+c+'"');
  panel.style.setProperty('--tablet-width',a==='accounts'?'minmax(200px,1fr) minmax(240px,1.3fr)':'minmax(240px,1.3fr) minmax(200px,1fr)');
 }
 arrangeCards();
 const visible=el=>!!el?.getClientRects().length;
 function cardIds(){
  if(cardOrder)return cardOrder;
  // Read the active CSS layout, including the two-column tablet breakpoint.
  const areas=getComputedStyle(panel).gridTemplateAreas.match(/library|stats|accounts/g)||[];
  return [...new Set([...areas,...cards.keys()])];
 }
 function move(ids,from,to,allowed){
  const shown=ids.filter(allowed),a=shown.indexOf(from),b=shown.indexOf(to);
  if(a<0||b<0||a===b)return null;
  shown.splice(b,0,...shown.splice(a,1));
  let i=0;
  return ids.map(id=>allowed(id)?shown[i++]:id);
 }
 const grids=new Map();
 for(const id of ['home-collections','youtube-saved-playlists','juice-catalog','juice-playlists','hidden-collections']){
  const grid=byId(id);
  if(!grid)continue;
  const name='vibefy-home-tiles-v1:'+id;
  let saved=readOrder(name);
  function restore(){
   if(!saved.length)return;
   const rank=new Map(saved.map((id,i)=>[id,i]));
   const tiles=[...grid.children];
   const index=el=>rank.get(el.dataset.homeTile)??Infinity;
   const sorted=tiles.slice().sort((a,b)=>index(a)-index(b));
   if(sorted.some((el,i)=>el!==tiles[i]))grid.replaceChildren(...sorted);
  }
  grids.set(grid,ids=>{saved=ids;save(name,ids);restore();});
  new MutationObserver(restore).observe(grid,{childList:true});
  restore();
 }
 for(const [id,el] of cards)el.dataset.homeCard=id;
 for(const [id,el] of sections)el.dataset.homeSection=id;
 for(const el of home.querySelectorAll('[data-home-card] h2, [data-home-section] > .section-label h2')){
  el.tabIndex=0;
  el.setAttribute('aria-keyshortcuts','Alt+ArrowUp Alt+ArrowDown Alt+ArrowLeft Alt+ArrowRight');
 }
 function source(el){
  const tile=el.closest('[data-home-tile]');
  if(tile&&grids.has(tile.parentElement))return {node:tile,grid:tile.parentElement};
  if(el.closest('button,a,input,select,textarea,[role=button],[contenteditable],label'))return;
  const node=el.closest('[data-home-card],.section-label')?.closest('[data-home-card],[data-home-section]');
  if(node&&home.contains(node))return {node};
 }
 function destination(d,el){
  if(!el||!home.contains(el))return;
  if(d.grid){
   const tile=el.closest('[data-home-tile]');
   return tile?.parentElement===d.grid?tile:null;
  }
  const section=el.closest('[data-home-section]');
  if(d.node.dataset.homeCard&&section===panel)return el.closest('[data-home-card]');
  return section;
 }
 function drop(d,to){
  if(!to||!visible(to)||!visible(d.node)||d.node===to)return;
  if(d.grid){
   if(d.node.parentElement!==d.grid||to.parentElement!==d.grid)return;
   const ids=[...d.grid.children].map(el=>el.dataset.homeTile);
   const next=move(ids,d.node.dataset.homeTile,to.dataset.homeTile,()=>true);
   if(next)grids.get(d.grid)(next);
  }else if(to.dataset.homeCard){
   const next=move(cardIds(),d.node.dataset.homeCard,to.dataset.homeCard,id=>visible(cards.get(id)));
   if(next){cardOrder=next;arrangeCards();save(cardKey,next);}
  }else{
   const next=move(order,d.node.dataset.homeSection||'library',to.dataset.homeSection,id=>visible(sections.get(id)));
   if(next){order=next;applySections();save(key,next);}
  }
 }
 home.addEventListener('keydown',e=>{
  if(!e.altKey||!['ArrowLeft','ArrowUp','ArrowDown','ArrowRight'].includes(e.key))return;
  const d=source(e.target);
  if(!d)return;
  const nodes=d.grid?[...d.grid.children]:d.node.dataset.homeCard?cardIds().map(id=>cards.get(id)):order.map(id=>sections.get(id));
  const shown=nodes.filter(visible),step=['ArrowLeft','ArrowUp'].includes(e.key)?-1:1;
  e.preventDefault();
  drop(d,shown[shown.indexOf(d.node)+step]);e.target.focus({preventScroll:true});
  d.node.scrollIntoView({block:'nearest'});
 });

 let drag,blockedClick=false;
 function point(d){
  const to=destination(d,document.elementFromPoint(d.x,d.y));
  if(to!==d.to){
   d.to?.classList.remove('home-drop');d.to=to;
   if(to&&to!==d.node)to.classList.add('home-drop');
  }
 }
 function scroll(d){
  if(d!==drag||!d.active)return;
  const bounds=view.getBoundingClientRect();
  const top=Math.max(0,bounds.top),bottom=Math.min(innerHeight,bounds.bottom);
  const delta=Math.min(15,Math.max(-15,(Math.max(0,d.y-bottom+75)-Math.max(0,top+45-d.y))*.28));
  if(delta&&d.x>=bounds.left&&d.x<=bounds.right){
   const old=view.scrollTop;
   view.scrollTop+=delta;
   if(view.scrollTop!==old)point(d);
  }
  d.frame=requestAnimationFrame(()=>scroll(d));
 }
 function begin(d){
  if(d!==drag||!visible(d.node))return cancel();
  d.active=true;
  d.node.classList.add('home-held');
  if(home.hasPointerCapture?.(d.pointer)===false){
   try{home.setPointerCapture(d.pointer);}catch{}
  }
  point(d);
 }
 function cancel(){
  const d=drag;
  if(!d)return;
  drag=null;
  clearTimeout(d.timer);cancelAnimationFrame(d.frame);
  d.node.classList.remove('home-held');d.to?.classList.remove('home-drop');
  if(home.hasPointerCapture?.(d.pointer))home.releasePointerCapture(d.pointer);
  blockedClick=!!d.active;
 }
 home.addEventListener('pointerdown',e=>{
  if(drag||!e.isPrimary||e.button!==0)return cancel();
  const item=source(e.target);
  if(!item)return;
  const d=drag={...item,pointer:e.pointerId,x:e.clientX,y:e.clientY,touch:e.pointerType==='touch'};
  if(d.touch)d.timer=setTimeout(()=>begin(d),320);
 });
 window.addEventListener('pointerdown',e=>{
  blockedClick=false;
  if(drag&&drag.pointer!==e.pointerId)cancel();
 },true);
 window.addEventListener('pointermove',e=>{
  const d=drag;
  if(!d||e.pointerId!==d.pointer)return;
  if(!d.active){
   if(Math.hypot(e.clientX-d.x,e.clientY-d.y)<(d.touch?9:5))return;
   if(d.touch)return cancel();
   begin(d);
  }
  d.x=e.clientX;d.y=e.clientY;point(d);
  if(!d.frame)scroll(d);
 });
 window.addEventListener('pointerup',e=>{
  const d=drag;
  if(!d||e.pointerId!==d.pointer)return;
  if(d.active){d.x=e.clientX;d.y=e.clientY;point(d);}
  cancel();
  if(d.active)drop(d,d.to);
 });
 home.addEventListener('touchmove',e=>{
  if(drag?.active&&drag.touch&&e.cancelable)e.preventDefault();
 },{passive:false});
 home.addEventListener('dragstart',e=>{if(drag)e.preventDefault();});
 home.addEventListener('contextmenu',e=>{if(drag?.touch){e.preventDefault();e.stopImmediatePropagation();}},true);
 home.addEventListener('click',e=>{
  if(blockedClick&&e.detail){e.preventDefault();e.stopImmediatePropagation();blockedClick=false;}
 },true);
 window.addEventListener('pointercancel',cancel);
 home.addEventListener('lostpointercapture',e=>{if(e.target===home)cancel();});
 window.addEventListener('blur',cancel);
 document.addEventListener('visibilitychange',cancel);
 window.addEventListener('keydown',e=>{if(e.key==='Escape')cancel();});
})();
