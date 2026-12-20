const {chromium} = require("playwright");
const assert = require("node:assert/strict");
const {readFileSync} = require("node:fs");

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH});
  try {
    const page = await browser.newPage();
    await page.setContent("<main></main>");
    const source = name => "data:text/javascript;base64," + readFileSync("ubi-ui/web/" + name + ".mjs").toString("base64");
    for (const type of ["bar","line"]) {
      await page.evaluate(async ([url,type]) => {
        const {chart} = await import(url);
        chart(document.querySelector("main"), {type,label:"Change",
          points:[{label:"A",value:-1},{label:"B",value:2}],
          select:(_,i) => { document.title = String(i); }});
      }, [source("chart"),type]);
      await page.getByRole("button",{name:"B · 2"}).press("Enter");
      assert.equal(await page.title(), "1");
      assert.equal(await page.locator("output").textContent(), "B · 2");
      assert.equal(await page.locator("polyline").count(), type === "bar" ? 0 : 1);
    }
    await page.evaluate(async url => {
      const {virtualList} = await import(url);
      const host = document.querySelector("main");
      host.style.cssText = "height:200px;overflow:auto";
      window.stopList = virtualList(host, {count:10000,rowHeight:20,render:i => "row " + i});
      host.scrollTop = 199800;
    }, source("virtual-list"));
    await page.getByText("row 9999", {exact:true}).waitFor({timeout:3000});
    assert.ok(await page.getByRole("listitem").count() <= 16);
    await page.evaluate(() => window.stopList());
    assert.equal(await page.getByRole("listitem").count(), 0);
    page.setDefaultTimeout(4000);
    page.on("pageerror", e => console.error(e.message));
    await page.route("http://localhost/**", route => {
      const path = new URL(route.request().url()).pathname;
      if (path === "/examples/ui/web/codec.mjs") return route.fulfill({path:path.slice(1),contentType:"text/javascript"});
      if (!/^\/(kanban|web|\.ubi-build)\/[\w./-]+$/.test(path) || path.includes("..")) return route.abort();
      return route.fulfill({path:"ubi-ui" + path,contentType:path.endsWith(".mjs") ? "text/javascript" :
        path.endsWith(".css") ? "text/css" : "text/html"});
    });
    await page.goto("http://localhost/kanban/index.html");
    await page.getByLabel("Task title").fill("Ship one");
    await page.getByLabel("Label", {exact:true}).fill("Release");
    await page.getByRole("button",{name:"Add task"}).click();
    await page.getByRole("button",{name:"Advance"}).click();
    await page.reload();
    await page.getByText("Ship one", {exact:true}).waitFor();
    await page.getByText("In progress · 1").waitFor();
    const search = page.getByLabel("Search by title or label");
    await search.fill("#other");
    assert.equal(await page.getByText("Ship one").count(), 0);
    await search.fill("#release");
    await page.getByText("Ship one").waitFor();
    await page.getByText("High priority only", {exact:true}).click();
    assert.equal(await page.getByText("Ship one").count(), 0);
    await page.getByText("High priority only", {exact:true}).click();
    await page.getByText("High priority", {exact:true}).click();
    await page.getByText("High priority only", {exact:true}).click();
    await page.getByText("Ship one").waitFor();
    assert.equal(await page.locator("output").textContent(), "");
    await page.evaluate(() => localStorage.setItem("ubi.kanban.v1", "corrupt"));
    await page.reload();
    await page.getByText("Could not restore", {exact:false}).waitFor();
    await page.getByLabel("Task title").fill("Unsaved");
    assert.equal(await page.evaluate(() => localStorage.getItem("ubi.kanban.v1")), "corrupt");
  } finally {
    await browser.close();
  }
})();
