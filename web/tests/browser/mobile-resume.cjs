const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium,webkit}=require('playwright');
const root=path.resolve(__dirname,'../../public');
(async()=>{
 const browser=process.argv.includes('--webkit')?await webkit.launch():await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE_PATH});
 try{
  const context=await browser.newContext({viewport:{width:390,height:844},hasTouch:true,isMobile:true,userAgent:'iPhone',serviceWorkers:'block'});
  let offlineCover=false,png;
  // A refused audio request triggers automatic skipping before the tab closes.
  // Provide 30s of local mono silence so this test isolates cover persistence.
  const silence=Buffer.alloc(44+8000*30,128);
  silence.write('RIFF',0);silence.writeUInt32LE(silence.length-8,4);
  silence.write('WAVEfmt ',8);silence.writeUInt32LE(16,16);
  silence.writeUInt16LE(1,20);silence.writeUInt16LE(1,22);
  silence.writeUInt32LE(8000,24);silence.writeUInt32LE(8000,28);
  silence.writeUInt16LE(1,32);silence.writeUInt16LE(8,34);
  silence.write('data',36);silence.writeUInt32LE(silence.length-44,40);
  await context.route('**/*',async route=>{
   const url=new URL(route.request().url());
   if(url.hostname==='api.juicevault.xyz'&&url.pathname.startsWith('/music/stream/'))
    return route.fulfill({body:silence,contentType:'audio/wav',headers:{'Access-Control-Allow-Origin':'*'}});
   if(url.hostname==='i.scdn.co')return offlineCover?route.abort():route.fulfill({body:png,contentType:'image/png',headers:{'Access-Control-Allow-Origin':'*'}});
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
  let page=await openPhone();
  png=Buffer.from(await page.evaluate(()=>{const c=document.createElement('canvas');c.width=32;c.height=32;const ctx=c.getContext('2d');ctx.fillStyle='#23c3a0';ctx.fillRect(0,0,32,32);return c.toDataURL().split(',')[1];}),'base64');
  await page.evaluate(()=>{
   const songs=Array.from({length:1100},(_,i)=>({id:'jv:00000000-0000-4000-8000-'+String(i).padStart(12,'0'),artist:'Fixture',title:'Song '+i,image:'https://i.scdn.co/image/demo',duration:30}));
   const b=window.vibefyWebLibrary;b.save({id:'local:test',title:'Large playlist',tracks:songs});b.open('local:test');
  });
  assert.equal(await page.locator('#collection-tracks .track-row').count(),60);
  await page.locator('#collection-tracks .track-row').last().scrollIntoViewIfNeeded();
  await page.waitForFunction(()=>document.querySelectorAll('#collection-tracks .track-row').length>=120);
  await page.locator('#collection-tracks .track-play').nth(61).click();
  await page.waitForFunction(()=>localStorage.getItem('vibefy-last-cover-v1')&&localStorage.getItem('vibefy-mobile-resume-v1'));
  await page.close();
  offlineCover=true;page=await openPhone();
  await page.waitForFunction(()=>document.querySelector('#mini-title').textContent==='Song 61'&&document.querySelector('#mini-cover').currentSrc.startsWith('data:image/'));
  assert(await page.locator('#mini-cover').evaluate(img=>img.complete&&img.naturalWidth>0));
  assert.deepEqual(errors,[]);
  console.log('Large playlist rendered progressively and the exact cover survived a fresh tab with the artwork host offline.');
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
