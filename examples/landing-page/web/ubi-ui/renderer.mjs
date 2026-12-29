import { encode } from './codec.mjs';
import { iconForGlyph, setIcon } from './icons.mjs';
import { validateView, containers, editable, interactive } from './validate.mjs';
import { createPresentation } from './presentation.mjs';
import { createOverlays } from './overlays.mjs';
import { createEffects } from './effects.mjs';
export { validateView } from './validate.mjs';

const owners = new WeakMap();
let nextMount = 0;
const clone = value => structuredClone(value);
// Public Ubi wrappers accept primitives directly and aggregates as JSON text.
export function argument(value) {
  const encoded = encode(value);
  return value !== null && typeof value === 'object' ? encoded : value;
}
const enabled = node => !node.props.Disabled && !node.props.Busy && (node.kind!=='TableHeader'||node.props.Change!==undefined);
const isGroupItem = node => ['Radio','Tab','ToggleItem'].includes(node.kind) && node.props.Group;
const dockIcons=new Map([['messages','message-square'],['terminal','terminal'],['browser','globe'],['files','folder']]);
const isActionable = node => interactive.has(node.kind) || (node.kind==='TableHeader'&&node.props.Change!==undefined);
const attr = (element, name, value) => value===undefined || value===null || value==='' ? element.removeAttribute(name) : element.setAttribute(name,String(value));
function place(parent, children) {
  children.forEach((child,i)=>{ if(parent.childNodes[i]!==child) parent.insertBefore(child,parent.childNodes[i]??null); });
  while (parent.childNodes.length>children.length) parent.lastChild.remove();
}
function snapshot(root) {
  const document=root.ownerDocument, focus=document.activeElement;
  const entries=[root,...root.querySelectorAll('*')].map(element=>({element,children:[...element.childNodes],attributes:[...element.attributes].map(a=>[a.name,a.value]),value:element.value,checked:element.checked,scroll:[element.scrollLeft,element.scrollTop]}));
  const texts=entries.flatMap(({children})=>children.filter(child=>child.nodeType===3).map(child=>[child,child.nodeValue]));
  const selection=focus && typeof focus.selectionStart==='number' ? [focus.selectionStart,focus.selectionEnd,focus.selectionDirection] : null;
  return () => {
    for(const {element,children,attributes,value,checked,scroll} of entries) {
      element.getAttributeNames().forEach(name=>element.removeAttribute(name));
      attributes.forEach(([name,value])=>element.setAttribute(name,value)); element.replaceChildren(...children);
      if(value!==undefined) element.value=value;
      if(checked!==undefined) element.checked=checked;
      [element.scrollLeft,element.scrollTop]=scroll;
    }
    texts.forEach(([text,value])=>{text.nodeValue=value;});
    if(root.contains(focus)) { focus.focus({preventScroll:true}); if(selection) focus.setSelectionRange(...selection); }
  };
}
function retainInteraction(root) {
  const focus=root.ownerDocument.activeElement;
  const selection=focus && typeof focus.selectionStart==='number' ? [focus.selectionStart,focus.selectionEnd,focus.selectionDirection] : null;
  const scrolled=[root,...root.querySelectorAll('*')].filter(element=>element.scrollTop||element.scrollLeft).map(element=>[element,element.scrollLeft,element.scrollTop]);
  return () => {
    if(root.contains(focus)) {
      if(root.ownerDocument.activeElement!==focus) focus.focus({preventScroll:true});
      if(selection) focus.setSelectionRange(...selection);
    }
    for(const [element,left,top] of scrolled) if(root.contains(element)||element===root) {element.scrollLeft=left;element.scrollTop=top;}
  };
}
function tagFor(node) {
  if(editable.has(node.kind) || ['Checkbox','Switch','Radio','Slider'].includes(node.kind)) return 'label';
  if(['Button','IconButton','Toggle','ToggleItem','Tab','Link','MenuItem','OptionItem'].includes(node.kind)) return 'button';
  if(node.kind==='TableHeader'||node.kind==='TableCell'||node.kind==='Table'||node.kind==='TableRow'||node.kind==='EffectSurface'||node.kind==='Overlay'||['Accordion','Collapsible','Pagination'].includes(node.kind)) return 'div';
  return {Heading:`h${node.props.Level}`,Text:'p',Kbd:'kbd',Label:'span',Badge:'span',Avatar:'span',ProgressBar:'div',Separator:'hr'}[node.kind]??'div';
}
function create(document,node) {
  const element=document.createElement(tagFor(node)); let control=element, caption, decrement, increment;
  const sortable=node.kind==='TableHeader'&&node.props.Change!==undefined;
  if(sortable) {
    control=document.createElement('button');
    control.type='button';
    element.append(control);
  }
  if(element.localName==='label') {
    control=document.createElement(node.kind==='TextArea'?'textarea':'input');
    if(control.localName==='input') control.type={PasswordInput:'password',NumberInput:'number',Checkbox:'checkbox',Switch:'checkbox',Radio:'radio',Slider:'range'}[node.kind]??'text';
    caption=document.createElement('span'); caption.className='ubi-caption';
    if(node.kind==='NumberInput') {
      const field=document.createElement('span');field.className='ubi-number-field';
      decrement=document.createElement('button');increment=document.createElement('button');
      for(const [button,step] of [[decrement,-1],[increment,1]]){button.type='button';button.dataset.ubiNumberStep=String(step);button.textContent=step<0?'−':'+';}
      field.append(decrement,control,increment);element.append(caption,field);
    } else if(editable.has(node.kind) || node.kind==='Slider') element.append(caption,control); else element.append(control,caption);
  }
  if(element.localName==='button') element.type='button';
  const text=control.localName==='button'?document.createElement('span'):null;
  if(text){text.className='ubi-button-label';control.append(text);}
  const entry={element,control,caption,decrement,increment,kind:node.kind,effect:node.props.Effect,sortable,text};
  if(node.kind==='Checkbox')setIcon(element,'check','check');
  if(node.kind==='ProgressBar') {
    entry.progressFill=document.createElement('span');entry.progressFill.className='ubi-progress-fill';entry.progressFill.setAttribute('aria-hidden','true');element.append(entry.progressFill);
  }
  if(node.props.Effect==='Sculpture') {
    entry.canvas=document.createElement('canvas');
    entry.canvas.setAttribute('aria-hidden','true');
  }
  if(node.props.Effect==='NumberTicker'||node.props.Effect==='TextReveal') {
    entry.semantic=document.createElement('span');entry.semantic.className='ubi-sr-only';
    entry.visual=document.createElement('span');entry.visual.setAttribute('aria-hidden','true');
    if(node.props.Effect==='NumberTicker') {
      entry.semantic.classList.add('ubi-number-semantic');
      entry.numberVisual=entry.visual;entry.numberVisual.className='ubi-number-visual';
    } else {
      entry.semantic.classList.add('ubi-text-reveal-semantic');entry.textVisual=entry.visual;entry.textVisual.className='ubi-text-reveal-visual';
    }
    element.append(entry.semantic,entry.visual);
  }
  return entry;
}
function styles(element,node) {
  const p=node.props,s=node.style,style=element.style;
  style.cssText='';
  style.gap=`${s.gap}px`;
  if(node.kind==='Window'||node.kind==='Card') style.padding=`${s.padding}px`;
  if(node.kind==='Heading') style.fontSize=`${s.fontSize}px`;
  // Explicit Ubi values outrank component and compact-preview CSS defaults.
  if(p.Padding!==undefined) {
    const padding = `${s.padding}px`;
    const inset = node.kind==='Window'||node.kind==='Card' ? `var(--ubi-inset,${padding})` : padding;
    style.setProperty('padding',inset,'important');
  }
  if(p.Gap!==undefined) style.setProperty('gap',node.kind==='Row' ? `var(--ubi-row-gap,${s.gap}px)` : `${s.gap}px`,'important');
  if(p.FontSize!==undefined) style.setProperty('font-size',`${s.fontSize}px`,'important');
  if(s.width!==undefined) style.width=s.width;
  if(s.height!==undefined) style.height=s.height;
  if(p.MinWidth!==undefined) style.minWidth=`min(100%, ${p.MinWidth}px)`;
  if(p.MinHeight!==undefined) style.minHeight=`${p.MinHeight}px`;
  if(p.MaxWidth!==undefined) style.maxWidth=`min(100%, ${p.MaxWidth}px)`;
  if(p.MaxHeight!==undefined) style.maxHeight=`${p.MaxHeight}px`;
  if(p.Grow!==undefined) style.flexGrow=String(p.Grow);
  if(node.kind==='Grid') style.gridTemplateColumns=`repeat(${s.columns}, minmax(0, 1fr))`;
  if(p.Center) { style.alignItems='center'; style.justifyContent='center'; style.textAlign='center'; }
  if(p.Clip) style.overflow='hidden';
  if(p.Absolute) { style.position='absolute'; style.left=`${p.Absolute[0]}px`; style.top=`${p.Absolute[1]}px`; }
}
/** Mount compiled Ubi init/update/view exports. Import renderer.css once per page. */
export function mount(root, app, options = {}) {
  if(!root || root.nodeType!==1) throw new TypeError('Ubi UI mount requires an element');
  for(const name of ['init','view','update']) if(typeof app?.[name]!=='function') throw new TypeError(`Missing Ubi app ${name}`);
  if(options.theme!==undefined && !['light','dark','system'].includes(options.theme)) throw new TypeError('Unsupported Ubi theme');
  if(options.motion!==undefined&&!['system','full','reduced'].includes(options.motion)) throw new TypeError('Unsupported Ubi motion mode');
  owners.get(root)?.dispose();
  const id=`ubi-web-${++nextMount}`,document=root.ownerDocument;
  const media=document.defaultView.matchMedia?.('(prefers-color-scheme: dark)');
  const preferReduced=document.defaultView.matchMedia?.('(prefers-reduced-motion: reduce)');
  const motionReduced=()=>motionMode==='reduced'||(motionMode==='system'&&preferReduced?.matches);
  const presentation=createPresentation(root,options),overlays=createOverlays(root,{motionReduced}),effects=createEffects(root,options);
  let theme=options.theme, motionMode=options.motion??'system', model, view, rawView, elements=new Map(), bindings=new Map(), revision=0, closed=false, processing=false, rendering=false, broken=false;
  const observer=typeof document.defaultView.ResizeObserver==='function' ? new document.defaultView.ResizeObserver(()=>applyResponsive(view,elements)) : null;
  function applyResponsive(next,entries) {
    const width=root.clientWidth;
    for(const node of next?.nodes??[]) if(node.props.CollapseAt!==undefined) {
      const element=entries.get(node.key)?.element;
      if(element) element.style.gridTemplateColumns=`repeat(${width<=node.props.CollapseAt?1:node.style.columns}, minmax(0,1fr))`;
    }
  }
  function report(error) {
    try { options.onError?.(error instanceof Error?error:new Error(String(error))); }
    catch(fault) { console.error('Ubi UI error handler failed',fault); }
  }
  function applyTheme(next=view, nextElements=elements) {
    for(const node of next?.nodes??[]) {
      const mode=node.key===next.root ? theme??node.props.Theme?.toLowerCase()??'system' : node.props.Theme?.toLowerCase();
      attr(nextElements.get(node.key).element,'data-ubi-theme',mode==='system'?media?.matches?'dark':'light':mode);
    }
    attr(root,'data-ubi-theme',nextElements.get(next?.root)?.element.getAttribute('data-ubi-theme'));
  }
  function patch(next) {
    root.setAttribute('data-ubi-mount',id);
    attr(root,'data-ubi-preview',options.preview?'true':null);
    const nextElements=new Map(), nextBindings=new Map();
    for(const [i,node] of next.nodes.entries()) {
      const old=elements.get(node.key);
      const entry=old?.kind===node.kind && old.effect===node.props.Effect && old.element.localName===tagFor(node) && old.sortable===(node.kind==='TableHeader'&&node.props.Change!==undefined)?old:create(document,node);
      const {element,control,caption}=entry,p=node.props;
      if(!element.id) element.id=`${id}-${revision+1}-${i}`;
      if(node.kind==='NumberInput'){control.id=`${element.id}-control`;element.htmlFor=control.id;}
      element.className=`ubi-node ubi-${node.kind.toLowerCase()}`;
      element.removeAttribute('data-ubi-select-trigger');
      element.removeAttribute('data-ubi-menu-trigger');
      if(node.kind==='Button') { attr(control,'aria-haspopup',null); attr(control,'aria-controls',null); }
      element.setAttribute('data-ubi-key',node.key);
      attr(element,'data-ubi-effect',p.Effect);
      element.hidden=Boolean((node.kind==='Overlay'&&!p.Open)||(options.preview && next.nodes.find(item=>item.key===next.root)?.children.includes(node.key) && ['title','description'].includes(node.key)));
      if(node.kind==='Overlay')element.inert=!p.Open;
      if(node.props.Role==='tablist')element.classList.add('ubi-tablist');
      if(node.kind==='Row'&&node.props.Role==='group'&&node.children.length&&node.children.every(key=>next.nodes.find(child=>child.key===key)?.kind==='ToggleItem'))element.classList.add('ubi-toggle-group');
      attr(element,'data-tone',p.Tone.toLowerCase()); attr(element,'data-variant',p.Variant.toLowerCase());
      attr(element,'data-checked',p.Checked?'true':null);
      attr(element,'data-ubi-search',node.kind==='TextInput'&&p.Content==='Search...'?'true':null);
      const isStaticHeader=node.kind==='TableHeader'&&!entry.sortable;
      attr(element,'data-disabled',enabled(node)||isStaticHeader?null:'true');
      if(node.kind==='Table') element.tabIndex=0;
      styles(element,node);
      if(node.kind==='TableRow') element.style.setProperty('--ubi-column-count',String(node.children.length));
      if(['Button','IconButton','Link','Switch','Tab','ToggleItem'].includes(node.kind)) {
        const motion=p.Motion??{durationMs:['Switch','Tab','ToggleItem'].includes(node.kind)?220:140,easing:['Switch','Tab','ToggleItem'].includes(node.kind)?'Spring':'EaseOut'};
        const easing={Linear:'linear',EaseOut:'cubic-bezier(.16,1,.3,1)',EaseInOut:'ease-in-out',Spring:'cubic-bezier(.2,1.3,.5,1)'}[motion.easing]??'cubic-bezier(.16,1,.3,1)';
        element.style.setProperty('--ubi-feedback-duration',`${motion.durationMs}ms`);
        element.style.setProperty('--ubi-feedback-easing',easing);
      }
      const role=p.Role??({Window:'region',Alert:'alert',Avatar:'img',Link:'link',Tab:'tab',Switch:'switch',ProgressBar:'progressbar',Overlay:({Dialog:'dialog',AlertDialog:'alertdialog',Drawer:'dialog',CommandPalette:'dialog',Popover:'region',Tooltip:'tooltip',Toast:'status',Select:'listbox',Combobox:'listbox',DropdownMenu:'menu',ContextMenu:'menu'})[p.OverlayKind],MenuItem:'menuitem',OptionItem:'option',Table:'table',TableRow:'row',TableHeader:'columnheader',TableCell:'cell'}[node.kind]);
      attr(entry.sortable?element:control,'role',role);
      attr(control,'aria-label',p.Label || (node.kind==='Avatar'?p.Content:null));
      attr(control,'aria-busy',p.Busy?'true':null);
      attr(control,'aria-expanded',node.kind==='Accordion'||node.kind==='Collapsible'?p.Disclosure:p.Expanded);
      attr(control,'aria-disabled',!enabled(node)&&!isStaticHeader?'true':null);
      attr(control,'aria-readonly',p.ReadOnly?'true':null);
      attr(control,'aria-selected',node.kind==='OptionItem'?p.Selected:node.kind==='Tab'?p.Checked:undefined);
      attr(control,'aria-pressed',['Toggle','ToggleItem'].includes(node.kind)&&p.Expanded===undefined?p.Checked:node.kind==='Button'?(p.Selected??(p.Pressed?true:undefined)):undefined);
      if(node.kind==='TextInput') {attr(control,'aria-controls',null);attr(control,'aria-activedescendant',null);attr(control,'aria-haspopup',null);attr(control,'aria-autocomplete',null);}
      if('disabled' in control && isActionable(node)) control.disabled=!enabled(node);
      if(editable.has(node.kind)) {
        attr(control,'placeholder',p.Content);
        control.readOnly=p.ReadOnly; control.maxLength=16384;
        if(control.value!==p.Value) {
          const selection=document.activeElement===control && typeof control.selectionStart==='number'?[control.selectionStart,control.selectionEnd,control.selectionDirection]:null;
          control.value=p.Value;
          if(selection) control.setSelectionRange(...selection);
        }
        if(node.kind==='NumberInput') {control.min=String(p.Min); control.max=String(p.Max); control.step=String(p.Step);}
        if(entry.decrement){
          const name=p.Label||p.Content||'value';
          attr(entry.decrement,'aria-label',`Decrease ${name}`);
          attr(entry.increment,'aria-label',`Increase ${name}`);
          entry.decrement.disabled=!enabled(node)||p.ReadOnly||Number(p.Value)<=p.Min;
          entry.increment.disabled=!enabled(node)||p.ReadOnly||Number(p.Value)>=p.Max;
        }
      }
      if(['Checkbox','Switch','Radio'].includes(node.kind)) control.checked=p.Checked;
      if(node.kind==='Radio') {control.name=`${id}-${p.Group||node.key}`; control.value=p.Option;}
      if(node.kind==='Slider') {
        control.min='0';control.max='100';control.step='1';
        control.value=String(p.Progress);
        caption.dataset.value=control.value;
        control.style.setProperty('--ubi-range-progress',`${p.Progress}%`);
      }
      if(node.kind==='ProgressBar') {
        attr(element,'aria-valuemin','0');attr(element,'aria-valuemax','100');attr(element,'aria-valuenow',String(p.Progress));
        attr(element,'aria-label',p.Label);
        entry.progressFill.style.setProperty('--ubi-progress-visual',`${p.Progress}%`);
      }
      if(entry.semantic) {
        const text=entry.effect==='NumberTicker'?String(p.Number):String(p.Label??p.Content??'');
        if(entry.semantic.textContent!==text)entry.semantic.textContent=text;
        if(entry.numberVisual && entry.numberVisual.textContent!==String(p.Number))entry.numberVisual.textContent=String(p.Number);
        if(entry.textVisual && !p.Content && entry.textVisual.textContent)entry.textVisual.textContent='';
        if(entry.semantic.parentElement===element)element.classList.toggle('ubi-text-reveal',entry.effect==='TextReveal');
        if(entry.effect==='NumberTicker') {attr(element,'role','status');element.setAttribute('aria-live','polite');element.setAttribute('aria-atomic','true');attr(element,'aria-label',p.Label);}
      }
      if(caption && caption.textContent!==(p.Label||p.Content)) caption.textContent=p.Label||p.Content;
      const contentNode=entry.text??element;
      if(!caption && !entry.canvas && !entry.semantic && !node.children.length && node.kind!=='ProgressBar' && contentNode.textContent!==p.Content) contentNode.textContent=p.Content;
      if(node.kind==='Separator') attr(element,'aria-orientation','horizontal');
      if(isActionable(node)) nextBindings.set(control,{node,revision:revision+1,control});
      nextElements.set(node.key,entry);
    }
    for(const node of next.nodes) {
      const element=nextElements.get(node.key).element,control=nextElements.get(node.key).control,p=node.props;
      attr(control,'aria-labelledby',p.LabelledBy?nextElements.get(p.LabelledBy)?.element.id:undefined);
      attr(control,'aria-describedby',p.DescribedBy?nextElements.get(p.DescribedBy)?.element.id:undefined);
    }
    for(const node of next.nodes) if(node.kind==='Overlay'&&['Select','Combobox','DropdownMenu'].includes(node.props.OverlayKind)) {
      const anchor=nextElements.get(node.props.Anchor)?.control,overlay=nextElements.get(node.key)?.element;
      if(!anchor)continue;
      if(node.props.OverlayKind==='Combobox') {
        attr(anchor,'role','combobox');attr(anchor,'aria-autocomplete','list');
      } else if(node.props.OverlayKind==='Select') {
        anchor.setAttribute('data-ubi-select-trigger','');
      } else {
        anchor.setAttribute('data-ubi-menu-trigger','');
      }
      attr(anchor,'aria-haspopup',node.props.OverlayKind==='DropdownMenu'?'menu':'listbox');
      attr(anchor,'aria-controls',overlay?.id);attr(anchor,'aria-expanded',node.props.Open?'true':'false');
    }
    const dockItems=new Set(next.nodes.filter(node=>node.props.Effect==='Dock').flatMap(node=>node.children));
    const disclosurePanels=new Set();
    for(const node of next.nodes) {
      if(!['Accordion','Collapsible'].includes(node.kind))continue;
      const [triggerKey,panelKey]=node.children;
      const trigger=nextElements.get(triggerKey)?.control,panel=nextElements.get(panelKey)?.element;
      if(!trigger||!panel)continue;
      disclosurePanels.add(panelKey);
      trigger.setAttribute('aria-controls',panel.id);
      panel.setAttribute('aria-labelledby',trigger.id);
    }
    for(const node of next.nodes) {
      const entry=nextElements.get(node.key),p=node.props;
      if(!entry.text)continue;
      const dock=dockItems.has(node.key)?dockIcons.get((p.Option||p.Label).toLowerCase()):undefined;
      attr(entry.control,'data-ubi-dock-icon',dock?'true':null);
      const glyph=dock??(['IconButton','Button'].includes(node.kind)?iconForGlyph(p.Content):undefined);
      entry.text.classList.toggle('ubi-sr-only',Boolean(glyph));
      setIcon(entry.control,glyph,'center');
      const disclosure=node.kind==='Toggle'&&typeof p.Expanded==='boolean';
      const popup=entry.control.matches('[data-ubi-select-trigger],[data-ubi-menu-trigger]');
      setIcon(entry.control,popup||disclosure?'chevron-down':node.kind==='OptionItem'?'check':undefined,'end');
    }
    for(const node of next.nodes) if(containers.has(node.kind)) {
      const entry=nextElements.get(node.key);
      // Leaf content and effect spans belong to the renderer, not the source child list.
      if(entry.canvas) place(entry.element,[entry.canvas]);
      else if(entry.semantic) place(entry.element,[entry.semantic,entry.visual]);
      else if(node.props.Disclosure!==undefined&&disclosurePanels.has(node.key)) {
        const body=entry.disclosureBody??=document.createElement('div');
        body.className='ubi-disclosure-body';
        body.style.gap=node.style.gap+'px';
        place(body,node.children.map(key=>nextElements.get(key).element));
        place(entry.element,[body]);
      } else if(node.children.length || !node.props.Content) place(entry.element,node.children.map(key=>nextElements.get(key).element));
    }
    // A visible Label directly before a control with the same text would read twice.
    const byKey=new Map(next.nodes.map(node=>[node.key,node]));
    for(const node of next.nodes) node.children.forEach((key,i)=>{
      const caption=nextElements.get(key).caption;
      if(!caption) return;
      const child=byKey.get(key),before=i>0?byKey.get(node.children[i-1]):undefined;
      const text=child.props.Label||child.props.Content;
      attr(caption,'data-ubi-redundant',before?.kind==='Label'&&text&&before.props.Content?.trim()===text.trim()?'true':null);
    });
    // Roving focus is scoped to this mount and source group identity.
    for(const node of next.nodes) {
      if(!isGroupItem(node)) continue;
      const peers=next.nodes.filter(peer=>peer.kind===node.kind && peer.props.Group===node.props.Group && enabled(peer));
      const target=peers.find(peer=>peer.props.Checked)??peers[0];
      nextElements.get(node.key).control.tabIndex=target?.key===node.key?0:-1;
      if(node.kind==='Tab') {
        const panel=next.nodes.find(peer=>peer.props.Role==='tabpanel' && (peer.props.Group===node.props.Group || (peer.props.Group===undefined && peer.key===`${node.props.Group}-panel`)));
        attr(nextElements.get(node.key).control,'aria-controls',panel?nextElements.get(panel.key).element.id:null);
        if(panel && node.props.Checked) attr(nextElements.get(panel.key).element,'aria-labelledby',nextElements.get(node.key).element.id);
      }
    }
    applyTheme(next,nextElements);
    place(root,[nextElements.get(next.root).element]);
    applyResponsive(next,nextElements);
    elements=nextElements;bindings=nextBindings;revision++;
  }
  function render(candidate) {
    // Encode model before calling view so unsupported objects cannot mutate state.
    const encoded=argument(candidate),candidateModel=clone(candidate);
    const candidateRaw=app.view(encoded),next=validateView(candidateRaw);
    const numberChanges=next.nodes.filter(node=>node.props.Effect==='NumberTicker').map(node=>({key:node.key,value:node.props.Number,previous:view?.nodes.find(old=>old.key===node.key)?.props.Number}));
    const candidateView=clone(candidateRaw), prepared=presentation.prepare(next,elements), preparedEffects=effects.prepare(next,elements), restore=snapshot(root), interactionFocus=document.activeElement, retain=retainInteraction(root);
    const previous={elements,bindings,revision,model,view,rawView};
    let overlaysAttempted=false,effectsAttempted=false;
    rendering=true;
    try {
      patch(next); retain();
      model=candidateModel;view=next;rawView=candidateView;
      overlaysAttempted=true;
      overlays.commit(next,elements,dispatchMessage,interactionFocus);
      effectsAttempted=true;
      effects.commit(next,elements,motionMode,dispatchMessage,preparedEffects);
      presentation.commit(prepared,elements);
      if(interactionFocus && !root.contains(interactionFocus) && previous.view) {
        let key=interactionFocus.closest?.('[data-ubi-key]')?.dataset.ubiKey;
        const parents=new Map(previous.view.nodes.flatMap(parent=>parent.children.map(child=>[child,parent])));
        for(let parent=parents.get(key);parent;parent=parents.get(parent.key)) {
          if(parent.props.Disclosure!==true||next.nodes.find(node=>node.key===parent.key)?.props.Disclosure!==false)continue;
          const disclosure=parents.get(parent.key);
          if(['Accordion','Collapsible'].includes(disclosure?.kind))elements.get(disclosure.children[0])?.control.focus({preventScroll:true});
          break;
        }
      }
      for(const {key,value,previous} of numberChanges)if(previous!==undefined&&value!==previous){
        const entry=elements.get(key);entry.numberAnimation?.cancel();
        entry.numberVisual.style.setProperty('--ubi-number-direction',value>previous?'1':'-1');
        if(root.dataset.ubiMotion!=='reduced'&&next.nodes.find(node=>node.key===key)?.props.Motion?.durationMs!==0)try{entry.numberAnimation=entry.numberVisual.animate?.([{translate:`0 ${value>previous?18:-18}px`,opacity:0},{translate:'0 0',opacity:1}],{duration:240,easing:'cubic-bezier(.16,1,.3,1)'});}catch{}
      }
    }
    catch(error) {
      ({elements,bindings,revision,model,view,rawView}=previous);
      try {
        restore();
        if(view){
          if(overlaysAttempted)overlays.commit(view,elements,dispatchMessage);
          if(effectsAttempted)effects.commit(view,elements,motionMode,dispatchMessage,undefined,{rollback:true});
        }
      } catch(fault) {broken=true;disconnect();report(new Error('Ubi UI rollback failed; remount required',{cause:fault}));}
      throw error;
    } finally {rendering=false;}
  }
  function resetControls() {
    for(const node of view.nodes) {
      const control=elements.get(node.key).control;
      if(editable.has(node.kind) && control.value!==node.props.Value) control.value=node.props.Value;
      if(['Checkbox','Switch','Radio'].includes(node.kind)) control.checked=node.props.Checked;
      if(node.kind==='Slider') control.value=String(node.props.Progress);
    }
  }
  function dispatch(binding,tag,value,sourceProp,allowClosedOverlay=false) {
    const node=binding.node,p=node.props,prop={Activate:'Activate',Input:'Input',Toggle:'Toggle',Select:'Change'}[tag];
    const messageProp=sourceProp??prop,eventTag=sourceProp?'Activate':tag;
    if(closed || broken || processing || rendering || owners.get(root)!==handle || binding.revision!==revision || !enabled(node) || (binding.control?.closest('[hidden],[inert]')&&!allowClosedOverlay) || (p.ReadOnly&&tag==='Input') || !Object.hasOwn(p,messageProp)) {resetControls();return;}
    processing=true;
    try {
      if(tag==='Input') {
        if(new TextEncoder().encode(value).length>16384) throw new TypeError('Input exceeds Ubi text limit');
        if(node.kind==='NumberInput' && value!=='' && value!=='-' && (!/^-?\d+$/.test(value) || !Number.isInteger(Number(value)) || Number(value)<-2147483648 || Number(value)>2147483647)) throw new TypeError('Expected 32-bit integer input');
      }
      const event={tag:eventTag,values:eventTag==='Activate'?[p[messageProp]]:[p[messageProp],value]};
      // A worker-backed host serializes events and returns checked models later.
      if(options.onEvent) { options.onEvent(clone(event)); return; }
      const candidate=app.update(argument(model),encode(event));
      render(candidate);
    } catch(error) {resetControls();report(error);}
    finally {processing=false;}
  }
  function dispatchMessage(source,prop,context) {
    const node=view?.nodes.find(item=>item.key===source.key&&item.kind===source.kind);
    if(!node||node.props[prop]===undefined)return;
    let allowClosedOverlay=false;
    if(prop==='OpenRequest') {
      if(context?.type!=='anchor-open'||node.kind!=='Overlay'||node.props.Open||!['Tooltip','ContextMenu'].includes(node.props.OverlayKind)||context.anchorKey!==node.props.Anchor)return;
      const anchor=view.nodes.find(item=>item.key===node.props.Anchor),entry=elements.get(node.props.Anchor);
      if(!anchor||!enabled(anchor)||!entry||!root.contains(entry.element)||!root.contains(entry.control)||entry.element.closest('[hidden],[inert]')||entry.control.closest('[hidden],[inert]'))return;
      allowClosedOverlay=true;
    }
    dispatch({node,revision,control:elements.get(node.key)?.control},'Activate',undefined,prop,allowClosedOverlay);
  }
  function bindingFor(event) {
    if(closed || broken || owners.get(root)!==handle) return null;
    const target=event.target;
    return root.contains(target)?bindings.get(target):null;
  }
  function activate(binding) {
    const {kind,props}=binding.node;
    if(['Toggle','Checkbox','Switch'].includes(kind)) dispatch(binding,'Toggle',!props.Checked);
    else if(kind==='OptionItem') {
      const input=overlays.comboboxInputForOption(binding.node);
      dispatch(binding,'Select',props.Option);
      if(input?.isConnected)input.focus({preventScroll:true});
    }
    else if(['Radio','Tab','ToggleItem','TableHeader'].includes(kind)) dispatch(binding,'Select',props.Option);
    else dispatch(binding,'Activate');
  }
  function click(event) {
    const target=event.target.closest?.('button');
    if(target?.dataset.ubiNumberStep&&root.contains(target)) {
      const entry=elements.get(target.closest('[data-ubi-key]')?.dataset.ubiKey),binding=entry&&bindings.get(entry.control);
      if(binding&&enabled(binding.node)&&!binding.node.props.ReadOnly&&!target.disabled){entry.control.stepUp(Number(target.dataset.ubiNumberStep));dispatch(binding,'Input',entry.control.value);entry.control.focus({preventScroll:true});}
      return;
    }
    const binding=target&&bindings.get(target);
    if(binding && root.contains(target)) activate(binding);
  }
  function change(event) {
    const binding=bindingFor(event);
    if(binding && ['Checkbox','Switch','Radio'].includes(binding.node.kind)) activate(binding);
  }
  function input(event) {
    if(event.isComposing) return;
    const binding=bindingFor(event);if(!binding) return;
    if(editable.has(binding.node.kind)) dispatch(binding,'Input',event.target.value);
    else if(binding.node.kind==='Slider') dispatch(binding,'Select',String(Math.round(Number(event.target.value))));
  }
  function keydown(event) {
    const binding=bindingFor(event);if(!binding) return;
    const node=binding.node;
    if(binding.control.matches('[data-ubi-select-trigger],[data-ubi-menu-trigger]')&&enabled(node)&&
      !event.isComposing&&!event.altKey&&!event.ctrlKey&&!event.metaKey&&['ArrowDown','ArrowUp'].includes(event.key)) {
      event.preventDefault();
      if(!event.repeat&&binding.control.getAttribute('aria-expanded')==='false')activate(binding);
      return;
    }
    if(node.kind==='TextInput'&&overlays.handleComboboxInputKeydown(event,node,option=>{
      const entry=elements.get(option.key),optionBinding=entry&&bindings.get(entry.control);
      if(optionBinding)activate(optionBinding);
    }))return;
    if(['MenuItem','OptionItem'].includes(node.kind)) {
      if(overlays.handleMenuKeydown(event,node))return;
      if(!event.repeat&&['Enter',' '].includes(event.key)){event.preventDefault();activate(binding);return;}
    }
    if(!isGroupItem(node) || !['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home','End'].includes(event.key)) return;
    event.preventDefault();
    if(!enabled(node)) return;
    const peers=view.nodes.filter(peer=>peer.kind===node.kind && peer.props.Group===node.props.Group && enabled(peer));
    const index=peers.findIndex(peer=>peer.key===node.key),direction=['ArrowLeft','ArrowUp'].includes(event.key)?-1:1;
    const next=peers[event.key==='Home'?0:event.key==='End'?peers.length-1:(index+direction+peers.length)%peers.length];
    const control=elements.get(next.key).control;
    if(node.kind==='ToggleItem') peers.forEach(peer=>{elements.get(peer.key).control.tabIndex=peer.key===next.key?0:-1;});
    control.focus();
    if(node.kind!=='ToggleItem') activate(bindings.get(control));
  }
  const listeners={click,change,input,keydown,compositionend:input};
  const onMotionPreference=()=>{if(motionReduced())overlays.cancelMotion();};
  function disconnect() {observer?.disconnect();preferReduced?.removeEventListener?.('change',onMotionPreference);for(const [event,listener] of Object.entries(listeners)) root.removeEventListener(event,listener);media?.removeEventListener?.('change',onTheme);}
  const onTheme=()=>applyTheme();
  const handle={
    replaceApp(next) {
      if(closed || broken || processing || rendering) throw new Error('Cannot replace a busy or closed Ubi app');
      for(const name of ['init','view','update']) if(typeof next?.[name]!=='function') throw new TypeError(`Missing Ubi app ${name}`);
      const previous=app;
      app=next;
      try { render(model); }
      catch(error) { app=previous; throw error; }
    },
    setModel(candidate) {
      if(!options.onEvent || closed || broken || processing || rendering) throw new Error('Cannot apply an external Ubi model');
      render(candidate);
    },
    dispose() {if(closed)return;closed=true;disconnect();for(const entry of elements.values())entry.numberAnimation?.cancel();effects.dispose();overlays.dispose();presentation.dispose();bindings.clear();if(owners.get(root)===handle)owners.delete(root);},
    setMotion(mode) {if(!['system','full','reduced'].includes(mode))throw new TypeError('Unsupported Ubi motion mode');if(closed)return;motionMode=mode;presentation.setMotion(mode);effects.setMotion(mode);onMotionPreference();if(root.dataset.ubiMotion==='reduced')for(const entry of elements.values())entry.numberAnimation?.cancel();},
    setTheme(mode) {if(!['light','dark','system'].includes(mode))throw new TypeError('Unsupported Ubi theme');if(closed)return;theme=mode;applyTheme();effects.setMotion(motionMode);},
    getModel:()=>clone(model),getView:()=>clone(rawView),
  };
  owners.set(root,handle);
  try {
    render(app.init());
    for(const [event,listener] of Object.entries(listeners)) root.addEventListener(event,listener);
    media?.addEventListener?.('change',onTheme);
    observer?.observe(root);
    preferReduced?.addEventListener?.('change',onMotionPreference);
  } catch(error) {handle.dispose();report(error);throw error;}
  return handle;
}
