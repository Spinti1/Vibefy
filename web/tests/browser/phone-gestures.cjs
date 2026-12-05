const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium,webkit}=require('playwright');
const root=path.resolve(__dirname,'../../public');
const mime={'.html':'text/html','.js':'application/javascript','.css':'text/css','.svg':'image/svg+xml','.png':'image/png','.json':'application/json','.webmanifest':'application/manifest+json','.woff2':'font/woff2'};
const songs=['Demo One','Demo Two'].map((title,i)=>({id:'jv:00000000-0000-4000-8000-00000000000'+i,title,artist:'Demo Artist',album:'Demo Album',duration:60,image:'/assets/icon.png'}));
(async()=>{
 const browser=process.argv.includes('--webkit') ? await webkit.launch() : await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE_PATH,headless:true,args:['--disable-component-update','--autoplay-policy=no-user-gesture-required']});
 try{
 const page=await browser.newPage({viewport:{width:390,height:844},hasTouch:true,isMobile:true,serviceWorkers:'block'});const errors=[];
 page.on('pageerror',e=>{errors.push(e.message);console.error(e.message,e.stack);});page.setDefaultTimeout(4500);
 await page.route('**/*',async r=>{
  const u=new URL(r.request().url());if(u.hostname==='api.juicevault.xyz'){
   const buf=Buffer.alloc(44+8000*60);buf.write('RIFF');buf.writeUInt32LE(buf.length-8,4);buf.write('WAVEfmt ',8);buf.writeUInt32LE(16,16);buf.writeUInt16LE(1,20);buf.writeUInt16LE(1,22);buf.writeUInt32LE(8000,24);buf.writeUInt32LE(8000,28);buf.writeUInt16LE(1,32);buf.writeUInt16LE(8,34);buf.write('data',36);buf.writeUInt32LE(buf.length-44,40);buf.fill(128,44);
   return r.fulfill({contentType:'audio/wav',body:buf,headers:{'Access-Control-Allow-Origin':'*'}});}
  if(u.hostname!=='vibefy.test')return r.abort();
  if(u.pathname.startsWith('/api/'))return r.fulfill({json:u.pathname==='/api/search'?{tracks:songs,artists:[]} : {}});
  const file=path.join(root,u.pathname==='/web'?'app.html':u.pathname);
  if(!fs.existsSync(file))return r.fulfill({status:404,body:''});
  return r.fulfill({contentType:mime[path.extname(file)]||'application/octet-stream',body:fs.readFileSync(file)});
 });
 await page.goto('https://vibefy.test/web');
 const $=s=>page.locator(s); await $('#phone-dock').waitFor();
 const rect=async s=>$(s).boundingBox();


 // Chromium accepts actual touch input through DevTools. WebKit uses pointer events on the same DOM targets.
 const actualChromium=!process.argv.includes('--webkit');
 const cdp=actualChromium?await page.context().newCDPSession(page):null;
 async function touch(sel,x=.5,y=.5,dx=0,dy=0,hold=0) {
  await $(sel).scrollIntoViewIfNeeded();const box=await rect(sel);assert(box,sel);
  const a={x:box.x+box.width*x,y:box.y+box.height*y},b={x:a.x+dx,y:a.y+dy};
  if(cdp){
   async function send(type,p){await cdp.send('Input.dispatchTouchEvent',{type,touchPoints:p?[p]:[]});}
   await send('touchStart',a);
   if(hold)await page.waitForTimeout(hold);
   if(dx||dy){await send('touchMove',{x:(a.x+b.x)/2,y:(a.y+b.y)/2});await send('touchMove',b);}
   await send('touchEnd');
  }else{
   await $(sel).evaluate((el,p)=>{window.touchTestTarget=document.elementFromPoint(p.x,p.y);window.touchTestTarget.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true,isPrimary:true,pointerType:'touch',pointerId:8,clientX:p.x,clientY:p.y}));},a);
   if(hold)await page.waitForTimeout(hold);
   await page.evaluate(({b,dx,dy})=>{for(const t of [...(dx||dy?['pointermove']:[]),'pointerup'])window.touchTestTarget.dispatchEvent(new PointerEvent(t,{bubbles:true,isPrimary:true,pointerType:'touch',pointerId:8,clientX:b.x,clientY:b.y}));},{b,dx,dy});
  }
 }
 await page.evaluate(tracks=>{const b=window.vibefyWebLibrary;b.save({id:'local:test',title:'Practice',tracks});b.open('local:test');},songs);
 await $('#collection-tracks .track-play').first().click();
 await $('#open-now').click();await $('#gesture-guide[open]').waitFor();
 const demo='.gesture-target';
 async function count(n){await page.waitForFunction(n=>document.querySelector('#gesture-count').textContent===n+' / 8',n);}
 await touch(demo);await count(1);assert.match(await page.locator("#gesture-feedback").innerText(),/across the cover/);
 await touch(demo,.65,.5,-65,0);assert.match(await page.locator("#gesture-feedback").innerText(),/Next song/);await count(2);
 await touch(demo);await touch(demo);await count(3);
 await touch(demo,.5,.75,0,-50);await count(4);
 await touch(demo,.5,.25,0,50);await count(5);
 await touch(demo,.15,.65,0,-45);await count(5);assert.match(await page.locator("#gesture-feedback").innerText(),/right edge/);await touch(demo,.85,.65,0,-45);await count(6);
 await touch(demo+' input',.25,.5,65,0);await count(7);
 await touch(demo,.35,.5,0,0,530);await count(8);
 await touch(demo,.75,.5,-65,0);await $('#gesture-guide').waitFor({state:'hidden'});
 assert.equal(await $('#collection-tracks .track-row').count(),2);
 const art='#now-dialog .now-artwork';
 // Start in the margins beside the image, with room for a downward drag to scroll the sheet.
 const sheet=$('#now-dialog');
 await sheet.evaluate(el=>{
  const spacer=document.createElement('div');spacer.id='test-scroll-space';spacer.style.height='800px';el.append(spacer);
  el.scrollTop=42;
 });
 const scrollTop=await sheet.evaluate(el=>el.scrollTop);
 assert(scrollTop>0);
 const coverBox=await rect(art);
 const inset=9/coverBox.width;
 await touch(art,-inset,.35,0,66);
 assert(Number(await sheet.evaluate(el=>el.style.getPropertyValue('--player-dimming')))>0,'left margin should dim the player');
 assert.equal(await sheet.evaluate(el=>el.scrollTop),scrollTop);
 const oldVol=await $('#volume').inputValue();
 await touch(art,1+inset,.35,0,66);
 assert(Number(await $('#volume').inputValue())<Number(oldVol),'right margin should lower the volume');
 assert.equal(await sheet.evaluate(el=>el.scrollTop),scrollTop);
 if(cdp){
  await touch('#now-dialog .now-heading',.5,.5,0,-52);
  await page.waitForFunction(top=>document.getElementById('now-dialog').scrollTop>top,scrollTop);
 }
 await sheet.evaluate(el=>{el.querySelector('#test-scroll-space').remove();el.scrollTop=0;});
 await touch(art,.7,.5,-60,0);await page.waitForFunction(()=>document.querySelector('#mini-title').textContent==='Demo Two');
 await touch(art,.2,.5,60,0);await page.waitForFunction(()=>document.querySelector('#mini-title').textContent==='Demo One');
 await page.evaluate(()=>{window.toggles=0;document.querySelector('#now-play').addEventListener('click',()=>window.toggles++);});
 await touch(art);await touch(art);assert.equal(await page.evaluate(()=>window.toggles),1);
 await touch(art,.5,.4,0,55);await $('#now-dialog').waitFor({state:'hidden'});
 await touch('#open-now',.5,.65,0,-50);await $('#now-dialog[open]').waitFor();assert(!await $('#gesture-guide').isVisible());
 await touch('#now-dialog > .dialog-header',.5,.4,0,55);
 const row='#collection-tracks .track-row:first-child .track-play';
 await touch(row,.4,.5,0,0,550);await $('#direct-actions').waitFor();assert(await $('#direct-actions button').count()>1);
 await page.evaluate(()=>document.querySelector('#direct-actions').hidePopover());
 await touch(row,.4,.5,55,0);
 await touch(row,.6,.5,-55,0);await $('#direct-actions').waitFor();assert.equal(await $('#direct-actions button').count(),1);assert.match(await $('#direct-actions').innerText(),/Remove/);
 assert.equal(await $('#collection-tracks .track-row').count(),2);
 assert.deepEqual(errors,[]);
 console.log('Verified all eight practice steps, cover gestures, mini-player and playlist actions.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
