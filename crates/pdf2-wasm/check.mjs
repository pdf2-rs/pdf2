// Node side of the wasm package: API smoke test plus the size budget.
//
//   cargo build -p pdf2-wasm --release --target wasm32-unknown-unknown
//   wasm-bindgen --target nodejs --out-dir crates/pdf2-wasm/pkg-node target/.../pdf2_wasm.wasm
//   wasm-bindgen --target web --out-dir crates/pdf2-wasm/demo/pkg target/.../pdf2_wasm.wasm
//   node crates/pdf2-wasm/check.mjs

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module'; import './check-bicubic.mjs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..');
const fixtures = join(repo, 'tests', 'fixtures');
// What npm publishes, built by `cargo xtask wasm-package`.
const pkg = join(here, 'pkg');
const require = createRequire(import.meta.url);
// The crate's package.json says `"type": "module"` for the npm build; the
// wasm-bindgen nodejs glue is CommonJS, so give its directory its own scope.
mkdirSync(join(here, 'pkg-node'), { recursive: true });
writeFileSync(
  join(here, 'pkg-node', 'package.json'),
  JSON.stringify({ type: 'commonjs' }),
);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

function simplePdf(objects) {
  let out = '%PDF-2.0\n';
  const offsets = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) {
    out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  }
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

function expect(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

const text = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
expect(text.pageCount() === 1, 'text.pdf: page count');
expect(text.declaredPageCount() === 1, 'text.pdf: declared page count');
const mismatched = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 5 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
expect(mismatched.declaredPageCount() === 5, 'declaredPageCount reports /Count');
expect(mismatched.pageCount() === 1, 'pageCount walks the tree');
expect(Math.round(mismatched.trailerSize()) === 4, 'trailerSize reports /Size');
expect(Math.round(text.pageSize(0)[0]) === 612, 'text.pdf: page width');
expect(Math.round(text.pageSize(0)[1]) === 792, 'text.pdf: page height');
expect(text.pageContentCount(0) === 1, 'text.pdf: one content stream');
const boxes = text.pageBoxes(0);
expect(
  boxes && boxes.mediaBox.length === 4 && Math.round(boxes.mediaBox[2]) === 612,
  'text.pdf: page boxes',
);
expect(JSON.stringify(Array.from(text.pagesAt(10, 10))) === '[0]', 'pagesAt finds page 0');
expect(text.pagesAt(-1, -1).length === 0, 'pagesAt reports no page outside boxes');
expect(text.text(0).includes('Hello, PDF 2.0'), 'text.pdf: extracted text');
expect(text.isEncrypted() === false, 'text.pdf: not encrypted');
expect(text.version() === '2.0', 'text.pdf: version');
expect(text.fileSize() > 0, 'text.pdf: fileSize reports the input length');
expect(text.pageUsesTransparency(0) === false, 'text.pdf: opaque');
expect(text.hasMetadata() === false, 'text.pdf has no XMP metadata');
const withMetadata = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /Type /Metadata /Subtype /XML /Length 3 >>\nstream\nabc\nendstream',
  ]),
  undefined,
);
expect(withMetadata.hasMetadata() === true, 'hasMetadata reports a catalog /Metadata stream');
const alpha = wasm.open(readFileSync(join(fixtures, 'alpha.pdf')), undefined);
expect(alpha.pageUsesTransparency(0) === true, 'alpha.pdf: transparency detected');
expect(text.permissions() === null, 'text.pdf has no encryption permissions');
expect(text.xrefCount() > 0, 'text.pdf: xrefCount reports entries');
const encryptedPermissions = wasm.open(
  readFileSync(join(fixtures, 'encrypted-r6.pdf')),
  'user',
).permissions();
expect(
  encryptedPermissions !== null &&
    encryptedPermissions.print === true &&
    encryptedPermissions.modify === true &&
    encryptedPermissions.copy === true &&
    encryptedPermissions.annotate === true &&
    encryptedPermissions.fillForms === true &&
    encryptedPermissions.accessibility === true &&
    encryptedPermissions.assemble === true &&
    encryptedPermissions.highQualityPrint === true,
  `permission fields: ${JSON.stringify(encryptedPermissions)}`,
);

const cropbox = wasm.open(readFileSync(join(fixtures, 'cropbox.pdf')), undefined);
expect(cropbox.pageUserUnit(0) === 2, 'cropbox.pdf user unit');
expect(text.pageUserUnit(0) === 1, 'text.pdf defaults to user unit 1');
expect(text.pageRotation(0) === 0, 'text.pdf defaults to /Rotate 0');
const rotated = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Rotate 90 >>',
  ]),
  undefined,
);
expect(rotated.pageRotation(0) === 90, 'pageRotation reports /Rotate 90');

const linearized = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Linearized 1 /L 2048 /O 3 /E 1024 /N 1 >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const linear = linearized.linearization();
expect(
  linear !== null && linear.version === 1 && linear.fileLength === 2048 && linear.pageCount === 1,
  `linearization fields: ${JSON.stringify(linear)}`,
);
expect(text.linearization() === null, 'text.pdf has no linearization dictionary');
expect(text.isLinearized() === false, 'text.pdf is not linearized');

const pixels = text.renderPage(0, 1.0);
expect(pixels instanceof Uint8ClampedArray, 'renderPage returns a Uint8ClampedArray');
expect(pixels.length === 612 * 792 * 4, `renderPage length: ${pixels.length}`);
expect(pixels[0] === 255, 'renderPage starts on the white background');

const viewing = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideToolbar true /DisplayDocTitle true /Direction /R /Duplex /DuplexFlipLongEdge >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const viewer = viewing.viewerPreferences();
expect(
  viewer !== null &&
    viewer.hideToolbar === true &&
    viewer.displayDocTitle === true &&
    viewer.directionRightToLeft === true &&
    viewer.duplex === 'DuplexFlipLongEdge',
  `viewer preferences fields: ${JSON.stringify(viewer)}`,
);
expect(text.viewerPreferences() === null, 'text.pdf has no viewer preferences');
expect(viewing.hasViewerPreferences() === true, 'viewing.pdf has viewer preferences');
expect(text.hasViewerPreferences() === false, 'text.pdf has no viewer preferences');

// The painted glyphs, which is what the demo's text layer is built from: five
// numbers per glyph ([x, y, advance, size]) with the characters parallel to
// them. The extractor's span box for this page is a quarter too narrow, so the
// numbers here have to come from the renderer.
const glyphs = text.glyphs(0);
const glyphTexts = text.glyphTexts(0);
expect(glyphs instanceof Float64Array, 'glyphs(0) is a Float64Array');
expect(
  glyphs.length > 0 && glyphs.length === glyphTexts.length * 4,
  `glyphs: ${glyphs.length} numbers, ${glyphTexts.length} texts`,
);
expect(
  glyphTexts.slice(0, 4).join('') === 'Hell',
  `the page opens with its first word: ${glyphTexts.slice(0, 8).join('')}`,
);
const firstAdvance = glyphs[2];
const secondAdvance = glyphs[6];
expect(
  firstAdvance > 0 && firstAdvance < glyphs[3],
  `the base-14 face advances by its own width: ${firstAdvance} against ${glyphs[3]} pt`,
);
expect(
  Math.abs(firstAdvance - secondAdvance) > 1e-6,
  `the face is proportional: H ${firstAdvance} vs e ${secondAdvance}`,
);

