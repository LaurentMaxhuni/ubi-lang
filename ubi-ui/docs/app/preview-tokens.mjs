export const defaults = {font:"Inter",size:14,padding:10,palette:"Mono"};
export const fonts = {
  Inter:"Inter,system-ui,sans-serif",
  System:"system-ui,sans-serif",
  Mono:"ui-monospace,Consolas,monospace",
  Serif:"Georgia,serif"
};

// Accent, text on accent, panel and border for each host theme.
export const palettes = {
  Mono:{dark:["#f4f4f4","#111","#232323","#454545"],light:["#191919","#fff","#fff","#d4d4d4"]},
  Ice:{dark:["#9ccaff","#091624","#182332","#384e67"],light:["#144fa3","#fff","#f1f7ff","#bacce3"]},
  Mint:{dark:["#97e6ce","#102420","#172c26","#38584d"],light:["#066450","#fff","#f1faf6","#b1d2c6"]},
  Clay:{dark:["#ffb593","#2d1610","#30221d","#62473c"],light:["#933a19","#fff","#fff6f0","#dfc3b6"]}
};

export function normalize(value) {
  const valid=(key,options)=>typeof value?.[key]==="string" && Object.hasOwn(options,value[key]) ? value[key] : defaults[key];
  const number=(key,min,max)=>Number.isInteger(value?.[key]) ? Math.max(min,Math.min(max,value[key])) : defaults[key];
  return {font:valid("font",fonts),palette:valid("palette",palettes),size:number("size",12,18),padding:number("padding",6,18)};
}
