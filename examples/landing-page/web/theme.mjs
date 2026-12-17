// Preview themes are data: never interpolate unchecked user input into CSS.
export const presets = Object.freeze({
  Graphite: {light:['#27272a','#ffffff','#e4e4e7','#fafafa'],dark:['#f4f4f5','#202023','#3f3f46','#131315']},
  Indigo: {light:['#4f46e5','#ffffff','#dfe1f3','#f7f8ff'],dark:['#a5b4fc','#222238','#414366','#151526']},
  Juniper: {light:['#12674d','#ffffff','#d9e9e1','#f6faf8'],dark:['#75d4af','#1b2c27','#34564a','#11201b']},
  Clay: {light:['#9f4029','#fffdfa','#e8ddd1','#faf6ef'],dark:['#f5a88c','#30241e','#5a4438','#211915']},
});
export const fonts = Object.freeze({
  Geist:'Geist, system-ui, sans-serif', System:'system-ui, sans-serif',
  Rounded:'"Trebuchet MS", system-ui, sans-serif', Mono:'"Cascadia Mono", Consolas, monospace'
});
const heights={Compact:36,Comfortable:42,Spacious:48};
const colorKeys=['accent','surface','border','background'];
export const defaults=Object.freeze({preset:'Graphite',mode:'light',font:'Geist',size:14,radius:8,density:'Comfortable'});
const choices=(value,allowed,fallback)=>typeof value==='string'&&Object.hasOwn(allowed,value)?value:fallback;
const bounded=(value,min,max,fallback)=>Number.isInteger(value)?Math.min(max,Math.max(min,value)):fallback;
export function normalize(value){
  const custom={light:{},dark:{}};
  for(const mode of Object.keys(custom)) for(const key of colorKeys){
    const c=value?.custom?.[mode]?.[key];
    if(typeof c==='string'&&/^#[a-f0-9]{6}$/i.test(c))custom[mode][key]=c.toLowerCase();
  }
  return {preset:choices(value?.preset,presets,defaults.preset),
    mode:['light','dark','system'].includes(value?.mode)?value.mode:defaults.mode,
    font:choices(value?.font,fonts,defaults.font),density:choices(value?.density,heights,defaults.density),
    size:bounded(value?.size,12,18,defaults.size),radius:bounded(value?.radius,0,24,defaults.radius),custom};
}
const luminance=hex=>[.2126,.7152,.0722].reduce((sum,w,i)=>{
  const n=parseInt(hex.slice(1+i*2,3+i*2),16)/255;
  return sum+w*(n<=.04045?n/12.92:((n+.055)/1.055)**2.4);
},0);
export function contrast(a,b){const x=luminance(a)+.05,y=luminance(b)+.05;return Math.max(x,y)/Math.min(x,y);}
const ink=(...colors)=>['#09090b','#ffffff'].sort((a,b)=>Math.min(...colors.map(c=>contrast(b,c)))-Math.min(...colors.map(c=>contrast(a,c))))[0];
export function themeTokens(value,mode){
  const s=normalize(value);
  mode=mode==='dark'?'dark':'light';
  const [accent,surface,border,background]=presets[s.preset][mode].map((c,i)=>s.custom[mode][colorKeys[i]]||c);
  const fg=ink(background,surface);
  return {'--ubi-font':fonts[s.font],'--ubi-font-size':s.size+'px','--ubi-radius':s.radius+'px',
    '--ubi-control-height':heights[s.density]+'px',
    ['--ubi-accent-'+mode]:accent,['--ubi-on-accent-'+mode]:ink(accent),['--ubi-panel-'+mode]:surface,
    ['--ubi-border-'+mode]:border,['--ubi-bg-'+mode]:background,['--ubi-fg-'+mode]:fg,
    ['--ubi-muted-'+mode]:'color-mix(in srgb, '+fg+' 76%, '+surface+')'};
}
export function serializeTheme(s){
  const all={...themeTokens(s,'light'),...themeTokens(s,'dark')};
  return '[data-ubi-mount] {\n'+Object.entries(all).map(([k,v])=>'  '+k+': '+v+';').join('\n')+'\n}';
}
