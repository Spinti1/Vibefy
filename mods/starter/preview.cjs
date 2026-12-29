// Run from any directory. No npm dependencies or network access required.
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const out = path.join(__dirname, '../packages/preview');
const file = path.join(out, 'pulse.wasm');

if (process.argv[2] !== '--render') {
  fs.mkdirSync(out, {recursive:true});
  execFileSync('rustc', ['--edition','2024','--target','wasm32-unknown-unknown',
    '--crate-type','cdylib','-C','opt-level=z','-C','panic=abort','-C','strip=symbols',
    path.join(__dirname,'pulse.rs'),'-o',file], {stdio:'inherit'});
  execFileSync(process.execPath,[__filename,'--render'],{stdio:'inherit',timeout:5000});
  return;
}

const code = fs.readFileSync(file);
assert(code.length <= 1024*1024, 'Wasm exceeds 1 MiB');
const mod = new WebAssembly.Module(code);
for (const item of WebAssembly.Module.imports(mod)) {
  assert(item.module==='vibefy' && item.kind==='function' && ['number','emit'].includes(item.name),
    'Unsupported import: '+item.module+'.'+item.name);
}
const input = new Float32Array(32);
let commands = [];
const api = new WebAssembly.Instance(mod,{vibefy:{
  number:i=>input[i]??0,
  emit:(kind,...args)=>{
    assert(commands.length<4096 && args.length===8 && args.every(x=>Number.isFinite(x)&&Math.abs(x)<=1e6));
    assert([3,4,8].includes(kind),'Preview supports rectangles, circles and repaint only');
    commands.push([kind,...args]);
  }
}}).exports;
assert.equal(api.abi(),1);
assert.equal(api.identity(),-1);
assert.equal(api.capabilities(),0);

function frame(width,height,playing,beat) {
  input.set([12,12,width,height,30,30,Number(playing),120]);
  input[17]=beat;
  commands=[];
  api.render();
  return commands.map(([kind,x,y,w,h,r,alpha,palette])=>{
    if(kind===8){
      assert(playing && x>=1 && x<=60,'Unexpected repaint');
      return '';
    }
    if(kind===4){
      assert(w>=0 && w<=100 && x-w>=12 && x+w<=12+width && y-w>=12 && y+w<=12+height);
      return `<circle cx="${x}" cy="${y}" r="${w}" opacity="${h}"/>`;
    }
    assert(x>=11.999 && y>=11.999 && w>=0 && h>=0 && x+w<=12.001+width && y+h<=12.001+height,
      'Rectangle outside the drawing area');
    const color=palette<0?'#29edc6':['red','#f90','yellow','green','#09f','#63f'][Math.min(5,Math.trunc(palette))];
    return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${Math.max(0,r)}" fill="${color}" opacity="${alpha}"/>`;
  }).join('');
}
for(const [w,h] of [[0,0],[56,12],[220,64],[640,110]]) {
  for(const beat of [0,0.5,1]) frame(w,h,true,beat);
  frame(w,h,false,1);
}
const panels=['Paused','Playing','Beat'].map((name,i)=>{
  const drawing=frame(236,100,i!==0,[1,0.45,1][i]);
  return `<g transform="translate(${i*272+10} 10)"><rect width="260" height="164" rx="18" fill="#19242e"/>
  <g fill="#29edc6">${drawing}</g><text x="130" y="146" text-anchor="middle" fill="#ecf8ff" font-family="sans-serif">${name}</text></g>`;
});
const svg=path.join(out,'preview.svg');
fs.writeFileSync(svg,`<svg xmlns="http://www.w3.org/2000/svg" width="824" height="184" viewBox="0 0 824 184">${panels.join('')}</svg>`);
console.log('Preview checks passed. Open '+svg);
