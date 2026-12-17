import { mount, validateView } from '../docs/public/previews/runtime/renderer.mjs';
const output = document.getElementById('results');
const fixtures = document.getElementById('fixtures');
const manifest = await (await fetch('../docs/public/previews/manifest.json')).json();
const results = [];
const assert = (condition, message) => { if (!condition) throw Error(message); };
function assertRenderedContent(root, handle) {
  for (const node of validateView(handle.getView()).nodes) {
    if (node.children.length || !node.props.Content) continue;
    const element = [...root.querySelectorAll('[data-ubi-key]')].find(element => element.dataset.ubiKey === node.key);
    const input = element?.querySelector('input,textarea');
    if (input && ['TextInput','PasswordInput','NumberInput','TextArea'].includes(node.kind)) {
      assert(input.getAttribute('placeholder') === node.props.Content, `${node.key}: source placeholder missing`);
    } else assert(element?.textContent.includes(node.props.Content), `${node.key}: source text missing from rendered content`);
  }
}
for (const example of manifest) {
  const root = document.createElement('div');
  fixtures.append(root);
  let handle;
  try {
    const app = await import(new URL(`../docs/public/previews/${example.module}`, import.meta.url));
    for (const motion of ['full', 'reduced']) for (const width of [320, 768, 1440]) {
      root.style.width = `${width}px`;
      const faults = [];
      handle = mount(root, app, { preview: true, theme: 'light', motion, onError: error => faults.push(error.message) });
      const appRoot = root.querySelector(`[data-ubi-key="${handle.getView().root}"]`);
      assert(appRoot, 'missing real component tree');
      assertRenderedContent(root, handle);
      assert(root.scrollWidth <= width + 1, `${width}px overflow (${root.scrollWidth}px)`);
      if(['aurora-background','grid-background'].includes(example.slug)){
        const surface=root.querySelector('.ubi-effectsurface'),bounds=surface.getBoundingClientRect();
        for(const child of surface.children)assert(child.getBoundingClientRect().bottom<=bounds.bottom-4,`${width}px background clips its content`);
      }
      const control = (example.slug === 'dock' ? root.querySelector('[data-ubi-key="workspace-dock-terminal"]') : null) ?? [...root.querySelectorAll('input:not(:disabled), textarea:not(:disabled), button:not(:disabled)')].find(control => control.getClientRects().length && !control.closest('[inert]') && !control.readOnly && !(control.type === 'radio' && control.checked) && control.getAttribute('aria-selected') !== 'true' && control.getAttribute('aria-pressed') !== 'true');
      if (control && width === 320) {
        const before = JSON.stringify(handle.getModel());
        if(example.slug==='context-menu')control.dispatchEvent(new KeyboardEvent('keydown',{key:'F10',shiftKey:true,bubbles:true,cancelable:true}));
        else if (control.matches('input[type=checkbox], input[type=radio], button')) control.click();
        else {
          control.value = control.type === 'range' ? '73' : control.type === 'number' ? '9' : 'Browser 🦀';
          control.dispatchEvent(new InputEvent('input', { bubbles: true }));
        }
        assert(!faults.length, faults.join(', '));
        assert(before !== JSON.stringify(handle.getModel()), 'real reducer did not change model');
        assertRenderedContent(root, handle);
      }
      if(example.slug==='calendar'&&width===320) {
        if(handle.getModel().month===1)root.querySelector('[data-ubi-key="calendar-next"]').click();
        const day=root.querySelector('[data-ubi-key="calendar-2028-02-29"]');
        assert(day?.getAttribute('aria-label')==='February 29, 2028','leap day is missing or unnamed');
        const rect=day.getBoundingClientRect();
        assert(rect.width>=24&&rect.right<=root.getBoundingClientRect().right,'day must fit on mobile');
        day.click();
        assert(day.getAttribute('aria-pressed')==='true'&&handle.getModel().selected==='2028-02-29','date selection did not persist');
        root.querySelector('[data-ubi-key="calendar-next"]').click();
        assert(handle.getModel().month===3&&!day.isConnected,'calendar did not move to March');
        root.querySelector('[data-ubi-key="calendar-previous"]').click();
        assert(root.querySelector('[data-ubi-key="calendar-2028-02-29"]').getAttribute('aria-pressed')==='true','returning to month lost the selected date');
      }
      if(example.slug==='tabs'&&width===320) {
        const daily=root.querySelector('[data-ubi-key="demo-tab-day"]');
        const weekly=root.querySelector('[data-ubi-key="demo-tab-week"]');
        daily.focus();
        daily.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true}));
        const panel=root.querySelector('[role="tabpanel"]');
        assert(weekly===document.activeElement&&weekly.getAttribute('aria-selected')==='true'&&panel.getAttribute('aria-labelledby')===weekly.id,'tab navigation and panel relationship');
      }
      handle.setTheme('dark');
      assert(appRoot.dataset.ubiTheme === 'dark', 'theme did not apply');
      handle.setMotion(motion === 'full' ? 'reduced' : 'full');
      assert(!faults.length, faults.join(', '));
      handle.dispose(); handle = null;
    }
    results.push(`PASS ${example.slug}: real Ubi, 320/768/1440px, light/dark, full/reduced motion${root.querySelector('button,input,textarea') ? ', interaction' : ''}`);
  } catch (error) { results.push(`FAIL ${example.slug}: ${error.message}`); }
  finally { handle?.dispose(); root.remove(); }
  output.textContent = results.join('\n');
}
document.body.dataset.testStatus = results.some(result => result.startsWith('FAIL')) ? 'failed' : 'passed';
output.textContent += `\n${results.filter(result => result.startsWith('PASS')).length}/${manifest.length} compiled examples passed`;
