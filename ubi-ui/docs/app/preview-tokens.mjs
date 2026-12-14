export const defaults = {font:"Inter",size:14,padding:10,radius:12,palette:"Mono",custom:{}};
export const fonts = {
  "Inter": "inter",
  "Manrope": "manrope",
  "Space Grotesk": "space-grotesk",
  "DM Sans": "dm-sans",
  "Outfit": "outfit",
  "Sora": "sora",
  "Nunito": "nunito",
  "Plus Jakarta Sans": "plus-jakarta-sans",
  "Figtree": "figtree",
  "Quicksand": "quicksand",
  "Playfair Display": "playfair-display",
  "Lora": "lora",
  "Merriweather": "merriweather",
  "Source Serif 4": "source-serif-4",
  "IBM Plex Mono": "ibm-plex-mono",
  "JetBrains Mono": "jetbrains-mono",
  "Space Mono": "space-mono"
};

const accents = {
  Mono:["f4f4f4","191919"], Ice:["9ccaff","144fa3"], Mint:["97e6ce","066450"], Clay:["ffb593","933a19"],
  Ruby:["ff7585","b01939"], Rose:["fda4af","be123c"], Coral:["ff8f70","b8371a"], Amber:["ffbd50","a35205"],
  Gold:["ffe27a","916809"], Lime:["bef264","4d7c0f"], Leaf:["78dc80","238044"], Jade:["40e3aa","007954"],
  Teal:["2dd4bf","0f766e"], Cyan:["52e2f9","0e7490"], Sky:["52baff","0369a1"], Blue:["669fff","1d4ed8"],
  Indigo:["98a5ff","4338ca"], Iris:["b49cff","6d28d9"], Violet:["cf97ff","7e22ce"], Orchid:["f09cff","a21caf"],
  Pink:["f885c4","be185d"], Sand:["e5cca3","73522b"], Slate:["acbfd6","475569"], Olive:["c4cc80","656720"]
};
const channels=hex=>hex.slice(1).match(/../g).map(pair=>parseInt(pair,16));
function ink(hex) {
  const luminance=channels(hex).reduce((sum,n,i)=>{
    const c=n/255;
    return sum+[.2126,.7152,.0722][i]*(c<=.04045?c/12.92:((c+.055)/1.055)**2.4);
  },0);
  return luminance>.179?"#000000":"#ffffff";
}
function mix(base,accent,amount) {
  return "#"+channels(accent).map(c=>Math.round(base+(c-base)*amount).toString(16).padStart(2,"0")).join("");
}
function colors(accent,dark,mono) {
  const panel=mono?(dark?"#232323":"#ffffff"):mix(dark?21:255,accent,dark ? .10 : .055);
  const border=mono?(dark?"#454545":"#d4d4d4"):mix(dark?42:237,accent,.24);
  return [accent,ink(accent),panel,border,dark?"#111111":"#f8f8f8",dark?"#f3f3f3":"#191919"];
}
export const palettes=Object.fromEntries(Object.entries(accents).map(([name,[dark,light]])=>[name,{
  dark:colors("#"+dark,true,name==="Mono"),light:colors("#"+light,false,name==="Mono")
}]));
export const editable = {accent:0,surface:2,border:3,background:4};
export function resolveColors(style,theme) {
  const values=[...palettes[style.palette][theme]];
  for(const [key,index] of Object.entries(editable)) if(style.custom[key]) values[index]=style.custom[key];
  values[1]=ink(values[0]);
  if(style.custom.background) values[5]=ink(values[4]);
  return values;
}
export function normalize(value) {
  const valid=(key,options)=>typeof value?.[key]==="string" && Object.hasOwn(options,value[key]) ? value[key] : defaults[key];
  const number=(key,min,max)=>Number.isInteger(value?.[key]) ? Math.max(min,Math.min(max,value[key])) : defaults[key];
  const custom={};
  for(const key of Object.keys(editable)) {
    const color=value?.custom?.[key];
    if(typeof color==="string" && /^#[0-9a-f]{6}$/i.test(color)) custom[key]=color.toLowerCase();
  }
  const legacy=new Map([["Mono","IBM Plex Mono"],["System","Inter"],["Serif","Lora"]]);
  return {font:legacy.get(value?.font)??valid("font",fonts),palette:valid("palette",palettes),
    size:number("size",12,18),padding:number("padding",6,18),radius:number("radius",0,32),custom};
}
export function nativeStyle(value,theme) {
  const style=normalize(value);
  const mode=theme==="dark"?"dark":"light";
  return [fonts[style.font],style.size,style.padding,style.radius,mode,
    ...resolveColors(style,mode).map(color=>color.slice(1))].join(":");
}
