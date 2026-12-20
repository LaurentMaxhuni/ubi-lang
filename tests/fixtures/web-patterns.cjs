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
  } finally {
    await browser.close();
  }
})();
