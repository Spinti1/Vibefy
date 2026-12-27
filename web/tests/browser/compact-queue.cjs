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
  page.setDefaultTimeout(5000);
  await page.evaluate(()=>{
   const lib=window.vibefyWebLibrary;
   lib.save({id:'local:test',title:'Test',tracks:[{id:'abcdefghijk',artist:'Test',title:'First',duration:120}]});
   lib.open('local:test');
   document.getElementById('edit-collection').click();
  });
  assert(await page.locator('#library-view #edit-playlist-dialog').isVisible());
  await page.locator('#playlist-cover-file').setInputFiles({name:'icon.png',mimeType:'image/png',buffer:fs.readFileSync(path.join(root,'assets/icon.png'))});
  await page.waitForFunction(()=>window.vibefyWebLibrary.selected()?.cover?.startsWith('data:image/'));
  await page.evaluate(()=>{
   closeInlinePanels();
   Object.defineProperty(navigator,'serviceWorker',{value:{controller:{}}, configurable:true});
   document.getElementById('offline-playlist').click();
  });
  await page.getByText('Choose MP3 files',{exact:true}).waitFor();
  page.once('dialog',dialog=>dialog.accept());
  await page.locator('input[accept="audio/mpeg"]').setInputFiles({name:'Test - First.mp3',mimeType:'audio/mpeg',buffer:Buffer.from('test storage only')});
  await page.waitForFunction(()=>window.vibefyOfflineUrl(window.vibefyWebLibrary.selected().tracks[0]));
  await page.evaluate(()=>document.getElementById('remove-offline-playlist').click());
  await page.waitForFunction(()=>!window.vibefyWebLibrary.selected().tracks[0].audioId);
  await page.evaluate(()=>window.vibefyWebLibrary.open(null));
  await page.waitForFunction(()=>!!window.vibefyWebLibrary);
  await page.evaluate(()=>{
   queue=['First','Second','Third','Fourth'].map((title,i)=>({title,artist:'Test',duration:120,id:String(i+1).repeat(11)}));
   index=0;queueOrder=[0,2,1,3];embedded.active=true;embedded.loadQueue=async()=>{};
   openDialog('queue');
  });
  const popup=page.locator('#queue-dialog'),rows=popup.locator('.track-play');
  assert(await popup.evaluate(el=>!el.matches(':modal')&&!!el.closest('#view')));
  await popup.evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)));
  const box=await popup.boundingBox();
  const viewport=await page.evaluate(()=>({h:innerHeight,w:innerWidth}));
  assert(box.width<=viewport.w && box.y<viewport.h && box.y+box.height>0);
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
  await page.evaluate(()=>openDialog('queue'));
  assert(await page.locator('#now-dialog #queue-dialog').isVisible());
  assert(await popup.evaluate(el=>!el.matches(':modal')));
  await page.locator('#queue-dialog [data-close]').click();
  assert(await page.locator('#now-dialog').isVisible());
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
  await page.evaluate(()=>openDialog('queue'));
  assert(await page.locator('#view #queue-dialog').isVisible());
  await page.evaluate(()=>openDialog('queue'));
  assert(!await popup.isVisible());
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
  await page.evaluate(()=>{
   $('lyrics-dialog').close();
   const a=window.vibefyYouTube;
   Object.defineProperties(a,{connected:{value:true,configurable:true},sessionVersion:{value:111,configurable:true}});
   a.listeningStats=async()=>({seconds:3660,months:{"2021-01":{milliseconds:60000,plays:2},"2021-02":{milliseconds:600000,plays:3},"2022-01":{milliseconds:60000,plays:1}},plays:42,songs:20,playlists:2,track:'Test Song',artist:'Test Artist',playlist:'Mix'});
   a.forYou=async()=>({prefs:{},mixes:[{name:'On Repeat',tracks:[{id:'abcdefghijk',title:'Test Song',artist:'Test Artist',duration:180}],updated:'today'}]});
   window.dispatchEvent(new Event('vibefy-account'));
  });
  await page.waitForTimeout(300);
  for(const width of [1280,920,390]){
   await page.setViewportSize({width,height:844});
   assert.match(await page.locator('#stats-card').innerText(),/42/);
   assert.match(await page.locator('#home-collections').innerText(),/On Repeat/);
   assert(await page.locator('#stats-card').isVisible());
   const stats=await page.locator('#stats-card').boundingBox();
   const accounts=await page.locator('.home-accounts').boundingBox();
   if(width>650){
    assert(stats.x+stats.width<accounts.x);
    assert(Math.abs(stats.y-accounts.y)<1 && Math.abs(stats.height-accounts.height)<1);
   }else{
    assert(stats.y+stats.height<accounts.y);
    assert(Math.abs(stats.x-accounts.x)<1 && Math.abs(stats.width-accounts.width)<1);
   }
  }
  await page.evaluate(async()=>{
   const picture=document.createElement('canvas'),ctx=picture.getContext('2d');
   ctx.fillStyle='#ff8040';ctx.fillRect(0,0,picture.width,picture.height);
   const img=document.getElementById('mini-cover');
   img.src=picture.toDataURL();await img.decode();
  });
  await page.waitForFunction(()=>{
   const c=document.querySelector('.cover-wash.lit');
   if(!c)return false;
   const [r,g,b]=c.getContext('2d').getImageData(1,1,1,1).data;
   return r>235&&g>110&&g<145&&b<85;
  });
  const pixel=await page.locator('.cover-wash.lit').evaluate(el=>Array.from(el.getContext('2d').getImageData(1,1,1,1).data));
  // Browser canvas privacy protection can perturb individual channels.
  assert(pixel.every((value,i)=>Math.abs(value-[255,128,64,255][i])<=3));
  await page.click('[data-range="month"]');
  await page.selectOption('#stats-period','2021-02');
  assert.match(await page.innerText('#stats-summary'),/10 min/);
  await page.click('[data-range="year"]');
  await page.selectOption('#stats-period','2021');
  assert.match(await page.innerText('#stats-summary'),/11 min/);
  assert.match(await page.innerText('#home-metrics'),/5/);
  await page.click('[data-range="all"]');
  assert.equal(await page.locator('.home-customize,.home-arrange,.section-grip').count(),0);
  const firstSection=()=>page.evaluate(()=>document.querySelector('#home-view > :is(.home-panels,#vibefy-playlist-section)').id);
  const playlistHeading=page.locator('#vibefy-playlist-section h2').first();
  const accountsHeading=page.locator('.home-accounts h2');
  const statsHeading=page.locator('#stats-card h2');
  await page.setViewportSize({width:1280,height:844});
  async function drag(from,to){
   if(!process.argv.includes('--webkit'))return from.dragTo(to);
   // WebKit mobile emulation can emit pointermove instead of mousedown for
   // dragTo. Exercise the actual long-press path on the mobile viewport.
   await from.scrollIntoViewIfNeeded();
   const target=await to.elementHandle();
   await from.evaluate(async(el,dest)=>{
    const send=(type,node)=>{
     const r=node.getBoundingClientRect();
     const x=r.left+Math.min(r.width/2,24),y=r.top+r.height/2;
     if(!node.contains(document.elementFromPoint(x,y)))throw Error('Drag target is obscured: '+node.textContent.slice(0,40));
     el.dispatchEvent(new PointerEvent(type,{bubbles:true,cancelable:true,isPrimary:true,pointerType:'touch',pointerId:53,button:0,buttons:type==='pointerup'?0:1,clientX:x,clientY:y}));
    };
    send('pointerdown',el);
    await new Promise(resolve=>setTimeout(resolve,370));
    if(!el.closest('.home-held'))throw Error('Touch hold did not activate');
    send('pointermove',dest);
    send('pointerup',dest);
   },target);
   await target.dispose();
  }
  const getCard=id=>page.locator('[data-home-card="'+id+'"] h2');
  const readCards=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('vibefy-home-cards-v1')));
  for(const ids of ['stats library accounts','stats accounts library','accounts stats library','accounts library stats','library accounts stats','library stats accounts']){
   const expected=ids.split(' ');
   const current=await readCards()||['library','stats','accounts'];
   const i=current.findIndex((id,j)=>id!==expected[j]);
   await drag(getCard(expected[i]),getCard(current[i]));
   assert.deepEqual(await readCards(),expected);
  }
  await drag(playlistHeading,statsHeading);
  assert.equal(await firstSection(),'vibefy-playlist-section');
  await drag(accountsHeading,statsHeading);
  assert((await accountsHeading.boundingBox()).x<(await statsHeading.boundingBox()).x);
  for(const width of [1180,920,768,651,650,390,320]){
   await page.setViewportSize({width,height:844});
   const a=await accountsHeading.boundingBox(),s=await statsHeading.boundingBox();
   assert(a.y<s.y, "Accounts precedes stats on stacked and two-row layouts");
   assert(await page.evaluate(()=>document.querySelector('.home-panels').scrollWidth<=document.querySelector('.home-panels').clientWidth+1));
  }
  const again=await openPhone();
  assert.equal(await again.locator('#home-view > :is(.home-panels,#vibefy-playlist-section)').first().getAttribute('id'),'vibefy-playlist-section');
  const savedOrder=await readCards();
  await again.setViewportSize({width:1280,height:850});
  const guestAccounts=again.locator('.home-accounts h2'),guestLibrary=again.locator('.welcome-card h2');
  await drag(guestAccounts,guestLibrary);
  assert.deepEqual(await readCards(),['accounts','library','stats']);
  await guestAccounts.press('Alt+ArrowRight');
  assert.deepEqual(await readCards(),savedOrder);
  if(!process.argv.includes('--webkit')){
   await again.setViewportSize({width:390,height:560});
   await again.evaluate(()=>{
    const grid=document.getElementById('home-collections');
    for(let i=0;i<20;i++){
     const copy=grid.firstElementChild.cloneNode(true);
     copy.dataset.homeTile='extra-'+i;grid.append(copy);
    }
    document.getElementById('view').scrollTop=0;
   });
   const screen=await context.newCDPSession(again);
   const header=await again.locator('#vibefy-playlist-section h2').first().boundingBox();
   const event=async(type,y)=>screen.send('Input.dispatchTouchEvent',{type,touchPoints:y?[{x:header.x+13,y}]:[]});
   await event('touchStart',header.y+10);
   await event('touchMove',header.y-15);
   await event('touchMove',header.y-65);
   await event('touchEnd');
   await again.waitForTimeout(380);
   assert(await again.evaluate(()=>document.getElementById('view').scrollTop>0),'swipe scrolls instead of dragging');
   assert.equal(await again.locator('.home-held').count(),0);
   await again.evaluate(()=>document.getElementById('view').scrollTop=0);
   const t=again.locator('#home-collections .collection-tile').first();
   await t.scrollIntoViewIfNeeded();
   const box=await t.boundingBox();
   await again.mouse.move(box.x+15,box.y+10);await again.mouse.down();
   await again.mouse.move(box.x+15,530,{steps:5});await again.waitForTimeout(220);
   assert(await again.evaluate(()=>document.getElementById('view').scrollTop>0),'auto scroll at bottom edge');
   await again.keyboard.press('Escape');await again.mouse.up();
  }
  await again.close();
  await page.bringToFront();
  await page.setViewportSize({width:390,height:1100});
  await page.evaluate(()=>document.querySelector('#view').scrollTop=0);
  if(!process.argv.includes('--webkit')){
   const session=await context.newCDPSession(page);
   const touch=async(type,box)=>session.send('Input.dispatchTouchEvent',{type,touchPoints:box?[{x:box.x+12,y:box.y+10}]:[]});
   const from=await statsHeading.boundingBox(),to=await accountsHeading.boundingBox();
   await touch('touchStart',from);await touch('touchMove',{x:from.x,y:from.y-38});
   await touch('touchEnd');await page.waitForTimeout(360);
   assert.equal(await page.locator('.home-held').count(),0);
   assert.deepEqual(await readCards(),savedOrder);
   await page.evaluate(()=>document.querySelector('#view').scrollTop=0);
   await touch('touchStart',from);await page.waitForTimeout(380);
   assert.equal(await page.locator('.home-held').count(),1);
   await touch('touchMove',to);await touch('touchEnd');
   await page.waitForTimeout(60);
   assert((await statsHeading.boundingBox()).y<(await accountsHeading.boundingBox()).y);
   await touch('touchStart',await statsHeading.boundingBox());
   await page.waitForTimeout(360);await touch('touchCancel');
   assert.equal(await page.locator('.home-held,.home-drop').count(),0);
  }
  await page.setViewportSize({width:1280,height:844});
  await drag(statsHeading,playlistHeading);
  assert.equal(await firstSection(),'');
  const tiles=page.locator('#home-collections .collection-tile');
  assert(await tiles.count()>=2);
  const second=await tiles.nth(1).getAttribute('data-home-tile');
  await drag(tiles.nth(1),tiles.first());
  assert.equal(await tiles.first().getAttribute('data-home-tile'),second);
  await drag(tiles.first(),accountsHeading);
  assert.equal(await tiles.first().getAttribute('data-home-tile'),second);
  await page.evaluate(()=>renderCollections());
  assert.equal(await tiles.first().getAttribute('data-home-tile'),second);
  const start=await accountsHeading.boundingBox(),end=await statsHeading.boundingBox();
  const cardsBefore=await page.evaluate(()=>localStorage.getItem('vibefy-home-cards-v1'));
  await page.mouse.move(start.x+8,start.y+8);await page.mouse.down();await page.mouse.move(end.x+8,end.y+8,{steps:4});
  await page.keyboard.press('Escape');await page.mouse.up();
  assert.equal(await page.evaluate(()=>localStorage.getItem('vibefy-home-cards-v1')),cardsBefore);
  await page.click('[data-range="month"]');
  assert(await page.locator('#stats-period').isVisible());
  await page.click('[data-range="all"]');
  await page.locator('#home-collections').getByText('On Repeat',{exact:true}).first().click({timeout:2000});
  assert.equal(await page.evaluate(()=>window.vibefyWebLibrary.selected()?.title),'On Repeat');
  await page.evaluate(()=>{
   Object.defineProperties(window.vibefyYouTube,{connected:{value:false},sessionVersion:{value:112}});
   window.dispatchEvent(new Event('vibefy-account'));
  });
  assert.equal(await page.locator('#stats-card').isVisible(),false);
  assert.doesNotMatch(await page.locator('#home-collections').textContent(),/On Repeat/);
  assert.deepEqual(errors,[]);
  console.log('Home drag, touch, keyboard, guest mode, persistence, queue gestures and lyrics verified.');
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
