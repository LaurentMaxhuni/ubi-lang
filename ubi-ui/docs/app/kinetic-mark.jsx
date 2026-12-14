"use client";
import { useEffect, useRef, useState } from "react";
import { Pause, Play } from "lucide-react";

export default function KineticMark() {
  const canvas = useRef(null);
  const pose = useRef({x:0,y:0,time:0});
  const [paused, setPaused] = useState(null);
  const [reduced, setReduced] = useState(false);
  const stopped = paused ?? reduced;
  useEffect(() => {
    const media = matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => setReduced(media.matches);
    sync();
    media.addEventListener("change", sync);
    return () => media.removeEventListener("change", sync);
  }, []);
  useEffect(() => {
    const el = canvas.current, ctx = el.getContext("2d");
    const cut = new Path2D("M2 3h5v9.5a5 5 0 0 0 1.14 3.18l-3.55 3.55A10 10 0 0 1 2 12.5V3Zm15 0h5v9.5A10 10 0 0 1 6.46 20.83l3.8-3.8A5 5 0 0 0 17 12.5V3Z");
    let {x,y,time} = pose.current;
    let tx=0, ty=0, last=0, frame, visible=false;
    function draw(now) {
      const dt = Math.min(.05,(now-last)/1000);
      last = now;
      if (!stopped) time += dt;
      const ease = stopped ? 0 : 1-Math.exp(-dt*6);
      x += (tx-x)*ease;
      y += (ty-y)*ease;
      const w=el.width, h=el.height, unit=Math.min(w/31,h/29);
      ctx.resetTransform();
      ctx.clearRect(0,0,w,h);
      const dark = document.documentElement.dataset.theme==="dark";
      const sway = Math.sin(time*.73);
      // Project parallel slices along the depth axis, back to front.
      for(let i=0;i<=44;i++) {
        const z=i/44, d=z-.5;
        const turn=.52+.16*sway+x*.48;
        const pitch=.34+.12*Math.cos(time*.64)+y*.4;
        ctx.setTransform(unit,0,0,unit,w/2,h/2);
        ctx.translate(-d*12*Math.sin(turn),d*10*Math.sin(pitch));
        ctx.rotate(-.18+.08*sway+d*(.13*Math.sin(time*.93)+y*.32));
        ctx.transform(Math.cos(turn),Math.sin(turn)*.32,0,Math.cos(pitch),0,0);
        ctx.translate(-12,-12);
        const shine = ctx.createLinearGradient(2,3,22,19);
        const peak=.46+.22*Math.sin(time*.8+z*2+x);
        shine.addColorStop(0,"#636363");
        shine.addColorStop(peak*.5,"#151515");
        shine.addColorStop(peak,"#f7f7f7");
        shine.addColorStop(peak+.12,"#737373");
        shine.addColorStop(1,"#292929");
        ctx.fillStyle=i===44 ? shine : "#111";
        ctx.fill(cut);
        ctx.strokeStyle=i===44 ? "#ddd" : dark ? "#ffffffb0" : "#ffffffa0";
        ctx.lineWidth=.052;
        ctx.stroke(cut);
      }
      if (!stopped && visible) frame=requestAnimationFrame(draw);
    }
    function refresh() {
      cancelAnimationFrame(frame);
      if (visible) frame=requestAnimationFrame(draw);
    }
    const size=new ResizeObserver(([entry])=>{
      const scale=Math.min(devicePixelRatio,2);
      el.width=entry.contentRect.width*scale;
      el.height=entry.contentRect.height*scale;
      refresh();
    });
    const observer=new IntersectionObserver(([entry])=>{visible=entry.isIntersecting;refresh()});
    function move(e) {
      const r=el.getBoundingClientRect();
      tx=2*(e.clientX-r.left)/r.width-1;
      ty=2*(e.clientY-r.top)/r.height-1;
    }
    function reset(){tx=ty=0}
    size.observe(el);
    observer.observe(el);
    el.addEventListener("pointermove",move);
    el.addEventListener("pointerleave",reset);
    return ()=>{
      pose.current={x,y,time};
      size.disconnect();
      observer.disconnect();
      cancelAnimationFrame(frame);
      el.removeEventListener("pointermove",move);
      el.removeEventListener("pointerleave",reset);
    };
  },[stopped]);
  return <div className="kinetic">
    <canvas ref={canvas} aria-hidden="true"/>
    <button onClick={()=>setPaused(!stopped)} aria-label={stopped?"Play logo animation":"Pause logo animation"}>
      {stopped?<Play size={14}/>:<Pause size={14}/>}
    </button>
  </div>;
}
