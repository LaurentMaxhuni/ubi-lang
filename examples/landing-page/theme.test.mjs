import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';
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

test('every page sets the day or night theme before its styles load',()=>{
  const web=process.env.UBI_SITE_DIR;
  const pages=readdirSync(web,{recursive:true}).filter(name=>name.endsWith('.html'));
  assert.ok(pages.length, 'No built HTML pages');
  for(const file of pages){
    const html=readFileSync(join(web,file),'utf8');
    const boot=html.indexOf('<script src="/theme-boot.js"></script>');
    assert.ok(boot>0 && boot<html.search(/<link rel=["']stylesheet/),file);
  }
  const source=readFileSync(join(web,'theme-boot.js'),'utf8');
  const night=(time,saved={})=>{
    let on;
    const now=class extends Date{constructor(){super(time);}};
    runInNewContext(source,{Date:now,sessionStorage:{getItem:key=>saved[key]??null},
      document:{documentElement:{classList:{toggle:(name,value)=>{on=value;}}}}});
    return on;
  };
  assert.deepEqual(['06:59','07:00','18:59','19:00'].map(t=>night(`2026-12-29T${t}:00`)),[true,false,false,true]);
  const slot={'ubi-theme-slot':'Tue Dec 29 2026 day'};
  assert.equal(night('2026-12-29T12:00:00',{...slot,'ubi-theme':'night'}),true);
  assert.equal(night('2026-12-29T22:00:00',{...slot,'ubi-theme':'day'}),true);
});
