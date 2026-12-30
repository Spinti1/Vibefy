const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const source=require('node:fs').readFileSync(require('node:path').join(__dirname,'../public/player.js'),'utf8');
const picks=source.slice(source.indexOf('function smartPicks('),source.indexOf('function advance(delta='));
const seed={id:'a',title:'One',artist:'North'};
const second={id:'b',title:'Two',artist:'North'};

test('smart picks stay related, diverse and bounded, excluding duplicates across providers',()=>{
 const {smartPicks}=vm.runInNewContext(picks+';({smartPicks})');
 const batch=Array.from({length:20},(_,i)=>({...seed,id:String(i),title:String(i)}));
 const list=smartPicks([seed],[{tracks:[{...seed,id:'alias'},second,...batch,{...second,id:'c',artist:'West'}]},
  {tracks:[{...second,id:'c',artist:'West'},{id:'d',artist:'Unrelated',title:'Four'}]}],[],[second]);
 assert.equal(list.length,12);
 assert.equal(list[0].id,'b');
 assert.equal(list[1].id,'c');
 assert.equal(new Set(list.map(t=>t.id)).size,12);
 assert.ok(!list.some(t=>['alias','a','d'].includes(t.id)));
});

test('manual stop, disabled setting, Jam, Connect and already extended lists never start a fresh queue',()=>{
 let plays=0;
 const env={window:{vibefyPreferences:{},vibefyJam:{},vibefyDeviceSync:{command:()=>false,active:()=>false}},
  queue:[seed],index:0,repeat:false,playOrder:()=>[0],current:()=>seed,playingCollection:null,
  state:{likes:[second],collections:[]},start:()=>plays++,normalizeTrack:t=>t,media:{pause(){}},embedded:{},updatePlay(){}};
 vm.runInNewContext(picks+source.slice(source.indexOf('function advance(delta='),source.indexOf('function addQueue(')),env);
 const end=()=>env.advance(1,true,false,false,null,true);
 env.advance();
 env.window.vibefyPreferences.smartQueue=false;end();
 env.window.vibefyPreferences.smartQueue=true;env.window.vibefyJam.active=true;end();
 env.window.vibefyJam.active=false;env.window.vibefyDeviceSync.active=()=>true;end();
 env.window.vibefyDeviceSync.active=()=>false;env.playingCollection={id:'vibefy:smart-queue'};end();
 assert.equal(plays,0);
 env.playingCollection=null;end();assert.equal(plays,1);
});
test('smart picks recover library artwork without changing the mix recording',()=>{
 const image='https://lh3.googleusercontent.com/cover';
 const {smartPicks}=vm.runInNewContext(picks+';({smartPicks})',{artwork:url=>url||'/assets/icon.png'});
 const original={...second,image:''};
 const list=smartPicks([seed],[{tracks:[{...second,id:'other',image}]}],[{mix:true,tracks:[original]}],[]);
 assert.equal(list.length,1);
 assert.equal(list[0].id,second.id);
 assert.equal(list[0].image,image);
 assert.equal(original.image,'');
});
