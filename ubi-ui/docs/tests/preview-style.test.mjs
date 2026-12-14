import test from "node:test";
import assert from "node:assert/strict";
import { defaults, normalize, palettes } from "../app/preview-tokens.mjs";

test("stored styles only admit named options and bounded integer sizes",()=>{
  assert.deepEqual(normalize(null),defaults);
  assert.deepEqual(normalize({font:"__proto__",palette:"constructor",size:14.5,padding:"12"}),defaults);
  assert.deepEqual(normalize({font:"Mono",palette:"Ice",size:100,padding:-1}),
    {font:"Mono",palette:"Ice",size:18,padding:6});
});

function luminance(hex) {
  return hex.slice(1).match(/../g).map(channel=>{
    const c=parseInt(channel,16)/255;
    return c<=.04045 ? c/12.92 : ((c+.055)/1.055)**2.4;
  }).reduce((sum,c,i)=>sum+c*[.2126,.7152,.0722][i],0);
}
test("accent text has at least 4.5:1 contrast in every preview palette",()=>{
  for(const [name,palette] of Object.entries(palettes)){
    for(const theme of ["dark","light"]){
      const [a,b]=palette[theme].slice(0,2).map(color=>luminance(color.length===4 ? "#"+[...color.slice(1)].map(c=>c+c).join("") : color));
      assert.ok((Math.max(a,b)+.05)/(Math.min(a,b)+.05)>=4.5,name+" "+theme);
    }
  }
});
