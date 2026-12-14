"use client";
import { PreviewFrame } from "./preview-style";
import Link from "next/link";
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
  Data: ["signal-bars","goal-meter","rank-swap","metric-tile"]
};

function Demo({ example }) {
  const [revision, replay] = useState(0);
  const { name, slug } = example;
  return <article className="sample" data-demo={slug}>
    <div className="stage">
      <NearViewport>
        <PreviewFrame key={revision} title={name+" interactive preview"} loading="lazy"
          src={`/previews/${slug}/index.html?preview=true&theme=dark&showcase=true`}/>
      </NearViewport>
    </div>
    <div className="sample-label">
      <Link href={`/docs/components/${slug}`}>{name} <span aria-hidden="true">↗</span></Link>
      <button aria-label={"Replay "+name} title="Restart example" onClick={()=>replay(revision+1)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 11a9 9 0 1 1 2 7M3 4v7h7"/></svg>
      </button>
    </div>
  </article>;
}

export default function Playground({examples}) {
  const [filter,select]=useState("Featured");
  const items=filter==="All" ? examples : sets[filter].map(slug=>examples.find(item=>item.slug===slug));
  return <section id="playground" aria-labelledby="play-title">
    <div className="play-heading">
      <h2 id="play-title">Motion playground</h2>
      <Link href="/docs/components">Full library ↗</Link>
    </div>
    <div className="filters" role="group" aria-label="Filter motion examples">
      {[...Object.keys(sets),"All"].map(label=><button key={label} aria-pressed={label===filter} onClick={()=>select(label)}>{label}</button>)}
    </div>
    <div className="samples">{items.map(example=><Demo key={example.slug} example={example}/>)}</div>
  </section>;
}
