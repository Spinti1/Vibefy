// Run on an isolated PGlite database. No accounts or external services required.
const {PGlite}=require('@electric-sql/pglite');
const assert=require('node:assert/strict');
const sql=file=>require('node:fs').readFileSync(require('node:path').join(__dirname,'..',file),'utf8');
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
  console.log('Calendar periods, account isolation, retries and migration passed');
 }finally{await db.close();}
})().catch(err=>{console.error(err.message);process.exitCode=1;});
