const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../../public');
const types={'.html':'text/html','.js':'application/javascript','.css':'text/css','.svg':'image/svg+xml','.png':'image/png','.json':'application/json','.woff2':'font/woff2'};
const rows=Array.from({length:4550},(_,i)=>({
 id:'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),
 title:'Demo song '+i, artist:'Artist', length:'3:02', category:['main','stem','cut','freestyle','remaster','released','instrumental','acapella'][i%8],
 is_session_edit:i%10===0,cover:null
}));
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE_PATH,headless:true});
 try{
 for(const width of [390,1280]){
  const page=await browser.newPage({viewport:{width,height:840},isMobile:width<500,hasTouch:width<500,serviceWorkers:'block'});
  const errors=[],streams=[];let calls=0;
  page.on('pageerror',e=>errors.push(e.message));
  page.setDefaultTimeout(7500);
  await page.route('**/*',r=>{
   const u=new URL(r.request().url());
   if(u.href==='https://api.juicevault.xyz/music/list'){
    calls++;
    return r.fulfill({headers:{'Access-Control-Allow-Origin':'*'},json:{songs:[...rows,rows[0],null,{id:'bad'}]}});
   }
   if(u.hostname==='api.juicevault.xyz'&&u.pathname.startsWith('/music/stream/')){
    streams.push(u.pathname);
    const audio=Buffer.alloc(8044,128);
    audio.write('RIFF');audio.writeUInt32LE(8036,4);audio.write('WAVEfmt ',8);
    audio.writeUInt32LE(16,16);audio.writeUInt16LE(1,20);audio.writeUInt16LE(1,22);
    audio.writeUInt32LE(8000,24);audio.writeUInt32LE(8000,28);audio.writeUInt16LE(1,32);
    audio.writeUInt16LE(8,34);audio.write('data',36);audio.writeUInt32LE(8000,40);
    return r.fulfill({contentType:'audio/wav',headers:{'Access-Control-Allow-Origin':'*'},body:audio});
   }
   if(u.hostname!=='vibefy.test')return r.abort();
   if(u.pathname.startsWith('/api/'))return r.fulfill({json:{}});
   const file=path.join(root,u.pathname==='/web'?'app.html':u.pathname);
   if(!fs.existsSync(file))return r.fulfill({status:404,body:''});
   return r.fulfill({contentType:types[path.extname(file)]||'application/octet-stream',body:fs.readFileSync(file)});
  });
  await page.goto('https://vibefy.test/web');
  const activate=enabled=>page.evaluate(enabled=>{
   window.vibefyBrowserMods.juicevault=enabled;
   window.dispatchEvent(new Event('vibefy-mods'));
  },enabled);
  const buttons=page.locator('#juice-catalog button');
  assert.equal(await buttons.count(),0);
  await activate(true);
  assert.equal(await buttons.count(),9);
  assert.equal(calls,0);
  await buttons.first().click();
  await page.waitForFunction(()=>window.vibefyWebLibrary.selected()?.tracks.length===4550);
  assert.equal(await page.locator('#collection-title').textContent(),'All songs');
  assert.equal(await page.locator('#edit-collection').isVisible(),false);
  assert.equal(await page.locator('#remove-collection').isVisible(),false);
  assert.ok(await page.locator('#collection-tracks .track-row').count()<200);
  await page.locator('#playlist-filter').fill('Demo song 4549');
  assert.equal(await page.locator('#collection-tracks .track-row').count(),1);
  await page.locator('#collection-tracks .track-play').click();
  await page.waitForFunction(()=>document.querySelector('#audio').currentTime>0);
  assert.equal(streams[0],'/music/stream/'+rows[4549].id);
  if(await page.locator('#now-dialog').isVisible())await page.keyboard.press('Escape');
  await page.evaluate(()=>document.getElementById('library-back').click());
  await buttons.nth(1).click();
  assert.equal(await page.evaluate(()=>window.vibefyWebLibrary.selected().tracks.length),455);
  await page.evaluate(()=>document.getElementById('library-back').click());
  await buttons.nth(2).click();
  assert.equal(await page.evaluate(()=>window.vibefyWebLibrary.selected().tracks[0].id),'jv:'+rows[1].id);
  for(const [key,expected] of [['cut',569],['freestyle',569],['released',569],['remaster',569],['instrumental',568],['acapella',568]]){
   const count=await page.evaluate(key=>window.vibefyJuiceCatalog.get('juice-catalog:'+key).tracks.length,key);
   assert.equal(count,expected);
  }
  assert.equal(calls,1);
  assert.equal(await page.evaluate(()=>window.vibefyWebLibrary.collections().some(c=>c.archive)),false);
  await activate(false);
  assert.equal(await buttons.count(),0);
  assert.deepEqual(errors,[]);
  console.log('JuiceVault '+width+'px OK');
  await page.close();
 }
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
