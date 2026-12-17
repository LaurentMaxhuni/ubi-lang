import { setIcon } from './ubi-ui/icons.mjs';
import { fonts, presets, normalize, themeTokens, serializeTheme, contrast } from './theme.mjs';

const storageKey='ubi:explorer-theme:v1';
export function installThemeEditor(root,onMode) {
  const document=root.ownerDocument,win=document.defaultView;
  const system=win.matchMedia('(prefers-color-scheme: dark)');
  let state;
  try {state=normalize(JSON.parse(win.localStorage.getItem(storageKey)));} catch {state=normalize();}
  const mode=()=>state.mode==='system'?(system.matches?'dark':'light'):state.mode;
  const box=root.closest('.demo-box'), bar=box.querySelector('.demo-bar');
  const workbench=document.createElement('div');
  workbench.className='theme-workbench';
  const area=box.querySelector('.preview-area');
  area.before(workbench);
  workbench.append(area);
  const panel=document.createElement('section');
  panel.className='theme-tools';
  panel.id='preview-theme-tools';
  panel.setAttribute('aria-label','Customize preview theme');
  panel.innerHTML=`
    <div class="theme-tools-head"><span class="theme-kicker">APPEARANCE</span><h3>Preview theme</h3><p>Changes apply to the live preview only.</p></div>
    <div class="theme-fields">
      <label>Preset <select data-setting="preset"></select></label>
      <label>Mode <select data-setting="mode"><option value="light">Light</option><option value="dark">Dark</option><option value="system">System</option></select></label>
      <label>Font <select data-setting="font"></select></label>
      <label>Density <select data-setting="density"><option>Compact</option><option value="Comfortable">Default</option><option value="Spacious">Roomy</option></select></label>
      <label class="theme-range"><span>Corner radius <output data-read="radius"></output></span><input data-setting="radius" type="range" min="0" max="24"></label>
      <label class="theme-range"><span>Text size <output data-read="size"></output></span><input data-setting="size" type="range" min="12" max="18"></label>
    </div>
    <details class="theme-colors"><summary>Custom colors <span data-color-mode></span></summary><div>
      <label>Accent <input type="color" data-color="accent"></label>
      <label>Surface <input type="color" data-color="surface"></label>
      <label>Background <input type="color" data-color="background"></label>
      <label>Border <input type="color" data-color="border"></label>
    </div><p class="theme-contrast" hidden>These colors may make some text harder to read.</p></details>
    <div class="theme-tools-foot"><button type="button" data-copy>Copy CSS</button><button type="button" data-reset>Reset theme</button></div>
    <p data-theme-status class="theme-status" role="status"></p>
    <textarea data-export aria-label="Copy theme CSS" readonly hidden></textarea>`;
  workbench.append(panel);
  for(const [key,table] of [['preset',presets],['font',fonts]]) {
    const select=panel.querySelector('[data-setting="'+key+'"]');
    for(const name of Object.keys(table))select.add(new Option(name,name));
  }
  const actions=document.createElement('div');
  actions.className='demo-actions';
  const toggle=document.createElement('button');
  toggle.type='button';toggle.className='theme-toggle';toggle.textContent='Customize';
  toggle.setAttribute('aria-controls',panel.id);
  const restart=bar.querySelector('#restart');
  bar.append(actions);actions.append(toggle,restart);
  restart.replaceChildren('Reset demo');
  setIcon(toggle,'sliders-horizontal','start');
  setIcon(restart,'rotate-ccw','start');
  setIcon(panel.querySelector('[data-copy]'),'copy','start');
  setIcon(panel.querySelector('[data-reset]'),'rotate-ccw','start');
  function open(value){panel.hidden=!value;toggle.setAttribute('aria-expanded',String(value));}
  open(!win.matchMedia('(max-width: 900px)').matches);
  toggle.addEventListener('click',()=>open(panel.hidden));
  root.setAttribute('data-ubi-customize','');
  const exported=panel.querySelector('[data-export]');
  const status=panel.querySelector('[data-theme-status]');
  const tokenKey={accent:'accent',surface:'panel',background:'bg',border:'border'};
  function apply(){
    const m=mode(),tokens={...themeTokens(state,'light'),...themeTokens(state,'dark')};
    for(const [key,value] of Object.entries(tokens))root.style.setProperty(key,value);
    area.style.setProperty('--preview-canvas',tokens['--ubi-bg-'+m]);
    panel.querySelector('[data-color-mode]').textContent=m==='dark'?'Dark':'Light';
    for(const field of panel.querySelectorAll('[data-setting]'))field.value=state[field.dataset.setting];
    for(const o of panel.querySelectorAll('[data-read]'))o.value=state[o.dataset.read]+' px';
    for(const field of panel.querySelectorAll('[data-color]'))field.value=tokens['--ubi-'+tokenKey[field.dataset.color]+'-'+m];
    const text=tokens['--ubi-fg-'+m];
    panel.querySelector('.theme-contrast').hidden=['bg','panel'].every(s=>contrast(text,tokens['--ubi-'+s+'-'+m])>=4.5);
    if(!exported.hidden)exported.value=serializeTheme(state);
    onMode();
  }
  function persist(){try{win.localStorage.setItem(storageKey,JSON.stringify(state));}catch{}}
  panel.addEventListener('input',event=>{
    const field=event.target,key=field.dataset.setting,color=field.dataset.color;
    if(key) {
      if(key==='preset')state.custom={light:{},dark:{}};
      state=normalize({...state,[key]:field.type==='range'?Number(field.value):field.value});
    } else if(color) {
      state.custom[mode()][color]=field.value;
      state=normalize(state);
    } else return;
    apply();persist();
  });
  panel.querySelector('[data-copy]').addEventListener('click',async()=>{
    exported.value=serializeTheme(state);
    try {await win.navigator.clipboard.writeText(exported.value);status.textContent='Theme CSS copied.';}
    catch {exported.hidden=false;exported.focus();exported.select();status.textContent='Select and copy the CSS below.';}
  });
  panel.querySelector('[data-reset]').addEventListener('click',()=>{
    state=normalize();exported.hidden=true;persist();apply();status.textContent='Theme reset to Graphite.';
  });
  system.addEventListener('change',()=>{if(state.mode==='system')apply();});
  apply();
  return {mode};
}
