// Local progress display. Never read prompts, transcripts, diffs or untracked names.
import {execFile, spawn} from 'node:child_process';
import {promisify} from 'node:util';
import {createServer} from 'node:http';
import {readFile, writeFile, mkdir, stat} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {join} from 'node:path';

const script = fileURLToPath(import.meta.url);
const root = fileURLToPath(new URL('../', import.meta.url));
const port = 43783, host = '127.0.0.1', url = 'http://' + host + ':' + port;
const dir = join(root, 'target', 'journey');
const activity = join(dir, 'activity');
const command = process.argv[2] || 'open';
const run = promisify(execFile);
const assets = new Map([
  ['/', ['scripts/journey/index.html','text/html']],
  ['/page.js', ['scripts/journey/page.js','text/javascript']],
  ['/page.css', ['scripts/journey/page.css','text/css']],
  ...Object.entries({'mark.svg':'image/svg+xml','balloon.svg':'image/svg+xml','landscape.js':'text/javascript','geist.woff2':'font/woff2'})
    .map(([name,mime]) => ['/'+name,['examples/landing-page/web/'+name,mime]])
]);

async function git(...args) {
  const options = {cwd:root, windowsHide:true, timeout:5000, maxBuffer:1024*1024};
  try {
    return (await run('rtk',['proxy','git',...args],options)).stdout;
  } catch (e) {
    if (e.code !== 'ENOENT') throw e;
    return (await run('git',args,options)).stdout;
  }
}

async function snapshot() {
  const [plan, log, status, work] = await Promise.all([
    readFile(join(root,'docs/journey.json'),'utf8'),
    git('log','-10','--format=%h%x00%cs%x00%s'),
    git('--no-optional-locks','status','--porcelain=v1','--branch'),
    stat(activity).catch(()=>null)
  ]);
  const [head,...files] = status.trimEnd().split(/\r?\n/);
  return {
    ...JSON.parse(plan),
    branch:head.replace(/^## /,'').split('...')[0],
    changed:files.length,
    working:work?.size===1 && Date.now()-work.mtimeMs<3_600_000,
    commits:log.trimEnd().split(/\r?\n/).map(line=>line.split('\0'))
  };
}

function serve() {
  const pages=new Set();
  let last=Date.now(), waiting=true, refreshing=false;
  async function refresh(){
    if(!pages.size || refreshing) return;
    refreshing=true;
    try {
      const data=JSON.stringify(await snapshot());
      for(const page of pages) page.write('data: '+data+'\n\n');
    } catch {
      for(const page of pages) page.write('event: unavailable\ndata: {}\n\n');
    } finally { refreshing=false; }
  }
  const server = createServer(async (req,res)=>{
    res.setHeader('Cache-Control','no-store');
    res.setHeader('Cross-Origin-Resource-Policy','same-origin');
    res.setHeader('Content-Security-Policy',"default-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'");
    res.setHeader('X-Content-Type-Options','nosniff');
    if(req.headers.host!==host+':'+port || req.method!=='GET' || req.headers['sec-fetch-site']==='cross-site'){
      return res.writeHead(403).end();
    }
    try {
      if(req.url==='/health'){
        return res.end(JSON.stringify({ubiJourney:1, open:pages.size>0 || (waiting && Date.now()-last<10000)}));
      }
      if(req.url==='/progress'){
        res.writeHead(200,{'Content-Type':'text/event-stream'});
        res.flushHeaders();
        pages.add(res);
        waiting=false;
        res.on('close',()=>{pages.delete(res);last=Date.now();});
        return refresh();
      }
      const asset=assets.get(req.url);
      if(!asset) return res.writeHead(404).end();
      const bytes=await readFile(join(root,asset[0]));
      res.writeHead(200,{'Content-Type':asset[1]}).end(bytes);
    } catch { res.writeHead(503).end('Progress unavailable'); }
  });
  server.on('error', e=>{ if(e.code!=='EADDRINUSE') throw e; });
  server.listen(port,host);
  setInterval(()=>{
    if(!pages.size && Date.now()-last>180000) server.close();
    else refresh();
  },5000).unref();
}

async function health() {
  let response;
  try {response=await fetch(url+'/health',{signal:AbortSignal.timeout(800),redirect:'error'});}
  catch(e) {if(e.cause?.code==='ECONNREFUSED') return null; throw e;}
  const data=await response.json();
  if(data.ubiJourney!==1) throw Error('Journey port already in use');
  return data;
}

async function launch() {
  const live=await health();
  if(!live){
    spawn(process.execPath,[script,'serve'],{cwd:root,detached:true,windowsHide:true,stdio:'ignore'}).unref();
    for(let i=0;i<40;i++){
      await new Promise(resolve=>setTimeout(resolve,100));
      if(await health()) break;
      if(i===39) throw Error('Journey did not start');
    }
  }
  if(!live?.open || command==='open'){
    const opener=process.platform==='win32'?'explorer.exe':process.platform==='darwin'?'open':'xdg-open';
    spawn(opener,[url],{detached:true,windowsHide:true,stdio:'ignore'}).unref();
  }
  if(command==='open') console.log(url);
}

if(command==='serve') serve();
else {
  if(command==='start'||command==='stop'){
    await mkdir(dir,{recursive:true});
    await writeFile(activity,command==='start'?'1':'');
  }
  if(command==='open'||command==='start') await launch();
}
