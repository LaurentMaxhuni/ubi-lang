// Selected icon geometry: lucide-static@1.94.0 (https://lucide.dev), see LUCIDE-LICENSE.txt.
const icons ={"chevron-down":[["path",{"d":"m6 9 6 6 6-6"}]],"chevron-left":[["path",{"d":"m15 18-6-6 6-6"}]],"chevron-right":[["path",{"d":"m9 18 6-6-6-6"}]],"check":[["path",{"d":"M20 6 9 17l-5-5"}]],"plus":[["path",{"d":"M5 12h14"}],["path",{"d":"M12 5v14"}]],"minus":[["path",{"d":"M5 12h14"}]],"x":[["path",{"d":"M18 6 6 18"}],["path",{"d":"m6 6 12 12"}]],"sliders-horizontal":[["path",{"d":"M10 5H3"}],["path",{"d":"M12 19H3"}],["path",{"d":"M14 3v4"}],["path",{"d":"M16 17v4"}],["path",{"d":"M21 12h-9"}],["path",{"d":"M21 19h-5"}],["path",{"d":"M21 5h-7"}],["path",{"d":"M8 10v4"}],["path",{"d":"M8 12H3"}]],"rotate-ccw":[["path",{"d":"M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"}],["path",{"d":"M3 3v5h5"}]],"copy":[["rect",{"width":"14","height":"14","x":"8","y":"8","rx":"2","ry":"2"}],["path",{"d":"M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"}]],"search":[["path",{"d":"m21 21-4.34-4.34"}],["circle",{"cx":"11","cy":"11","r":"8"}]],"external-link":[["path",{"d":"M15 3h6v6"}],["path",{"d":"M10 14 21 3"}],["path",{"d":"M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"}]],"message-square":[["path",{"d":"M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"}]],"terminal":[["path",{"d":"M12 19h8"}],["path",{"d":"m4 17 6-6-6-6"}]],"globe":[["circle",{"cx":"12","cy":"12","r":"10"}],["path",{"d":"M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"}],["path",{"d":"M2 12h20"}]],"folder":[["path",{"d":"M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"}]]};
const ns='http://www.w3.org/2000/svg';
const glyphs=new Map([['+','plus'],['-','minus'],['−','minus'],['<','chevron-left'],['>','chevron-right'],['‹','chevron-left'],['›','chevron-right'],['×','x']]);
export function iconForGlyph(glyph) { return glyphs.get(glyph); }
export function createIcon(document,name) {
  if(!Object.hasOwn(icons,name)) return null;
  const svg=document.createElementNS(ns,'svg');
  const attrs={viewBox:'0 0 24 24',width:'16',height:'16',fill:'none',stroke:'currentColor','stroke-width':'2','stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true',focusable:'false','data-ubi-icon':name,class:'ubi-icon'};
  for(const [key,value] of Object.entries(attrs))svg.setAttribute(key,value);
  for(const [tag,attributes] of icons[name]){
    const item=document.createElementNS(ns,tag);
    for(const [key,value] of Object.entries(attributes))item.setAttribute(key,value);
    svg.append(item);
  }
  return svg;
}
// A keyed decoration lives beside the label, never in the keyboard focus order.
export function setIcon(container,name,slot='end') {
  const prior=[...container.children].find(child=>child.getAttribute('data-ubi-icon-slot')===slot);
  if(prior?.getAttribute('data-ubi-icon')===name)return;
  const svg=createIcon(container.ownerDocument,name);
  if(!svg){prior?.remove();return;}
  svg.setAttribute('data-ubi-icon-slot',slot);
  if(prior)prior.replaceWith(svg);
  else if(slot==='start')container.prepend(svg);
  else container.append(svg);
}
