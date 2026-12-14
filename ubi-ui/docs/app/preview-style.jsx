"use client";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { SlidersHorizontal, X } from "lucide-react";
import { defaults, normalize, palettes, fonts, nativeStyle, resolveColors, editable } from "./preview-tokens.mjs";
import "./preview-style.css";

const Styles = createContext(null);
const storageKey = "ubi-preview-style";

export function PreviewStyles({children,theme}) {
  const [style,setStyle] = useState(defaults);
  useEffect(()=>{
    try { setStyle(normalize(JSON.parse(localStorage.getItem(storageKey)))); } catch {}
  },[]);
  function update(patch) {
    const next = normalize({...style,...patch});
    setStyle(next);
    try { localStorage.setItem(storageKey,JSON.stringify(next)); } catch {}
  }
  return <Styles.Provider value={{style,update,theme}}>{children}</Styles.Provider>;
}

export function useNativeStyle(mode="site"){
  const {style,theme}=useContext(Styles);
  return nativeStyle(style,mode==="site"?theme:mode);
}

function ColorField({name,value,change}){
  const [draft,setDraft]=useState(null);
  return <div className="custom-tone">
    <span>{name}</span>
    <input type="color" aria-label={name+" color"} value={value} onChange={e=>{setDraft(null);change(e.target.value)}}/>
    <input type="text" aria-label={name+" hex"} spellCheck={false} maxLength={7} value={draft??value}
      onBlur={()=>setDraft(null)} onChange={e=>{
        const next=e.target.value;
        setDraft(next);
        if(/^#?[0-9a-f]{6}$/i.test(next)) change("#"+next.replace("#",""));
      }}/>
  </div>;
}

export function StylePanel(){
  const {style,update,theme}=useContext(Styles);
  const colors=resolveColors(style,theme);
  const custom=Object.keys(style.custom).length>0;
  const panel=useRef(null);
  return <>
    <button className="style-trigger" popoverTarget="preview-styles" aria-label="Preview styles" title="Preview styles">
      <SlidersHorizontal size={16}/><span>Style</span>
    </button>
    <section className="style-panel" popover="auto" id="preview-styles" ref={panel} aria-label="Preview styles">
      <header><strong>Preview styles</strong><button aria-label="Close styles" onClick={()=>panel.current.hidePopover()}><X/></button></header>
      <p>Updates web previews and the launch command in each Native tab.</p>
      <label>Typeface
        <select value={style.font} onChange={e=>update({font:e.target.value})}>
          {Object.keys(fonts).map(name=><option key={name}>{name}</option>)}
        </select>
      </label>
      {[["size","Font size",12,18],["padding","Padding",6,18],["radius","Corner radius",0,32]].map(([key,label,min,max])=>
        <label key={key}>{label}<output>{style[key]}px</output>
          <input type="range" aria-label={label} min={min} max={max} value={style[key]} onChange={e=>update({[key]:e.target.valueAsNumber})}/>
        </label>)}
      <fieldset className="palette-swatches"><legend>Palette · {custom?"Custom":style.palette}</legend>
        {Object.entries(palettes).map(([name,colors])=>
          <button key={name} aria-label={name} title={name} aria-pressed={!custom&&style.palette===name} onClick={()=>update({palette:name,custom:{}})}>
            <i style={{background:colors.dark[0]}}/>
          </button>)}
      </fieldset>
      <details open={custom||undefined}>
        <summary>Custom colors</summary>
        {Object.entries(editable).map(([name,index])=><ColorField key={name} name={name} value={colors[index]}
          change={color=>update({custom:{...style.custom,[name]:color}})}/>)}
      </details>
      <button className="reset-styles" onClick={()=>update(defaults)}>Reset styles</button>
    </section>
  </>;
}

// Set tokens in the embedded document without remounting its running Ubi model.
export function PreviewFrame({ref,onLoad,...props}) {
  const local=useRef(null);
  const frame=ref??local;
  const {style}=useContext(Styles);
  function apply() {
    const doc=frame.current?.contentDocument;
    if (!doc?.getElementById("app")) return;
    if (!doc.querySelector("link[data-ubi-styles]")) {
      const sheet=doc.createElement("link");
      sheet.rel="stylesheet";
      sheet.href="/exhibit.css";
      sheet.dataset.ubiStyles="";
      doc.head.append(sheet);
    }
    const vars=doc.documentElement.style;
    vars.setProperty("--preview-font",style.font==="Inter"?"Inter,system-ui,sans-serif":'"'+style.font+'",Inter,sans-serif');
    vars.setProperty("--preview-radius",style.radius+"px");
    vars.setProperty("--preview-size",style.size+"px");
    vars.setProperty("--preview-pad",style.padding+"px");
    for(const theme of ["dark","light"]) {
      const values=resolveColors(style,theme);
      ["accent","ink","panel","border","bg","fg"].forEach((token,i)=>vars.setProperty("--preview-"+theme+"-"+token,values[i]));
    }
  }
  useEffect(apply,[style]);
  return <iframe {...props} ref={frame} data-palette={Object.keys(style.custom).length?"Custom":style.palette} onLoad={event=>{apply();onLoad?.(event)}}/>;
}
