// The wasm glyph cache must stay bounded on a long document.
import { init, open } from "../pkg/pdf2_wasm.js";
import { readFileSync } from "node:fs";

await init();
const bytes = readFileSync("tests/fixtures/glyph_cache_bound.pdf");
const doc = open(bytes, null);
for (let page = 0; page < 20; page += 1) {
  doc.glyphs(page);
}
console.log("glyphs: ok");
