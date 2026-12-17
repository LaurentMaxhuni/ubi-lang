import test from 'node:test';
import assert from 'node:assert/strict';
import { defaults, presets, normalize, themeTokens, serializeTheme, contrast } from './web/theme.mjs';

test('all shipped themes have readable primary and canvas text in both modes',()=>{
  for(const preset of Object.keys(presets)) for(const mode of ['light','dark']){
    const tokens=themeTokens({preset},mode);
    assert.ok(contrast(tokens['--ubi-accent-'+mode],tokens['--ubi-on-accent-'+mode])>=4.5,preset+' primary');
    assert.ok(contrast(tokens['--ubi-bg-'+mode],tokens['--ubi-fg-'+mode])>=4.5,preset+' canvas');
    assert.ok(contrast(tokens['--ubi-panel-'+mode],tokens['--ubi-fg-'+mode])>=4.5,preset+' panel');
  }
});

test('live tokens normalize user input and keep custom colors separate for each mode',()=>{
  const state={preset:'Indigo',mode:'dark',radius:0,font:'Mono',size:17,density:'Compact',
    custom:{dark:{accent:'#cbaaff',surface:'#201535'},light:{background:'#eeeeee'}}};
  const dark=themeTokens(state,'dark'), light=themeTokens(state,'light');
  assert.equal(dark['--ubi-radius'],'0px');
  assert.equal(dark['--ubi-font-size'],'17px');
  assert.match(dark['--ubi-font'],/monospace/);
  assert.equal(dark['--ubi-control-height'],'36px');
  assert.equal(dark['--ubi-accent-dark'],'#cbaaff');
  assert.equal(light['--ubi-bg-light'],'#eeeeee');
  assert.notEqual(light['--ubi-accent-light'],'#cbaaff');
  const invalid=normalize({font:'url(http://bad.test)',radius:120,size:1,custom:{dark:{accent:'url(http://bad.test)'}}});
  assert.equal(invalid.font,defaults.font);
  assert.equal(invalid.radius,24);
  assert.equal(invalid.size,12);
  assert.deepEqual(invalid.custom.dark,{});
  const css=serializeTheme(state);
  assert.match(css,/\[data-ubi-mount\]/);
  assert.match(css,/--ubi-accent-dark: #cbaaff/);
  assert.match(css,/--ubi-radius: 0px/);
  assert.doesNotMatch(serializeTheme(invalid),/bad\.test/);
});
