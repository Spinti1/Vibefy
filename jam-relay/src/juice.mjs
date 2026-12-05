// Fixed JuiceVault API adapter. No arbitrary URLs, cookies or stored credentials.
const BASE='https://api.juicevault.xyz';
const UUID=/^[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}$/;
const cache=new Map();
export function searchQuery(query){
  const cleaned=query.replace(/\bjuice\s*wrld\b/gi,'').replace(/^\s*[-–:]+|[-–:]+\s*$/g,'').trim().replace(/\s+/g,' ');
  return cleaned||query.trim();
}
const words=s=>String(s||'').toLowerCase().replace(/[^\p{L}\p{N}]+/gu,' ').trim();
export function rankResults(query,rows){
  const q=words(searchQuery(query));
  const score=t=>{const name=words(t.title);if(name===q)return 3;if(name.startsWith(q+' '))return 2;return q.split(' ').filter(w=>name.split(' ').includes(w)).length/Math.max(1,q.split(' ').length);};
  const seen=new Set();
  return rows.filter(t=>t&&UUID.test(t.id)&&!seen.has(t.id)&&seen.add(t.id)).map((t,i)=>({t,i,score:score(t)})).sort((a,b)=>b.score-a.score||a.i-b.i).map(v=>v.t);
}
async function upstream(path,token='',body,grant='',fetcher=fetch){
  const response=await fetcher(BASE+path,{method:body===undefined?'GET':'POST',redirect:'manual',headers:{'Accept':'application/json',...(body===undefined?{}:{'Content-Type':'application/json'}),...(token?{'Authorization':'Bearer '+token}:{}),...(grant?{'X-CA':grant}:{})},body:body===undefined?undefined:JSON.stringify(body),signal:AbortSignal.timeout(15000)});
  if(!response.ok){await response.body?.cancel();const error=new Error(response.status===429?'JuiceVault is busy. Please try again shortly.':response.status===401?'JuiceVault could not authorize this request. Check your account.':'JuiceVault is temporarily unavailable. Please try again later.');error.status=response.status===429?429:response.status===401?401:502;throw error;}
  const reader=response.body.getReader();let size=0,chunks=[];
  try{for(;;){const {done,value}=await reader.read();if(done)break;size+=value.length;if(size>2*1024*1024)throw Error('JuiceVault response is too large.');chunks.push(value);}}finally{await reader.cancel();}
  const bytes=new Uint8Array(size);let offset=0;for(const part of chunks){bytes.set(part,offset);offset+=part.length;}
  return JSON.parse(new TextDecoder().decode(bytes));
}
async function bodyJSON(request){
  const reader=request.body?.getReader();if(!reader)throw Error('Missing sign-in details.');let size=0,chunks=[];
  try{for(;;){const {done,value}=await reader.read();if(done)break;size+=value.length;if(size>8192)throw Error('Sign-in request is too large.');chunks.push(value);}}finally{await reader.cancel();}
  const bytes=new Uint8Array(size);let at=0;for(const part of chunks){bytes.set(part,at);at+=part.length;}
  return JSON.parse(new TextDecoder().decode(bytes));
}
export async function juice(request,respond,fetcher=fetch){
  const url=new URL(request.url),action=url.pathname.slice('/juice/'.length);
  const auth=request.headers.get('Authorization')||'';
  if(auth&&!/^Bearer [A-Za-z0-9_.-]{1,16384}$/.test(auth))return respond({detail:'Invalid session.'},400);
  const token=auth.slice(7);
  try{
    if(action==='search'&&request.method==='GET'){
      const raw=(url.searchParams.get('q')||'').trim();if(raw.length<2||raw.length>160)return respond({detail:'Enter a song title (2–160 characters).'},400);
      const q=searchQuery(raw),key=q.toLowerCase(),held=cache.get(key);
      if(held&&held.until>Date.now())return respond(held.data);
      const data=await upstream('/music/search?'+new URLSearchParams({q}),'',undefined,'',fetcher);
      const results=rankResults(q,Array.isArray(data.results)?data.results:[]),result={query:q,count:results.length,results};
      cache.set(key,{until:Date.now()+60000,data:result});while(cache.size>128)cache.delete(cache.keys().next().value);
      return respond(result);
    }
    if(action==='playlists'&&request.method==='GET'){
      const name=url.searchParams.get('username')||'';if(!name||name.length>100)return respond({detail:'Invalid username.'},400);
      return respond(await upstream('/user/playlists/user/'+encodeURIComponent(name),token,undefined,'',fetcher));
    }
    if(action==='playlist'&&request.method==='GET'){
      const id=url.searchParams.get('id')||'';if(!UUID.test(id))return respond({detail:'Invalid playlist ID.'},400);
      return respond(await upstream('/user/playlists/'+id,token,undefined,'',fetcher));
    }
    if(action==='login'&&request.method==='POST'){
      const value=await bodyJSON(request);if(typeof value.username!=='string'||!value.username.trim()||value.username.length>100||typeof value.password!=='string'||!value.password||value.password.length>1024)return respond({detail:'Enter your JuiceVault username and password.'},400);
      const ticket=await upstream('/user/auth/token','',{},'',fetcher),loginToken=ticket.data?.token;
      const part=String(loginToken||'').split('.')[1]||'',grant=JSON.parse(atob(part.replace(/-/g,'+').replace(/_/g,'/')+'='.repeat((4-part.length%4)%4))).ca;
      if(typeof grant!=='string'||!(/^[!-~]{1,16384}$/).test(grant))throw Error('JuiceVault sign-in is unavailable.');
      const data=await upstream('/user/auth/login','',{login:value.username.trim(),password:value.password,loginToken},grant,fetcher),access=data.data?.accessToken;
      if(typeof access!=='string'||!(/^[A-Za-z0-9_.-]{1,16384}$/).test(access))return respond({detail:'JuiceVault did not grant a session.'},401);
      return respond({accessToken:access});
    }
    return respond({detail:'Unknown JuiceVault operation.'},404);
  }catch(error){return respond({detail:error.status?error.message:'JuiceVault could not answer. Please try again later.'},error.status||502);}
}
