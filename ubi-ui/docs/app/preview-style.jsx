"use client";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { SlidersHorizontal, X } from "lucide-react";
import { defaults, normalize, palettes, fonts } from "./preview-tokens.mjs";
import "./preview-style.css";

const Styles = createContext(null);
const storageKey = "ubi-preview-style";

export function PreviewStyles({children}) {
  const [style,setStyle] = useState(defaults);
  useEffect(()=>{
    try { setStyle(normalize(JSON.parse(localStorage.getItem(storageKey)))); } catch {}
  },[]);
  function update(patch) {
    const next = normalize({...style,...patch});
    setStyle(next);
    try { localStorage.setItem(storageKey,JSON.stringify(next)); } catch {}
  }
  return <Styles.Provider value={{style,update}}>{children}</Styles.Provider>;
}

export function StylePanel(){
  const {style,update}=useContext(Styles);
  const panel=useRef(null);
  return <>
    <button className="style-trigger" popoverTarget="preview-styles" aria-label="Preview styles" title="Preview styles">
      <SlidersHorizontal size={16}/><span>Style</span>
    </button>
    <section className="style-panel" popover="auto" id="preview-styles" ref={panel} aria-label="Preview styles">
      <header><strong>Preview styles</strong><button aria-label="Close styles" onClick={()=>panel.current.hidePopover()}><X/></button></header>
      <p>Applies to all embedded web examples on this device.</p>
      <label>Typeface
        <select value={style.font} onChange={e=>update({font:e.target.value})}>
          {Object.keys(fonts).map(name=><option key={name}>{name}</option>)}
        </select>
      </label>
      {[["size","Font size",12,18],["padding","Padding",6,18]].map(([key,label,min,max])=>
        <label key={key}>{label}<output>{style[key]}px</output>
          <input type="range" aria-label={label} min={min} max={max} value={style[key]} onChange={e=>update({[key]:e.target.valueAsNumber})}/>
        </label>)}
      <fieldset><legend>Color palette</legend>
        {Object.entries(palettes).map(([name,colors])=>
          <button key={name} aria-pressed={style.palette===name} onClick={()=>update({palette:name})}>
            <i style={{background:colors.dark[0]}}/>{name}
          </button>)}
      </fieldset>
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
    vars.setProperty("--preview-font",fonts[style.font]);
    vars.setProperty("--preview-size",style.size+"px");
    vars.setProperty("--preview-pad",style.padding+"px");
    for(const [theme,values] of Object.entries(palettes[style.palette])) {
      ["accent","ink","panel","border"].forEach((token,i)=>vars.setProperty("--preview-"+theme+"-"+token,values[i]));
    }
  }
  useEffect(apply,[style]);
  return <iframe {...props} ref={frame} data-palette={style.palette} onLoad={event=>{apply();onLoad?.(event)}}/>;
}
