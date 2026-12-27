// Run on an isolated PGlite database. No accounts or external services required.
const {PGlite}=require('@electric-sql/pglite');
const assert=require('node:assert/strict');
const sql=file=>require('node:fs').readFileSync(require('node:path').join(__dirname,'..',file),'utf8');
// Run the actual mobile counter in two independent JS contexts with an isolated
// database in place of HTTP. Each context gets its own clock and event queue.
function phone(db,totals){
 const events={},elements={};
 const element=()=>({hidden:false,children:[],addEventListener(){},querySelectorAll:()=>[],
  replaceChildren(...children){this.children=children;},append(...children){this.children.push(...children);}});
 const byId=id=>elements[id]??=element();
 const window={addEventListener:(name,fn)=>{events[name]=fn;}};
 const document={...window,createElement:element,getElementById:byId};
 let owner='a',now=Date.now(),timer,loseAck=false;
 const account=window.vibefyYouTube={connected:true,sessionVersion:1,
  async listeningStats(sample,version){
   assert.equal(version,account.sessionVersion);
   if(!sample)return totals(owner);
   assert.ok([...sample.track].length<=300&&[...sample.playlist].length<=200);
   const {id,play_id,track_id,track,artist,playlist_id,playlist,seconds}=sample;
   await db.query('insert into vibefy_listening_samples(owner,id,play_id,track_id,track,artist,playlist_id,playlist,seconds) values($1,$2,$3,$4,$5,$6,$7,$8,$9) on conflict(owner,id) do nothing',
    [owner,id,play_id,track_id,track,artist,playlist_id,playlist,seconds]);
   if(loseAck){loseAck=false;throw Error('connection dropped after insert');}
  }};
 require('node:vm').runInNewContext(sql('public/listening-stats.js'),{
  window,document,URLSearchParams,location:{hash:''},crypto:require('node:crypto'),
  MutationObserver:class {observe(){}},Date:class extends Date {static now(){return now;}},
  setInterval:fn=>{timer=fn;}
 });
 return {
  play(id,seconds,drop=false){
   loseAck=drop;
   for(let i=0;i<=seconds+1;i++)window.vibefyListen({id,title:'x'.repeat(350),artist:'Artist'},
    {id:'mix',title:'y'.repeat(220)},Math.min(i,seconds),i>seconds,0);
  },
  reconnect(){events.online();},
  switchAccount(){owner='b';account.sessionVersion++;events['vibefy-account']();},
  tick(){now+=60000;timer();},
  plays(){return byId('home-metrics').children[0]?.children[1].textContent;}
 };
}
async function waitFor(condition){
 for(let i=0;i<200;i++){
  if(await condition())return;
  await new Promise(resolve=>setTimeout(resolve,5));
 }
 assert.ok(await condition(),'phone did not refresh shared stats');
}
(async()=>{
 const db=new PGlite();
 try{
  await db.exec('create role anon; create role authenticated; create role service_role;');
  await db.exec(sql('listening-stats.sql'));
  const sample="insert into vibefy_listening_samples(owner,id,play_id,track_id,track,artist,playlist_id,playlist,seconds) values ('a',gen_random_uuid(),'00000000-0000-0000-0000-000000000001','t','Track','Artist','','',10)";
  await db.exec(sample);
  const migration=sql('listening-stats-sync.sql');
  await db.exec(migration);
  await db.exec(migration);
  await db.exec(sample+';'+sample);
  await db.exec("update vibefy_listening_samples set recorded_at='2025-01-01 00:01:00+00' where recorded_at is not null");
  await db.exec("select vibefy_pair_listening_device('a',repeat('a',64))");
  const totals=async id=>(await db.query('select vibefy_listening_totals($1) as data',[id])).rows[0].data;
  const sync=s=>db.query("select vibefy_sync_listening_device(repeat('a',64),$1::jsonb)",[JSON.stringify(s)]);
  const snapshot={milliseconds:90000,plays:2,months:{'2025-01':{milliseconds:90000,plays:2}}};
  await sync(snapshot);await sync(snapshot);
  const a=await totals('a');
  assert.equal(a.seconds,120);
  assert.deepEqual(a.months,{'2025-01':{milliseconds:110000,plays:3}});
  assert.deepEqual((await totals('b')).months,{});
  await sync({milliseconds:92000,plays:3});
  assert.deepEqual((await totals('a')).months,a.months);
  const one=phone(db,totals),two=phone(db,totals);
  await waitFor(()=>one.plays()==='4'&&two.plays()==='4');
  one.play('t',15,true);
  await waitFor(async()=>(await totals('a')).plays===5);
  two.play('u',20);
  await waitFor(()=>two.plays()==='6');
  one.reconnect();
  await waitFor(()=>one.plays()==='6');
  const shared=await totals('a');
  assert.equal(shared.seconds,157);
  assert.equal(shared.songs,2);
  assert.equal(shared.playlists,1);
  const pc=await db.query("select vibefy_sync_listening_device(repeat('a',64),null) as data");
  assert.deepEqual(pc.rows[0].data,shared);
  await sync({milliseconds:95000,plays:4});
  await sync(snapshot); // delayed desktop update must not rewind the account
  one.tick();two.tick();
  await waitFor(()=>one.plays()==='7'&&two.plays()==='7');
  one.switchAccount();
  await waitFor(()=>one.plays()==='0');
  assert.equal(two.plays(),'7');
  assert.equal((await totals('a')).seconds,160);
  console.log('Calendar, PC + two phone clients, retries, delayed snapshots and account isolation passed');
 }finally{await db.close();}
})().catch(err=>{console.error(err.message);process.exitCode=1;});