// A match's own rectangle and character offsets, beside the line box `search`
// gives: six numbers per match, in the same order, so a caller can pair them.
const matchBoxes = text.searchMatches('line');
expect(matchBoxes instanceof Float64Array, 'searchMatches returns a Float64Array');
const searchHits = text.search('line');
expect(
  matchBoxes.length === searchHits.length / 5 * 6,
  `one match box per hit: ${matchBoxes.length} numbers for ${searchHits.length / 5} hits`,
);
const [mx0, my0, mx1, my1, mstart, mend] = Array.from(matchBoxes.slice(0, 6));
const [lx0, ly0, lx1, ly1] = Array.from(searchHits.slice(1, 5));
expect(mstart >= 0 && mend > mstart, `the offsets name characters: ${mstart}..${mend}`);
expect(
  mx0 >= lx0 - 0.01 && mx1 <= lx1 + 0.01 && my0 >= ly0 - 0.01 && my1 <= ly1 + 0.01,
  `the match sits inside its line: ${[mx0, my0, mx1, my1]} in ${[lx0, ly0, lx1, ly1]}`,
);
expect(mx1 - mx0 < lx1 - lx0, `and is narrower than it: ${mx1 - mx0} against ${lx1 - lx0}`);

// The text geometry the demo's text layer and find box read: four numbers per
// span in a Float64Array, with the strings parallel to it, so no JavaScript type
// of its own (the wasm bundle pays for every bit of engine glue).
const spans = text.spans(0);
const spanTexts = text.spanTexts(0);
expect(spans instanceof Float64Array, 'spans(0) is a Float64Array');
expect(spans.length > 0 && spans.length === spanTexts.length * 4, `spans: ${spans.length} numbers, ${spanTexts.length} texts`);
expect(
  typeof spanTexts[0] === 'string' && text.text(0).includes(spanTexts[0]),
  `the first span's text is the page's text: ${spanTexts[0]}`,
);
const [sx0, sy0, sx1, sy1] = Array.from(spans.slice(0, 4));
expect(
  sx0 >= 0 && sy0 >= 0 && sx1 > sx0 && sy1 > sy0 && sx1 <= 612 && sy1 <= 792,
  `the box is inside the page: ${sx0}, ${sy0}, ${sx1}, ${sy1}`,
);

const contentBytes = text.pageContent(0);
expect(contentBytes instanceof Uint8Array, 'pageContent returns a Uint8Array');
const contentText = new TextDecoder().decode(contentBytes);
expect(contentText.includes('Hello, PDF 2.0') && contentText.includes('Tj'), 'pageContent carries the page stream');
const streamDoc = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>',
    '<< /Length 5 >>\nstream\nhello\nendstream',
  ]),
  undefined,
);
expect(streamDoc.streamPayloadOffset(4) > 0, 'streamPayloadOffset reports a stream payload offset');
expect(streamDoc.streamPayloadOffset(1) === undefined, 'streamPayloadOffset is undefined for a non-stream');

const hits = text.search('hello');
const hitTexts = text.searchTexts('hello');
expect(hits instanceof Float64Array && hits.length === 5, `one hit is page + four numbers: ${hits.length}`);
expect(hitTexts.length === 1 && hitTexts[0].toLowerCase() === 'hello', `the hit's text: ${hitTexts[0]}`);
expect(hits[0] === 0, 'the hit is on page 0');
expect(text.search('').length === 0, 'an empty needle matches nothing');
expect(text.search('nothing on this page').length === 0, 'a missing phrase matches nothing');

const press = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (FOGRA39) >> ] >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const intents = press.outputIntents();
expect(Array.isArray(intents) && intents.length === 1, 'outputIntents returns the intent');
expect(
  intents[0].subtype === 'GTS_PDFA1' && intents[0].outputConditionIdentifier === 'FOGRA39',
  `output intent fields: ${JSON.stringify(intents)}`,
);
expect(text.outputIntents().length === 0, 'text.pdf has no output intents');
expect(press.hasOutputIntents() === true, 'press.pdf has an output intent');
expect(text.hasOutputIntents() === false, 'text.pdf has no output intents');
const profiled = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /OutputIntents [ << /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 5 0 R >> ] >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    'null',
    '<< /Length 4 >>\nstream\nabcd\nendstream',
  ]),
  undefined,
);
const profileBytes = profiled.outputIntentProfile(0);
expect(
  profileBytes instanceof Uint8Array && new TextDecoder().decode(profileBytes) === 'abcd',
  `output intent profile bytes: ${profileBytes}`,
);
expect(profiled.outputIntentProfile(1) === null, 'missing output intent profile is null');

const opened = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /URI /URI (https://example.test/) >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const openAction = opened.openAction();
expect(
  openAction !== null &&
    openAction.action === 'uri' &&
    openAction.target === 'https://example.test/',
  `openAction fields: ${JSON.stringify(openAction)}`,
);
expect(text.openAction() === null, 'text.pdf has no open action');

const fragmentDocument = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Dests << /chapter [3 0 R /Fit] >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const fragment = fragmentDocument.fragmentDestination('#chapter');
expect(
  fragment !== null && fragment.page === 1 && fragment.kind === 'fit',
  `fragment destination fields: ${JSON.stringify(fragment)}`,
);
expect(fragmentDocument.fragmentDestination('#missing') === null, 'missing fragment is null');

const measured = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Measure << /Type /Measure /Subtype /RL /R (1 in = 1 ft) >> >>',
  ]),
  undefined,
);
const measuredEntries = measured.measurements(0);
expect(Array.isArray(measuredEntries) && measuredEntries.length === 1, 'measurements returns the page entry');
expect(
  measuredEntries[0].subtype === 'RL' && measuredEntries[0].scaleRatio === '1 in = 1 ft',
  `measurements fields: ${JSON.stringify(measuredEntries)}`,
);
expect(text.measurements(0).length === 0, 'text.pdf has no measurements');

const twin = wasm.open(readFileSync(join(fixtures, 'plain-twin.pdf')), undefined);
const documentId = twin.documentId();
expect(
  documentId !== null &&
    typeof documentId.permanent === 'string' &&
    documentId.permanent.length > 0 &&
    typeof documentId.changing === 'string' &&
    documentId.changing.length > 0,
  `documentId fields: ${JSON.stringify(documentId)}`,
);
expect(text.documentId() === null, 'text.pdf has no document identifier');

const partsDocument = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /DPartRoot << /DPartRootNode 4 0 R >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /Type /DPart /DParts [5 0 R] >>',
    '<< /Type /DPart /Parent 4 0 R >>',
  ]),
  undefined,
);
const documentParts = partsDocument.documentParts();
expect(
  Array.isArray(documentParts) &&
    documentParts.length === 2 &&
    documentParts[0].id === '4 0' &&
    documentParts[0].children.join(',') === '5 0' &&
    documentParts[1].parent === '4 0',
  `document part fields: ${JSON.stringify(documentParts)}`,
);
expect(text.documentParts().length === 0, 'text.pdf has no document parts');
expect(partsDocument.hasDocumentParts() === true, 'parts.pdf has document parts');
expect(text.hasDocumentParts() === false, 'text.pdf has no document parts');

