// Run from the repo root with Playwright and Chrome installed.
const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch({channel:'chrome'});
  try {
    const p = await b.newPage({viewport:{width:1400,height:1050},reducedMotion:'reduce'});
    p.setDefaultTimeout(8000);
    for (const [id,route] of ['','playground','showcase','roadmap'].entries()) {
      await p.goto('https://ubi-lang.vercel.app/'+(route?route+'.html':''));
      await p.waitForSelector('body:not([inert]) #theme[title]');
      await p.evaluate(()=>document.fonts.ready);
      const night = id===1 || id===3;
      if(Boolean(await p.locator('html.night').count())!==night)await p.locator('#theme').click();
      await p.waitForFunction(n=>document.documentElement.classList.contains('night')===n,night);
      if(id===1)await p.getByText('Add a star',{exact:true}).waitFor();
      if(id===2)await p.getByText('Passport',{exact:true}).waitFor();
      if(id===3)await p.locator('summary').first().click();
      await p.evaluate(()=>window.scrollTo(0,0));
      await p.mouse.move(1,1);
      await p.waitForTimeout(1000);
      await p.screenshot({path:__dirname+'/gallery/'+(id+1)+'-'+(route||'website')+'.png'});
    }
  } finally {await b.close()}
})().catch(e=>{console.error(e.message);process.exitCode=1});
