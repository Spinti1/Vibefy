// Run with @electric-sql/pglite installed locally. All data lives in memory.
const {PGlite}=require('@electric-sql/pglite'), assert=require('node:assert/strict');
(async()=>{
 const db=new PGlite();
 await db.exec('create role anon;create role authenticated;create role service_role bypassrls; grant all on schema public to service_role; alter default privileges grant all on tables to service_role;');
 const sql=require('fs').readFileSync(require('node:path').join(__dirname,'../for-you.sql'),'utf8');
 await db.exec(sql);await db.exec(sql);
 await db.exec('set role authenticated');
 await assert.rejects(db.query('select * from vibefy_plays'));
 await assert.rejects(db.query("select vibefy_taste_sync('a','read','{}')"));
 await db.exec('set role service_role');
 const call=async(owner,cmd='read',p={})=>(await db.query('select vibefy_taste_sync($1,$2,$3) as r',[owner,cmd,JSON.stringify(p)])).rows[0].r;
 const e={id:crypto.randomUUID(),song:'abcdefghijk',kind:'listen',seconds:50,skip:false};
 await call('a','events',[e,e]);assert.equal((await call('a')).events.length,1);assert.equal((await call('b')).events,null);
 await call('a','events',[{...e,seconds:20}]);assert.equal((await call('a')).events[0].seconds,50);
 const a=await call('a');await call('a','cache',{rev:a.rev,pool:[],mixes:[]});assert.equal((await call('a')).ready,true);
 await call('a','prefs',{private:true});await call('a','events',[{...e,id:crypto.randomUUID()}]);assert.equal((await call('a')).events.length,1);
 await db.exec("update vibefy_plays set started=now()-interval '31 days'");
 assert.equal((await call('a')).signals[0].count,1);
 await call('a','prefs',{private:false});
 await call('a','events',[e]);
 await call('b','events',[e]);
 await call('a','exclude',{id:e.id});
 assert.equal((await call('a')).events,null);
 assert.equal((await call('b')).events.length,1);
 await call('a','reset');assert.equal((await call('a')).signals,null);
 console.log('SQL PASS');await db.close();
})().catch(e=>{console.error(e.message,e.detail,e.where);process.exit(1)})