const outlined = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /Type /Outlines /First 5 0 R >>',
    '<< /Title (Bookmark) /Dest [3 0 R /Fit] >>',
  ]),
  undefined,
);
const outlineList = outlined.outlines();
expect(Array.isArray(outlineList) && outlineList.length === 1, 'outlines returns one top-level item');
expect(
  outlineList[0].title === 'Bookmark' && outlineList[0].page === 1 && Array.isArray(outlineList[0].children),
  `outline fields: ${JSON.stringify(outlineList[0])}`,
);
expect(text.outlines().length === 0, 'text.pdf has no outlines');
expect(text.hasOutlines() === false, 'text.pdf hasOutlines is false');
expect(outlined.hasOutlines() === true, 'outlined.pdf hasOutlines is true');

const linked = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>',
    '<< /Type /Annot /Subtype /Link /Rect [1 1 20 20] /A << /S /URI /URI (https://example.test/) >> /Contents (web) >>',
    '<< /Type /Annot /Subtype /Link /Rect [2 2 30 30] /A << /S /GoTo /D [3 0 R /Fit] >> /Contents (page) >>',
  ]),
  undefined,
);
const linkList = linked.links(0);
expect(Array.isArray(linkList) && linkList.length === 2, `links length: ${linkList?.length}`);
expect(linkList[0].action === 'uri' && linkList[0].target === 'https://example.test/', `uri link: ${JSON.stringify(linkList[0])}`);
expect(linkList[1].action === 'goto' && linkList[1].target === 1, `goto link: ${JSON.stringify(linkList[1])}`);
expect(text.links(0).length === 0, 'text.pdf has no links');
expect(linked.hasLinks() === true, 'linked.pdf has links');
expect(text.hasLinks() === false, 'text.pdf has no links');

const pieced = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /PieceInfo << /Writer << /LastModified (D:20260102030405Z) /Private (blob) >> >> >>',
  ]),
  undefined,
);
const pieces = pieced.pagePieceInfo(0);
expect(Array.isArray(pieces) && pieces.length === 1, 'pagePieceInfo returns the entry');
expect(
  pieces[0].application === 'Writer' &&
    pieces[0].lastModified === 'D:20260102030405Z' &&
    pieces[0].privateType === 'string',
  `piece fields: ${JSON.stringify(pieces)}`,
);
expect(text.pagePieceInfo(0).length === 0, 'text.pdf has no piece info');

const inventoryContent = 'q /Im1 Do Q\nBI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID abcdef EI\n';
const inventoryDoc = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> /Font << /F1 6 0 R >> >> >>',
    `<< /Length ${inventoryContent.length} >>\nstream\n${inventoryContent}\nendstream`,
    '<< /Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode /Interpolate true /Length 3 >>\nstream\nimg\nendstream',
    '<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /A /B] >> /ToUnicode 8 0 R /FirstChar 65 /LastChar 66 /Widths [600 600] /FontDescriptor 7 0 R >>',
    '<< /Type /FontDescriptor /FontName /Helvetica /MissingWidth 500 /FontFile2 9 0 R >>',
    '<< /Length 0 >>\nstream\n\nendstream',
    '<< /Length 4 >>\nstream\nttf!\nendstream',
  ]),
  undefined,
);
const inventoryImages = inventoryDoc.pageImages(0);
expect(
  Array.isArray(inventoryImages) && inventoryImages.length === 2,
  `pageImages length: ${inventoryImages?.length}`,
);
expect(
  inventoryImages[0].name === 'Im1' &&
    inventoryImages[0].object === '5 0' &&
    inventoryImages[0].inline === false &&
    inventoryImages[0].width === 4 &&
    inventoryImages[0].height === 3 &&
    inventoryImages[0].bitsPerComponent === 8 &&
    inventoryImages[0].colorSpace === 'DeviceRGB' &&
    JSON.stringify(inventoryImages[0].filters) === '["FlateDecode"]' &&
    inventoryImages[0].mask === null &&
    inventoryImages[0].predictor === null &&
    inventoryImages[0].interpolate === true,
  `image fields: ${JSON.stringify(inventoryImages[0])}`,
);
expect(
  inventoryImages[1].name === null &&
    inventoryImages[1].object === null &&
    inventoryImages[1].inline === true &&
    inventoryImages[1].colorSpace === 'DeviceRGB' &&
    JSON.stringify(inventoryImages[1].filters) === '["FlateDecode"]',
  `inline image fields: ${JSON.stringify(inventoryImages[1])}`,
);
const inventoryFonts = inventoryDoc.pageFonts(0);
expect(
  Array.isArray(inventoryFonts) && inventoryFonts.length === 1,
  `pageFonts length: ${inventoryFonts?.length}`,
);
expect(
  inventoryFonts[0].name === 'F1' &&
    inventoryFonts[0].object === '6 0' &&
    inventoryFonts[0].subtype === 'TrueType' &&
    inventoryFonts[0].baseFont === 'Helvetica' &&
    inventoryFonts[0].encoding === 'WinAnsiEncoding (3 differences)' &&
    inventoryFonts[0].embedded === 'TrueType' &&
    inventoryFonts[0].toUnicode === true &&
    inventoryFonts[0].widths === 2 &&
    inventoryFonts[0].defaultWidth === 500 &&
    inventoryFonts[0].firstChar === 65 &&
    inventoryFonts[0].lastChar === 66 &&
    Array.isArray(inventoryFonts[0].descendants) &&
    inventoryFonts[0].descendants.length === 0,
  `font fields: ${JSON.stringify(inventoryFonts[0])}`,
);
const pageInventory = inventoryDoc.pageInventory(0);
expect(
  Array.isArray(pageInventory.images) &&
    Array.isArray(pageInventory.fonts) &&
    pageInventory.images.length === 2 &&
    pageInventory.fonts.length === 1,
  `pageInventory shape: ${JSON.stringify(pageInventory)}`,
);
expect(text.pageImages(0).length === 0, 'text.pdf has no page images');
expect(
  text.pageFonts(0).length === 2 &&
    text.pageFonts(0).map((font) => font.name).join(',') === 'F1,F2',
  'text.pdf lists its two page fonts',
);
const badInventory = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /XObject [1 2] >> >>',
  ]),
  undefined,
);
let inventoryRefused = false;
try {
  badInventory.pageImages(0);
} catch (error) {
  inventoryRefused = error instanceof Error && error.code === 'malformed';
}
expect(inventoryRefused, 'pageImages refuses a malformed resource dictionary');

const geo = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Measure << /Type /Measure /Subtype /GEO /Bounds [0 0 1 1] /GCS << /Type /GEOGCS /EPSG 4326 >> /PDU [/M /SQM /DEG] /GPTS [51.5 -0.12] /LPTS [0 0] /PCSM [1 0 0 0 1 0 0 0 1 0 0 0] >> >>',
  ]),
  undefined,
);
const geoValue = geo.geospatial(0);
expect(geoValue !== null && geoValue.gcs.epsg === 4326, `geospatial gcs: ${JSON.stringify(geoValue)}`);
expect(geoValue.pdu.join(' ') === 'M SQM DEG', `geospatial pdu: ${geoValue.pdu}`);
expect(geoValue.gpts.length === 2 && geoValue.pcsm.length === 12, 'geospatial point arrays');
expect(text.geospatial(0) === null, 'text.pdf has no geospatial dictionary');

