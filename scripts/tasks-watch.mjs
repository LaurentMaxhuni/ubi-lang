// Local Tasks development server. Only serves bundled output and the revision.
import {execFileSync} from 'node:child_process';
import {createServer} from 'node:http';
import {readFileSync,watch} from 'node:fs';
import {resolve} from 'node:path';

const port=43782;
const root=resolve('ubi-ui');
const build=resolve('target/tasks-watch');
const bundle=entry=>execFileSync(process.env.ESBUILD || 'esbuild',
  [entry,'--format=esm','--bundle','--platform=browser','--minify'],{maxBuffer:32*1024*1024});
const renderer=bundle('ubi-ui/web/renderer.mjs');
const css=readFileSync('ubi-ui/web/renderer.css');
let revision=0,app,timer;
function compile(){
  execFileSync('rtk',['proxy',process.env.UBI || 'ubi','build','examples/tasks.ubi','--root',root,'--out-dir',build],{stdio:'inherit'});
  app=bundle(resolve(build,'examples/tasks.mjs'));
  console.log('Tasks revision',++revision);
}
compile();
watch(root,{recursive:true},(_,path)=>{
  if(!path?.endsWith('.ubi'))return;
  clearTimeout(timer);
  timer=setTimeout(()=>{try{compile();}catch{console.error('Keeping previous build.');}},300);
});
const page=`<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Ubi Tasks development</title><link rel="icon" href="data:,"><link rel="stylesheet" href="/renderer.css">
<output></output><main></main><script type="module">
import {mount,validateView} from '/renderer.mjs';
let handle,version;
async function refresh(){
  try {
    const next=await (await fetch('/revision')).text();
    if(next===version)return;
    const app=await import('/app.mjs?'+next);
    const model=handle?.getModel() ?? app.init();
    validateView(app.view(JSON.stringify(model)));
    handle?.dispose();
    const root=document.querySelector('main');
    root.replaceChildren();
    handle=mount(root,{init:()=>model,view:app.view,update:app.update});
    version=next;
    document.querySelector('output').textContent='Build '+next;
  }catch(error){document.querySelector('output').textContent=error.message;}
  finally{setTimeout(refresh,750);}
}
refresh();
</script>`;
createServer((req,res)=>{
  if(req.headers.host!=='127.0.0.1:'+port){res.writeHead(403).end();return;}
  const files=new Map([['/',['text/html',page]],['/revision',['text/plain',String(revision)]],
    ['/app.mjs',['text/javascript',app]],['/renderer.mjs',['text/javascript',renderer]],['/renderer.css',['text/css',css]]]);
  const file=files.get(req.url.split('?')[0]);
  if(!file){res.writeHead(404).end();return;}
  res.writeHead(200,{'Content-Type':file[0]+'; charset=utf-8','Cache-Control':'no-store','Cross-Origin-Resource-Policy':'same-origin'});
  res.end(file[1]);
}).listen(port,'127.0.0.1',()=>console.log('http://127.0.0.1:'+port));
