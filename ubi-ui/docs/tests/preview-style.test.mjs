import test from "node:test";
import assert from "node:assert/strict";
import { defaults, normalize, palettes, nativeStyle, resolveColors, fonts } from "../app/preview-tokens.mjs";

test("stored styles only admit named options and bounded integer sizes",()=>{
  assert.deepEqual(normalize(null),defaults);
  assert.deepEqual(normalize({font:"__proto__",palette:"constructor",size:14.5,padding:"12"}),defaults);
  assert.deepEqual(normalize({font:"Mono",palette:"Ice",size:100,padding:-1}),
    {...defaults,font:"IBM Plex Mono",palette:"Ice",size:18,padding:6});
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

test("native commands serialize the same bounded tokens as web previews",()=>{
  const value=normalize({font:"Space Grotesk",size:17,padding:12,radius:0,palette:"Mint",custom:{accent:"#aabbcc",border:"#123456",surface:"red; echo unsafe"}});
  assert.deepEqual(value.custom,{accent:"#aabbcc",border:"#123456"});
  const snapshot=nativeStyle(value,"dark");
  assert.equal(snapshot,"space-grotesk:17:12:0:dark:"+resolveColors(value,"dark").map(color=>color.slice(1)).join(":"));
  assert.equal(normalize({radius:55}).radius,32);
  assert.equal(normalize({radius:-1}).radius,0);
  for(const font of Object.keys(fonts)) assert.match(nativeStyle({font},"light"),/^[a-z0-9-]+:14:10:12:light(:[a-f0-9]{6}){6}$/);
});