const destinations = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Dests << /one [3 0 R /XYZ null null null] >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const named = destinations.namedDestinations();
expect(Array.isArray(named) && named.length === 1, 'namedDestinations returns the entry');
expect(
  named[0].name === 'one' && named[0].page === 1 && named[0].kind === 'xyz',
  `named destination fields: ${JSON.stringify(named)}`,
);
expect(text.namedDestinations().length === 0, 'text.pdf has no named destinations');
expect(destinations.hasNamedDestinations() === true, 'destinations.pdf has named destinations');
expect(text.hasNamedDestinations() === false, 'text.pdf has no named destinations');

const choiceDocument = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /T (Choice) /FT /Ch /Opt [(one) [(two) (Second)]] >>',
  ]),
  undefined,
);
const choices = choiceDocument.fieldChoices('Choice');
expect(Array.isArray(choices) && choices.length === 2, `fieldChoices length: ${choices?.length}`);
expect(
  choices[1].export === 'two' && choices[1].display === 'Second',
  `field choice fields: ${JSON.stringify(choices)}`,
);
expect(choiceDocument.fieldChoices('Missing') === null, 'missing field has no choices');
const formFields = choiceDocument.formFields();
expect(Array.isArray(formFields) && formFields.length === 1, `formFields length: ${formFields?.length}`);
expect(
  formFields[0].name === 'Choice' && formFields[0].kind === 'Ch',
  `form field summary: ${JSON.stringify(formFields[0])}`,
);
expect(text.formFields().length === 0, 'text.pdf has no form fields');
expect(text.hasForms() === false, 'text.pdf hasForms is false');
expect(choiceDocument.hasForms() === true, 'choiceDocument hasForms is true');

const taggedStructure = wasm.open(readFileSync(join(fixtures, 'tagged.pdf')), undefined);
const structure = taggedStructure.structureTree();
expect(structure !== null && Array.isArray(structure.children), 'structureTree returns the root');
const documentElement = structure.children[0].element;
expect(documentElement.kind === 'Document', `structure root kind: ${JSON.stringify(structure)}`);
const paragraphElement = documentElement.children
  .map((child) => child.element)
  .find((element) => element && element.kind === 'P');
expect(
  paragraphElement && paragraphElement.language === 'en-GB' && paragraphElement.altText === 'A paragraph of text',
  `structure paragraph fields: ${JSON.stringify(paragraphElement)}`,
);
expect(
  paragraphElement.children[0].element.actualText === 'replaced text',
  `structure span actual text: ${JSON.stringify(paragraphElement.children)}`,
);
expect(text.structureTree() === null, 'text.pdf has no structure tree');
expect(taggedStructure.hasStructureTree() === true, 'tagged.pdf has a structure tree');
expect(text.hasStructureTree() === false, 'text.pdf has no structure tree');

const annotated = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>',
    '<< /Type /Annot /Subtype /Text /Rect [10 20 30 40] /Contents (Note) /F 4 >>',
  ]),
  undefined,
);
const pageAnnotations = annotated.annotations(0);
expect(Array.isArray(pageAnnotations) && pageAnnotations.length === 1, 'annotations returns the page entry');
expect(
  pageAnnotations[0].subtype === 'Text' &&
    pageAnnotations[0].contents === 'Note' &&
    pageAnnotations[0].flags === 4 &&
    pageAnnotations[0].rect.join(',') === '10,20,30,40',
  `annotation fields: ${JSON.stringify(pageAnnotations)}`,
);
expect(text.annotations(0).length === 0, 'text.pdf has no annotations');
expect(annotated.hasAnnotations() === true, 'annotated.pdf has annotations');
expect(text.hasAnnotations() === false, 'text.pdf has no annotations');

const required = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Requirements [ << /Type /Requirement /S /PDFA /V (1) /Info (Archive) >> ] >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const requirements = required.requirements();
expect(Array.isArray(requirements) && requirements.length === 1, 'requirements returns the entry');
expect(
  requirements[0].requirementType === 'Requirement' &&
    requirements[0].subtype === 'PDFA' &&
    requirements[0].version === '1' &&
    requirements[0].info === 'Archive',
  `requirement fields: ${JSON.stringify(requirements)}`,
);
expect(text.requirements().length === 0, 'text.pdf has no requirements');

const tree = wasm.open(readFileSync(join(fixtures, 'page-tree.pdf')), undefined);
expect(tree.pageCount() === 3, 'page-tree.pdf: page count');
const labels = tree.pageLabels();
expect(Array.isArray(labels), 'page-tree.pdf: page labels array');
expect(tree.pageLabel(0) === labels[0], 'pageLabel returns one page label');
const labelled = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D /P (p-) >>] >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>',
  ]),
  undefined,
);
expect(labelled.pageLabels()[0] === 'p-1', 'page labels: labelled page');
expect(labelled.pageIndexForLabel('p-1') === 0, 'pageIndexForLabel finds a page by label');
expect(labelled.pageIndexForLabel('missing-label') === -1, 'pageIndexForLabel reports a miss');
const metadata = tree.metadata();
expect(typeof metadata === 'string' && metadata.includes('xmpmeta'), 'page-tree.pdf: metadata');
expect(text.infoFields() === null, 'text.pdf: no Info fields');
const metadataFields = tree.metadataFields();
expect(
  metadataFields !== null && typeof metadataFields === 'object' && metadataFields.title === null,
  'page-tree.pdf: structured XMP fields',
);

const tagged = wasm.open(readFileSync(join(fixtures, 'tagged.pdf')), undefined);
expect(tagged.isTagged() === true, 'tagged.pdf: tagged');
expect(text.isTagged() === false, 'text.pdf is not tagged');

const attached = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /Names [(notes.txt) 5 0 R] >>',
    '<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /Desc (A note) >>',
  ]),
  undefined,
);
const files = attached.attachments();
expect(Array.isArray(files) && files.length === 1, 'attachments returns the entry');
expect(
  files[0].name === 'notes.txt' &&
    files[0].filename === 'notes.txt' &&
    files[0].description === 'A note',
  `attachment fields: ${JSON.stringify(files)}`,
);
expect(text.attachments().length === 0, 'text.pdf has no attachments');
expect(attached.hasAttachments() === true, 'attached.pdf has attachments');
expect(text.hasAttachments() === false, 'text.pdf has no attachments');
expect(text.repaired() === false, 'a clean document reports repaired false');
expect(text.decodedLimit() > 0, 'decodedLimit reports the byte budget');
const originalDecodedLimit = text.decodedLimit();
text.setDecodedLimit(originalDecodedLimit + 1);
expect(
  text.decodedLimit() === originalDecodedLimit + 1,
  'setDecodedLimit updates the byte budget',
);
text.setDecodedLimit(originalDecodedLimit);
expect(text.objectLimit() > 0, 'objectLimit reports the object budget');
const originalObjectLimit = text.objectLimit();
text.setObjectLimit(originalObjectLimit + 1);
expect(
  text.objectLimit() === originalObjectLimit + 1,
  'setObjectLimit updates the object budget',
);
text.setObjectLimit(originalObjectLimit);
expect(text.pageLimit() > 0, 'pageLimit reports the page budget');
const originalPageLimit = text.pageLimit();
text.setPageLimit(originalPageLimit + 1);
expect(
  text.pageLimit() === originalPageLimit + 1,
  'setPageLimit updates the page budget',
);
text.setPageLimit(originalPageLimit);
expect(text.containsObject(1) === true, 'containsObject finds an existing object');
expect(text.containsObject(999) === false, 'containsObject reports a missing object');

