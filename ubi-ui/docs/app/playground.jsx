"use client";
import { PreviewFrame } from "./preview-style";
import Link from "next/link";
import { ArrowUpRight, RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";

export function NearViewport({ children }) {
  const anchor = useRef(null);
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) {
        setReady(true);
        observer.disconnect();
      }
    }, { rootMargin: "140px" });
    observer.observe(anchor.current);
    return () => observer.disconnect();
  }, []);
  return ready ? children : <div ref={anchor} className="loading-stage" aria-label="Loading example"/>;
}

const sets = {
  Featured: ["metric-tile","kinetic-title","profile-pass","signal-bars","release-banner","rank-swap"],
  Typography: ["kinetic-title","aurora-quote","metric-tile"],
  Controls: ["reaction-counter","save-button","release-banner","profile-pass"],
  Components: ["calendar","tabs","table","dialog","dropdown-menu","grid"],
  Data: ["signal-bars","goal-meter","rank-swap","metric-tile"]
};

function Demo({ example, theme }) {
  const [revision, replay] = useState(0);
  const { name, slug } = example;
  return <article className="sample" data-demo={slug}>
    <div className="stage">
      <NearViewport>
        <PreviewFrame key={revision+theme} title={name+" interactive preview"} loading="lazy"
          src={`/previews/${slug}/index.html?preview=true&theme=${theme}&showcase=true`}/>
      </NearViewport>
    </div>
    <div className="sample-label">
      <Link href={`/docs/components/${slug}`}>{name} <ArrowUpRight size={15}/></Link>
      <button aria-label={"Replay "+name} title="Restart example" onClick={()=>replay(revision+1)}>
        <RotateCcw size={16}/>
      </button>
    </div>
  </article>;
}

export default function Playground({examples}) {
  const [filter,select]=useState("Featured");
  const [theme,setTheme]=useState("dark");
  const items=filter==="All" ? examples : sets[filter].map(slug=>examples.find(item=>item.slug===slug)).filter(Boolean);
  return <section id="playground" aria-labelledby="play-title">
    <div className="play-heading">
      <h2 id="play-title">Component playground</h2>
      <Link href="/docs/components">Full library <ArrowUpRight size={15}/></Link>
    </div>
    <div className="play-controls"><div className="filters" role="group" aria-label="Filter live examples">
      {[...Object.keys(sets),"All"].map(label=><button key={label} aria-pressed={label===filter} onClick={()=>select(label)}>{label}</button>)}
    </div>
    <label className="play-theme">Preview theme <select value={theme} onChange={event=>setTheme(event.target.value)}><option value="dark">Dark</option><option value="light">Light</option></select></label></div>
    <div className="samples">{items.map(example=><Demo key={example.slug} example={example} theme={theme}/>)}</div>
  </section>;
}
