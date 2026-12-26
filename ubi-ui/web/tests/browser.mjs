// ABI fixtures exercise renderer failure paths. Production reducers remain Ubi.
import { mount } from '../renderer.mjs';
const output=document.querySelector('#results'), results=[];
const assert=(condition,message)=>{if(!condition)throw new Error(message);};
const tag=(tag,...values)=>({tag,values});
const node=(key,kind,props=[],children=[])=>({key,kind:tag(kind),props,children});
const view=(...nodes)=>({schemaVersion:1,root:nodes[0].key,nodes});
const prop=(name,value)=>tag(name,value);
const message=tag('Action');
async function test(name,fn) {
  const root=document.createElement('div');root.style.width='300px';document.body.append(root);
  try {await fn(root);results.push({name,ok:true});} catch(error) {results.push({name,ok:false,error:String(error.stack)});} finally {root.remove();}
}
await test('live edits preserve control identity and roll back a rejected reducer',root=>{
  const counter=step=>({
    init:()=>0,update:n=>n+step,
    view:n=>view(node('root','Window',[],['count']),node('count','Button',[prop('Content',step+':'+n),prop('Activate',message)]))
  });
  const handle=mount(root,counter(1)),button=root.querySelector('button');
  button.focus();button.click();
  handle.replaceApp(counter(3));
  assert(document.activeElement===button && button.textContent==='3:1','retained live control and model');
  let rejected=false;
  try { handle.replaceApp({...counter(9),view:()=>null}); } catch { rejected=true; }
  assert(rejected,'invalid view rejected');
  button.click();
  assert(handle.getModel()===4 && button.textContent==='3:4','last valid reducer and view still coupled');
  handle.dispose();
});
await test('neutral buttons accept host accents in both modes',root=>{
  const app={init:()=>0,update:n=>n,view:()=>view(node('root','Window',[],['button']),node('button','Button',[prop('Content','Save'),prop('Activate',message)]))};
  const handle=mount(root,app,{theme:'light',motion:'reduced'});
  const style=getComputedStyle(root.querySelector('button'));
  for(const [mode,accent,ink] of [['light','rgb(0, 90, 70)','rgb(250, 255, 250)'],['dark','rgb(255, 210, 140)','rgb(40, 20, 0)']]) {
    handle.setTheme(mode);
    assert(new Set(style.backgroundColor.match(/\d+/g)).size===1,`${mode} neutral default`);
    root.style.setProperty(`--ubi-accent-${mode}`,accent);
    root.style.setProperty(`--ubi-on-accent-${mode}`,ink);
    assert(style.backgroundColor===accent && style.color===ink,`${mode} host override`);
  }
  handle.dispose();
});
await test('typed source ABI, retained input, IME, theme and disposal',root=>{
  const app={init:()=>'',update:(_,event)=>JSON.parse(event).values[1],view:model=>view(node('root','Window',[],['input']),node('input','TextInput',[prop('Label','Name'),prop('Content','Type your name'),prop('Value',model),prop('Input',message)]))};
  const handle=mount(root,app),input=root.querySelector('input'); input.focus(); input.value='Orbit';input.setSelectionRange(3,3);
  input.dispatchEvent(new InputEvent('input',{bubbles:true}));
  assert(input.placeholder==='Type your name','source input placeholder');
  assert(handle.getModel()==='Orbit','input reducer');assert(root.querySelector('input')===input,'keyed identity');assert(document.activeElement===input&&input.selectionStart===3,'focus and selection');
  input.value='Orbit!';input.dispatchEvent(new InputEvent('input',{bubbles:true,isComposing:true}));assert(handle.getModel()==='Orbit','IME intermediate ignored');
  input.dispatchEvent(new CompositionEvent('compositionend',{bubbles:true}));assert(handle.getModel()==='Orbit!','IME committed');
  handle.setTheme('dark');assert(root.firstElementChild.dataset.ubiTheme==='dark','theme changed');
  const copy=handle.getView();copy.root='bad';assert(handle.getView().root==='root','view snapshot isolated');
  handle.dispose();input.value='stale';input.dispatchEvent(new InputEvent('input',{bubbles:true}));assert(handle.getModel()==='Orbit!','disposed listeners');
});
await test('validation failure and DOM patch failure preserve last model and UI',root=>{
  const errors=[];let invalid=true;
  const app={init:()=>0,update:model=>model+1,view:model=>{
    const n=model;if(n&&invalid)return view(node('root','Text',[prop('Unknown',true)]));
    return view(node('root','Window',[],n?['button','extra']:['button']),node('button','Button',[prop('Content',`Count ${n}`),prop('Activate',message)]),...(n?[node('extra','Text',[prop('Content','Added')])]:[]));
  }};
  const handle=mount(root,app,{onError:error=>errors.push(error)}),button=root.querySelector('button');button.focus();button.click();
  assert(handle.getModel()===0&&button.textContent==='Count 0'&&errors.length===1,'invalid view rolled back');
  invalid=false;const container=root.firstElementChild,insert=container.insertBefore;
  container.insertBefore=function(...args){container.insertBefore=insert;throw new Error('injected DOM failure');};
  button.click();assert(handle.getModel()===0&&button.textContent==='Count 0'&&document.activeElement===button&&errors.length===2,'DOM rollback');
  button.click();assert(handle.getModel()===1&&button.textContent==='Count 1'&&root.querySelectorAll('button').length===1,'working update after rollback');
  assert(root.querySelector('button')===button,'button identity');handle.dispose();
});
await test('checkbox, switch, slider and disabled bindings',root=>{
  let events=[];
  const app={init:()=>false,update:(_,event)=>{events.push(JSON.parse(event));return events.at(-1).values[1];},view:model=>view(node('root','Window',[],['check','switch','slider','disabled']),
    node('check','Checkbox',[prop('Label','Checkbox'),prop('Checked',model===true),prop('Toggle',message)]),
    node('switch','Switch',[prop('Label','Switch'),prop('Checked',model===true),prop('Toggle',message)]),
    node('slider','Slider',[prop('Label','Volume'),prop('Progress',40),prop('Change',message)]),
    node('disabled','Button',[prop('Content','Disabled'),prop('Disabled',true),prop('Activate',message)]))};
  const handle=mount(root,app);
  root.querySelector('input[type="checkbox"]').click();assert(events.at(-1).tag==='Toggle'&&handle.getModel()===true,'native checkbox');
  root.querySelector('[role="switch"]').click();assert(handle.getModel()===false,'native switch');
  const slider=root.querySelector('input[type="range"]');assert(slider.closest('label').querySelector('.ubi-caption').dataset.value==='40','slider shows controlled value');
  slider.value='63';slider.dispatchEvent(new Event('input',{bubbles:true}));assert(events.at(-1).tag==='Select'&&events.at(-1).values[1]==='63','slider Select');
  const count=events.length;root.querySelector('button').click();assert(events.length===count,'disabled ignored');handle.dispose();
});
await test('reordering keyed controls retains focus and scroll',root=>{
  const app={init:()=>false,update:()=>true,view:model=>view(node('root','Window',[],model?['b','a']:['a','b']),node('a','TextInput',[prop('Value','abc'),prop('Input',message)]),node('b','Text',[prop('Content','Other')]))};
  const handle=mount(root,app),input=root.querySelector('input');input.focus();input.setSelectionRange(1,1);input.dispatchEvent(new InputEvent('input',{bubbles:true}));
  assert(root.querySelector('input')===input&&document.activeElement===input&&input.selectionStart===1,'focus survives keyed move');handle.dispose();
});
await test('radio/tab arrow selection, toggle focus only and mount-scoped groups',root=>{
  for(const kind of ['Radio','Tab','ToggleItem']) {
    let calls=0;
    const app={init:()=> 'a',update:(_,event)=>{calls++;return JSON.parse(event).values[1];},view:model=>view(node('root','Row',[prop('Role',kind==='Radio'?'radiogroup':kind==='Tab'?'tablist':'group')],['a','b','c']),...['a','b','c'].map(key=>node(key,kind,[prop('Content',key),prop('Label',key),prop('Group','shared'),prop('Option',key),prop('Selected',model===key),prop('Disabled',key==='b'),prop('Change',message)])))};
    const handle=mount(root,app);const first=root.querySelector(kind==='Radio'?'input':'button');first.focus();first.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true,cancelable:true}));
    assert(document.activeElement.closest('[data-ubi-key]').dataset.ubiKey==='c',`${kind} skips disabled`);
    assert(kind==='ToggleItem'?calls===0&&handle.getModel()==='a':calls===1&&handle.getModel()==='c',`${kind} correct selection behavior`);handle.dispose();
  }
});
await test('all primitive controls fit narrow mounts without changing host controls',root=>{
  const host=document.createElement('button');host.textContent='Host';document.body.append(host);const before=getComputedStyle(host).minHeight;
  const app={init:()=>0,update:()=>0,view:()=>view(node('root','Window',[],['input','button','grid']),node('input','TextInput',[prop('Label','Workspace'),prop('Width',460),prop('Value','Narrow')]),node('button','Button',[prop('Content','Button'),prop('Width',420)]),node('grid','Grid',[prop('Columns',3)],['a','b']),node('a','Text',[prop('Content','One')]),node('b','Text',[prop('Content','Two')]))};
  const handle=mount(root,app);assert(root.scrollWidth<=root.clientWidth,'narrow root overflow');assert(getComputedStyle(host).minHeight===before,'host CSS isolation');assert(root.querySelector('button').getBoundingClientRect().height>=44,'touch target');handle.dispose();host.remove();
});
await test('semantic feedback text has readable contrast in both themes',root=>{
  const luminance = rgb => {
    const values = rgb.match(/[\d.]+/g).slice(0,3).map(Number).map(value=>value/255).map(value=>value<=.04045?value/12.92:((value+.055)/1.055)**2.4);
    return values[0]*.2126+values[1]*.7152+values[2]*.0722;
  };
  for(const theme of ['light','dark']) for(const tone of ['Success','Warning','Danger']) {
    const app={init:()=>0,update:()=>0,view:()=>view(node('root','Window',[],['alert']),node('alert','Alert',[prop('Content','Status'),prop('Tone',tag(tone))]))};
    const handle=mount(root,app,{theme});
    const style=getComputedStyle(root.querySelector('.ubi-alert'));
    const a=luminance(style.color),b=luminance(style.backgroundColor),ratio=(Math.max(a,b)+.05)/(Math.min(a,b)+.05);
    assert(ratio>=4.5,`${theme} ${tone} contrast ${ratio.toFixed(2)}`);handle.dispose();
  }
});
await test('simultaneous mounts isolate radio groups, state and themes',root=>{
  const first=document.createElement('div'),second=document.createElement('div');root.append(first,second);
  const app={init:()=> 'a',update:(_,event)=>JSON.parse(event).values[1],view:model=>view(
    node('root','Row',[prop('Role','radiogroup')],['a','b']),
    ...['a','b'].map(key=>node(key,'Radio',[prop('Label',key),prop('Group','same-group'),prop('Option',key),prop('Selected',model===key),prop('Change',message)]))
  )};
  const a=mount(first,app,{theme:'light'}),b=mount(second,app,{theme:'dark'});
  try {
    const aInputs=first.querySelectorAll('input'),bInputs=second.querySelectorAll('input');
    assert(aInputs[0].name!==bInputs[0].name,'radio names must be mount-scoped');
    aInputs[1].click();
    assert(a.getModel()==='b'&&b.getModel()==='a'&&bInputs[0].checked,'one mount must not uncheck another');
    a.setTheme('dark');b.setTheme('light');
    assert(first.querySelector('[data-ubi-key="root"]').dataset.ubiTheme==='dark'&&second.querySelector('[data-ubi-key="root"]').dataset.ubiTheme==='light','themes remain independent');
  } finally {a.dispose();b.dispose();}
});
function fakeClock() {
  let time=0, nextId=0;
  const callbacks=new Map();
  return {
    now:()=>time,
    requestFrame:callback=>{const id=++nextId;callbacks.set(id,callback);return id;},
    cancelFrame:id=>callbacks.delete(id),
    pending:()=>callbacks.size,
    step:next=>{time=next;const pending=[...callbacks.values()];callbacks.clear();for(const callback of pending)callback(time);},
  };
}
const linearMotion={durationMs:100,delayMs:0,easing:tag('Linear')};
await test('finite motion uses presentation frames and sleeps after settling',root=>{
  const clock=fakeClock();let updates=0,views=0;
  const app={init:()=>0,update:model=>{updates++;return model+1;},view:model=>{views++;return view(
    node('root','Window',[],['move','target']),node('move','Button',[prop('Content','Move'),prop('Activate',message)]),
    node('target','Text',[prop('Content','Moving'),prop('Motion',linearMotion),tag('Translate',model*100,0)])
  );}};
  const handle=mount(root,app,{motion:'full',clock});
  const target=root.querySelector('[data-ubi-key="target"]');
  root.querySelector('button').click();
  const calls=[updates,views];
  clock.step(25);
  assert(parseFloat(target.style.getPropertyValue('--ubi-motion-x'))===25,'quarter-frame presentation');
  for(let time=26;time<=150;time++)clock.step(time);
  assert(updates===calls[0]&&views===calls[1],'frames must not rerun update or view');
  assert(clock.pending()===0,'settled presentation must stop requesting frames');
  root.querySelector('button').click();clock.step(175);
  assert(clock.pending()>0,'new transition schedules a frame');
  handle.setMotion('reduced');
  assert(clock.pending()===0&&parseFloat(target.style.getPropertyValue('--ubi-motion-x'))===200,'reduced motion settles and cancels frames');
  handle.setMotion('full');root.querySelector('button').click();
  assert(clock.pending()>0,'full motion restarts for a later update');
  handle.dispose();assert(clock.pending()===0,'dispose cancels pending frames');
});
await test('a failed DOM commit preserves an in-flight animation',root=>{
  const clock=fakeClock(),errors=[];
  const app={init:()=>0,update:model=>model+1,view:model=>view(
    node('root','Window',[],['move','target',...(model>1?['extra']:[])]),
    node('move','Button',[prop('Content','Move'),prop('Activate',message)]),
    node('target','Text',[prop('Content','Moving'),prop('Motion',linearMotion),tag('Translate',model*100,0)]),
    ...(model>1?[node('extra','Text',[prop('Content','Extra')])]:[])
  )};
  const handle=mount(root,app,{motion:'full',clock,onError:error=>errors.push(error)});
  const button=root.querySelector('button'),target=root.querySelector('[data-ubi-key="target"]');
  button.focus();button.click();clock.step(25);
  const container=root.querySelector('[data-ubi-key="root"]'),insert=container.insertBefore;
  container.insertBefore=function(...args){container.insertBefore=insert;throw Error('injected animated patch failure');};
  button.click();
  assert(errors.length===1&&handle.getModel()===1&&document.activeElement===button,'logical state and focus roll back');
  clock.step(50);
  assert(parseFloat(target.style.getPropertyValue('--ubi-motion-x'))===50,'previous track continues on its original timeline');
  clock.step(150);assert(clock.pending()===0,'previous track still settles');
  handle.dispose();
});
await test('visual exits remove editable values and live identity',root=>{
  const clock=fakeClock();
  const app={init:()=>true,update:model=>!model,view:model=>view(
    node('root','Window',[],['toggle',...(model?['card']:[])]),
    node('toggle','Button',[prop('Content','Toggle'),prop('Activate',message)]),
    ...(model?[
      node('card','Column',[prop('Motion',linearMotion),prop('Exit',tag('Fade'))],['secret','caption']),
      node('secret','PasswordInput',[prop('Label','Secret'),prop('Value','private-value')]),
      node('caption','Text',[prop('Content','Visible caption')])
    ]:[])
  )};
  const handle=mount(root,app,{motion:'full',clock});
  root.querySelector('button').click();
  const exit=root.querySelector('.ubi-exit-layer');
  assert(exit&&exit.inert&&exit.getAttribute('aria-hidden')==='true','exit must be visual-only');
  assert(!exit.querySelector('input,[id],[data-ubi-key],[tabindex]'),'exit omits editable content and live identities');
  assert(!exit.innerHTML.includes('private-value'),'exit cannot retain password values');
  root.querySelector('button').click();
  assert(root.querySelectorAll('[data-ubi-key="card"]').length===1&&!root.querySelector('.ubi-exit-layer'),'resurrection keeps one live identity');
  handle.dispose();assert(clock.pending()===0,'exit disposal cancels frames');
});
await test('explicit source spacing wins over control, compact and preview CSS defaults',root=>{
  const app={init:()=>0,update:model=>model+1,view:()=>view(
    node('root','Window',[prop('Padding',40),prop('Gap',tag('Xl'))],['card']),
    node('card','EffectSurface',[prop('Effect',tag('SpotlightCard')),prop('Padding',28),prop('Gap',tag('Lg'))],['button','badge']),
    node('button','Button',[prop('Content','Action'),prop('Padding',20),prop('Activate',message)]),
    node('badge','Badge',[prop('Content','Label'),prop('Padding',12),prop('FontSize',18)])
  )};
  for(const preview of [false,true]) {
    const handle=mount(root,app,{preview});
    const style=key=>getComputedStyle(root.querySelector(`[data-ubi-key="${key}"]`));
    assert(style('root').paddingTop==='40px',`window padding ignored in preview=${preview}`);
    assert(style('root').gap==='24px','source gap ignored');
    assert(style('card').paddingTop==='28px'&&style('card').gap==='16px','card spacing ignored at narrow width');
    const button=root.querySelector('[data-ubi-key="button"]'),badge=root.querySelector('[data-ubi-key="badge"]');
    assert(style('card').display==='flex'&&badge.getBoundingClientRect().top-button.getBoundingClientRect().bottom>=16,'effect container does not lay out its child gap');
    assert(style('button').paddingLeft==='20px','button padding ignored');
    assert(style('badge').paddingLeft==='12px'&&style('badge').fontSize==='18px','badge spacing/typography ignored');
    handle.dispose();
  }
});
await test('a source update inside a spotlight preserves the current pointer highlight',root=>{
  const app={init:()=>0,update:model=>model+1,view:model=>view(
    node('root','Window',[],['surface']),
    node('surface','EffectSurface',[prop('Effect',tag('SpotlightCard')),prop('Padding',24)],['action']),
    node('action','Button',[prop('Content',`Opened ${model}`),prop('Activate',message)])
  )};
  const handle=mount(root,app,{motion:'full'}),surface=root.querySelector('[data-ubi-key="surface"]'),button=root.querySelector('button'),bounds=surface.getBoundingClientRect();
  button.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,pointerType:'mouse',clientX:bounds.left+bounds.width*.8,clientY:bounds.top+bounds.height*.4}));
  const x=surface.style.getPropertyValue('--ubi-pointer-x'),y=surface.style.getPropertyValue('--ubi-pointer-y');
  assert(x&&y,'pointer effect did not update');
  button.click();
  assert(handle.getModel()===1&&surface.style.getPropertyValue('--ubi-pointer-x')===x&&surface.style.getPropertyValue('--ubi-pointer-y')===y,'source update snapped the pointer effect back to its center');
  handle.dispose();
});
await test('anchored overlays open beside their anchor after a re-render',root=>{
  // Each patch detaches the overlay host; placement must not measure it while detached.
  root.style.marginLeft='clamp(0px, 100% - 300px, 420px)';
  const app={init:()=>false,update:()=>true,view:open=>view(
    node('root','Window',[],['trigger','pop']),
    node('trigger','Button',[prop('Content','Priority'),prop('Activate',message)]),
    node('pop','Overlay',[prop('OverlayKind',tag('Popover')),prop('Anchor','trigger'),prop('Placement',tag('Bottom')),prop('Label','Priority'),prop('Open',open===true)],['hint']),
    node('hint','Text',[prop('Content','Pick one')]))};
  const handle=mount(root,app,{theme:'light'});
  root.querySelector('[data-ubi-key="trigger"]').click();
  const anchor=root.querySelector('[data-ubi-key="trigger"]').getBoundingClientRect(),overlay=root.querySelector('[data-ubi-key="pop"]').getBoundingClientRect();
  const centered=anchor.left+(anchor.width-overlay.width)/2;
  const expected=Math.max(8,Math.min(centered,document.documentElement.clientWidth-overlay.width-8));
  const offset=Math.abs(overlay.left-expected);
  assert(offset<2,`popover is ${offset.toFixed(0)}px off its anchor`);
  assert(overlay.top>=anchor.bottom||overlay.bottom<=anchor.top,'popover covers its anchor');
  handle.dispose();
});
await test('select trigger connects its listbox and supports keyboard open, selection and cancel',root=>{
  const app={init:()=>0,update:(model,event)=>{
    const action=JSON.parse(event);
    return action.tag==='Select'?2:model===1?0:1;
  },view:model=>view(
    node('root','Window',[],['trigger','list']),
    node('trigger','Button',[prop('Content',model===2?'Daily':'Weekly'),prop('Label','Frequency'),prop('Activate',message),prop('Expanded',model===1)]),
    node('list','Overlay',[prop('OverlayKind',tag('Select')),prop('Anchor','trigger'),prop('Label','Frequency'),prop('Open',model===1),prop('Dismiss',message)],['weekly','unavailable','daily']),
    ...['weekly','unavailable','daily'].map(key=>node(key,'OptionItem',[prop('Content',key),prop('Label',key),prop('Option',key),prop('Selected',key==='weekly'),prop('Disabled',key==='unavailable'),prop('Change',message)])))};
  const handle=mount(root,app),trigger=root.querySelector('[data-ubi-key="trigger"]'),list=root.querySelector('[data-ubi-key="list"]');
  const key=(element,key,repeat=false)=>element.dispatchEvent(new KeyboardEvent('keydown',{key,repeat,bubbles:true,cancelable:true}));
  assert(trigger.getAttribute('aria-haspopup')==='listbox'&&trigger.getAttribute('aria-controls')===list.id,'trigger names its popup');
  trigger.focus();key(trigger,'ArrowDown',true);
  assert(list.hidden,'held key does not reopen a dismissed select');
  key(trigger,'ArrowDown');
  assert(!list.hidden&&trigger.getAttribute('aria-expanded')==='true'&&document.activeElement.dataset.ubiKey==='weekly','ArrowDown opens and focuses selection');
  key(document.activeElement,'ArrowDown');
  assert(document.activeElement.dataset.ubiKey==='daily','disabled option skipped');
  key(document.activeElement,'Enter');
  assert(list.hidden&&trigger.textContent==='Daily'&&document.activeElement===trigger,'selection closes and returns focus');
  key(trigger,'ArrowUp');key(document.activeElement,'Escape');
  assert(list.hidden&&document.activeElement===trigger,'Escape closes and returns focus');
  trigger.click();assert(!list.hidden,'trigger click opens');document.body.click();
  assert(list.hidden,'outside click closes the select');
  handle.dispose();
});
await test('dropdown button exposes its menu and supports keyboard and outside dismissal',root=>{
  const app={init:()=>false,update:open=>!open,view:open=>view(
    node('root','Window',[],['trigger','menu']),
    node('trigger','Button',[prop('Content','Project actions'),prop('Expanded',open),prop('Activate',message)]),
    node('menu','Overlay',[prop('OverlayKind',tag('DropdownMenu')),prop('Label','Project actions'),prop('Anchor','trigger'),prop('Open',open),prop('Dismiss',message)],['first']),
    node('first','MenuItem',[prop('Label','Rename'),prop('Content','Rename'),prop('Option','rename'),prop('Activate',message)]))};
  const handle=mount(root,app),trigger=root.querySelector('[data-ubi-key="trigger"]'),menu=root.querySelector('[data-ubi-key="menu"]');
  const key=(element,key)=>element.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true}));
  assert(trigger.getAttribute('aria-haspopup')==='menu'&&trigger.getAttribute('aria-controls')===menu.id,'trigger identifies its menu');
  trigger.focus();key(trigger,'ArrowDown');
  assert(!menu.hidden&&document.activeElement.dataset.ubiKey==='first','ArrowDown opens menu and focuses item');
  key(document.activeElement,'Escape');
  assert(menu.hidden&&document.activeElement===trigger,'Escape restores trigger focus');
  trigger.click();assert(!menu.hidden,'click opens menu');
  document.body.click();assert(menu.hidden,'outside click dismisses menu');
  handle.dispose();
});
await test('wide tables align tracks and keep scroll within the table',root=>{
  root.style.width='290px';
  const cols=['a','b','c'];
  const app={init:()=>0,update:m=>m+1,view:()=>view(
    node('root','Window',[prop('Padding',0)],['table']),
    node('table','Table',[prop('Label','Example invoices')],['header','data']),
    node('header','TableRow',[],cols.map(c=>'h-'+c)),
    node('data','TableRow',[prop('Option','invoice')],cols.map(c=>'d-'+c)),
    ...cols.map(c=>node('h-'+c,'TableHeader',[prop('Content',c),prop('Label',c),prop('Option',c),...(c==='a'?[prop('Change',message)]:[])])),
    ...cols.map(c=>node('d-'+c,'TableCell',[prop('Content',c),prop('Option',c)])))};
  const handle=mount(root,app);
  const el=k=>root.querySelector('[data-ubi-key="'+k+'"]'),table=el('table');
  assert(el('h-a').getAttribute('role')==='columnheader'&&el('h-a').querySelector('button'),'sortable header has a separate button');
  assert(!el('h-b').hasAttribute('aria-disabled'),'static heading is not a disabled control');
  assert(table.tabIndex===0&&table.scrollWidth>table.clientWidth&&root.scrollWidth===root.clientWidth,'only table scrolls');
  const a=el('h-b').getBoundingClientRect(),b=el('d-b').getBoundingClientRect();
  assert(a.left===b.left&&a.width===b.width&&a.width>=120,'table tracks align and never overlap');
  el('h-a').querySelector('button').click();
  assert(handle.getModel()===1,'sort still dispatches');
  handle.dispose();
});
await test('only opt-in grids collapse at narrow widths',async root=>{
  root.style.width='250px';
  const app={init:()=>0,update:m=>m,view:()=>view(
    node('root','Window',[prop('Padding',0)],['fixed','responsive']),
    node('fixed','Grid',[prop('Columns',7)],['a','b']),
    node('responsive','Grid',[prop('Columns',2),prop('CollapseAt',360)],['c','d']),
    ...['a','b','c','d'].map(k=>node(k,'Text',[prop('Content',k)])))};
  const handle=mount(root,app);
  const rect=k=>root.querySelector('[data-ubi-key="'+k+'"]').getBoundingClientRect();
  assert(rect('b').left>rect('a').left,'fixed grids hold their columns');
  assert(rect('d').top>rect('c').top,'opt-in grid stacks');
  // Exercise a wide container even when the test runs in a phone viewport.
  root.style.maxWidth='none';
  root.style.width='520px';
  await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
  assert(rect('d').left>rect('c').left,'opt-in grid grows back to declared columns');
  handle.dispose();
});
await test('Lucide affordances are decorative and updates retain button and svg identity',root=>{
  const app={init:()=>false,update:m=>!m,view:open=>view(
    node('root','Window',[],['icon','trigger','menu']),
    node('icon','IconButton',[prop('Content','+'),prop('Label','Add item'),prop('Activate',message)]),
    node('trigger','Button',[prop('Content','Actions'),prop('Activate',message)]),
    node('menu','Overlay',[prop('Open',open),prop('OverlayKind',tag('DropdownMenu')),prop('Label','Actions'),prop('Anchor','trigger'),prop('Dismiss',message)],['item']),
    node('item','MenuItem',[prop('Content','Rename'),prop('Label','Rename'),prop('Option','rename'),prop('Activate',message)]))};
  const h=mount(root,app,{motion:'full'}),icon=root.querySelector('[data-ubi-key="icon"]'),trigger=root.querySelector('[data-ubi-key="trigger"]');
  const svg=icon.querySelector('svg[data-ubi-icon="plus"]');
  const chevron=trigger.querySelector('svg[data-ubi-icon="chevron-down"]');
  assert(svg&&chevron&&svg.getAttribute('aria-hidden')==='true'&&icon.getAttribute('aria-label')==='Add item','real svg affordances preserve accessible names');
  trigger.click();
  const menu=root.querySelector('[role="menu"]');
  assert(trigger.querySelector('svg')===chevron&&root.querySelector('[data-ubi-key="icon"] svg')===svg,'keyed updates retain both SVGs');
  assert(menu.getAnimations().some(a=>a.id==='ubi-overlay-enter'),'full motion animates overlay entry');
  h.setMotion('reduced');
  assert(!menu.getAnimations().some(a=>a.id==='ubi-overlay-enter'),'reducing motion cancels an active entrance');
  document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));
  assert(menu.hidden&&document.activeElement===trigger,'Escape dismisses and restores focus immediately');
  trigger.click();
  assert(!menu.hidden&&!menu.getAnimations().some(a=>a.id==='ubi-overlay-enter'),'reduced mode opens without animation');
  h.dispose();
});
await test('disclosure triggers are linked and collapse to zero without losing focus',root=>{
  const app={init:()=>true,update:m=>!m,view:open=>view(
    node('root','Window',[],['accordion']),
    node('accordion','Accordion',[],['trigger','panel']),
    node('trigger','Toggle',[prop('Content','Details'),prop('Role','button'),prop('Checked',open),prop('Expanded',open),prop('Toggle',message)]),
    node('panel','Column',[prop('Disclosure',open)],open?['action']:[]),
    ...(open?[node('action','Button',[prop('Content','Close from inside'),prop('Activate',message)])]:[]))};
  const h=mount(root,app,{motion:'reduced'});
  const trigger=root.querySelector('[data-ubi-key="trigger"]'),panel=root.querySelector('[data-ubi-key="panel"]');
  assert(trigger.getAttribute('aria-controls')===panel.id&&!trigger.hasAttribute('aria-pressed'),'expanded button names controlled region');
  const action=root.querySelector('[data-ubi-key="action"]');action.focus();action.click();
  assert(document.activeElement===trigger&&panel.inert&&panel.getBoundingClientRect().height===0,'closed content is inert, zero height and returns focus');
  trigger.click();
  assert(panel.getBoundingClientRect().height>0&&!panel.inert,'region opens again');
  h.dispose();
});
await test('Dock binds icons to actions, retains unknown labels, and avoids touch magnification',async root=>{
  const app={init:()=>0,update:m=>m+1,view:()=>view(
    node('root','Window',[],['dock']),
    node('dock','EffectSurface',[prop('Effect',tag('Dock')),prop('Label','Workspace')],['terminal','other']),
    node('terminal','Button',[prop('Label','Command line'),prop('Option','terminal'),prop('Content','Command line'),prop('Activate',message)]),
    node('other','Button',[prop('Content','Notes'),prop('Activate',message)]))};
  const h=mount(root,app,{motion:'full'});
  const terminal=root.querySelector('[data-ubi-key="terminal"]'),other=root.querySelector('[data-ubi-key="other"]');
  assert(terminal.querySelector('svg[data-ubi-icon="terminal"]')&&!other.querySelector('svg')&&other.innerText==='Notes','icons are action-specific with readable fallback');
  const rect=terminal.getBoundingClientRect();
  const point=pointerType=>new PointerEvent('pointermove',{bubbles:true,pointerType,clientX:rect.x+rect.width/2,clientY:rect.y+rect.height/2});
  await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
  terminal.dispatchEvent(point('touch'));
  assert(Number(terminal.style.getPropertyValue('--ubi-dock-scale')||1)===1,'touch does not magnify');
  terminal.dispatchEvent(point('mouse'));
  assert(Number(terminal.style.getPropertyValue('--ubi-dock-scale'))>1,'mouse proximity magnifies');
  terminal.click();assert(h.getModel()===1,'Dock action still invokes reducer');
  h.dispose();
});
await test('number steps follow updated labels and retain input focus',root=>{
  const app={init:()=>'2',update:(_,event)=>JSON.parse(event).values[1],view:value=>view(
    node('root','Window',[],['qty']),
    node('qty','NumberInput',[prop('Label',value==='2'?'Seats':'Guests'),prop('Value',value),prop('Min',1),prop('Max',5),prop('Step',1),prop('Input',message)]))};
  const h=mount(root,app,{motion:'reduced'});
  const [minus,plus]=root.querySelectorAll('button');
  assert(plus.getAttribute('aria-label')==='Increase Seats','initial step name');
  plus.click();
  assert(plus.getAttribute('aria-label')==='Increase Guests'&&minus.getAttribute('aria-label')==='Decrease Guests','stale step names');
  assert(document.activeElement===root.querySelector('input'),'focus after step');
  h.dispose();
});
output.textContent=results.map(result=>`${result.ok?'PASS':'FAIL'} ${result.name}${result.error?'\n'+result.error:''}`).join('\n');
document.body.dataset.testStatus=results.every(result=>result.ok)?'passed':'failed';
window.__ubiBrowserTests=results;
