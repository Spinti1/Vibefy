// Local, disposable PostgreSQL. Never uses the production service key.
const {PGlite}=require('@electric-sql/pglite');
const assert=require('node:assert/strict');
const sql=file=>require('node:fs').readFileSync(require('node:path').join(__dirname,'..',file),'utf8');
(async()=>{
 const db=new PGlite();
 try{
  await db.exec('create role anon; create role authenticated; create role service_role bypassrls;');
  await db.exec(sql('match-feedback.sql'));
  await db.exec(sql('match-pool.sql'));
  await db.exec(sql('match-pool.sql'));
  const read=async()=> (await db.query("select read_vibefy_recordings(repeat('a',64),'Song','Artist') as data")).rows[0].data;
  for(const role of ['anon','authenticated']){
   await db.exec('set role '+role);
   await assert.rejects(read(),/permission denied/);
   await assert.rejects(db.query('select * from vibefy_recordings'),/permission denied/);
   await db.exec('reset role');
  }
  await db.exec('set role service_role');
  const save=()=>db.query("select save_vibefy_recordings(repeat('a',64),$1)",[JSON.stringify([{id:'aaaaaaaaaaa'}])]);
  await save();await save();
  assert.equal((await read()).items[0].id,'aaaaaaaaaaa');
  const report=id=>db.query("select report_vibefy_match(repeat($1,64),'song','artist','aaaaaaaaaaa','web')",[id]);
  await report('x');await report('x');
  assert.deepEqual((await read()).avoid,[]);
  await report('y');
  assert.deepEqual((await read()).avoid,['aaaaaaaaaaa']);
  await db.exec("update vibefy_recordings set saved=now()-interval '15 days'");
  assert.equal((await read()).items,null);
  console.log('PASS matching migration, permissions, refresh, independent reports and expiry');
 }finally{await db.close();}
})().catch(err=>{console.error(err.message);process.exitCode=1;});
