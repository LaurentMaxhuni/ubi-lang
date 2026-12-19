// Run after compiling examples/tasks.ubi to the given output directory.
import {readFileSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {execFileSync} from 'node:child_process';

const dir=resolve(process.argv[2] ?? 'target/tasks-web');
const app=join(dir,'examples/tasks.mjs');
const renderer=resolve('ubi-ui/web/renderer.mjs');
const input=`
import * as app from ${JSON.stringify(app)};
import {mount,validateView} from ${JSON.stringify(renderer)};
const key='ubi.tasks.v1';
const warn=message=>document.querySelector('output').textContent=message;
function init(){
  try {
    const saved=localStorage.getItem(key);
    if(saved!==null){
      validateView(app.view(saved));
      return JSON.parse(saved);
    }
  } catch {
    warn("Could not restore local tasks. Changes will stay in memory.");
    writable=false;
  }
  return app.init();
}
let writable=true;
mount(document.querySelector('main'),{init,view:app.view,update(model,event){
  const next=app.update(model,event);
  if(writable) {
    const json=JSON.stringify(next);
    validateView(app.view(json));
    try {localStorage.setItem(key,json);}
    catch {writable=false;warn("Storage unavailable. Changes will stay in memory.");}
  }
  return next;
}},{onError:e=>warn(e.message)});
`;
const js=execFileSync(process.env.ESBUILD || 'esbuild',['--bundle','--minify','--platform=browser','--format=iife'],{input,encoding:'utf8',maxBuffer:32*1024*1024});
const css=readFileSync('ubi-ui/web/renderer.css','utf8');
const html=`<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Ubi Tasks</title><style>${css}
body{margin:auto;max-width:960px}output{font:16px system-ui;color:#a32618}</style>
<output role="status"></output><main></main><script>${js.replace(/<\/script/gi,'<\\/script')}</script></html>`;
writeFileSync(join(dir,'Tasks.html'),html);
