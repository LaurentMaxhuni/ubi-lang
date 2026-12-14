"use client";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { ArrowUpRight, ArrowRight, RotateCcw, Search, LayoutGrid, List } from "lucide-react";
import "./gallery.css";

const collections = {
  Featured: ["kinetic-title","signal-bars","shimmer-button","card-stack","reaction-counter","dock"],
  Controls: ["switch","segmented-control","slider","combobox","stepper","save-button"],
  Motion: ["number-ticker","rotating-text","tilt-card","marquee","border-beam","spotlight-card"]
};

function Exhibit({item, index}) {
  const {slug,name,category} = item;
  const stage = useRef(null);
  const [mounted,setMounted] = useState(false);
  const [revision,replay] = useState(0);
  useEffect(()=>{
    const observer = new IntersectionObserver(([entry])=>setMounted(entry.isIntersecting),{rootMargin:"260px"});
    observer.observe(stage.current);
    return ()=>observer.disconnect();
  },[]);
  return <article className="exhibit" style={{"--delay":Math.min(index,5)*48+"ms"}}>
    <div className="exhibit-stage" ref={stage} style={{viewTransitionName:"demo-"+slug}}>
      {mounted && <iframe key={revision} title={name+" interactive demo"}
        src={"/previews/"+slug+"/index.html?preview=true&theme=dark&showcase=true"}
        onLoad={({currentTarget})=>{
          const doc=currentTarget.contentDocument;
          const style=doc.createElement("link");
          style.rel="stylesheet";
          style.href="/exhibit.css";
          doc.head.append(style);
        }}/>}
    </div>
    <div className="exhibit-line">
      <a href={"/docs/components/"+slug+"/"}>{name}<ArrowUpRight size={17}/><small>{category}</small></a>
      <button onClick={()=>replay(n=>n+1)} aria-label={"Replay "+name}><RotateCcw size={15}/></button>
    </div>
  </article>;
}

export default function Gallery({items, compact=false}) {
  const [filter,setFilter] = useState(compact?"Featured":"All");
  const [term,setTerm] = useState("");
  const [list,setList] = useState(false);
  const groups = compact ? Object.keys(collections) : ["All",...new Set(items.map(item=>item.category))];
  const featured = collections.Featured.map(slug=>items.find(item=>item.slug===slug));
  const catalog = filter==="All" && !list && !term ? [...featured,...items.filter(item=>!collections.Featured.includes(item.slug))] : items;
  const matches = compact ? collections[filter].map(slug=>items.find(item=>item.slug===slug)) :
    catalog.filter(item=>(filter==="All"||item.category===filter) &&
      [item.name,item.category,item.slug,item.description].join(" ").toLowerCase().includes(term.trim().toLowerCase()));
  const Heading = compact ? "h2" : "h1";
  return <section className={"exhibits"+(compact?" curated":"")} aria-label="Component gallery">
    <div className="gallery-head">
      <Heading>{compact?"In rotation":"Components"}{!compact && <sup aria-live="polite">{matches.length}</sup>}</Heading>
      {compact ? <Link href="/docs/components">View all {items.length}<ArrowRight size={17}/></Link> :
      <div className="gallery-tools">
        <label><Search size={16}/><input type="search" placeholder="Find a component" aria-label="Find a component" value={term} onChange={e=>setTerm(e.target.value)}/></label>
        <button aria-label="Grid view" aria-pressed={!list} onClick={()=>setList(false)}><LayoutGrid size={17}/></button>
        <button aria-label="List view" aria-pressed={list} onClick={()=>setList(true)}><List size={18}/></button>
      </div>}
    </div>
    <div className="collection-tabs">{groups.map(group=><button key={group} aria-pressed={group===filter} onClick={()=>setFilter(group)}>{group}</button>)}</div>
    {!matches.length ? <p className="gallery-empty">No matching components. <button onClick={()=>{setTerm("");setFilter("All")}}>Clear filters</button></p> :
      list ? <div className="gallery-list">{matches.map(item=>
        <Link key={item.slug} prefetch={false} href={"/docs/components/"+item.slug}><strong>{item.name}</strong><span>{item.description}</span><small>{item.category}</small><ArrowUpRight size={18}/></Link>
      )}</div> :
      <div className="gallery-grid">{matches.map((item,i)=><Exhibit item={item} key={item.slug} index={i}/>)}</div>}
  </section>;
}
