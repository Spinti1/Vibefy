const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium,webkit}=require('playwright');
const root=path.resolve(__dirname,'../../public');
(async()=>{
 const browser=process.argv.includes('--webkit')?await webkit.launch():await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE_PATH});
 try{
  const context=await browser.newContext({viewport:{width:390,height:844},hasTouch:true,isMobile:true,userAgent:'iPhone',serviceWorkers:'block'});
  await context.route('**/*',async route=>{
   const url=new URL(route.request().url());
   if(url.host!=='phone.test')return route.abort();
   if(url.pathname.startsWith('/api/'))return route.fulfill({json:{}});
   const file=path.join(root,url.pathname==='/phone'?'app.html':url.pathname);
   if(!fs.existsSync(file))return route.fulfill({status:404});
   return route.fulfill({body:fs.readFileSync(file),contentType:({'.js':'text/javascript','.css':'text/css','.html':'text/html','.svg':'image/svg+xml','.png':'image/png'})[path.extname(file)]||'application/octet-stream'});
  });
  const errors=[];
  async function openPhone(){
   const page=await context.newPage();page.on('pageerror',e=>errors.push(String(e)));
   await page.goto('https://phone.test/phone');return page;
  }
  await context.addInitScript(()=>localStorage.setItem('vibefy-phone-gesture-guide-v2','1'));
  const page=await openPhone();
  await page.waitForFunction(()=>!!window.vibefyWebLibrary);
  await page.evaluate(()=>{
   queue=['First','Second','Third','Fourth'].map((title,i)=>({title,artist:'Test',duration:120,id:String(i+1).repeat(11)}));
   index=0;queueOrder=[0,2,1,3];embedded.active=true;
   openDialog('queue');
  });
  const popup=page.locator('#queue-dialog'),rows=popup.locator('.track-play');
  assert(await popup.evaluate(el=>el.matches(':modal')));
  await popup.evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)));
  const box=await popup.boundingBox();
  const viewport=await page.evaluate(()=>({h:innerHeight,w:innerWidth}));
  assert(Math.abs(box.y+box.height/2-viewport.h/2)<5,JSON.stringify({box,viewport,style:await popup.evaluate(el=>{const s=getComputedStyle(el);return [s.position,s.margin,s.inset,s.height,s.transform]})}));
  assert.equal(await rows.first().getAttribute('aria-label'),'Play Third by Test');
  await rows.first().evaluate(el=>{
   for(const [type,x] of [['pointerdown',210],['pointermove',175],['pointerup',110]]){
    el.dispatchEvent(new PointerEvent(type,{bubbles:true,cancelable:true,isPrimary:true,pointerType:'touch',pointerId:5,button:0,clientX:x,clientY:220}));
   }
  });
  assert.equal(await rows.count(),2);
  assert.deepEqual(await page.evaluate(()=>[current().title,...playOrder().slice(1).map(i=>queue[i].title)]),['First','Second','Fourth']);
  await rows.last().click();
  assert.equal(await page.evaluate(()=>current().title),'Fourth');
  assert.equal(await popup.isVisible(),false);
  assert(await page.locator('.home-accounts .account-action').first().evaluate(el=>el.offsetHeight>=44));
  await page.evaluate(()=>{
   const t=current();
   window.vibefyWebLibrary.lyrics=async()=>({synced:Array.from({length:45},(_,i)=>'[00:'+String(i).padStart(2,'0')+'.00]Line '+i).join('\n')});
   window.vibefyPlayerBridge.snapshot=()=>({track:t,position:28,paused:true,lyricsEligible:true});
   openDialog('now');
   document.dispatchEvent(new Event('vibefy-playback'));
  });
  const lines=page.locator('.phone-preview-lines'),follow=page.locator('.phone-lyrics-preview .lyric-follow');
  await lines.locator('.current').waitFor();
  await lines.evaluate(el=>{el.dispatchEvent(new WheelEvent('wheel',{deltaY:-100}));el.scrollTop=0;});
  assert(await follow.isVisible());
  const before=await page.evaluate(()=>[current().id,audio.currentTime,audio.paused]);
  await follow.click();
  assert.equal(await follow.isVisible(),false);
  assert.equal(await lines.locator('.current').textContent(),'Line 28');
  await page.waitForFunction(()=>document.querySelector('.phone-preview-lines').scrollTop>0);
  assert.deepEqual(await page.evaluate(()=>[current().id,audio.currentTime,audio.paused]),before);
  await page.evaluate(()=>document.querySelector('#now-dialog').close());
  await page.setViewportSize({width:1280,height:800});
  const accountBox=await page.locator('.home-accounts .account-action').first().boundingBox();
  assert(accountBox.width<190 && accountBox.height<=34,JSON.stringify(accountBox));
  await page.evaluate(()=>{
   lyricLines=Array.from({length:35},(_,i)=>({at:i,text:'Line '+i}));
   const content=$('lyrics-content');content.replaceChildren(...lyricLines.map(line=>text('p',line.text,'lyric-line')));
   $('lyrics-dialog').showModal();content.dispatchEvent(new WheelEvent('wheel',{deltaY:90}));
  });
  const desktopBefore=await page.evaluate(()=>[current().id,audio.currentTime,audio.paused]);
  await page.locator('#lyrics-follow').click();
  assert.equal(await page.locator('#lyrics-follow').isVisible(),false);
  assert.deepEqual(await page.evaluate(()=>[current().id,audio.currentTime,audio.paused]),desktopBefore);
  assert.deepEqual(errors,[]);
  console.log('Queue gestures, phone and desktop button sizes, and returning to lyrics without changing playback verified.');
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
