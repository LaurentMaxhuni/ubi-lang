import './landscape.js';

const id = name => document.getElementById(name);
const el = (name,text='',cls='') => {
  const node=document.createElement(name);
  node.textContent=text;
  node.className=cls;
  return node;
};
const states={next:'Up next',active:'In progress',blocked:'Blocked',done:'Done'};
const phases=['All work','0.3 preview','Roadmap','Foundations'];
const fields=id('form').elements;
let target='', phase=phases[0], data, drag, editing, saving=false, timer, reveal;
for(const label of phases.slice(1)) fields.phase.add(new Option(label,label));
for(const [key,label] of Object.entries(states)) fields.state.add(new Option(label,key));
for(const label of phases){
  const button=el('button',label);
  button.append(el('span'));
  button.onclick=()=>{phase=label;draw()};
  id('phases').append(button);
}

function edit(index,state='next'){
  const card=data.items[index]??{
    title:'',detail:'',category:id('category').value,phase:phase===phases[0]?'Roadmap':phase,state
  };
  editing={index,revision:data.revision};
  id('editTitle').textContent=index===null?'New card':'Edit card';
  id('commit').textContent=card.commit??'';
  id('error').textContent='';
  fields.namedItem('target').value=card.target??(data.items[index]?'':target);
  for(const key of ['title','detail','category','phase','state']) fields[key].value=card[key];
  id('editor').showModal();
}
function notify(message){
  clearTimeout(timer);
  id('feedback').textContent=message;
  timer=setTimeout(()=>id('feedback').textContent='',4800);
}
async function save(change,modal=false){
  if(saving)return;
  saving=true;
  reveal=change.index??data.items.length;
  id('save').disabled=true;
  try{
    const response=await fetch('/card',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(change)});
    if(response.status===409)throw Error('The board changed. Reopen the card to use the latest version.');
    if(!response.ok)throw Error('Could not save. Check the card fields and connection.');
    if(modal)id('editor').close();
    const hidden=(target&&target!==change.card.target)||(phase!==phases[0]&&phase!==change.card.phase)||
      (id('category').value&&id('category').value!==change.card.category)||
      !Object.values(change.card).join(' ').toLowerCase().includes(id('search').value.trim().toLowerCase());
    notify(hidden?'Saved outside this view.':'Saved · '+states[change.card.state]);
  }catch(error){
    reveal=undefined;
    if(modal)id('error').textContent=error.message;
    else notify(error.message);
  }finally{saving=false;id('save').disabled=false}
}
id('form').onsubmit=event=>{
  event.preventDefault();
  const card=Object.fromEntries(new FormData(event.target));
  card.detail=card.detail.replace(/\s*\n\s*/g,' ');
  save({...editing,card},true);
};
for(const button of document.querySelectorAll('[data-close]')) button.onclick=()=>button.closest('dialog').close();
id('history').onclick=()=>id('activity').showModal();
id('add').onclick=()=>{if(data)edit(null)};

function tile(item,index){
  const button=el('button','','card');
  button.draggable=true;
  button.dataset.index=index;
  const meta=el('span','','meta');
  const color=['Tooling','Mobile','Desktop','Data & APIs','Releases','Web','Compiler','Language','Testing','Packages','UI & design'].indexOf(item.category);
  const tone=color<0?0:color%6;
  meta.append(el('span',item.category,'tag c'+tone),el('small',item.target || item.phase));
  button.append(meta,el('strong',item.title),el('span',item.detail,'detail'));
  if(item.commit)button.append(el('code',item.commit));
  button.onclick=()=>edit(index);
  button.ondragstart=event=>{
    drag={index,revision:data.revision,card:item};
    event.dataTransfer.setData('text/plain',item.title);
    event.dataTransfer.effectAllowed='move';
    button.classList.add('moving');
  };
  button.ondragend=()=>{
    drag=null;
    button.classList.remove('moving');
    document.querySelectorAll('.over').forEach(lane=>lane.classList.remove('over'));
  };
  return button;
}
function lane(state,label,cards){
  const column=el('section','','lane '+state);
  column.setAttribute('aria-label',label);
  const heading=el('h2',label), add=el('button','+');
  add.setAttribute('aria-label','Add card to '+label);
  add.onclick=()=>edit(null,state);
  heading.append(el('span',cards.length),add);
  const stack=el('div','','stack');
  for(const {item,index} of cards) stack.append(tile(item,index));
  if(!cards.length){
    const empty=el('button','Drop a card here or click to add','empty');
    empty.onclick=add.onclick;
    stack.append(empty);
  }
  column.append(heading,stack);
  column.ondragover=event=>{
    if(!drag)return;
    event.preventDefault();
    column.classList.add('over');
  };
  column.ondragleave=event=>{if(!column.contains(event.relatedTarget))column.classList.remove('over')};
  column.ondrop=event=>{
    event.preventDefault();
    column.classList.remove('over');
    if(drag && drag.card.state!==state)save({...drag,card:{...drag.card,state}});
    drag=null;
  };
  return column;
}

