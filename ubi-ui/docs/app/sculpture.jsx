"use client";
import { useEffect, useRef, useState } from "react";

const forms = ["Knot", "Bloom", "Orbit"];
const { cos, sin, PI } = Math;
const tau = PI * 2;

// Project a stack of glass rings. Each ellipse follows the local tangent
// of a closed 3D curve. Sort back to front to keep the crossings opaque.
function paint(ctx, width, height, t, pointer, weights, light) {
  const count = width < 460 ? 108 : 162;
  const size = Math.min(width, height) * .49;
  const rx = .36 * sin(t * .38) + pointer.y * .78;
  const ry = .29 * cos(t * .31) + pointer.x * .92;
  const rz = t * .13 - .28;
  const [k,b,o] = weights;
  const points = [];
  for (let i=0; i<count; i++) {
    const u = tau * i/count;
    const radius = .57 + .17 * cos(5*u + t*.54);
    const x = k*(.24*sin(u)+.48*sin(2*u)) + b*radius*cos(u) + o*.76*cos(u);
    const y = k*(.24*cos(u)-.48*cos(2*u)) + b*radius*sin(u) + o*.54*sin(2*u);
    const z = -k*.41*sin(3*u) + b*.26*sin(5*u+t*.54) + o*.5*sin(u);
    const a = x*cos(ry)+z*sin(ry), d = z*cos(ry)-x*sin(ry);
    const c = y*cos(rx)-d*sin(rx);
    points.push({x:a*cos(rz)-c*sin(rz),y:c*cos(rz)+a*sin(rz),z:y*sin(rx)+d*cos(rx),i});
  }
  ctx.clearRect(0,0,width,height);
  ctx.save();
  ctx.translate(width/2,height/2);
  const ink = light ? "#f3f4ff" : "#090921";
  const sheen = ctx.createLinearGradient(-size,-size*.65,size,size*.8);
  const colors = light ? ["#251578","#7958ff","#1f40ea","#cc66ff","#3522aa","#286dff"] :
    ["#4426ff","#a493ff","#64edff","#6261ff","#eda5ff","#4d39fc"];
  colors.forEach((color,i)=>sheen.addColorStop(i/(colors.length-1),color));
  ctx.fillStyle=ink;
  ctx.lineWidth=1.45;
  for(const p of [...points].sort((a,b)=>a.z-b.z)) {
    const next=points[(p.i+1)%count], prev=points[(p.i+count-1)%count];
    const dx=next.x-prev.x,dy=next.y-prev.y,dz=next.z-prev.z;
    const r=size*(.209+.038*sin(p.i/count*tau*6-t*1.8)+.028*p.z);
    const angle=Math.atan2(dy,dx);
    const minor=r*Math.abs(dz)/Math.hypot(dx,dy,dz)+.4;
    ctx.beginPath();
    ctx.ellipse(p.x*size,p.y*size,minor,r,angle,0,tau);
    if (p.i % 2 === 0) {
      ctx.globalAlpha=.47;
      ctx.fill();
    }
    ctx.globalAlpha=.74+p.z*.36;
    ctx.strokeStyle=sheen;
    ctx.stroke();
    ctx.beginPath();
    const glint = -angle-.93 + .33*sin(t+p.i*.09);
    ctx.ellipse(p.x*size,p.y*size,minor,r,angle,glint,glint+.57);
    ctx.strokeStyle=light ? "#3926c0" : "#fff";
    ctx.globalAlpha=.62;
    ctx.stroke();
  }
  ctx.restore();
}

export default function Sculpture() {
  const canvas = useRef(null);
  const [form,setForm]=useState(0);
  const [paused,setPaused]=useState(false);
  const state=useRef({time:0,weights:[1,0,0],x:0,y:0});
  useEffect(()=>{
    const el=canvas.current, ctx=el.getContext("2d"), s=state.current;
    const reduce=matchMedia("(prefers-reduced-motion: reduce)");
    let frame, last, visible=false, x=0,y=0,w,h;
    function render(now) {
      const dt=last ? Math.min((now-last)/1000,.05) : 0;
      last=now;
      const still=paused || reduce.matches;
      const blend=still ? 1 : 1-Math.exp(-dt*6);
      s.weights=s.weights.map((weight,i)=>weight+((form===i?1:0)-weight)*blend);
      if(!still){
        s.time+=dt;
        s.x+=(x-s.x)*blend;
        s.y+=(y-s.y)*blend;
      }
      paint(ctx,w,h,s.time,s,s.weights,document.documentElement.dataset.theme==="light");
      if(visible && !still) frame=requestAnimationFrame(render);
    }
    function refresh(){
      cancelAnimationFrame(frame);
      last=0;
      if(visible) frame=requestAnimationFrame(render);
    }
    function resize(){
      const ratio=Math.min(devicePixelRatio,2);
      w=el.clientWidth;h=el.clientHeight;
      el.width=w*ratio;el.height=h*ratio;
      ctx.setTransform(ratio,0,0,ratio,0,0);
      refresh();
    }
    function move(e){x=e.offsetX/w-.5;y=e.offsetY/h-.5}
    function leave(){x=y=0}
    const bounds=new ResizeObserver(resize);
    const view=new IntersectionObserver(([entry])=>{visible=entry.isIntersecting;refresh()});
    const theme=new MutationObserver(refresh);
    resize();
    bounds.observe(el);
    view.observe(el);
    theme.observe(document.documentElement,{attributes:true,attributeFilter:["data-theme"]});
    reduce.addEventListener("change",refresh);
    el.addEventListener("pointermove",move);
    el.addEventListener("pointerleave",leave);
    return ()=>{
      cancelAnimationFrame(frame);
      view.disconnect();bounds.disconnect();theme.disconnect();
      reduce.removeEventListener("change",refresh);
      el.removeEventListener("pointermove",move);
      el.removeEventListener("pointerleave",leave);
    };
  },[form,paused]);
  return <div className="sculpture">
    <canvas ref={canvas} aria-hidden="true"/>
    <div className="morph" role="group" aria-label="Sculpture shape">
      {forms.map((name,i)=><button key={name} aria-pressed={form===i} onClick={()=>setForm(i)}>{name}</button>)}
      <button className="pause-art" aria-label={paused?"Play sculpture":"Pause sculpture"} onClick={()=>setPaused(!paused)}>
        <svg viewBox="0 0 16 16" width="14" height="14" fill="currentColor" aria-hidden="true"><path d={paused?"M4 2L14 8L4 14Z":"M3 2H6V14H3ZM10 2H13V14H10Z"}/></svg>
      </button>
    </div>
  </div>;
}
