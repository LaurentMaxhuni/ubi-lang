"use client";
import { useEffect, useRef, useState } from "react";
import Link from "next/link";

export default function Sculpture() {
  const root = useRef(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let closed = false, handle;
    const theme = () => document.documentElement.dataset.theme || "system";
    const observer = new MutationObserver(() => handle?.setTheme(theme()));
    Promise.all([
      import(/* webpackIgnore: true */ "/previews/runtime/renderer.mjs"),
      import(/* webpackIgnore: true */ "/previews/sculpture/app.mjs"),
    ]).then(([{ mount }, app]) => {
      if (closed) return;
      handle = mount(root.current, app, { theme: theme(), onError: () => setFailed(true) });
      observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    }).catch(() => { if (!closed) setFailed(true); });
    return () => {
      closed = true;
      observer.disconnect();
      handle?.dispose();
    };
  }, []);
  return <div className="sculpture">
    <div className="art-mount" ref={root} hidden={failed}/>
    {failed && <p role="alert">Couldn’t load the sculpture.</p>}
    <div className="art-source">
      <Link href="/docs/components/sculpture/">Sculpture ↗</Link>
      <Link href="/docs/components/gradient-text/">Gradient Text ↗</Link>
    </div>
  </div>;
}