function drawPath(){
  const nav=id('path');
  if(!nav.childElementCount){
    for(const [version,label] of Object.entries({'':'Path to 1.0',...data.targets})){
      const button=el('button',version || 'All');
      button.value=version;
      button.append(el('span',label),el('small'));
      button.onclick=()=>{
        target=version;
        phase=phases[0];
        draw();
      };
      nav.append(button);
      if(version)fields.namedItem('target').add(new Option(version+' · '+label,version));
    }
  }
  for(const button of nav.children){
    const cards=data.items.filter(item=>!button.value || item.target===button.value);
    button.setAttribute('aria-pressed',button.value===target);
    button.lastElementChild.textContent=cards.filter(item=>item.state==='done').length+'/'+cards.length+' done';
  }
}
function draw(){
  if(!data)return;
  drawPath();
  const category=id('category').value, query=id('search').value.trim().toLowerCase();
  const matches=data.items.map((item,index)=>({item,index})).filter(({item})=>
    (!target||item.target===target) &&
    (!category||item.category===category) &&
    [item.title,item.category,item.detail,item.commit].join(' ').toLowerCase().includes(query));
  const subset=name=>name===phases[0]?matches:matches.filter(({item})=>item.phase===name);
  const visible=subset(phase);
  const count=visible.filter(({item})=>item.state==='done').length;
  [...id('phases').children].forEach((button,i)=>{
    button.setAttribute('aria-pressed',phases[i]===phase);
    button.firstElementChild.textContent=subset(phases[i]).length;
  });
  id('release').textContent=target ? (target==='Beyond'?'Research':'Ubi '+target) : category || ['Ubi journey','Ubi 0.3','Proposed roadmap','Foundations'][phases.indexOf(phase)];
  id('progress').max=visible.length||1;
  id('progress').value=count;
  id('total').textContent=visible.length?count+' of '+visible.length+' complete':'No matching cards';
  id('balloon').style.left=59+30*count/(visible.length||1)+'%';
  const oldScroll=[...document.querySelectorAll('.stack')].map(s=>s.scrollTop);
  const lanes=Object.entries(states).map(([state,label])=>lane(state,label,visible.filter(({item})=>item.state===state)));
  id('board').replaceChildren(...lanes);
  if(restoreScroll)lanes.forEach((l,i)=>l.lastChild.scrollTop=oldScroll[i]||0);
}
let restoreScroll=false;
id('category').onchange=draw;
id('search').oninput=draw;

function render(next){
  const previous=data;
  data=next;
  const {items,commits,branch,changed,working}=data;
  id('status').textContent=working?'Codex is working':'Between sessions';
  id('status').classList.toggle('busy',working);
  const current=items.find(i=>i.state==='active');
  id('focus').textContent=current?.title??'';
  id('changes').textContent=branch+' · '+(changed?changed+' local change'+(changed===1?'':'s'):'Clean');
  id('branch').textContent=branch;
  if(previous?.revision!==data.revision){
    const category=id('category'),selected=category.value;
    const names=[...new Set(items.map(i=>i.category))].sort();
    category.replaceChildren(new Option('All categories',''),...names.map(name=>new Option(name,name)));
    if(names.includes(selected))category.value=selected;
    id('categories').replaceChildren(...names.map(name=>new Option(name,name)));
    restoreScroll=true;draw();restoreScroll=false;
    if(reveal!==undefined){
      const saved=document.querySelector('[data-index="'+reveal+'"]');
      saved?.scrollIntoView({block:'nearest'});
      saved?.focus({preventScroll:true});
      reveal=undefined;
    }
  }
  if(JSON.stringify(commits)!==JSON.stringify(previous?.commits)){
    id('log').replaceChildren(...commits.map(([hash,date,message])=>{
      const entry=el('li',message),meta=el('div');
      meta.append(el('code',hash),el('time',date));
      entry.append(meta);
      return entry;
    }));
  }
}
const stream=new EventSource('/progress');
function status(label){
  id('connection').textContent=label;
  id('connection').classList.toggle('live',label==='Live');
}
stream.onmessage=event=>{render(JSON.parse(event.data));status('Live')};
stream.onerror=()=>status('Reconnecting');
stream.addEventListener('unavailable',()=>status('Retrying'));
