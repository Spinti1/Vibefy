const test=require("node:test");
const assert=require("node:assert/strict");
const vm=require("node:vm");
const fs=require("node:fs");
const path=require("node:path");
const source=fs.readFileSync(path.resolve(__dirname,"../public/for-you.js"),"utf8");
const next=()=>new Promise(resolve=>setImmediate(resolve));

function setup(){
 const handlers={}, requests=[], dom={};
 function node(){
  return {children:[],append(n){this.children.push(n)},replaceChildren(){this.children=[]},close(){this.open=false},showModal(){this.open=true}};
 }
 const document={getElementById:id=>dom[id]??=node(),createElement:node,addEventListener:(k,fn)=>handlers[k]=fn};
 const account={connected:true,sessionVersion:1,forYou:async(body,version)=>{
  requests.push({body,version});return {prefs:{},mixes:[]};
 }};
 let time=0;
 const window={vibefyYouTube:account,vibefyWebLibrary:{},addEventListener:(k,fn)=>handlers[k]=fn};
 vm.runInNewContext(source,{window,document,location:{hash:"#search"},crypto:require("node:crypto"),performance:{now:()=>time},setInterval:fn=>handlers.tick=fn});
 const track={id:"abcdefghijk",title:"Song",artist:"Artist"};
 return {window,handlers,requests,account,dom,track,step(pos){time+=1000;window.vibefyTaste.record(track,0,pos,false,200)}};
}

test("seek is not listening time and a manual skip reports the actual timestamp",async()=>{
 const x=setup();await next();
 for(const n of [0,1,2,130,131,132])x.step(n);
 x.window.vibefyTaste.skip();x.handlers.tick();await next();
 const e=x.requests[1].body.events[0];
 assert.equal(e.seconds,4);assert.equal(e.position,132);assert.equal(e.skip,true);assert.equal(e.search,true);
});

test("a Connect controller never sends another copy of the output play",async()=>{
 const x=setup();await next();x.window.vibefyDeviceSync={isOutput:()=>false};
 for(let i=0;i<20;i++)x.step(i);
 x.handlers.tick();await next();assert.equal(x.requests.length,1);
});

test("account change drops unsent events and ignores a late response",async()=>{
 const x=setup();await next();
 for(let i=0;i<20;i++)x.step(i);
 let finish;x.account.forYou=()=>new Promise(r=>finish=r);
 x.account.sessionVersion++;x.handlers['vibefy-account']();
 x.account.connected=false;x.handlers['vibefy-account']();
 finish({prefs:{},mixes:[]});await next();x.handlers.tick();await next();
 assert.equal(x.dom['for-you'].hidden,true);assert.equal(x.dom['for-you'].children.length,0);
 assert.equal(x.requests.length,1);
});

test("private listening suppresses track reports",async()=>{
 const x=setup();await next();
 x.account.sessionVersion++;
 x.account.forYou=async body=>{assert.equal(body.cmd,'read');return {prefs:{private:true}}};
 x.handlers['vibefy-account']();await next();
 for(let i=0;i<20;i++)x.step(i);
 x.window.vibefyTaste.skip();x.handlers.tick();await next();assert.equal(x.requests.length,1);
});
