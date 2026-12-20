const {chromium} = require("playwright");
const {spawn} = require("node:child_process");
const {once} = require("node:events");
const assert = require("node:assert/strict");

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH});
  const server = spawn(process.execPath, ["examples/offline-notes/server.mjs", "--memory"], {
    stdio:["ignore","pipe","inherit"]
  });
  try {
    const [data] = await Promise.race([once(server.stdout, "data"),
      once(server, "exit").then(() => { throw Error("Server exited"); })]);
    const origin = data.toString().trim();
    const page = await browser.newPage({viewport:{width:360,height:700}});
    page.setDefaultTimeout(6000);
    page.on("pageerror", error => console.error(error));
    await page.goto(origin);
    await page.getByText("Synced · 0 / 100").waitFor();
    await page.evaluate(async () => { await navigator.serviceWorker.ready; });
    await page.waitForFunction(() => !!navigator.serviceWorker.controller);
    await page.context().setOffline(true);
    const note = "Rain 🌧 <b>field</b>";
    await page.fill("textarea", note);
    await page.click("form button");
    await page.getByText(note).waitFor();
    await page.reload();
    await page.getByText(note).waitFor();
    await page.getByText("Offline · saved here").waitFor();
    await page.context().setOffline(false);
    await page.getByText("Synced · 1 / 100").waitFor();
    await page.click("#sync");
    await page.waitForSelector("#sync:enabled");
    const other = await browser.newPage();
    await other.goto(origin);
    await other.getByText(note).waitFor({timeout:6000});
    assert.deepEqual(await other.locator("li").allTextContents(), [note]);
    assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth), true);
    console.log("Offline reload, reconnect, repeated sync and second profile passed");
  } finally {
    server.kill();
    await browser.close();
  }
})();