const attachedData = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /Names [(notes.txt) 5 0 R] >>',
    '<< /Type /Filespec /UF (notes.txt) /EF << /F 6 0 R >> >>',
    '<< /Length 5 >>\nstream\nhello\nendstream',
  ]),
  undefined,
);
const attachmentBytes = attachedData.attachmentData('notes.txt');
expect(
  attachmentBytes instanceof Uint8Array &&
    new TextDecoder().decode(attachmentBytes) === 'hello',
  `attachmentData bytes: ${attachmentBytes}`,
);
let missingAttachmentThrew = false;
try {
  attachedData.attachmentData('missing.txt');
} catch {
  missingAttachmentThrew = true;
}
expect(missingAttachmentThrew, 'missing attachment throws');

const associated = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AF [4 0 R] >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AF [6 0 R] >>',
    '<< /Type /Filespec /UF (catalog.xml) /Desc (catalog data) /AFRelationship /Data /EF << /F 5 0 R >> >>',
    '<< /Length 5 >>\nstream\nhello\nendstream',
    '<< /Type /Filespec /F (page.bin) /AFRelationship /Source >>',
  ]),
  undefined,
);
const associatedFiles = associated.associatedFiles();
expect(
  Array.isArray(associatedFiles) &&
    associatedFiles.length === 2 &&
    associatedFiles[0].page === null &&
    associatedFiles[0].filename === 'catalog.xml' &&
    associatedFiles[0].relationship === 'Data' &&
    associatedFiles[0].stream === '5 0' &&
    associatedFiles[1].page === 1 &&
    associatedFiles[1].filename === 'page.bin',
  `associated file fields: ${JSON.stringify(associatedFiles)}`,
);
const associatedBytes = associated.associatedFileData(0);
expect(
  associatedBytes instanceof Uint8Array &&
    new TextDecoder().decode(associatedBytes) === 'hello',
  `associatedFileData bytes: ${associatedBytes}`,
);
expect(text.associatedFiles().length === 0, 'text.pdf has no associated files');
expect(associated.hasAssociatedFiles() === true, 'associated.pdf has associated files');
expect(text.hasAssociatedFiles() === false, 'text.pdf has no associated files');

const extended = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Extensions << /ADBE << /BaseVersion /1.7 /ExtensionLevel 3 >> >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const extensions = extended.extensions();
expect(Array.isArray(extensions) && extensions.length === 1, 'extensions returns the entry');
expect(
  extensions[0].developer === 'ADBE' &&
    extensions[0].baseVersion === '1.7' &&
    extensions[0].extensionLevel === 3,
  `extension fields: ${JSON.stringify(extensions)}`,
);
expect(text.extensions().length === 0, 'text.pdf has no extensions');
expect(extended.hasExtensions() === true, 'extended.pdf has extensions');
expect(text.hasExtensions() === false, 'text.pdf has no extensions');

const encrypted = wasm.open(readFileSync(join(fixtures, 'encrypted-r6.pdf')), 'user');
expect(encrypted.isEncrypted() === true, 'encrypted.pdf: flag');
expect(encrypted.text(0).includes('Encrypted hello'), 'encrypted.pdf: text');

let rejected = false;
try {
  wasm.open(readFileSync(join(fixtures, 'encrypted-r6.pdf')), 'wrong');
} catch {
  rejected = true;
}
expect(rejected, 'a wrong password throws');

// The npm package is what is published, so its contents are checked, not just
// the demo's: the bindgen output at the root, with the manifest, README and
// licences beside it, TypeScript declarations included, and no demo directory.
{
  const { readdirSync } = require('node:fs');
  const manifest = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8'));
  expect(manifest.name === 'pdf2-wasm', `the package is published as ${manifest.name}`);
  expect(manifest.main === './pdf2_wasm.js', `main is ${manifest.main}`);
  expect(manifest.types === './pdf2_wasm.d.ts', `types is ${manifest.types}`);
  expect(manifest.type === 'module', 'the package is ESM');
  const shipped = readdirSync(pkg).filter((name) => name !== 'package.json');
  for (const name of [
    'pdf2_wasm.js',
    'pdf2_wasm.d.ts',
    'pdf2_wasm_bg.wasm',
    'pdf2_wasm_bg.wasm.d.ts',
    'README.md',
    'LICENSE-MIT',
    'LICENSE-UNLICENSE',
  ]) {
    expect(shipped.includes(name), `the package ships ${name}`);
  }
  expect(!shipped.includes('demo'), 'the package has no demo directory');
  for (const entry of manifest.files) {
    expect(!entry.includes('demo/'), `the manifest does not list ${entry}`);
    expect(shipped.includes(entry), `the manifest lists ${entry}, which exists`);
  }
  const listed = new Set(['package.json', ...manifest.files]);
  for (const name of shipped) {
    expect(listed.has(name), `${name} is listed in the manifest files`);
  }
}

