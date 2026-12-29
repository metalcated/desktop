// Draws pages into PNGs of the exact size asked, without an alpha channel.
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');

/** @param jobs [{file, w, h, html}] */
export async function draw(jobs, workers = 4) {
  for (const j of jobs) if (/gradient|box-shadow|drop-shadow|blur\(/i.test(j.html.replace(/base64,[^"')]*/g, ''))) throw new Error(`${j.file}: only flat colours, no gradient or shadow`);
  const browser = await chromium.launch();
  const queue = [...jobs];
  await Promise.all(Array.from({ length: Math.min(workers, jobs.length) }, async () => {
    const tab = await (await browser.newContext({ deviceScaleFactor: 1 })).newPage();
    for (let j = queue.shift(); j; j = queue.shift()) {
      await tab.setViewportSize({ width: j.w, height: j.h });
      await tab.setContent(j.html, { waitUntil: 'load' });
      await tab.evaluate(async () => { await document.fonts.ready; await Promise.all([...document.images].map((i) => i.decode())); });
      mkdirSync(path.dirname(j.file), { recursive: true });
      await tab.screenshot({ path: j.file, clip: { x: 0, y: 0, width: j.w, height: j.h } });
    }
  }));
  await browser.close();
}
