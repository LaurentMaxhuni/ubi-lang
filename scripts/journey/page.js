import './landscape.js';

const id = name => document.getElementById(name);
const labels = {done:'Done', active:'In progress', blocked:'Needs testing', next:'Up next'};
const el = (name,text='') => {
  const node = document.createElement(name);
  node.textContent = text;
  return node;
};
function filter(mode) {
  for (const button of document.querySelectorAll('[data-filter]')) {
    button.setAttribute('aria-pressed',button.dataset.filter===mode);
  }
  for (const item of id('tasks').children) item.hidden = mode==='open' && item.className==='done';
}
for (const button of document.querySelectorAll('[data-filter]')) {
  button.onclick = () => filter(button.dataset.filter);
}
let previous;
function render(data) {
  const {items,commits,branch,changed,working} = data;
  const count = items.filter(item=>item.state==='done').length;
  id('release').textContent = data.milestone;
  id('goal').textContent = data.title;
  id('progress').max = items.length;
  id('progress').value = count;
  id('total').textContent = count+' of '+items.length+' complete';
  id('balloon').style.left = 56+32*count/items.length+'%';
  id('status').textContent = working?'Codex is working':'Between sessions';
  id('status').parentElement.classList.toggle('busy',working);
  const focus = items.find(i=>i.state==='active') || items.find(i=>i.state==='next');
  id('focus').textContent = focus ? (focus.state==='next'?'Up next · ':'')+focus.title : '';
  id('branch').textContent = branch;
  id('changes').textContent = changed ? changed+' local change'+(changed===1?'':'s') : 'Clean';
  if (JSON.stringify(items)!==JSON.stringify(previous?.items)) {
    const opened = new Set([...document.querySelectorAll('details[open]')].map(d=>d.dataset.title));
    id('tasks').replaceChildren(...items.map(item=>{
      const details=el('details'),summary=el('summary'),note=el('p',item.detail);
      details.dataset.title=item.title;
      details.className=item.state;
      details.open=opened.has(item.title);
      summary.append(el('i'),el('span',item.title),el('small',labels[item.state]));
      if(item.commit)note.prepend(el('code',item.commit));
      details.append(summary,note);
      return details;
    }));
    filter(document.querySelector('[aria-pressed=true]').dataset.filter);
  }
  if (JSON.stringify(commits)!==JSON.stringify(previous?.commits)) {
    id('log').replaceChildren(...commits.map(([hash,date,message])=>{
      const entry=el('li',message),meta=el('div');
      meta.append(el('code',hash),el('time',new Date(date+'T12:00').toLocaleDateString(undefined,{month:'short',day:'numeric'})));
      entry.append(meta);
      return entry;
    }));
  }
  previous=data;
}
const stream=new EventSource('/progress');
function status(label){
  id('connection').textContent=label;
  id('connection').classList.toggle('live',label==='Live');
}
stream.onmessage=event=>{
  if(previous && event.data===JSON.stringify(previous)) {status('Live');return;}
  render(JSON.parse(event.data));
  status('Live');
};
stream.onerror=()=>status('Reconnecting');
stream.addEventListener('unavailable',()=>status('Retrying'));
