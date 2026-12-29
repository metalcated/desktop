// Draws the set: node scripts/store-images/render.mjs <folder> [part of a file's name]
// STORE_SHOTS=<folder> has the app's screens; STORE_NAME and STORE_TAGLINE change the words.
import path from 'node:path';
import { statSync, readFileSync } from 'node:fs';
import { draw } from './draw.mjs';
import { SET } from './set.mjs';

const [out, only = ''] = process.argv.slice(2);
if (!out) { console.error('usage: render.mjs <folder> [part of a name]'); process.exit(2); }
const jobs = SET.filter((j) => j.file.includes(only)).map((j) => ({ ...j, file: path.join(out, j.file) }));
await draw(jobs);
// What the stores check when a picture goes up: its exact size, no alpha channel, its weight.
let wrong = 0;
for (const j of jobs) {
  const png = readFileSync(j.file), w = png.readUInt32BE(16), h = png.readUInt32BE(20), alpha = png[25] & 4, size = statSync(j.file).size;
  const bad = [w !== j.w || h !== j.h ? `is ${w}x${h}, not ${j.w}x${j.h}` : '', alpha ? 'has an alpha channel' : '', size > (j.max ?? 8 * 1024 * 1024) ? `is ${size} bytes` : ''].filter(Boolean);
  if (bad.length) { wrong++; console.error(`${j.file}: ${bad.join(', ')}`); }
}
console.log(`${jobs.length} pictures, ${wrong} wrong`);
process.exit(wrong ? 1 : 0);
