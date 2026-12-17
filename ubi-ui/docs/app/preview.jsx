"use client";
import { PreviewFrame, useNativeStyle } from "./preview-style";
import { useEffect, useId, useRef, useState } from "react";
import { Code } from "./controls";

export function NativeCommand({source,theme="site"}) {
  const snapshot=useNativeStyle(theme);
  return <Code language="terminal" title="Native command">{`cargo run --locked --features native-ui -- ui ${source} --root ubi-ui --style ${snapshot}`}</Code>;
}

export function NativePreview({ slug, name, code, home = false }) {
  const [tab, setTab] = useState("preview");
  const [version, setVersion] = useState(0);
  const [status, setStatus] = useState("loading");
  const [error, setError] = useState("");
  const [width,setWidth] = useState("100%");
  const [theme,setTheme] = useState("site");
  const [motion, setMotion] = useState("system");
  const frame = useRef(null);
  const id = useId();
  const example = home ? "gallery" : slug;
  const source = home ? "examples/gallery.ubi" : `examples/components/${slug}.ubi`;
  const tabs = ["preview", "native", "code"];
  function sendTheme() { frame.current?.contentWindow?.postMessage({ type: "ubi-preview-theme", theme: theme==="site" ? document.documentElement.dataset.theme || "system" : theme }, location.origin); frame.current?.contentWindow?.postMessage({type:"ubi-preview-motion",motion},location.origin); }
  function syncFrame() {
    const document = frame.current?.contentDocument;
    if (document?.documentElement?.dataset.ubiStatus === "ready") { setStatus("ready"); sendTheme(); }
    if (document?.documentElement?.dataset.ubiStatus === "error") { setStatus("error"); setError(document.getElementById("error")?.textContent || "Example failed to load"); }
  }
  useEffect(() => {
    function receive(event) {
      if (event.source !== frame.current?.contentWindow || event.origin !== location.origin || event.data?.type !== "ubi-preview-status") return;
      if (event.data.status === "ready") { setStatus("ready"); sendTheme(); }
      if (event.data.status === "error") { setStatus("error"); setError(String(event.data.message)); }
    }
    const observer = new MutationObserver(sendTheme);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    window.addEventListener("message", receive);
    syncFrame();
    return () => { observer.disconnect(); window.removeEventListener("message", receive); };
  }, [version, motion, theme]);
  return <><div className={`native-preview${home ? " home-preview" : ""}`}>
    <div className="preview-toolbar"><div role="tablist" aria-label={`${name} example`} onKeyDown={event => {
      if (!["ArrowRight", "ArrowLeft", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      const index = tabs.indexOf(tab);
      const next = tabs[event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : (index + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length];
      setTab(next); document.getElementById(`${id}-${next}`)?.focus();
    }}>{tabs.map(value => <button key={value} id={`${id}-${value}`} role="tab" tabIndex={tab === value ? 0 : -1} aria-selected={tab === value} aria-controls={`${id}-${value}-panel`} onClick={() => setTab(value)}>{value === "preview" ? "Preview" : value === "native" ? "Native" : "Code"}</button>)}</div><div className="preview-actions">{tab === "preview" && <button className="preview-reset" aria-label={`Reset ${name} example`} onClick={() => { setStatus("loading"); setError(""); setVersion(value => value + 1); }}>Reset</button>}<span className="native-label"><span/>{tab === "native" ? "Run locally" : tab === "code" ? "Ubi source" : "Live web"}</span></div></div>
    <div id={`${id}-preview-panel`} role="tabpanel" aria-labelledby={`${id}-preview`} hidden={tab !== "preview"}>
      <div className="preview-preferences">
        <label>Width <select aria-label={name+" preview width"} value={width} onChange={e=>setWidth(e.target.value)}>
          <option value="100%">Fill</option><option value="360px">360px</option><option value="480px">480px</option>
        </select></label>
        <label>Theme <select aria-label={name+" preview theme"} value={theme} onChange={e=>setTheme(e.target.value)}>
          <option value="site">Site</option><option value="light">Light</option><option value="dark">Dark</option>
        </select></label>
        <label>Motion <select aria-label={`${name} preview motion`} value={motion} onChange={event=>setMotion(event.target.value)}><option value="system">System preference</option><option value="full">Full motion</option><option value="reduced">Reduced motion</option></select></label></div>
      {status === "loading" && <p className="live-status" role="status">Loading interactive Ubi example…</p>}
      <div className="live-stage" style={{"--stage-width":width,viewTransitionName:"demo-"+slug}}><PreviewFrame key={version} ref={frame} title={`${name} live web example`} src={`/previews/${example}/index.html?preview=true`} style={{height:slug==='text-reveal'?'540px':slug==='popover'?'620px':slug==='calendar'?'480px':undefined}} loading={home ? "eager" : "lazy"} onLoad={syncFrame}/></div>
      {status === "error" && <p className="live-error" role="alert">Unable to run this example: {error}</p>}
      <div className="capture-caption">Interactive Ubi preview<a href={`/previews/${example}/index.html`} target="_blank" rel="noreferrer">Open example ↗</a></div>
    </div>
    <div id={`${id}-native-panel`} role="tabpanel" aria-labelledby={`${id}-native`} hidden={tab !== "native"} className="native-run">
      <h3>Run {name} on your desktop</h3>
      <p>With Rust and Cargo installed, run this from the root of your <a href="/docs/installation/">Ubi checkout</a>. The first build compiles the native renderer and opens a desktop window.</p>
      <NativeCommand source={source} theme={theme}/>
      <p>Includes your current styles. Copy and rerun after changing them to refresh the desktop window.</p>
      <p>Edit <code>ubi-ui/{source}</code> and rerun the command to see changes.</p>
    </div>
    <div id={`${id}-code-panel`} role="tabpanel" aria-labelledby={`${id}-code`} hidden={tab !== "code"}><Code title="Ubi example">{code}</Code></div>
  </div></>;
}