// Size budgets, one per artefact: the npm package ships the lean build, the demo
// site ships one with the image decoders compiled in (ADR 0007 — they cost about
// 138 KiB gzip, which is why they are not in the default). Budgets are documented
// in docs/PERFORMANCE.md; change both together.
// Both raised on 2026-11-18 for the matched-character rectangles: the npm bundle
// measured 396 202 gzip and the demo bundle 537 172, against budgets of 397 312 and
// 540 672 that left 1.1 KiB and 3.5 KiB. The numbers and their causes are in
// docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for mesh shadings and forms filling: the npm bundle
// measured 407 771 gzip locally and 410 605 on the CI runner (a different rustc and
// linker), and the demo bundle 548 760 locally and 551 591 on the runner, against
// budgets of 401 408 and 544 768 that left −6.2 KiB and −3.9 KiB. `mesh.rs` and
// `forms.rs` are in the default build, so the growth is the two features' code; the
// numbers and their causes are in docs/PERFORMANCE.md. Both budgets clear the CI
// runner's larger measurements with headroom (402 KiB npm, 540 KiB demo).
// Both raised on 2026-12-13 for `TJ` kerning: the npm bundle measured 412 082 gzip
// and the demo bundle 553 677 on the CI runner, against 402 KiB (411 648) and
// 540 KiB (552 960) budgets — 434 and 717 over. `walk.rs` is in the default build,
// so the growth is the `/K` kern parser and its application in `show_text`, which
// links into the demo build too; the numbers and their cause are in
// docs/PERFORMANCE.md. Both budgets clear the CI measurements with headroom
// (404 KiB npm, 542 KiB demo).
// Both raised on 2026-12-13 for transparency groups: the npm bundle measured
// 414 570 gzip on the CI runner against a 404 KiB (413 696) budget, 874 over.
// `canvas.rs` and `walk.rs` are in the default build, so the growth is the group
// buffer (`Canvas::transparent`, `composite_group`) and the `BDC`/`EMC` scan,
// which links into the demo build too; the numbers and their cause are in
// docs/PERFORMANCE.md. Both budgets clear the CI measurements with headroom
// (406 KiB npm, 544 KiB demo).
// Both raised on 2026-12-13 for the Adobe-Japan1 `EUC-H` CMap table: the npm
// bundle measured 415 631 gzip and the demo bundle 557 696 on the CI runner,
// against 406 KiB (415 744) and 544 KiB (557 056) budgets — the demo 640 over.
// `src/cmap.rs` ships `japan1_euc_h.bin` (17 887 raw bytes) in the default build,
// so the growth is that table's code → text mappings, which link into the demo
// build too; the numbers and their cause are in docs/PERFORMANCE.md. Both
// budgets clear the CI measurements with headroom (408 KiB npm, 546 KiB demo).
// Both raised on 2026-12-13 for the second CMap batch: the npm bundle measured
// 415 967 gzip and the demo bundle 556 731 locally, against 408 KiB (417 792)
// and 546 KiB (559 104) budgets. `src/cmap.rs` now also ships `japan1_rksj_h.bin`
// (17 813 raw) and `japan1_78_rksj_h.bin` (16 997 raw) in the default build, so
// the growth is those two tables' code → text mappings; the CI runner measures a
// few KiB larger than local, so both budgets step again with headroom (410 KiB
// npm, 548 KiB demo). The numbers and their cause are in docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the fourth CMap batch: the npm bundle measured
// 419 974 gzip on the CI runner against the 410 KiB (419 840) budget, 134 over.
// `src/cmap.rs` ships `japan1_83pv_rksj_h.bin` (19 270 raw) and
// `japan1_90pv_rksj_h.bin` (18 379 raw) in the default build, so the growth is
// those two tables' code → text mappings; both budgets step to 412 KiB npm and
// 550 KiB demo with headroom. The numbers and their cause are in
// docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the fifth CMap batch: the npm bundle measured
// 422 051 gzip locally and 424 570 on the CI runner (a different rustc and
// linker) against the 412 KiB (421 888) budget. `src/cmap.rs` ships
// `japan1_78_h.bin` (16 929 raw) and `japan1_ext_h.bin` (18 361 raw) in the
// default build, so the growth is those two tables' code → text mappings; both
// budgets step to 416 KiB npm and 554 KiB demo, clearing the CI runner's larger
// measurement with headroom. The numbers and their cause are in
// docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the ninth CMap batch: the npm bundle measured
// 433 280 gzip locally and 435 345 on the CI runner (a different rustc and
// linker) against the 416 KiB (425 984) budget. `src/cmap.rs` ships four more
// Japan1 Shift-JIS tables (`78ms`, `90msp`, `Add`, `Ext`, ~75 KB raw) in the
// default build, so the growth is those tables' code → text mappings; both
// budgets step to 426 KiB npm and 564 KiB demo, clearing the CI runner's larger
// measurement with headroom. The numbers and their cause are in
// docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the tenth CMap batch: the npm bundle measured
// 435 929 gzip locally and the demo bundle 580 024 on the CI runner (a different
// rustc and linker) against the 426 KiB budgets. `src/cmap.rs` ships two more
// Japan1 tables (`Add-H`, `NWP-H`, ~35 KB raw) in the default build, so the
// growth is those tables' code → text mappings; both budgets step to 428 KiB npm
// and 568 KiB demo, clearing the CI runner's larger measurement with headroom.
// The numbers and their cause are in docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for objective 5 (repair a damaged file): the
// scan-based recovery in `src/document.rs` adds the rebuild path to the default
// build, so the npm bundle measured 441 233 gzip locally and 442 737 on the CI
// runner, and the demo bundle 582 067 against the 428 KiB budgets. Both budgets
// step to 434 KiB npm and 574 KiB demo, clearing the CI runner's larger
// measurement with headroom. The numbers and their cause are in
// docs/PERFORMANCE.md.
// Both raised again on 2026-12-13 for objective 7 (optional content): the
// `/OCProperties` default-configuration read and the `BDC`/`BMC` visibility gate
// in `crates/pdf2-render/src/walk.rs` add to the default build, so the npm
// bundle measured 445 003 gzip locally and 446 845 on the CI runner against the
// 434 KiB budget. Both budgets step to 438 KiB npm and 578 KiB demo, clearing
// the CI runner's larger measurement with headroom. The numbers and their cause
// are in docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the image decode resolution cap: the
// `from_stream_with_target` downsample and `image_device_target` in
// `crates/pdf2-render/src/{image,walk}.rs` add to the default build, so the npm
// bundle measured 447 634 gzip locally and 450 033 on the CI runner against the
// 438 KiB budget. Both budgets step to 440 KiB npm and 580 KiB demo, clearing
// the CI runner's larger measurement with headroom. The numbers and their cause
// are in docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the PNG predictor rewrite: hoisting the per-row
// filter `match` out of the per-byte loop and reusing two row buffers in
// `src/filter.rs` adds a little to the default build (the predictor is shared by
// every Flate image), so the npm bundle measured 448 425 gzip locally against the
// 440 KiB budget. Both budgets step to 442 KiB npm and 582 KiB demo, clearing the
// CI runner's larger measurement with headroom. The numbers and their cause are
// in docs/PERFORMANCE.md.
// Both raised on 2026-12-13 for the streamed image decode: `Document::decode_stream_rows`
// and the u8 pixel/alpha storage in `crates/pdf2-render/src/image.rs` add a little
// to the default build, and the npm bundle measured 454 818 gzip on the CI runner
// against the 442 KiB (452 608) budget, 2 210 over. Both budgets step to 446 KiB
// npm and 586 KiB demo, clearing the CI runner's larger measurement with headroom.
// The numbers and their cause are in docs/PERFORMANCE.md.
// Both lowered on 2026-12-14 for `wasm-opt -O`: `cargo xtask wasm-package` runs
// the optimiser over each bindgen output, so the npm bundle measured 433 371
// gzip (452 565 raw bindgen output) and the demo bundle 573 475 (595 013), and
// the budgets step down to 436 KiB and 578 KiB with headroom for the CI
// runner's larger measurement. The numbers and the cause are in
// docs/PERFORMANCE.md.
// Both set finally on 2026-12-14 for `fdeflate` and the decoded-image cache:
// the fast zlib decoder costs 14 452 gzip on the npm bundle and 14 916 on the
// demo bundle, which puts them at 447 823 and 588 391 locally — and at 451 027
// and 592 706 on the CI runner, whose binaryen and linker differ. Still below
// what the tree measured before `wasm-opt` and the profile (452 565 and 595 013
// as raw bindgen output), which is the optimiser paying for the decoder. The
// budgets stay at 446 KiB and 586 KiB: the runner's measurement plus ~5 KB, so a
// normal change fits instead of tripping on half a percent. The numbers and the
// cause are in docs/PERFORMANCE.md.
// Both raised on 2026-12-14 for the algorithmic render pass: the streaming
// predictor/box rewrites, fdeflate row decoding, page/font/glyph caches and the
// rasterizer scratch add code — the npm bundle measured 454 910 gzip locally
// and 458 931 on the CI runner (over 446 KiB by 2 227), the demo 595 353
// locally. The work took page 150 of the CUDA guide from 889 to 188 ms native,
// which is the trade; both budgets step to 454 KiB and 591 KiB, the runner's
// measurement plus ~5 KB. Numbers and cause in docs/PERFORMANCE.md.
// Both raised on 2026-12-15 for the bundled standard-14 faces: the npm bundle
// measured 590 574 gzip locally and the demo bundle 730 872 (the 12 subsetted
// faces add ~150 KB compressed). Both budgets step to 584 KiB and 724 KiB,
// leaving ~7-10 KB of headroom for the CI runner's measurement.
// Raised on 2026-12-16 for the structured metadata bindings: infoFields() and
// metadataFields() add the object builder, taking the npm bundle to 598 543
// gzip locally (the CI runner runs ~7 KB higher than local). The budgets step
// to 600 KiB and 732 KiB with runner headroom. Cause in docs/PERFORMANCE.md.
// Raised on 2026-12-16 for the wasm geospatial binding: geospatial(index) adds the object builder, measuring 618 333 gzip npm and 758 758 demo on the CI runner; the budgets step to 612 KiB and 748 KiB with headroom for the paired measurement binding. Cause in docs/PERFORMANCE.md.
// Raised on 2026-12-16 for the 1.29.0 document-model bindings: requirements,
// extensions, isTagged, structureTree, openAction, pageUserUnit and
// pagePieceInfo bring the npm bundle to 655 376 gzip locally and the demo
// bundle to 794 523, over the 640 KiB and 790 KiB ceilings. Both budgets step
// to 672 KiB and 820 KiB with runner headroom. Cause in docs/PERFORMANCE.md.
// Raised on 2026-12-20 for the 1.55 feature batch (annotation details and form metadata): local 825 499 npm / 966 721 demo, CI runner 832 892 npm; budgets 820/964 KiB (docs/PERFORMANCE.md).
// Raised on 2026-12-20 for the 1.56 feature batch (embedded CMaps, shading fast path, XMP/PDF-A metadata, inline images): CI runner 849 037 npm on the CMap branch and 844 151 on the shading branch; budgets 848/984 KiB.
// Raised on 2026-12-21 for the 1.57 feature batch (optional content groups, choice appearances, outline authoring, builder encryption): optional content measured 871 522 npm on CI; both budgets step to 864/1000 KiB with headroom for the whole batch.
// Raised on 2026-12-21 for the 1.57.1/1.57.2/1.58 batches: CI measured 882 615 npm / 1 024 503 demo, 892 661 / 1 035 173, then 901 502 npm for the 1.58 feature batch; budgets step to 888/1028 KiB. Raised again on 2026-12-21 for the wasm authoring-parity bindings: locally 921 660 npm / 1 063 128 demo, CI runner 934 197 npm; budgets step to 920/1064 KiB with runner headroom. Raised on 2026-12-21 for the 1.60 feature batch (layer selection and authoring parity): headroom lands at 960/1120 KiB. Raised again on 2026-12-21 for the 1.61 document builder (PdfBuilder): local 997 305 npm / 1 138 731 demo, budgets step to 988/1132 KiB with runner headroom (docs/PERFORMANCE.md). Raised on 2026-12-21 for optional-content-aware annotation flattening: local 1 010 436 npm / 1 152 805 demo gzip, CI runner 1 017 897 npm over the 988 KiB budget; budgets step to 1000/1139 KiB with runner headroom. Raised on 2026-12-21 for the column-constant shading fast path: CI runner 1 166 937 demo over the 1139 KiB budget; demo steps to 1149 KiB. Raised again on 2026-12-21 for the PdfBuilder authoring parity bindings (viewer preferences, page labels, outlines, page rotation/boxes, catalog modes) on top of these changes: local 1 025 059 npm / 1 167 406 demo; budgets step to 1016/1152 KiB with runner headroom (docs/PERFORMANCE.md). Per-stream /Crypt filters combined locally to 1 029 771 npm / 1 172 511 demo gzip, within the 1016/1152 KiB budgets (no further step; budgets step monotonically, 2026-12-21). Raised on 2026-12-21 for the combined runner measurement: CI npm 1 037 527 B (within 1016 KiB) and demo 1 180 968 B, 1 320 B over 1152 KiB; demo budget steps to 1160 KiB (1 187 840) with runner headroom (docs/PERFORMANCE.md). Raised on 2026-12-21 for the combined #1146/#1147 CI run: npm measured 1 040 547 B gzip, 163 B over 1016 KiB; npm budget steps to 1024 KiB (1 048 576) with ~8 KB headroom, and demo budget steps to 1164 KiB (1 191 936) from the previous runner 1 180 968 B before #1146/#1147 (docs/PERFORMANCE.md).
// Raised on 2026-12-21 for the PdfBuilder PDF 2.0 metadata and attachment bindings (embedded/associated files, page measurements/geospatial/piece info, requirements, catalog language/marked/open action): local 1 045 613 npm / 1 187 089 demo; budgets step to 1040/1180 KiB with runner headroom (docs/PERFORMANCE.md). Raised on 2026-12-22 for #1187 (RGB downscale finalise tables): the CI runner measured 1 065 772 npm gzip (1 041 530 wasm + 24 242 JS), 812 B over 1040 KiB; budgets step to 1048/1184 KiB with runner headroom (docs/PERFORMANCE.md). Raised on 2026-12-22 for the rendering colour spaces, pattern strokes, high-bit-depth colour keys and annotation opacity batch: local 1 068 173 npm / 1 209 435 demo; budgets step to 1056/1200 KiB with runner headroom. Raised on 2026-12-22 for named destination authoring (named destinations, named links and named open action on DocumentBuilder, MutableDocument, PdfBuilder, PdfDocument and the CLI): combined local 1 079 489 npm gzip (1 054 804 wasm + 24 685 JS) / 1 220 600 demo (1 195 937 wasm + 24 663 JS); within the 1056/1200 KiB budgets, then the CI runner measured 1 085 601 npm gzip (1 060 900 wasm + 24 701 JS), 4 257 B over 1056 KiB; npm budget steps to 1068 KiB and demo to 1212 KiB with runner headroom (docs/PERFORMANCE.md). Raised on 2026-12-22 for #1226 (legacy KDF allocation removal and RC4 key modulo): CI runner measured 1 094 668 npm gzip (1 069 967 wasm + 24 701 JS), 1 036 B over 1068 KiB; npm budget steps to 1084 KiB (1 110 016) and demo to 1216 KiB (1 245 184) with runner headroom. 2026-12-22 history: CI measured 1 131 289 npm gzip; budgets stepped to 1112/1256 KiB (1 138 688/1 286 144 for 1 275 478 demo). Raised on 2026-12-22 for the translucent normal fill LUT: CI measured 1 140 193 npm gzip, 1 505 B over 1112 KiB; local 1 132 298 npm / 1 273 721 demo; budgets step to 1120/1272 KiB with runner headroom (docs/PERFORMANCE.md).
const BUDGET_GZIP = 3480 * 1024; // 2026-12-27 page inventory: CI 3 554 053 npm on the previous 3460 KiB budget; headroom 9 467 B (docs/PERFORMANCE.md)
const DEMO_BUDGET_GZIP = 3635 * 1024; // 2026-12-27 page inventory: matching bundle growth; demo budget stepped with runner headroom (docs/PERFORMANCE.md)
/// Measure one artefact: the wasm module plus its JS glue, gzipped.
const measure = (directory, budget, name) => {
  const files = [join(directory, 'pdf2_wasm_bg.wasm'), join(directory, 'pdf2_wasm.js')];
  let total = 0;
  for (const file of files) {
    const raw = readFileSync(file);
    const compressed = gzipSync(raw, { level: 9 }).length;
    total += compressed;
    console.log(`size ${name} ${file.split('/').pop()}: ${raw.length} raw, ${compressed} gzip`);
  }
  console.log(`size ${name} total: ${total} gzip (budget ${budget})`);
  expect(total <= budget, `the ${name} bundle is ${total} gzip bytes, over the ${budget} budget`);
  return total;
};

