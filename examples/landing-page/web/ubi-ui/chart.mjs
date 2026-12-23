// Mount into a dedicated host outside the renderer-owned tree.
export function chart(host, {type, label, points, select = () => {}}) {
  if (!["line", "bar"].includes(type) || !label || !points.length ||
      points.some(p => !Number.isFinite(p.value) || typeof p.label !== "string"))
    throw new TypeError("Expected a named line or bar series");
  const svg = (name, attrs) => {
    const node = document.createElementNS("http://www.w3.org/2000/svg", name);
    for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
    return node;
  };
  const plot = svg("svg", {viewBox:"0 0 600 240", role:"group", "aria-label":label});
  const output = document.createElement("output");
  output.textContent = label;
  const scale = points.reduce((n, p) => Math.max(n, Math.abs(p.value)), 0) || 1;
  const values = points.map(p => p.value / scale);
  const low = values.reduce((a,b) => Math.min(a,b), 0);
  const high = values.reduce((a,b) => Math.max(a,b), 0);
  const y = v => 220 - 200 * (v - low) / (high - low || 1);
  const step = 600 / points.length;
  const x = i => step * (i + 0.5);
  plot.append(svg("line", {x1:0,x2:600,y1:y(0),y2:y(0),stroke:"currentColor",opacity:0.35}));
  if (type === "line") plot.append(svg("polyline", {
    points:values.map((v,i) => [x(i),y(v)].join(",")).join(" "),
    stroke:"currentColor","stroke-width":3,fill:"none"
  }));
  let selected;
  points.forEach((p,i) => {
    const title = p.label + " · " + p.value;
    const group = svg("g", {role:"button",tabindex:0,"aria-label":title,"aria-pressed":false,fill:"currentColor"});
    const top = y(values[i]);
    group.append(svg("rect",{x:i*step,y:0,width:step,height:240,fill:"transparent"}));
    group.append(type === "line" ? svg("circle",{cx:x(i),cy:top,r:6}) :
      svg("rect",{x:x(i)-step*0.35,y:Math.min(top,y(0)),width:step*0.7,height:Math.max(1,Math.abs(top-y(0)))}));
    const preview = () => { output.textContent = title; };
    group.onfocus = group.onpointerenter = preview;
    group.onclick = () => {
      if (selected) {
        selected.setAttribute("aria-pressed", "false");
        selected.setAttribute("fill", "currentColor");
      }
      selected = group;
      group.setAttribute("aria-pressed", "true");
      group.setAttribute("fill", "var(--chart-accent, #0d9488)");
      preview();
      select(p,i);
    };
    group.onkeydown = event => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        group.onclick();
      }
    };
    plot.append(group);
  });
  host.replaceChildren(plot, output);
}
