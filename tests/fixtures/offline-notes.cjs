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
    const storage = await browser.newPage();
    await storage.route(origin + "/storage-test", route => route.fulfill({contentType:"text/html", body:"<!doctype html>"}));
    for (const path of ["tests/fixtures/indexeddb.mjs", "std/storage/indexeddb.mjs"]) {
      await storage.route(origin + "/" + path, route => route.fulfill({path, contentType:"text/javascript"}));
    }
    await storage.goto(origin + "/storage-test");
    await storage.evaluate(async () => (await import("/tests/fixtures/indexeddb.mjs")).checkStorage());
    await storage.close();
    console.log("IndexedDB storage checks passed");
    const page = await browser.newPage({viewport:{width:360,height:700}});
    page.setDefaultTimeout(6000);
    page.on("pageerror", error => console.error(error));
    await page.goto(origin);
    await page.getByText("Synced · 0 / 100").waitFor();
    await page.waitForFunction(async () => !!(await navigator.serviceWorker.getRegistration())?.active);
    await page.waitForFunction(() => !!navigator.serviceWorker.controller);
    await page.context().setOffline(true);
    const note = "Rain 🌧 <b>field</b>";
    await page.fill("textarea", note);
    await page.click("form button");
    await page.getByText(note).waitFor();
    await page.reload();
    await page.getByText(note).waitFor();
    await page.getByText("Offline · saved here").waitFor();
    await page.fill("#search", "FIELD  rain");
    assert.equal(await page.locator("li").count(), 1);
    await page.fill("#search", "rain sun");
    assert.equal(await page.locator("li").count(), 0);
    await page.fill("#search", "");
    await page.context().setOffline(false);
    await page.getByText("Synced · 1 / 100").waitFor();
    await page.click("#sync");
    await page.waitForSelector("#sync:enabled");
    const other = await browser.newPage();
    await other.goto(origin);
    await other.getByText(note).waitFor({timeout:6000});
    assert.deepEqual(await other.locator("li div").allTextContents(), [note]);
    await other.getByRole("button", {name:"Edit", exact:true}).click();
    await other.fill("textarea", "Updated rain");
    await other.click("form button");
    await other.getByText("Updated rain").waitFor();
    await other.click("#sync");
    await other.waitForSelector("#sync:enabled");
    await page.click("#sync");
    await page.getByText("Updated rain").waitFor();
    const [download] = await Promise.all([page.waitForEvent("download"), page.click("#export")]);
    const backup = await download.path();
    assert.deepEqual(JSON.parse(require("node:fs").readFileSync(backup, "utf8")), ["Updated rain"]);
    await page.setInputFiles("#import", {
      name:"invalid.json", mimeType:"application/json", buffer:Buffer.from('["valid",null]')
    });
    await page.getByText("Import failed", {exact:false}).waitFor();
    assert.equal(await page.locator("li").count(), 1);
    page.once("dialog", dialog => dialog.accept());
    await page.getByText("Delete", {exact:true}).click();
    await page.getByText("Deleted here · sync pending").waitFor();
    await page.click("#sync");
    await page.getByText("Synced · 0 / 100").waitFor();
    await other.click("#sync");
    await other.getByText("Synced · 0 / 100").waitFor({timeout:6000});
    assert.equal(await other.locator("li").count(), 0);
    await page.setInputFiles("#import", backup);
    await page.getByText("Imported 1", {exact:false}).waitFor();
    await page.getByText("Updated rain").waitFor();
    assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth), true);
    console.log("Offline reload, reconnect, repeated sync and second profile passed");
  } finally {
    server.kill();
    await browser.close();
  }
})();