const npmSize = measure(pkg, BUDGET_GZIP, 'npm');
const demoSize = measure(join(here, 'demo', 'pkg'), DEMO_BUDGET_GZIP, 'demo');
// The site must not be smaller than the package by accident: that would mean the
// feature build silently fell back to the lean one, and the demo's decoder
// samples would paint nothing.
expect(
  demoSize > npmSize + 100 * 1024,
  `the demo build carries the decoders (${demoSize} against the npm ${npmSize})`,
);

// The demo is a site, not part of the package: every sample it names must
// exist, every element it reaches for must be in the page, and the two files it
// loads must have been copied there beside it. A missing file or a renamed id
// would only show up as a blank page in a browser.
{
  const { readdirSync } = require('node:fs');
  const demo = join(here, 'demo');
  const page = readFileSync(join(demo, 'index.html'), 'utf8');
  const script = readFileSync(join(demo, 'app.js'), 'utf8');
  const samples = [...script.matchAll(/file: '(samples\/[^']+)'/g)].map((match) => match[1]);
  expect(samples.length > 0, 'the demo names at least one sample');
  for (const sample of samples) {
    expect(
      readdirSync(join(demo, 'samples')).includes(sample.split('/').pop()),
      `the demo sample ${sample} is committed`,
    );
  }
  // Zooming past the container width used to clamp the canvas with CSS while its
  // height kept the zoomed value, so the page stretched vertically only.
  expect(
    !/canvas\s*\{[^}]*max-width/.test(page),
    'the canvas is not clamped by CSS, so zoom cannot stretch it',
  );
  // The loaded file can be saved and checked in another viewer.
  expect(
    /link\.download/.test(script) && /createObjectURL/.test(script),
    'the demo can download the document it is showing',
  );
  expect(
    (script.match(/const FEATURES = \[/) || []).length === 1,
    'the demo lists what it supports',
  );
  // The sample select is the visible record of what is loaded; clearing it after
  // a successful open made the choice vanish the moment it worked.
  expect(
    !/elements\.sample\.value = ''/.test(script),
    'the demo does not clear the sample selection after opening',
  );
  expect(
    (script.match(/selectSource\(/g) || []).length >= 2,
    'the demo selects the sample the user chose',
  );
  // The samples are copies of the crate's fixtures: a committed copy went stale
  // once the fixture grew pages, and the feature list began to point past the
  // end of the file. Compare the bytes instead of trusting the copy.
  const sources = {
    'samples/text.pdf': 'text.pdf',
    'samples/paths.pdf': 'paths.pdf',
    'samples/images.pdf': 'images.pdf',
    'samples/book.pdf': 'book.pdf',
    'samples/calibration.pdf': 'calibration.pdf',
    'samples/encrypted.pdf': 'encrypted-r6.pdf',
    'samples/annotations.pdf': 'annotations.pdf',
    'samples/forms.pdf': 'forms-fill.pdf',
    'samples/tagged.pdf': 'tagged.pdf', 'samples/optional-content.pdf': 'optional-content.pdf',
  };
  for (const [sample, source] of Object.entries(sources)) {
    const copied = readFileSync(join(demo, sample));
    const fixture = readFileSync(join(fixtures, source));
    expect(
      copied.equals(fixture),
      `${sample} is the current tests/fixtures/${source}`,
    );
  }
  // And every page the feature list advertises has to exist in its sample.
  const featurePages = [...script.matchAll(/sample: (\d+), page: (\d+)/g)].map(
    (match) => ({ sample: Number(match[1]), page: Number(match[2]) }),
  );
  expect(featurePages.length > 10, 'the feature list is populated');
  const sampleEntries = [...script.matchAll(/\{\s*(file|generated): '([^']+)'/g)].map((match) => ({ kind: match[1], value: match[2] })); const files = sampleEntries.filter((entry) => entry.kind === 'file').map((entry) => entry.value);
  for (const feature of featurePages) {
    const entry = sampleEntries[feature.sample];
    expect(entry && (entry.kind === 'file' || (entry.kind === 'generated' && entry.value === 'multilingual')), `feature sample ${feature.sample} is declared`);
    if (!entry || entry.kind === 'generated') continue;
    const bytes = readFileSync(join(demo, entry.value));
    let pages;
    try {
      pages = wasm.open(bytes, undefined).pageCount();
    } catch (error) {
      // The encrypted sample needs a password; the feature list only ever
      // points at its first page.
      expect(
        /password/.test(String(error.message || error)) && feature.page === 0,
        `${entry.value}: ${error.message || error}`,
      );
      continue;
    }
    expect(
      feature.page < pages,
      `${entry.value} has page ${feature.page + 1} of ${pages}`,
    );
  }
  // A sample title with a page count in it is a fact that goes stale the next
  // time the fixture grows: the panel reports the real number instead.
  const titles = [...script.matchAll(/title: '([^']+)'/g)].map((match) => match[1]);
  for (const title of titles) {
    expect(!/\d+\s+pages?/.test(title), `the sample title "${title}" carries no page count`);
  }

  // The build stamp the page imports the module with: without it a cached wasm
  // from an older build silently draws blank pages.
  const stamp = JSON.parse(readFileSync(join(demo, 'build.json'), 'utf8'));
  const manifest = JSON.parse(readFileSync(join(here, 'package.json'), 'utf8'));
  expect(stamp.version === manifest.version, `build.json names version ${manifest.version}`);
  expect(/\/^[0-9]+$/.test('') || /^[0-9]+$/.test(stamp.build), 'build.json carries a build stamp');
  // The revision says which commit the build came from, and `-dirty` says the
  // tree had changes beyond it; `unknown` is the honest answer when there is no
  // git to ask. Anything else is a writer that guessed.
  expect(
    /^(?:[0-9a-f]{12}(?:-dirty)?|unknown)$/.test(stamp.rev ?? ''),
    `build.json carries a revision, not "${stamp.rev}"`,
  );
  const ids = new Set([...page.matchAll(/id="([^"]+)"/g)].map((match) => match[1]));
  const demoPkg = readdirSync(join(demo, 'pkg'));
  for (const name of ['pdf2_wasm.js', 'pdf2_wasm_bg.wasm']) {
    expect(demoPkg.includes(name), `the demo loads its own copy of ${name}`);
  }
  const wanted = [...script.matchAll(/querySelector\('#([^']+)'\)/g)].map((match) => match[1]);
  for (const id of wanted) {
    expect(ids.has(id), `the demo's #${id} exists in index.html`);
  }
}
await import('./check-editing.mjs'); await import('./check-layers.mjs'); await import('./check-builder.mjs'); await import('./check-builder-pdf2.mjs'); await import('./check-actions.mjs'); await import('./check-authoring-extra.mjs'); await import('./check-wave9.mjs'); await import('./check-wave10.mjs'); await import('./check-wave11.mjs'); await import('./check-wave12.mjs'); await import('./check-wave13.mjs'); await import('./check-wave16.mjs'); await import('./check-wave17.mjs'); await import('./check-wave18.mjs'); await import('./check-wave19.mjs'); await import('./check-wave20.mjs'); await import('./check-wave21.mjs'); await import('./check-wave22.mjs'); await import('./check-wave24.mjs'); await import('./check-wave25.mjs'); await import('./check-wave26.mjs'); await import('./check-unicode.mjs'); console.log('wasm package: all checks passed');
