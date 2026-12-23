// Fixed-height windowing. The host must have a bounded height.
export function virtualList(host, {count, rowHeight, render, overscan = 3}) {
  if (![count, rowHeight, overscan].every(Number.isSafeInteger) ||
      count < 0 || rowHeight < 1 || overscan < 0 || typeof render !== "function")
    throw new TypeError("Invalid virtual list settings");
  const list = document.createElement("div");
  list.setAttribute("role", "list");
  list.style.position = "relative";
  list.style.height = count * rowHeight + "px";
  host.replaceChildren(list);
  const rows = new Map();
  function paint() {
    const start = Math.max(0, Math.floor(host.scrollTop / rowHeight) - overscan);
    const end = Math.min(count, Math.ceil((host.scrollTop + host.clientHeight) / rowHeight) + overscan);
    for (const [index, row] of rows) {
      if ((index < start || index >= end) && !row.contains(document.activeElement)) {
        row.remove();
        rows.delete(index);
      }
    }
    let next = null;
    for (let i = end - 1; i >= start; --i) {
      let row = rows.get(i);
      if (!row) {
        row = document.createElement("div");
        row.setAttribute("role", "listitem");
        row.setAttribute("aria-setsize", count);
        row.setAttribute("aria-posinset", i + 1);
        row.style.cssText = "position:absolute;left:0;right:0;overflow:hidden";
        row.style.height = rowHeight + "px";
        row.style.top = i * rowHeight + "px";
        row.append(render(i));
        list.insertBefore(row, next);
        rows.set(i, row);
      }
      next = row;
    }
  }
  paint();
  const resize = new ResizeObserver(paint);
  resize.observe(host);
  host.addEventListener("scroll", paint, {passive:true});
  return () => {
    resize.disconnect();
    host.removeEventListener("scroll", paint);
    list.remove();
  };
}
