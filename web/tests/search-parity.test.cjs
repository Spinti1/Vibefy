const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../public/player.js'),'utf8');
test('live search waits 1.5 seconds and replaces the previous timer while typing',()=>{
 const input={value:'Dem'},calls=[],timers=new Map();
 let next=0;
 const context={document:{activeElement:input},searchTimer:null,
  setTimeout:(task,ms)=>{assert.equal(ms,1500);timers.set(++next,task);return next;},
  clearTimeout:id=>timers.delete(id),showPage:value=>calls.push(value),search:value=>calls.push(value)};
 vm.createContext(context);
 vm.runInContext(source.slice(source.indexOf('function scheduleSearch('),source.indexOf("for(const id of ['header-query','query','home-query'])")),context);
 context.scheduleSearch({target:input});
 input.value='Demo';
 context.scheduleSearch({target:input});
 assert.equal(timers.size,1);
 assert.deepEqual(calls,[]);
 timers.get(next)();
 assert.deepEqual(calls,['search','Demo']);
});
function page(){const nodes=new Map(),requests=[],events=[];function node(id){if(!nodes.has(id))nodes.set(id,{children:[],value:'',dataset:{},setAttribute(k,v){this[k]=v;},append(...x){this.children.push(...x);},replaceChildren(...x){this.children=x;},after(){},before(){}});return nodes.get(id);}
const c={$:node,text:(tag,content,cls)=>Object.assign(node(Symbol()),{textContent:content,className:cls}),Image:function(){return{}},document:{dispatchEvent:e=>events.push(e)},CustomEvent:class{constructor(type,options){this.type=type;this.detail=options.detail;}},artwork:x=>x,searchCache:new Map(),searchSequence:0,searchTimer:null,searchController:null,results:[],renderResults(){},normalizeTrack:t=>t,AbortController,clearTimeout(){},setTimeout:()=>1,Date,encodeURIComponent,fetch:(url,{signal})=>new Promise(resolve=>requests.push({url,signal,resolve}))};
vm.createContext(c);vm.runInContext(source.slice(source.indexOf("let searchKind='all'"),source.indexOf('// Live search waits')),c);return{c,nodes,node,requests,events};}
function answer(r,tracks,artists=[]){r.resolve({ok:true,json:async()=>({tracks,artists})});}
test('search waits for submission, preserves artist cards and reuses a category-specific cache',async()=>{const p=page();assert.equal(p.requests.length,0);const pending=p.c.search('Example');answer(p.requests[0],[{id:'abcdefghijk'}],[{id:'UC'+'a'.repeat(22),name:'Example Band'}]);await pending;const artists=p.node('results').children;const artistBox=[...p.nodes.values()].find(n=>n.id==='search-artists');assert.equal(artistBox.children.length,1);artistBox.children[0].onclick();assert.equal(p.events[0].type,'vibefy-open-artist');await p.c.search('Example');assert.equal(p.requests.length,1);});
test('older search responses cannot overwrite newer results',async()=>{const p=page();const first=p.c.search('first'),second=p.c.search('second');assert.equal(p.requests[0].signal.aborted,true);answer(p.requests[1],[{id:'bbbbbbbbbbb'}]);await second;answer(p.requests[0],[{id:'aaaaaaaaaaa'}]);await first;assert.equal(p.c.results[0].id,'bbbbbbbbbbb');assert.equal(p.node('search-status').textContent,'1 results');});
test('recording versions and views stay visible under audio results without a Videos filter',async()=>{
 const p=page();
 assert.deepEqual(p.node('search-form').children,[]);
 const filters=[...p.nodes.values()].find(node=>node.className==='search-filters');
 assert.deepEqual(filters.children.map(button=>button.dataset.kind),['all','songs','artists']);
 const pending=p.c.search('Example');
 answer(p.requests[0],[{id:'abcdefghijk',version:'Official music video',views:1200000}]);
 await pending;
 assert.match(p.c.results[0].searchDetail,/^Official music video · .+ views$/);
 assert.equal(p.node('results-heading').textContent,'Songs');
});
