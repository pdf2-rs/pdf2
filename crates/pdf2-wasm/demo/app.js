// The demo drives the wasm package through its public API only: open a document and render it.
//
// The module is imported with a build stamp from `build.json` so a cached
// filename cannot pair this page with an older wasm build and show a blank page.
import './selection-drag.js';
import { layerCanvas, layerPixels, syncLayerPanel } from './layers.js'; import { attachEditor } from './editor.js'; import { buildMultilingualSample } from './multilingual.js';
const stamp = await fetch('build.json', { cache: 'no-store' }).then((response) => response.json());
const module = await import(`./pkg/pdf2_wasm.js?v=${encodeURIComponent(stamp.build)}`);
// The page says which build it is, from the same file the import stamp came from:
// a version alone cannot tell two builds of one release apart.
document.querySelector('#appVersion').textContent =
  `pdf2-wasm ${stamp.version} (${stamp.rev ?? 'unknown'})`;
const init = module.default;
const open = module.open;

const SAMPLES = [
  { file: 'samples/text.pdf', title: 'Text and accents' },
  { file: 'samples/paths.pdf', title: 'Paths, fills, dashes' },
  { file: 'samples/images.pdf', title: 'Images and text' },
  // No page count in the title: it goes stale when the fixture grows, and the panel reports the real number.
  { file: 'samples/calibration.pdf', title: 'Calibration' },
  // Deliberately no password: the point of this sample is the password field.
  { file: 'samples/book.pdf', title: 'A page of a book, in an embedded serif' },
  { file: 'samples/encrypted.pdf', title: 'AES-256 encrypted (password: user)' },
  // 1.2's samples: a modern font, older encryption, a non-media visible box and a predefined CMap.
  { file: 'samples/cff.pdf', title: 'CFF outlines, CID-keyed (no TrueType)' },
  { file: 'samples/encrypted-legacy.pdf', title: 'AES-128 encrypted, revision 4 (password: user)' },
  { file: 'samples/cropbox.pdf', title: '/CropBox and /UserUnit page' },
  { file: 'samples/cjk.pdf', title: 'CJK text from Shift-JIS (text panel)' },
  // 1.3's own samples: the painting family the release is about.
  { file: 'samples/shading.pdf', title: 'Gradients: axial, radial, function-based' },
  { file: 'samples/blend-modes.pdf', title: 'The sixteen blend modes' },
  { file: 'samples/type1.pdf', title: 'A Type 1 font program, drawn' },
  // 1.4's own samples: the three painting features, then a clip with no outline (reported).
  { file: 'samples/colorkeymask.pdf', title: 'A tiling pattern whose key hides its samples' },
  { file: 'samples/colour-key.pdf', title: 'An image /Mask that hides its own samples' },
  { file: 'samples/tr-clip.pdf', title: 'Clipped text: Tr modes 4 to 7' },
  { file: 'samples/tr-clip-type3.pdf', title: 'A Type 3 glyph under a text clip (reported)' },
  // 1.5's own samples: the two image codecs the site carries and the npm package does not (ADR 0007).
  { file: 'samples/jpx.pdf', title: 'JPEG 2000: a /JPXDecode image' },
  { file: 'samples/jbig2-scan.pdf', title: 'JBIG2: a bi-level scan' },
  // The inspector samples, plus the optional-content layers the Layers panel toggles.
  { file: 'samples/annotations.pdf', title: 'Annotations: Square marks and a widget' },
  { file: 'samples/forms.pdf', title: 'AcroForm fields and choices' },
  { file: 'samples/tagged.pdf', title: 'Tagged PDF with a structure tree' },
  { file: 'samples/alphatrans.pdf', title: 'Links, metadata and alpha transparency' },
  { file: 'samples/attachment.pdf', title: 'An encrypted file with an attachment' },
  { file: 'samples/optional-content.pdf', title: 'Optional-content layers' },
  { generated: 'multilingual', title: 'Multilingual: Russian, Chinese, Japanese, Arabic, Hindi' },
];

// Each entry names a sample (index into SAMPLES) and the page it starts on, to jump to a capability.
const FEATURES = [
  { label: 'Colour spaces: gray, RGB, CMYK', sample: 3, page: 0 },
  { label: 'Caps: butt, round, square', sample: 3, page: 1 },
  { label: 'Joins: miter, bevel, miter limit', sample: 3, page: 1 },
  { label: 'Non-zero and even-odd fill rules', sample: 3, page: 1 },
  { label: 'Dash patterns and dash phase', sample: 3, page: 1 },
  { label: 'Bézier curves: a filled circle of known area', sample: 3, page: 1 },
  { label: 'Images: exact scale, /Decode, /Indexed', sample: 3, page: 2 },
  { label: 'Image on a quarter-turn matrix', sample: 3, page: 2 },
  { label: 'Media box with a non-zero origin', sample: 3, page: 3 },
  { label: '/Rotate 90 pages', sample: 3, page: 4 },
  { label: 'Text metrics: horizontal scaling, word spacing', sample: 3, page: 5 },
  { label: '/Widths and /MissingWidth advances', sample: 3, page: 6 },
  { label: 'Embedded TrueType program', sample: 3, page: 8 },
  { label: 'Composite (Type 0) fonts over a CID map', sample: 3, page: 9 },
  { label: 'A page of prose in an embedded serif font', sample: 4, page: 0 },
  { label: 'AES-256 encrypted file (password: user)', sample: 5, page: 0 },
  { label: 'Standard-14 outlines and accents', sample: 0, page: 0 },
  { label: 'Text extraction for the page', sample: 2, page: 0 },
  // 1.2
  { label: 'CFF outlines: a CID-keyed font program', sample: 6, page: 0 },
  { label: 'Encrypted file, revision 4 (password: user)', sample: 7, page: 0 },
  { label: '/CropBox and /UserUnit decide the page', sample: 8, page: 0 },
  { label: 'CJK text through a predefined CMap', sample: 9, page: 0 },
  // 1.3
  { label: 'Shadings through /Function objects', sample: 10, page: 0 },
  { label: 'A radial gradient with its own colour stops', sample: 10, page: 1 },
  { label: 'All sixteen /BM blend modes', sample: 11, page: 0 },
  { label: 'A Type 1 font program (`/FontFile`)', sample: 12, page: 0 },
  // 1.4
  { label: 'A tiling pattern filling a rectangle', sample: 13, page: 0 },
  { label: 'Its colour key: the red band is the page', sample: 13, page: 0 },
  { label: 'A colour key that hides its own samples', sample: 14, page: 0 },
  { label: '`Tr` 7 clips to the glyph and paints nothing', sample: 15, page: 0 },
  { label: '`Tr` 4 fills the glyph and clips what follows', sample: 15, page: 1 },
  // 1.5
  { label: 'A JPEG 2000 codestream decoded and drawn', sample: 17, page: 0 },
  { label: 'A JBIG2 scan, ink on white', sample: 18, page: 0 },
  // The document-model samples: what the inspector exposes above the canvas.
  { label: 'Annotations: Square, Widget and flags', sample: 19, page: 0 },
  { label: 'Form field choices through /Opt', sample: 20, page: 0 },
  { label: 'Tagged structure tree and /Lang', sample: 21, page: 0 },
  { label: 'Link annotation, metadata and transparency', sample: 22, page: 0 },
  { label: 'Encrypted document and embedded attachment', sample: 23, page: 0 },
  { label: 'Optional-content layers shown and hidden in the panel', sample: 24, page: 0 },
  { label: 'Multilingual: Russian, Chinese, Japanese, Arabic, Hindi', sample: 25, page: 0 },
];

const ZOOM_STEPS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3];
const SETTINGS_KEY = 'pdf2.demo.settings.v1';
const LAST_LOCATION_KEY = 'pdf2.demo.last.v1';
const CONTINUOUS_GAP = 14;
const THUMBNAIL_WIDTH = 96;

const elements = {
  canvas: document.querySelector('#canvas'),
  canvasWrap: document.querySelector('#canvasWrap'),
  viewer: document.querySelector('#viewer'),
  status: document.querySelector('#status'),
  file: document.querySelector('#file'),
  sample: document.querySelector('#sample'),
  passwordRow: document.querySelector('#passwordRow'),
  password: document.querySelector('#password'),
  prev: document.querySelector('#prev'),
  next: document.querySelector('#next'),
  pageInfo: document.querySelector('#pageInfo'),
  zoomIn: document.querySelector('#zoomIn'),
  zoomOut: document.querySelector('#zoomOut'),
  zoomInfo: document.querySelector('#zoomInfo'), renderSpeed: document.querySelector('#renderSpeed'),
  fit: document.querySelector('#fit'), factName: document.querySelector('#factName'),
  factVersion: document.querySelector('#factVersion'), factPages: document.querySelector('#factPages'),
  factSize: document.querySelector('#factSize'),
  factEncrypted: document.querySelector('#factEncrypted'),
  factTime: document.querySelector('#factTime'), factSkipped: document.querySelector('#factSkipped'),
  text: document.querySelector('#text'),
  download: document.querySelector('#download'),
  features: document.querySelector('#features'),
  fitPage: document.querySelector('#fitPage'),
  minimapBox: document.querySelector('#minimapBox'),
  minimapInner: document.querySelector('#minimapInner'),
  minimap: document.querySelector('#minimap'),
  minimapViewport: document.querySelector('#minimapViewport'),
  pageBox: document.querySelector('#pageBox'),
  textLayer: document.querySelector('#textLayer'),
  selectionLayer: document.querySelector('#selectionLayer'),
  linkLayer: document.querySelector('#linkLayer'),
  continuousPages: document.querySelector('#continuousPages'),
  thumbnailSection: document.querySelector('#thumbnailSection'),
  thumbnails: document.querySelector('#thumbnails'),
  settingContinuous: document.querySelector('#settingContinuous'),
  settingThumbnails: document.querySelector('#settingThumbnails'),
  settingRemember: document.querySelector('#settingRemember'),
  pageInput: document.querySelector('#pageInput'),
  find: document.querySelector('#find'),
  findPrev: document.querySelector('#findPrev'),
  findNext: document.querySelector('#findNext'),
  findInfo: document.querySelector('#findInfo'),
  copySelection: document.querySelector('#copySelection'),
  selectionInfo: document.querySelector('#selectionInfo'),
  pageLabel: document.querySelector('#pageLabel'),
  exportPng: document.querySelector('#exportPng'),
  outline: document.querySelector('#outline'),
  pageMarks: document.querySelector('#pageMarks'),
  metadata: document.querySelector('#metadata'),
  structure: document.querySelector('#structure'),
  attachments: document.querySelector('#attachments'),
  associatedFiles: document.querySelector('#associatedFiles'),
  outputIntents: document.querySelector('#outputIntents'),
  fieldName: document.querySelector('#fieldName'),
  fieldLookup: document.querySelector('#fieldLookup'),
  fieldLookupInfo: document.querySelector('#fieldLookupInfo'),
  fragmentUri: document.querySelector('#fragmentUri'),
  fragmentLookup: document.querySelector('#fragmentLookup'),
  fragmentInfo: document.querySelector('#fragmentInfo'),
  documentJson: document.querySelector('#documentJson'),
  pageJson: document.querySelector('#pageJson'),
  factDeclaredPages: document.querySelector('#factDeclaredPages'),
  factPageLabel: document.querySelector('#factPageLabel'),
  factPageBoxes: document.querySelector('#factPageBoxes'),
  factUserUnit: document.querySelector('#factUserUnit'),
  factTransparency: document.querySelector('#factTransparency'),
  factPermissions: document.querySelector('#factPermissions'),
  factLinearized: document.querySelector('#factLinearized'),
  factTagged: document.querySelector('#factTagged'),
  factDocumentId: document.querySelector('#factDocumentId'),
};

const state = {
  document: null,
  bytes: null,
  password: null,
  name: '–',
  page: 0,
  sampleIndex: null,
  // The document waiting for a password, if any: retrying must not reopen
  // whatever happened to be loaded before.
  pending: null,
  zoom: 'fit',
  renderToken: 0,
  spans: [],
  // Painted glyph boxes per page: page-space, so a zoom or a re-render reuses
  // the answer instead of asking the renderer to paint the page again.
  glyphs: new Map(),
  // The needle `hits` and `hitIndex` belong to, so an arrow press steps from
  // where the reader is while new text starts again at the first hit.
  needle: null,
  // Each hit's own rectangle and character offsets, in the same order as `hits`.
  matches: [],
  // The library's line texts per page, for putting a hit's offsets on a painted run.
  spanTexts: new Map(),
  hits: [],
  hitIndex: 0,
  canvasWidth: 0,
  canvasHeight: 0,
  documentFacts: null,
  pageFacts: new Map(),
  pageSizes: new Map(),
  continuous: false,
  continuousDom: null,
  continuousFrame: null,
  thumbnailsEnabled: true,
  remember: true,
  thumbnailObserver: null,
  thumbnailQueue: [],
  thumbnailDrain: null,
  panelsFor: null,
  panelsDoc: null,
};
const editor = attachEditor({ module, showDocument, getState: () => state, status });
function status(message, isError = false) {
  elements.status.textContent = message;
  elements.status.classList.toggle('error', isError);
}
function afterLayerChange() {
  if (state.continuousDom) for (const entry of state.continuousDom.entries) entry.renderedKey = null;
  render(); renderThumbnails();
}

function clampPage(index) {
  const pages = state.document ? state.document.pageCount() : 0;
  return Math.max(0, Math.min(index, pages - 1));
}

const MINIMAP_WIDTH = 108;

function scaleFor(pageWidth, pageHeight) {
  if (typeof state.zoom === 'number') {
    return state.zoom;
  }
  const wrap = elements.canvasWrap;
  const availableWidth = Math.max(wrap.clientWidth - 4, 120);
  const byWidth = availableWidth / pageWidth;
  if (state.zoom === 'page') {
    // The wrap's **height** is content: it grows with the canvas up to its CSS
    // cap, so measuring `clientHeight` feeds the page's own size back into the
    // scale — and with a ResizeObserver re-rendering on every wrap resize that
    // feeds itself: choosing "Page" shrank the page a few pixels per frame, all
    // the way to the floor. The cap is the honest number, and it does not depend
    // on what is currently drawn.
    const cap = Number.parseFloat(getComputedStyle(wrap).maxHeight);
    const height = Number.isFinite(cap) ? cap : (globalThis.innerHeight || 0) * 0.78;
    const availableHeight = Math.max(height - 8, 120);
    return Math.min(byWidth, availableHeight / pageHeight);
  }
  return byWidth;
}

/// Put a selectable, transparent copy of the page's text over the canvas.
///
/// One span per *painted glyph*, positioned where the renderer put it: the
/// renderer knows each glyph's x, how far the pen moved and the size it used, so
/// the layer needs no font of its own and no `scaleX` -- a browser that
/// substitutes a proportional font for the document's can no longer drag the
/// selection off the paint. The extractor's line boxes are what this replaces:
/// for a base-14 font with no `/Widths` they fall back to 500/1000 em and come
/// out a quarter too narrow, which is the bug this fixes.
function buildTextLayer(base, pageHeight) {
  elements.textLayer.replaceChildren();
  state.spans = [];
  // The hits belong to the needle, not to the page: clearing them here made a
  // zoom lose the counter and the mark (`state.hitIndex` too), which is why the
  // find result must survive a render.
  if (!state.document) {
    return;
  }
  let cached = state.glyphs.get(state.page);
  if (!cached) {
    try {
      cached = {
        numbers: state.document.glyphs(state.page),
        texts: state.document.glyphTexts(state.page),
      };
    } catch {
      return;
    }
    state.glyphs.set(state.page, cached);
  }
  const numbers = cached.numbers;
  const texts = cached.texts;
  const layer = elements.textLayer;
  for (let index = 0; index < texts.length; index += 1) {
    const [x, y, advance, size] = Array.from(numbers.slice(index * 4, index * 4 + 4));
    const width = Math.max(1, advance * base);
    const height = Math.max(1, size * base);
    const span = document.createElement('span');
    span.textContent = texts[index];
    span.dataset.index = String(index);
    span.dataset.box = width.toFixed(2);
    span.style.left = `${x * base}px`;
    // The baseline sits at `y`; the em box runs from there up to `y + size`.
    span.style.top = `${(pageHeight - y - size) * base}px`;
    span.style.width = `${width}px`;
    span.style.height = `${height}px`;
    span.style.fontSize = `${height}px`;
    layer.append(span);
    state.spans.push({ text: texts[index], x0: x, y0: y, x1: x + advance, y1: y + size });
  }
  layer.style.width = `${Math.round(state.canvasWidth)}px`;
  layer.style.height = `${Math.round(state.canvasHeight)}px`;
  // The spans were just replaced, so whatever the overlay highlighted is stale.
  paintSelection();
  renderMinimap();
}

/// Paint the selection as one inverted area per line, from the layer's own cells.
///
/// The browser's `::selection` follows the font it substituted, so its rectangles
/// are narrower than the painted glyphs for some letters and taller for all of
/// them: "l" got 4.6 px inside a 14 px cell. This draws the highlight from the
/// cells the spans were positioned with, welding neighbours into one rectangle, so
/// adjacent characters share an edge instead of leaving a sliver -- and a white
/// rectangle in `difference` mode inverts the page instead of tinting it.
/// Clear one kind of mark (`selection` or `find`) and leave the other alone.
///
/// Both kinds share the inverted overlay, so a painter that cleared the whole
/// layer would erase the other one: a selection change would wipe a find mark and
/// vice versa.
function clearMarks(kind) {
  for (const mark of elements.selectionLayer.querySelectorAll(`i.${kind}`)) {
    mark.remove();
  }
}

/// One rectangle per run: cells that sit on one baseline and touch are one mark.
function weldCells(cells) {
  const boxes = [];
  for (const cell of cells) {
    const last = boxes[boxes.length - 1];
    if (
      last &&
      Math.abs(last.top - cell.top) < 1 &&
      cell.left <= last.left + last.width + 0.5
    ) {
      last.width = cell.left + cell.width - last.left;
      last.height = Math.max(last.height, cell.height);
    } else {
      boxes.push({ ...cell });
    }
  }
  return boxes;
}

/// Paint mark rectangles into the overlay under `kind`, `active` on the current one.
function paintMarks(kind, boxes) {
  clearMarks(kind);
  for (const box of boxes) {
    const mark = document.createElement('i');
    mark.className = kind === 'find' ? 'find active' : 'selection';
    mark.style.left = `${box.left}px`;
    mark.style.top = `${box.top}px`;
    mark.style.width = `${box.width}px`;
    mark.style.height = `${box.height}px`;
    elements.selectionLayer.append(mark);
  }
}

function paintSelection() {
  const selection = globalThis.getSelection();
  clearMarks('selection');
  if (!selection || selection.rangeCount === 0 || selection.isCollapsed) {
    return;
  }
  const range = selection.getRangeAt(0);
  const anchor = selection.anchorNode;
  const node = anchor && anchor.nodeType === 1 ? anchor : anchor?.parentNode;
  if (!node || !elements.textLayer.contains(node)) {
    return;
  }
  const origin = elements.pageBox.getBoundingClientRect();
  const cells = [];
  for (const span of elements.textLayer.querySelectorAll('span')) {
    if (!range.intersectsNode(span)) {
      continue;
    }
    const rect = span.getBoundingClientRect();
    if (rect.width < 0.5) {
      continue;
    }
    cells.push({
      left: rect.left - origin.left,
      top: rect.top - origin.top,
      width: rect.width,
      height: rect.height,
    });
  }
  paintMarks('selection', weldCells(cells));
}

/// The text the browser currently has selected, inside the text layer only.
function selectedText() {
  const selection = globalThis.getSelection();
  if (!selection || selection.rangeCount === 0) {
    return '';
  }
  const node = selection.anchorNode;
  if (node && elements.textLayer.contains(node.nodeType === 1 ? node : node.parentNode)) {
    return selection.toString();
  }
  return '';
}

/// Highlight every hit, with the active one brighter.
/// The painted lines of a page: cells grouped by baseline and split at a gap
/// wider than two ems, with the text they spell and where each character starts.
///
/// A page's glyph texts weld their lines together when concatenated, so matching
/// has to happen run by run -- which is also the only granularity `search` matches
/// at, since its haystack is one span (`src/content.rs:1021`).
function paintedLines(page) {
  const cached = state.glyphs.get(page);
  if (!cached) {
    return null;
  }
  const numbers = cached.numbers;
  const texts = cached.texts;
  const glyphs = [];
  for (let index = 0; index < texts.length; index += 1) {
    const [x, y, advance, size] = Array.from(numbers.slice(index * 4, index * 4 + 4));
    glyphs.push({ text: texts[index], x, y, advance, size });
  }
  glyphs.sort((left, right) => right.y - left.y || left.x - right.x);
  const lines = [];
  let current = null;
  for (const glyph of glyphs) {
    const gap = current ? glyph.x - (current.glyphs[current.glyphs.length - 1].x + current.glyphs[current.glyphs.length - 1].advance) : 0;
    const sameLine = current && Math.abs(glyph.y - current.glyphs[0].y) < 1.0;
    if (!sameLine || gap > 2 * glyph.size) {
      current = { glyphs: [], text: '', starts: [] };
      lines.push(current);
    }
    current.starts.push(current.text.length);
    current.text += glyph.text;
    current.glyphs.push(glyph);
  }
  for (const line of lines) {
    const first = line.glyphs[0];
    const last = line.glyphs[line.glyphs.length - 1];
    line.x0 = first.x;
    line.y0 = first.y;
    line.x1 = last.x + last.advance;
    line.height = Math.max(...line.glyphs.map((glyph) => glyph.size));
  }
  return lines;
}

/// The library's own text for the line the hit sits on.
///
/// `search_matches` counts characters in the extractor's line, and the extractor may
/// insert a space the painter has no glyph for; this is the string those offsets
/// index, found by the same geometric rule the painted run uses.
function spanTextFor(hit) {
  let cached = state.spanTexts.get(hit.page);
  if (!cached) {
    try {
      cached = {
        boxes: state.document.spans(hit.page),
        texts: state.document.spanTexts(hit.page),
      };
    } catch {
      return null;
    }
    state.spanTexts.set(hit.page, cached);
  }
  const [x0, y0, , y1] = hit.box;
  const middle = (y0 + y1) / 2;
  let best = null;
  for (let index = 0; index < cached.texts.length; index += 1) {
    const [sx0, sy0, , sy1] = Array.from(cached.boxes.slice(index * 4, index * 4 + 4));
    const distance = Math.abs((sy0 + sy1) / 2 - middle) + Math.abs(sx0 - x0) * 0.01;
    if (best === null || distance < best.distance) {
      best = { distance, text: cached.texts[index] };
    }
  }
  return best ? best.text : null;
}

/// The painted run a hit belongs to: the one nearest its line box.
///
/// The library's hit names its line's box and the characters it matched; the run is
/// chosen geometrically, not by searching its text, because the extractor and the
/// renderer need not agree on a line's y (they differ by 14 px on one line of
/// `text.pdf`) and searching text again is what made two hits mark the same word.
function paintedLineFor(lines, hit, match, spanText) {
  const [x0, y0, , y1] = hit.box;
  const middle = (y0 + y1) / 2;
  let best = null;
  for (const line of lines) {
    // A candidate must be able to place the offsets: the extractor's line text and
    // the painted run are not always the same string (a `TJ` gap is a space in one
    // and nothing in the other), and that alignment is also what tells two
    // equidistant runs apart — the extractor's y and the renderer's differ by 14 px
    // on one line of `text.pdf`.
    const aligned = alignOffsets(spanText, line, match.start, match.end);
    if (!aligned) {
      continue;
    }
    const vertical = Math.abs(line.y0 + line.height / 2 - middle);
    const horizontal = Math.abs(line.x0 - x0);
    const better =
      best === null ||
      vertical < best.vertical - 0.01 ||
      (Math.abs(vertical - best.vertical) <= 0.01 && horizontal < best.horizontal);
    if (better) {
      best = { line, aligned, vertical, horizontal };
    }
  }
  return best;
}

/// Where the extractor's character offsets land in a painted run.
///
/// The two texts are not always the same string: the extractor inserts a space
/// where a `TJ` adjustment or a gap separates two runs, and the painter has no glyph
/// there. Walking both once gives the mapping without searching for the needle
/// again; a real mismatch (a different character) returns null, and the caller falls
/// back.
function alignOffsets(spanText, line, start, end) {
  const from = spanText.toLocaleLowerCase();
  const to = line.text.toLocaleLowerCase();
  const map = new Array(from.length);
  let at = 0;
  for (let index = 0; index < from.length; index += 1) {
    const character = from[index];
    if (at < to.length && to[at] === character) {
      map[index] = at;
      at += 1;
    } else if (character === ' ') {
      // A space the painter does not hold: the offsets stay where they are.
      map[index] = at;
    } else {
      return null;
    }
  }
  if (end > from.length || start >= end) {
    return null;
  }
  const first = map[start];
  const last = map[end - 1];
  if (first === undefined || last === undefined || last < first) {
    return null;
  }
  return { start: first, end: last + 1 };
}

/// The glyph cells of `line` covering the character offsets `[start, end)`.
function cellsForOffsets(line, start, end) {
  if (start < 0 || end <= start || end > line.text.length) {
    return null;
  }
  const cells = [];
  for (let index = 0; index < line.glyphs.length; index += 1) {
    const at = line.starts[index];
    if (at < start || at >= end) {
      continue;
    }
    const glyph = line.glyphs[index];
    cells.push({
      left: glyph.x,
      top: glyph.y,
      width: Math.max(1, glyph.advance),
      height: glyph.size,
    });
  }
  return cells.length > 0 ? cells : null;
}

function paintHits() {
  clearMarks('find');
  if (state.hits.length === 0) {
    return;
  }
  const hit = state.hits[state.hitIndex];
  if (hit.page !== state.page) {
    // The layer shows another page; a mark in this page's coordinates would
    // land on the wrong one.
    return;
  }
  // The scale is derived here rather than read from the hit: `focusHit` sets it
  // once, and a zoom since then has moved on from that value.
  const [, pageHeight] = state.document.pageSize(hit.page);
  const base = scaleFor(...state.document.pageSize(hit.page));
  // The library says which characters matched; the painted run they belong to is
  // chosen by geometry, and the glyphs are taken at those offsets -- no search of
  // the run's text.
  const match = state.matches[state.hitIndex];
  const lines = paintedLines(hit.page);
  let cells = null;
  if (lines && match) {
    const spanText = spanTextFor(hit);
    const candidate = spanText === null ? null : paintedLineFor(lines, hit, match, spanText);
    if (candidate) {
      cells = cellsForOffsets(candidate.line, candidate.aligned.start, candidate.aligned.end);
    }
  }
  if (!cells) {
    // A hit whose offsets cannot be placed on a painted run falls back to the
    // library's own rectangle for the match (or its line), rather than vanishing:
    // the two engines need not agree on a line's y, and the offsets are characters
    // of the extractor's text, which a run that lost or gained a space would shift.
    const [x0, y0, x1, y1] = match ? match.bounds : hit.box;
    paintMarks('find', [
      {
        left: x0 * base,
        top: (pageHeight - y1) * base,
        width: Math.max(1, (x1 - x0) * base),
        height: Math.max(1, (y1 - y0) * base),
      },
    ]);
    for (const mark of elements.selectionLayer.querySelectorAll('i.find')) {
      mark.classList.add('fallback');
    }
    return;
  }
  globalThis.__findDebug = { ...globalThis.__findDebug, cells: cells.length, aligned: cells[0] };
  paintMarks(
    'find',
    weldCells(
      cells.map((cell) => ({
        left: cell.left * base,
        top: (pageHeight - cell.top - cell.height) * base,
        width: cell.width * base,
        height: cell.height * base,
      })),
    ),
  );
  // The library's own rectangle for the match, in the same units the mark uses:
  // where the document's advances and the paint agree, the two coincide, and a
  // test can say so without reaching into the module.
  const [mx0, my0, mx1, my1] = match.bounds;
  for (const mark of elements.selectionLayer.querySelectorAll('i.find')) {
    mark.dataset.match = [
      mx0 * base,
      (pageHeight - my1) * base,
      (mx1 - mx0) * base,
      (my1 - my0) * base,
    ]
      .map((value) => value.toFixed(2))
      .join(',');
  }
}

/// Run the current needle, moving to the first hit's page when it is elsewhere.
async function runFind(needle, move = 0) {
  // A press of next/previous is a *move within* the current result, not a new
  // search: zeroing the index first made every press start from the first hit, so
  // the second press stayed on the second hit and the step back never moved.
  const sameNeedle = needle === state.needle;
  state.hits = [];
  state.needle = needle;
  if (!sameNeedle) {
    state.hitIndex = 0;
  }
  if (!needle) {
    state.hitIndex = 0;
    elements.findInfo.textContent = '–';
    paintHits();
    return;
  }
  let boxes;
  let texts;
  let matches;
  try {
    boxes = state.document.search(needle);
    texts = state.document.searchTexts(needle);
    matches = state.document.searchMatches(needle);
  } catch {
    elements.findInfo.textContent = '0 / 0';
    return;
  }
  const count = Math.floor(boxes.length / 5);
  state.matches = [];
  for (let index = 0; index < count; index += 1) {
    const [page, x0, y0, x1, y1] = Array.from(boxes.slice(index * 5, index * 5 + 5));
    state.hits.push({ page, text: texts[index], box: [x0, y0, x1, y1] });
    const [mx0, my0, mx1, my1, start, end] = Array.from(
      matches.slice(index * 6, index * 6 + 6),
    );
    state.matches.push({ bounds: [mx0, my0, mx1, my1], start, end });
  }
  if (state.hits.length === 0) {
    state.hitIndex = 0;
    elements.findInfo.textContent = '0 / 0';
    paintHits();
    return;
  }
  const total = state.hits.length;
  // A needle reaches its first hit; the arrows move by one and wrap, which is
  // what every find bar does (`n / total` from `total / total` to `1 / total`).
  state.hitIndex = sameNeedle
    ? (state.hitIndex + move + total) % total
    : (move < 0 ? total - 1 : 0);
  await focusHit();
}

/// Show one hit: its page, its highlight, and the counter.
async function focusHit() {
  const hit = state.hits[state.hitIndex];
  if (!hit) {
    return;
  }
  if (hit.page !== state.page) {
    if (state.continuous) {
      setPage(hit.page);
    } else {
      state.page = hit.page;
      await render();
    }
  }
  elements.findInfo.textContent = `${state.hitIndex + 1} / ${state.hits.length}`;
  paintHits();
  const mark = elements.selectionLayer.querySelector('i.find.active');
  if (mark) {
    mark.scrollIntoView({ block: 'center', inline: 'center' });
  }
}

/// The thumbnail is only useful when the page does not fit, so it hides itself
/// when everything is visible, and its rectangle tracks the scroll position.
function renderMinimap() {
  const document_ = state.document;
  if (!document_ || state.continuous) {
    elements.minimapBox.classList.remove('visible');
    return;
  }
  const [width, height] = document_.pageSize(state.page);
  const scale = MINIMAP_WIDTH / width;
  const dpr = Math.min(globalThis.devicePixelRatio || 1, 2);
  layerCanvas(document_, state.page, scale * dpr, elements.minimap);
  elements.minimap.style.width = `${Math.round(width * scale)}px`;
  elements.minimap.style.height = `${Math.round(height * scale)}px`;
  const canvas = elements.canvas;
  const wrap = elements.canvasWrap;
  const overflows =
    canvas.offsetWidth > wrap.clientWidth + 1 || canvas.offsetHeight > wrap.clientHeight + 1;
  elements.minimapBox.classList.toggle('visible', overflows);
  updateViewport();
}

function updateViewport() {
  if (state.continuous || !elements.minimapBox.classList.contains('visible')) {
    return;
  }
  const canvas = elements.canvas;
  const wrap = elements.canvasWrap;
  const page = canvas.getBoundingClientRect();
  const view = wrap.getBoundingClientRect();
  if (page.width === 0 || page.height === 0) {
    return;
  }
  const left = Math.max(0, view.left - page.left);
  const top = Math.max(0, view.top - page.top);
  const right = Math.min(page.width, view.right - page.left);
  const bottom = Math.min(page.height, view.bottom - page.top);
  const width = elements.minimap.clientWidth;
  const height = elements.minimap.clientHeight;
  const box = elements.minimapViewport;
  box.style.left = `${(left / page.width) * width}px`;
  box.style.top = `${(top / page.height) * height}px`;
  box.style.width = `${(Math.max(0, right - left) / page.width) * width}px`;
  box.style.height = `${(Math.max(0, bottom - top) / page.height) * height}px`;
}

function fact(element, value) {
  element.textContent = value; if (element === elements.factTime) elements.renderSpeed.textContent = `Render ${value}`;
}

function safe(callback) {
  try {
    return callback();
  } catch (error) {
    return { error: String(error?.message || error) };
  }
}

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function downloadBytes(bytes, name, type = 'application/octet-stream') {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

function displayValue(value) {
  if (value === null || value === undefined) return '–';
  if (typeof value === 'object' && value.error) return '–';
  return String(value);
}

function shortId(value) {
  if (!value || typeof value !== 'object' || value.error) return '–';
  const permanent = String(value.permanent ?? '');
  const changing = String(value.changing ?? '');
  const id = permanent || changing;
  return id ? `${id.slice(0, 12)}${id.length > 12 ? '…' : ''}` : '–';
}

function permissionSummary(permissions) {
  if (permissions === null || permissions === undefined) return 'unencrypted';
  if (typeof permissions === 'object' && permissions.error) return '–';
  if (typeof permissions !== 'object') return String(permissions);
  const denied = Object.entries(permissions)
    .filter(([, allowed]) => allowed === false)
    .map(([key]) => key);
  return denied.length === 0 ? 'all allowed' : `denied: ${denied.join(', ')}`;
}

function formatBoxSize(box) {
  if (!Array.isArray(box) || box.length !== 4) return 'none';
  const width = Math.round(box[2] - box[0]);
  const height = Math.round(box[3] - box[1]);
  return `${width} × ${height} pt`;
}

function describeBoxes(boxes) {
  if (!boxes || typeof boxes !== 'object' || boxes.error) return '–';
  const crop = boxes.cropBox ?? boxes.mediaBox;
  const media = boxes.mediaBox;
  const same =
    Array.isArray(crop) &&
    Array.isArray(media) &&
    crop.every((value, index) => Math.abs(value - media[index]) < 0.01);
  return same
    ? `media/crop ${formatBoxSize(crop)}`
    : `crop ${formatBoxSize(crop)} (media ${formatBoxSize(media)})`;
}

function collectDocumentFacts() {
  const document_ = state.document;
  const facts = {
    version: document_.version(),
    encrypted: document_.isEncrypted(),
    pages: safe(() => document_.pageCount()),
    declaredPages: safe(() => document_.declaredPageCount()),
    permissions: safe(() => document_.permissions()),
    linearization: safe(() => document_.linearization()),
    documentId: safe(() => document_.documentId()),
    info: safe(() => document_.infoFields()),
    metadataFields: safe(() => document_.metadataFields()),
    metadata: safe(() => document_.metadata()),
    isTagged: safe(() => document_.isTagged()),
    structureTree: safe(() => document_.structureTree()),
    outlines: safe(() => document_.outlines()),
    namedDestinations: safe(() => document_.namedDestinations()),
    openAction: safe(() => document_.openAction()),
    documentParts: safe(() => document_.documentParts()),
    requirements: safe(() => document_.requirements()),
    extensions: safe(() => document_.extensions()),
    outputIntents: safe(() => document_.outputIntents()),
    viewerPreferences: safe(() => document_.viewerPreferences()),
    attachments: safe(() => document_.attachments()),
    associatedFiles: safe(() => document_.associatedFiles()),
    pageLabels: safe(() => document_.pageLabels()),
  };
  state.documentFacts = facts;
  return facts;
}

function outlineList(items) {
  const list = element('ul', 'outline-tree');
  for (const item of items) {
    if (!item || typeof item !== 'object') continue;
    const entry = document.createElement('li');
    const row = element('div', 'outline-row');
    const children = Array.isArray(item.children) ? item.children : [];
    let toggle = null;
    let childrenList = null;
    if (children.length > 0) {
      const open = item.open === true;
      toggle = element('button', 'outline-toggle', open ? '▾' : '▸');
      toggle.type = 'button';
      toggle.setAttribute('aria-expanded', String(open));
      toggle.title = open ? 'Collapse bookmarks' : 'Expand bookmarks';
      childrenList = element('ul', 'outline-children');
      childrenList.hidden = !open;
      const ensureChildren = () => {
        if (childrenList.childElementCount === 0) {
          childrenList.append(...outlineList(children).children);
        }
      };
      if (open) ensureChildren();
      toggle.addEventListener('click', (event) => {
        event.stopPropagation();
        const opening = childrenList.hidden;
        if (opening) ensureChildren();
        childrenList.hidden = !opening;
        toggle.textContent = opening ? '▾' : '▸';
        toggle.setAttribute('aria-expanded', String(opening));
        toggle.title = opening ? 'Collapse bookmarks' : 'Expand bookmarks';
        if (opening) updateNavigationActive(state.page);
      });
    }
    const button = element('button', 'outline-link', item.title || '(untitled bookmark)');
    button.type = 'button';
    button.style.fontWeight = item.bold ? '600' : '400';
    button.style.fontStyle = item.italic ? 'italic' : 'normal';
    if (typeof item.page === 'number') {
      button.dataset.page = String(item.page - 1);
      button.title = `Go to page ${item.page}`;
      button.addEventListener('click', () => setPage(item.page - 1));
    } else {
      button.title = 'This bookmark has no page destination';
      button.disabled = true;
    }
    if (toggle) {
      row.append(toggle, button);
    } else {
      row.append(button);
    }
    entry.append(row);
    if (childrenList) {
      entry.append(childrenList);
    }
    list.append(entry);
  }
  return list;
}

function renderOutlinePanel(facts) {
  const node = elements.outline;
  const outlines = Array.isArray(facts.outlines) ? facts.outlines : [];
  const destinations = Array.isArray(facts.namedDestinations)
    ? facts.namedDestinations
    : [];
  node.replaceChildren();
  if (outlines.length === 0) {
    node.append(element('p', 'empty', 'No bookmarks.'));
  } else {
    node.append(outlineList(outlines));
  }
  if (destinations.length > 0) {
    const details = element('details', 'named-destinations');
    details.append(element('summary', '', `Named destinations (${destinations.length})`));
    const list = element('ul', 'plain-list');
    let built = false;
    const build = () => {
      if (built) return;
      built = true;
      for (const destination of destinations) {
        const entry = document.createElement('li');
        const button = element(
          'button',
          '',
          `${destination.name}${destination.page ? ` → page ${destination.page}` : ''}`,
        );
        button.type = 'button';
        button.disabled = typeof destination.page !== 'number';
        button.addEventListener('click', () => {
          if (typeof destination.page === 'number') setPage(destination.page - 1);
        });
        entry.append(button);
        list.append(entry);
      }
    };
    details.addEventListener('toggle', () => {
      if (details.open) build();
    });
    details.append(list);
    node.append(details);
  }
}

const METADATA_LABELS = [
  ['title', 'Title'],
  ['author', 'Author'],
  ['creator', 'Creator'],
  ['subject', 'Subject'],
  ['description', 'Description'],
  ['keywords', 'Keywords'],
  ['producer', 'Producer'],
  ['creationDate', 'Created'],
  ['modificationDate', 'Modified'],
];

function renderMetadataPanel(facts) {
  const node = elements.metadata;
  node.replaceChildren();
  const info = facts.info && !facts.info.error ? facts.info : null;
  const xmp = facts.metadataFields && !facts.metadataFields.error ? facts.metadataFields : null;
  const rows = [];
  for (const [key, label] of METADATA_LABELS) {
    const infoValue = info?.[key];
    const xmpValue = xmp?.[key];
    if (infoValue !== null && infoValue !== undefined && infoValue !== '') {
      rows.push([`Info · ${label}`, String(infoValue)]);
    }
    if (
      xmpValue !== null &&
      xmpValue !== undefined &&
      xmpValue !== '' &&
      String(xmpValue) !== String(infoValue ?? '')
    ) {
      rows.push([`XMP · ${label}`, String(xmpValue)]);
    }
  }
  if (rows.length === 0) {
    node.append(element('p', 'empty', 'No document metadata.'));
  } else {
    const grid = element('dl', 'metadata-grid');
    for (const [label, value] of rows) {
      grid.append(element('dt', '', label), element('dd', '', value));
    }
    node.append(grid);
  }
  if (typeof facts.metadata === 'string' && facts.metadata.length > 0) {
    const details = document.createElement('details');
    details.append(element('summary', '', `XMP packet (${facts.metadata.length} bytes)`));
    const pre = element('pre', 'inspector-json', facts.metadata);
    details.append(pre);
    node.append(details);
  }
}

function structureTree(node) {
  if (!node || typeof node !== 'object' || node.error) return null;
  const list = element('ul', 'outline-tree');
  const item = document.createElement('li');
  const parts = [String(node.kind ?? '(root)')];
  if (node.language) parts.push(`lang=${node.language}`);
  if (node.altText) parts.push(`alt=${JSON.stringify(node.altText)}`);
  if (node.actualText) parts.push(`actual=${JSON.stringify(node.actualText)}`);
  item.append(element('span', 'meta', parts.join(' · ')));
  const children = Array.isArray(node.children) ? node.children : [];
  if (children.length > 0) {
    const childList = element('ul', '');
    for (const child of children) {
      const entry = document.createElement('li');
      if (child && child.element) {
        const nested = structureTree(child.element);
        if (nested) {
          const first = nested.firstElementChild;
          entry.append(first ?? nested);
        }
      } else if (child && typeof child.content === 'number') {
        entry.append(element('span', 'empty', `content #${child.content}`));
      } else if (child && typeof child.marked === 'string') {
        entry.append(element('span', 'empty', `marked /${child.marked}`));
      }
      if (entry.childNodes.length > 0) childList.append(entry);
    }
    if (childList.childNodes.length > 0) item.append(childList);
  }
  list.append(item);
  return list;
}

function renderStructurePanel(facts) {
  const node = elements.structure;
  node.replaceChildren();
  if (facts.isTagged !== true) {
    node.append(element('p', 'empty', 'Not a tagged PDF.'));
    return;
  }
  const tree = structureTree(facts.structureTree);
  node.append(tree ?? element('p', 'empty', 'The structure tree is empty.'));
}

function renderAttachmentsPanel(facts) {
  const attachments = Array.isArray(facts.attachments) ? facts.attachments : [];
  elements.attachments.replaceChildren();
  if (attachments.length === 0) {
    elements.attachments.append(element('p', 'empty', 'No embedded attachments.'));
  } else {
    for (const file of attachments) {
      const entry = element('div', 'entry');
      const label = file.description || file.filename || file.name;
      entry.append(element('span', '', label));
      if (file.filename && file.filename !== label) {
        entry.append(element('span', 'meta', file.filename));
      }
      if (file.description && file.filename && file.description !== label) {
        entry.append(element('span', 'meta', file.description));
      }
      const button = element('button', '', 'Save');
      button.type = 'button';
      button.title = `Save embedded file ${file.name}`;
      button.addEventListener('click', () => {
        try {
          const data = state.document.attachmentData(file.name);
          downloadBytes(data, file.filename || file.name, 'application/octet-stream');
          status(`saved attachment ${file.name} (${data.length} bytes)`);
        } catch (error) {
          status(`attachment ${file.name}: ${error.message || error}`, true);
        }
      });
      entry.append(button);
      elements.attachments.append(entry);
    }
  }

  const associated = Array.isArray(facts.associatedFiles) ? facts.associatedFiles : [];
  elements.associatedFiles.replaceChildren();
  if (associated.length > 0) {
    elements.associatedFiles.append(element('p', 'empty', 'Associated files'));
    for (const file of associated) {
      const entry = element('div', 'entry');
      entry.append(element('span', '', file.filename || file.description || '(unnamed)'));
      const meta = [
        typeof file.page === 'number' ? `page ${file.page}` : null,
        file.relationship,
        file.description,
      ].filter(Boolean);
      if (meta.length > 0) entry.append(element('span', 'meta', meta.join(' · ')));
      elements.associatedFiles.append(entry);
    }
  }

  const intents = Array.isArray(facts.outputIntents) ? facts.outputIntents : [];
  elements.outputIntents.replaceChildren();
  if (intents.length > 0) {
    elements.outputIntents.append(element('p', 'empty', 'Output intents'));
    intents.forEach((intent, index) => {
      const entry = element('div', 'entry');
      const name =
        intent.outputConditionIdentifier || intent.info || intent.subtype || `output intent ${index + 1}`;
      entry.append(element('span', '', name));
      const meta = [intent.subtype, intent.registryName].filter(Boolean);
      if (meta.length > 0) entry.append(element('span', 'meta', meta.join(' · ')));
      const profile = safe(() => state.document.outputIntentProfile(index));
      if (profile instanceof Uint8Array && profile.length > 0) {
        const button = element('button', '', `Save profile (${profile.length} bytes)`);
        button.type = 'button';
        button.addEventListener('click', () => {
          downloadBytes(profile, `${String(name).replaceAll(/[^A-Za-z0-9._-]+/g, '_')}.icc`, 'application/octet-stream');
          status(`saved output profile ${name}`);
        });
        entry.append(button);
      }
      elements.outputIntents.append(entry);
    });
  }
}

function renderDocumentPanels() {
  if (!state.document || !state.documentFacts) return;
  const facts = state.documentFacts;
  fact(elements.factDeclaredPages, displayValue(facts.declaredPages));
  fact(elements.factPermissions, permissionSummary(facts.permissions));
  fact(
    elements.factLinearized,
    facts.linearization && !facts.linearization.error
      ? `yes (v${facts.linearization.version})`
      : facts.linearization === null || facts.linearization === undefined
        ? 'no'
        : '–',
  );
  fact(elements.factTagged, facts.isTagged === true ? 'yes' : 'no');
  fact(elements.factDocumentId, shortId(facts.documentId));
  const info = facts.info && !facts.info.error ? facts.info : null;
  const preferences = facts.viewerPreferences && !facts.viewerPreferences.error
    ? facts.viewerPreferences
    : null;
  const title =
    preferences?.displayDocTitle && info?.title ? String(info.title) : state.name;
  document.title = `pdf2 — ${title}`;
  renderOutlinePanel(facts);
  renderMetadataPanel(facts);
  renderStructurePanel(facts);
  renderAttachmentsPanel(facts);
  elements.documentJson.textContent = JSON.stringify(facts, null, 2);
}

function collectPageFacts(index) {
  const document_ = state.document;
  const labels = state.documentFacts?.pageLabels;
  const label = Array.isArray(labels) ? (labels[index] ?? null) : null;
  const content = safe(() => {
    const bytes = document_.pageContent(index);
    return { byteLength: bytes.length };
  });
  return {
    page: index + 1,
    label,
    boxes: safe(() => document_.pageBoxes(index)),
    userUnit: safe(() => document_.pageUserUnit(index)),
    usesTransparency: safe(() => document_.pageUsesTransparency(index)),
    links: safe(() => document_.links(index)),
    annotations: safe(() => document_.annotations(index)),
    measurements: safe(() => document_.measurements(index)),
    pagePieceInfo: safe(() => document_.pagePieceInfo(index)),
    geospatial: safe(() => document_.geospatial(index)),
    content,
  };
}

function pageFactsFor(index) {
  let facts = state.pageFacts.get(index);
  if (!facts) {
    facts = collectPageFacts(index);
    state.pageFacts.set(index, facts);
  }
  return facts;
}

function followLink(link) {
  if (!state.document || !link) return;
  if (link.action === 'goto' && typeof link.target === 'number') {
    setPage(link.target - 1);
    status(`followed a ${link.contents || 'link'} to page ${link.target}`);
    return;
  }
  if (link.action === 'uri') {
    const target = String(link.target ?? '');
    if (target.startsWith('#')) {
      const destination = safe(() => state.document.fragmentDestination(target));
      if (destination && typeof destination === 'object' && !destination.error && typeof destination.page === 'number') {
        setPage(destination.page - 1);
        status(`resolved ${target} to page ${destination.page}`);
      } else {
        status(`unresolved URI fragment ${target}`, true);
      }
    } else if (target) {
      globalThis.open(target, '_blank', 'noopener');
      status(`link: ${target}`);
    }
    return;
  }
  status(`link action: ${link.action}${link.target ? ` → ${link.target}` : ''}`);
}

function renderPageMarksPanel(facts) {
  const node = elements.pageMarks;
  node.replaceChildren();
  const links = Array.isArray(facts.links) ? facts.links : [];
  const annotations = Array.isArray(facts.annotations) ? facts.annotations : [];
  if (links.length === 0 && annotations.length === 0) {
    node.append(element('p', 'empty', 'No links or annotations on this page.'));
    return;
  }
  const list = element('ul', 'plain-list');
  for (const link of links) {
    const entry = document.createElement('li');
    const target =
      link.action === 'goto'
        ? typeof link.target === 'number'
          ? `page ${link.target}`
          : 'destination'
        : String(link.target ?? link.action);
    const button = element('button', '', `Link → ${target}`);
    button.type = 'button';
    button.title = link.contents || target;
    button.addEventListener('click', () => followLink(link));
    entry.append(button);
    list.append(entry);
  }
  for (const annotation of annotations) {
    if (annotation.subtype === 'Link') continue;
    const entry = document.createElement('li');
    const text = `${annotation.subtype}${annotation.contents ? `: ${annotation.contents}` : ''}`;
    entry.append(element('span', '', text));
    list.append(entry);
  }
  node.append(list);
}

function renderLinkOverlay(facts, base, pageHeight, layer = elements.linkLayer) {
  layer.replaceChildren();
  const links = Array.isArray(facts.links) ? facts.links : [];
  const annotations = Array.isArray(facts.annotations) ? facts.annotations : [];
  const place = (rect) => {
    if (!Array.isArray(rect) || rect.length !== 4) return null;
    const [x0, y0, x1, y1] = rect;
    return {
      left: x0 * base,
      top: (pageHeight - y1) * base,
      width: Math.max(2, (x1 - x0) * base),
      height: Math.max(2, (y1 - y0) * base),
    };
  };
  const styleCell = (cell, box) => {
    cell.style.left = `${box.left}px`;
    cell.style.top = `${box.top}px`;
    cell.style.width = `${box.width}px`;
    cell.style.height = `${box.height}px`;
  };
  for (const link of links) {
    const box = place(link.rect);
    if (!box) continue;
    const target = link.action === 'goto' && typeof link.target === 'number'
      ? `page ${link.target}`
      : String(link.target ?? link.action);
    const cell = link.action === 'uri' && !String(link.target ?? '').startsWith('#')
      ? element('a')
      : element('button');
    if (cell.tagName === 'A') {
      cell.href = String(link.target);
      cell.target = '_blank';
      cell.rel = 'noopener';
    } else {
      cell.type = 'button';
      cell.addEventListener('click', () => followLink(link));
    }
    cell.className = 'link';
    cell.title = `${link.action === 'goto' ? 'Go to' : 'Open'} ${target}${link.contents ? ` — ${link.contents}` : ''}`;
    cell.setAttribute('aria-label', cell.title);
    cell.dataset.action = link.action || '';
    styleCell(cell, box);
    layer.append(cell);
  }
  for (const annotation of annotations) {
    if (annotation.subtype === 'Link') continue;
    if (typeof annotation.flags === 'number' && (annotation.flags & 3) !== 0) continue;
    const box = place(annotation.rect);
    if (!box) continue;
    const cell = element('button', 'annotation');
    cell.type = 'button';
    cell.title = `${annotation.subtype}${annotation.contents ? `: ${annotation.contents}` : ''}`;
    cell.setAttribute('aria-label', cell.title);
    cell.dataset.action = 'annotation';
    cell.addEventListener('click', () => status(`annotation ${annotation.subtype}${annotation.contents ? `: ${annotation.contents}` : ''}`));
    styleCell(cell, box);
    layer.append(cell);
  }
}

function renderPagePanels(facts) {
  fact(elements.factPageLabel, facts.label ?? '–');
  fact(elements.factPageBoxes, describeBoxes(facts.boxes));
  fact(elements.factUserUnit, displayValue(facts.userUnit));
  fact(
    elements.factTransparency,
    facts.usesTransparency === true ? 'yes' : facts.usesTransparency === false ? 'no' : '–',
  );
  elements.pageLabel.textContent =
    facts.label && facts.label !== String(facts.page) ? `(${facts.label})` : '';
  renderPageMarksPanel(facts);
  elements.pageJson.textContent = JSON.stringify(facts, null, 2);
}

function lookupFieldChoices() {
  if (!state.document) return;
  const name = elements.fieldName.value.trim();
  if (!name) {
    elements.fieldLookupInfo.textContent = 'enter a field name';
    return;
  }
  try {
    const choices = state.document.fieldChoices(name);
    if (choices === null) {
      elements.fieldLookupInfo.textContent = `no field named ${name}`;
      return;
    }
    if (!Array.isArray(choices)) {
      elements.fieldLookupInfo.textContent = 'no choices returned';
      return;
    }
    elements.fieldLookupInfo.textContent =
      choices.length === 0
        ? `${name}: no options`
        : choices
            .map((choice) => choice.display || choice.export || '')
            .filter(Boolean)
            .join(', ');
  } catch (error) {
    elements.fieldLookupInfo.textContent = `field: ${error.message || error}`;
  }
}

function resolveFragmentInput() {
  if (!state.document) return;
  const uri = elements.fragmentUri.value.trim();
  if (!uri) {
    elements.fragmentInfo.textContent = 'enter a fragment';
    return;
  }
  const destination = safe(() => state.document.fragmentDestination(uri));
  if (destination && typeof destination === 'object' && !destination.error && typeof destination.page === 'number') {
    elements.fragmentInfo.textContent = `page ${destination.page} (${destination.kind})`;
    setPage(destination.page - 1);
  } else {
    elements.fragmentInfo.textContent = 'no matching destination';
  }
}

function applyFragment(hash) {
  if (!state.document || !hash) return false;
  const destination = safe(() => state.document.fragmentDestination(hash));
  if (destination && typeof destination === 'object' && !destination.error && typeof destination.page === 'number') {
    setPage(destination.page - 1);
    return true;
  }
  return false;
}

function loadSettings() {
  const settings = { continuous: false, thumbnails: true, remember: true };
  try {
    const stored = JSON.parse(localStorage.getItem(SETTINGS_KEY) || 'null');
    if (stored && typeof stored === 'object') {
      if (typeof stored.continuous === 'boolean') settings.continuous = stored.continuous;
      if (typeof stored.thumbnails === 'boolean') settings.thumbnails = stored.thumbnails;
      if (typeof stored.remember === 'boolean') settings.remember = stored.remember;
    }
  } catch {
    // Storage can be disabled or full; defaults are always valid.
  }
  return settings;
}

function saveSettings() {
  try {
    localStorage.setItem(
      SETTINGS_KEY,
      JSON.stringify({
        continuous: state.continuous,
        thumbnails: state.thumbnailsEnabled,
        remember: state.remember,
      }),
    );
  } catch {
    // The viewer still works when storage is unavailable.
  }
}

function loadLastLocation() {
  try {
    const stored = JSON.parse(localStorage.getItem(LAST_LOCATION_KEY) || 'null');
    if (
      stored &&
      typeof stored === 'object' &&
      Number.isInteger(stored.sampleIndex) &&
      stored.sampleIndex >= 0 &&
      Number.isInteger(stored.page) &&
      stored.page >= 0
    ) {
      return stored;
    }
  } catch {
    // Ignore unreadable locations and fall back to the default sample.
  }
  return null;
}

function writeLastLocation() {
  try {
    if (!state.remember || !state.document || state.sampleIndex === null) {
      localStorage.removeItem(LAST_LOCATION_KEY);
      return;
    }
    localStorage.setItem(
      LAST_LOCATION_KEY,
      JSON.stringify({ sampleIndex: state.sampleIndex, page: state.page }),
    );
  } catch {
    // Ignore storage failures; the current document remains usable.
  }
}

function pageSizeFor(index) {
  let size = state.pageSizes.get(index);
  if (!size) {
    try {
      const [width, height] = state.document.pageSize(index);
      size = [width, height];
    } catch {
      size = [612, 792];
    }
    state.pageSizes.set(index, size);
  }
  return size;
}

function labelForPage(index) {
  const labels = state.documentFacts?.pageLabels;
  return Array.isArray(labels) && labels[index] ? String(labels[index]) : String(index + 1);
}

function updateNavigationActive(index) {
  for (const button of elements.outline.querySelectorAll('button[data-page]')) {
    button.classList.toggle('active', Number(button.dataset.page) === index);
  }
  for (const button of elements.thumbnails.querySelectorAll('.thumbnail')) {
    button.classList.toggle('active', Number(button.dataset.page) === index);
  }
  const active = elements.thumbnails.querySelector(`.thumbnail[data-page="${index}"]`);
  const box = elements.thumbnails, area = box.getBoundingClientRect(), card = active?.getBoundingClientRect();
  if (card && area.height > 0) box.scrollTop += card.top < area.top ? card.top - area.top - 8 : card.bottom > area.bottom ? card.bottom - area.bottom + 8 : 0;
  elements.pageInput.value = String(index + 1);
  const pages = state.document ? safe(() => state.document.pageCount()) : null;
  if (typeof pages === 'number') {
    elements.pageInput.max = String(pages);
  }
}

function renderThumbnails() {
  if (state.thumbnailObserver) {
    state.thumbnailObserver.disconnect();
    state.thumbnailObserver = null;
  }
  if (state.thumbnailDrain !== null) {
    clearTimeout(state.thumbnailDrain);
    state.thumbnailDrain = null;
  }
  state.thumbnailQueue.length = 0;
  elements.thumbnails.replaceChildren();
  if (!state.document || !state.thumbnailsEnabled) {
    return;
  }
  const pages = safe(() => state.document.pageCount());
  if (typeof pages !== 'number') {
    return;
  }
  const observer =
    typeof IntersectionObserver === 'function'
      ? new IntersectionObserver(
          (entries) => {
            for (const entry of entries) {
              if (entry.isIntersecting) {
                observer.unobserve(entry.target);
                enqueueThumbnail(entry.target);
              }
            }
          },
          { root: elements.thumbnails, rootMargin: '160px' },
        )
      : null;
  const dpr = Math.min(globalThis.devicePixelRatio || 1, 2);
  for (let index = 0; index < pages; index += 1) {
    const button = element('button', 'thumbnail');
    button.type = 'button';
    button.dataset.page = String(index);
    button.title = `Go to page ${labelForPage(index)}`;
    const canvas = document.createElement('canvas');
    const [pageWidth, pageHeight] = pageSizeFor(index);
    canvas.width = Math.max(1, Math.round(THUMBNAIL_WIDTH * dpr));
    canvas.height = Math.max(1, Math.round((canvas.width * pageHeight) / Math.max(pageWidth, 1)));
    const label = element('span', '', labelForPage(index));
    button.append(canvas, label);
    button.addEventListener('click', () => setPage(index));
    elements.thumbnails.append(button);
    if (observer) {
      observer.observe(button);
    } else if (index < 12) {
      enqueueThumbnail(button);
    }
  }
  state.thumbnailObserver = observer;
  updateNavigationActive(state.page);
}

function enqueueThumbnail(button) {
  if (!state.document || !state.thumbnailsEnabled || button.dataset.rendered === '1') {
    return;
  }
  if (state.thumbnailQueue.some((job) => job.button === button)) {
    return;
  }
  state.thumbnailQueue.push({
    document: state.document,
    index: Number(button.dataset.page),
    button,
    canvas: button.querySelector('canvas'),
  });
  if (state.thumbnailDrain === null) {
    state.thumbnailDrain = setTimeout(drainThumbnails, 0);
  }
}

function drainThumbnails() {
  state.thumbnailDrain = null;
  if (!state.document || !state.thumbnailsEnabled) {
    state.thumbnailQueue.length = 0;
    return;
  }
  const job = state.thumbnailQueue.shift();
  if (!job) {
    return;
  }
  if (job.document === state.document) {
    try {
      const [width] = pageSizeFor(job.index);
      const dpr = Math.min(globalThis.devicePixelRatio || 1, 2);
      const scale = Math.max(0.02, Math.min(2, (THUMBNAIL_WIDTH * dpr) / Math.max(width, 1)));
      layerCanvas(job.document, job.index, scale, job.canvas);
      job.canvas.dataset.rendered = '1';
    } catch {
      job.button.dataset.failed = 'true';
    }
  }
  if (state.thumbnailQueue.length > 0) {
    state.thumbnailDrain = setTimeout(drainThumbnails, 0);
  }
}

function fillTextPanel(index, notes) {
  try {
    const text = (state.document.text(index) || '').trim();
    elements.text.textContent = text.length > 0 ? text.slice(0, 800) : '(no extractable text)';
  } catch (error) {
    elements.text.textContent = `text extraction unavailable\n${error.message || error}`;
    notes.push('its text cannot be extracted');
  }
}

function buildContinuousTextLayer(entry) {
  if (!entry.textLayer) {
    return;
  }
  let cached = state.glyphs.get(entry.index);
  if (!cached) {
    try {
      cached = {
        numbers: state.document.glyphs(entry.index),
        texts: state.document.glyphTexts(entry.index),
      };
    } catch {
      entry.textLayer.replaceChildren();
      return;
    }
    state.glyphs.set(entry.index, cached);
  }
  const numbers = cached.numbers;
  const texts = cached.texts;
  const layer = entry.textLayer;
  layer.replaceChildren();
  layer.style.width = `${entry.cssWidth}px`;
  layer.style.height = `${entry.cssHeight}px`;
  for (let index = 0; index < texts.length; index += 1) {
    const [x, y, advance, size] = Array.from(numbers.slice(index * 4, index * 4 + 4));
    const width = Math.max(1, advance * entry.scale);
    const height = Math.max(1, size * entry.scale);
    const span = document.createElement('span');
    span.textContent = texts[index];
    span.style.left = `${x * entry.scale}px`;
    span.style.top = `${(entry.height - y - size) * entry.scale}px`;
    span.style.width = `${width}px`;
    span.style.height = `${height}px`;
    span.style.fontSize = `${height}px`;
    layer.append(span);
  }
}

function scrollContinuousToPage(index) {
  const dom = state.continuousDom;
  const entry = dom?.entries[index];
  if (!entry) {
    return;
  }
  elements.canvasWrap.scrollTop = Math.max(0, entry.top - 8);
}

function activePageFromScroll(dom) {
  const scrollTop = elements.canvasWrap.scrollTop;
  for (const entry of dom.entries) {
    if (entry.top + entry.cssHeight > scrollTop + 1) {
      return entry.index;
    }
  }
  return Math.max(0, dom.entries.length - 1);
}

function visibleContinuousEntries(dom) {
  const wrap = elements.canvasWrap;
  const viewHeight = Math.max(wrap.clientHeight || 0, 600);
  const viewTop = wrap.scrollTop;
  const viewBottom = viewTop + viewHeight;
  const margin = Math.max(320, viewHeight * 0.75);
  return dom.entries.filter(
    (entry) => entry.top + entry.cssHeight >= viewTop - margin && entry.top <= viewBottom + margin,
  );
}

function renderVisibleContinuous() {
  if (!state.continuous || !state.document || !state.continuousDom || state.continuousDom.doc !== state.document) {
    return;
  }
  const dom = state.continuousDom;
  const dpr = Math.min(globalThis.devicePixelRatio || 1, 2);
  for (const entry of visibleContinuousEntries(dom)) {
    const key = `${entry.scale.toFixed(6)}:${dpr}`;
    if (entry.renderedKey === key) {
      continue;
    }
    try {
      const started = performance.now();
      const report = JSON.parse(
        layerCanvas(state.document, entry.index, entry.scale * dpr, entry.canvas) || '{}',
      );
      entry.elapsed = performance.now() - started;
      entry.report = report;
    } catch (error) {
      entry.elapsed = 0;
      entry.report = { error: String(error?.message || error) };
    }
    entry.renderedKey = key;
    entry.canvas.dataset.rendered = '1';
    buildContinuousTextLayer(entry);
    renderLinkOverlay(pageFactsFor(entry.index), entry.scale, entry.height, entry.linkLayer);
  }
}

function updateActivePageContinuous() {
  const dom = state.continuousDom;
  const entry = dom?.entries[state.page];
  if (!entry) {
    return;
  }
  for (const candidate of dom.entries) {
    candidate.node.classList.toggle('active', candidate.index === state.page);
  }
  const facts = pageFactsFor(state.page);
  const pages = dom.entries.length;
  elements.pageInfo.textContent = `${state.page + 1} / ${pages}`;
  elements.pageLabel.textContent =
    facts.label && facts.label !== String(state.page + 1) ? `(${facts.label})` : '';
  elements.zoomInfo.textContent =
    typeof state.zoom === 'number' ? `${Math.round(state.zoom * 100)}%` : state.zoom;
  elements.prev.disabled = state.page === 0;
  elements.next.disabled = state.page >= pages - 1;
  fact(elements.factPages, String(pages));
  fact(elements.factSize, `${Math.round(entry.width)} × ${Math.round(entry.height)} pt`);
  renderPagePanels(facts);
  updateNavigationActive(state.page);
  const report = entry.report && !entry.report.error ? entry.report : {};
  const reasons = Object.entries(report);
  fact(
    elements.factSkipped,
    report.error
      ? entry.report.error
      : reasons.length === 0
        ? 'nothing'
        : reasons.map(([reason, count]) => `${reason} ×${count}`).join(', '),
  );
  fact(elements.factTime, `${(entry.elapsed ?? 0).toFixed(1)} ms (continuous)`);
  const notes = [];
  if (reasons.length > 0) {
    notes.push(
      `the page uses ${reasons
        .map(([reason]) => reason.replace(/^font:/, 'the font '))
        .join(', ')}`,
    );
  }
  fillTextPanel(state.page, notes);
  status(
    `${state.name}: PDF ${state.document.version()}, ${pages} page(s), page ${state.page + 1} (continuous)` +
      (notes.length > 0 ? ` — ${notes.join('; ')}` : ''),
  );
}

function renderContinuous() {
  if (!state.document) {
    return;
  }
  const document_ = state.document;
  const pages = safe(() => document_.pageCount());
  if (typeof pages !== 'number') {
    return;
  }
  elements.canvasWrap.classList.add('continuous');
  elements.continuousPages.classList.add('visible');
  elements.minimapBox.classList.remove('visible');
  const wrap = elements.canvasWrap;
  let dom = state.continuousDom;
  const oldActive = dom?.doc === document_ ? dom.entries[state.page] : null;
  const oldTop = oldActive?.top ?? 0;
  const oldHeight = oldActive?.cssHeight ?? 0;
  const relative =
    dom?.initialized && oldHeight > 0
      ? Math.min(1, Math.max(0, (wrap.scrollTop - oldTop) / oldHeight))
      : 0;
  if (!dom || dom.doc !== document_ || dom.entries.length !== pages) {
    elements.continuousPages.replaceChildren();
    const entries = [];
    for (let index = 0; index < pages; index += 1) {
      const [width, height] = pageSizeFor(index);
      const node = element('div', 'continuous-page');
      node.dataset.page = String(index);
      const canvas = document.createElement('canvas');
      canvas.width = 0;
      canvas.height = 0;
      const textLayer = element('div', 'text-layer');
      const linkLayer = element('div', 'link-layer');
      const stamp = element('span', 'page-stamp', labelForPage(index));
      node.append(canvas, textLayer, linkLayer, stamp);
      elements.continuousPages.append(node);
      entries.push({
        index,
        node,
        canvas,
        textLayer,
        linkLayer,
        stamp,
        width,
        height,
        top: 0,
        cssWidth: 0,
        cssHeight: 0,
        scale: 1,
        renderedKey: null,
        report: {},
        elapsed: 0,
      });
    }
    dom = { doc: document_, entries, initialized: false };
    state.continuousDom = dom;
  }
  let y = 0;
  for (const entry of dom.entries) {
    const scale = scaleFor(entry.width, entry.height);
    const cssWidth = Math.max(1, Math.round(entry.width * scale));
    const cssHeight = Math.max(1, Math.round(entry.height * scale));
    entry.scale = scale;
    entry.cssWidth = cssWidth;
    entry.cssHeight = cssHeight;
    entry.top = y;
    entry.node.style.width = `${cssWidth}px`;
    entry.node.style.height = `${cssHeight}px`;
    y += cssHeight + CONTINUOUS_GAP;
  }
  if (!dom.initialized) {
    scrollContinuousToPage(state.page);
  } else if (oldHeight > 0) {
    const current = dom.entries[state.page];
    if (current) {
      wrap.scrollTop = Math.max(0, current.top + relative * current.cssHeight);
    }
  }
  dom.initialized = true;
  renderVisibleContinuous();
  updateActivePageContinuous();
}

function scheduleContinuousScroll() {
  if (state.continuousFrame !== null) {
    return;
  }
  state.continuousFrame = requestAnimationFrame(() => {
    state.continuousFrame = null;
    if (!state.continuous || !state.document || !state.continuousDom) {
      return;
    }
    const dom = state.continuousDom;
    const active = activePageFromScroll(dom);
    const changed = active !== state.page;
    if (changed) {
      state.page = active;
    }
    renderVisibleContinuous();
    if (changed) {
      writeLastLocation();
      updateActivePageContinuous();
    }
  });
}

function updateSettingsFromControls() {
  const previousContinuous = state.continuous;
  const previousThumbnails = state.thumbnailsEnabled;
  const previousRemember = state.remember;
  state.continuous = elements.settingContinuous.checked;
  state.thumbnailsEnabled = elements.settingThumbnails.checked;
  state.remember = elements.settingRemember.checked;
  elements.thumbnailSection.hidden = !state.thumbnailsEnabled;
  saveSettings();
  if (!state.document) {
    return;
  }
  if (previousContinuous !== state.continuous) {
    if (state.continuous) {
      elements.canvasWrap.classList.add('continuous');
      elements.continuousPages.classList.add('visible');
      elements.minimapBox.classList.remove('visible');
    } else {
      elements.canvasWrap.classList.remove('continuous');
      elements.continuousPages.classList.remove('visible');
      state.continuousDom = null;
      elements.continuousPages.replaceChildren();
    }
    render();
  }
  if (previousThumbnails !== state.thumbnailsEnabled) {
    renderThumbnails();
  }
  if (!previousRemember && state.remember) {
    writeLastLocation();
  }
}

async function render() {
  if (!state.document) {
    return;
  }
  const token = ++state.renderToken;
  if (state.continuous) {
    renderContinuous();
    return;
  }
  elements.canvasWrap.classList.remove('continuous');
  elements.continuousPages.classList.remove('visible');
  try {
    const [width, height] = state.document.pageSize(state.page);
    const base = scaleFor(width, height);
    const pageFacts = pageFactsFor(state.page);
    const dpr = Math.min(globalThis.devicePixelRatio || 1, 2);
    const started = performance.now();
    const skipped = JSON.parse(
      layerCanvas(state.document, state.page, base * dpr, elements.canvas) || '{}',
    );
    const elapsed = performance.now() - started;
    if (token !== state.renderToken) {
      return;
    }
    elements.canvas.style.width = `${Math.round(width * base)}px`;
    elements.canvas.style.height = `${Math.round(height * base)}px`;
    state.canvasWidth = width * base;
    state.canvasHeight = height * base;
    // The text layer is rebuilt with every render: the geometry moves with the
    // page and the zoom, and a stale layer would select the wrong words.
    buildTextLayer(base, height);
    // The find mark is drawn from the same geometry, at this render's scale: a
    // zoom rebuilds the layer, so the mark has to be rebuilt with it.
    paintHits();
    renderLinkOverlay(pageFacts, base, height);
    if (state.panelsFor !== state.page || state.panelsDoc !== state.document) {
      state.panelsFor = state.page;
      state.panelsDoc = state.document;
      renderPagePanels(pageFacts);
    }
    const pages = state.document.pageCount();
    elements.pageInfo.textContent = `${state.page + 1} / ${pages}`;
    elements.zoomInfo.textContent =
      typeof state.zoom === 'number' ? `${Math.round(base * 100)}%` : state.zoom;
    renderMinimap();
    elements.prev.disabled = state.page === 0;
    elements.next.disabled = state.page >= pages - 1;
    updateNavigationActive(state.page);
    fact(elements.factPages, String(pages));
    fact(elements.factSize, `${Math.round(width)} × ${Math.round(height)} pt`);
    fact(elements.factTime, `${elapsed.toFixed(1)} ms at ${base.toFixed(2)}×`);
    const skippedReasons = Object.entries(skipped);
    fact(
      elements.factSkipped,
      skippedReasons.length === 0
        ? 'nothing'
        : skippedReasons.map(([reason, count]) => `${reason} ×${count}`).join(', '),
    );
    // Text extraction can fail for a page the renderer draws perfectly well —
    // composite fonts without ToUnicode, for one — so it gets its own report
    // instead of taking the render down with it.
    let notes = [];
    if (skippedReasons.length > 0) {
      notes.push(
        `the page is blank where it used ${skippedReasons
          .map(([reason]) => reason.replace(/^font:/, 'the font '))
          .join(', ')}`,
      );
    }
    try {
      const text = (state.document.text(state.page) || '').trim();
      elements.text.textContent = text.length > 0 ? text.slice(0, 800) : '(no extractable text)';
    } catch (error) {
      elements.text.textContent = `text extraction unavailable\n${error.message || error}`;
      notes.push('its text cannot be extracted');
    }
    status(
      `${state.name}: PDF ${state.document.version()}, ${pages} page(s), ` +
        `rendered page ${state.page + 1} in ${elapsed.toFixed(1)} ms` +
        (notes.length > 0 ? ` — ${notes.join('; ')}` : ''),
    );
  } catch (error) {
    status(`${state.name}: ${error.message || error}`, true);
  }
}

function looksEncrypted(error) {
  return /password|encrypt|decrypt|security/i.test(String(error.message || error));
}

// The select is the visible record of what is loaded: the chosen sample keeps
// its own option, and a dropped file gets an option of its own so the control
// never shows something that is not on screen.
function selectSource(sampleIndex, label) {
  const custom = elements.sample.querySelector('option[data-custom]');
  if (custom) {
    custom.remove();
  }
  if (sampleIndex !== null) {
    elements.sample.value = String(sampleIndex);
    return;
  }
  const option = document.createElement('option');
  option.value = 'custom';
  option.dataset.custom = 'true';
  option.textContent = label;
  elements.sample.prepend(option);
  elements.sample.value = 'custom';
}

async function showDocument(bytes, name, password, source) {
  state.pending = null;
  try {
    state.document = open(bytes, password ?? null);
    state.glyphs.clear();
    state.spanTexts.clear();
    state.pageFacts.clear();
    state.pageSizes.clear();
    state.documentFacts = null;
    state.continuousDom = null;
    state.continuousFrame = null;
    elements.continuousPages.replaceChildren();
    if (state.thumbnailObserver) {
      state.thumbnailObserver.disconnect();
      state.thumbnailObserver = null;
    }
    if (state.thumbnailDrain !== null) {
      clearTimeout(state.thumbnailDrain);
      state.thumbnailDrain = null;
    }
    state.thumbnailQueue.length = 0;
    elements.thumbnails.replaceChildren();
    state.panelsFor = null;
    state.panelsDoc = null;
    state.bytes = bytes;
    state.name = name;
    state.password = password ?? null;
    state.page = Math.min(Math.max(0, Number(source.page) || 0), Math.max(0, state.document.pageCount() - 1));
    state.sampleIndex = source.sampleIndex ?? null;
    elements.passwordRow.classList.remove('visible');
    selectSource(source.sampleIndex ?? null, name);
    fact(elements.factVersion, state.document.version());
    fact(elements.factEncrypted, state.document.isEncrypted() ? 'yes' : 'no');
    elements.download.disabled = false;
    elements.download.textContent = `Download ${name}`;
    elements.exportPng.disabled = false;
    elements.fieldLookupInfo.textContent = '';
    elements.fragmentInfo.textContent = '';
    document.title = `pdf2 — ${name}`;
    collectDocumentFacts();
    renderDocumentPanels(); editor.sync();
    syncLayerPanel(state.document, afterLayerChange);
    await render();
    fact(elements.factName, name);
    renderThumbnails();
    writeLastLocation();
    if (location.hash) applyFragment(location.hash);
  } catch (error) {
    elements.download.disabled = true;
    elements.exportPng.disabled = true;
    if (looksEncrypted(error) && !password) {
      state.sampleIndex = source.sampleIndex ?? null;
      state.pending = { bytes, name, source };
      selectSource(source.sampleIndex ?? null, name);
      elements.passwordRow.classList.add('visible');
      elements.password.focus();
      status(`${name}: encrypted — enter the password to open it`, true);
      return;
    }
    state.document = null;
    syncLayerPanel(null, afterLayerChange);
    state.documentFacts = null;
    state.pageFacts.clear();
    elements.thumbnails.replaceChildren();
    elements.continuousPages.replaceChildren();
    elements.canvasWrap.classList.remove('continuous');
    fact(elements.factName, name);
    elements.linkLayer.replaceChildren();
    status(`${name}: ${error.message || error}`, true);
  }
}

function setPage(index) {
  const page = clampPage(index);
  if (state.continuous) {
    state.page = page;
    if (state.continuousDom && state.continuousDom.doc === state.document) {
      scrollContinuousToPage(page);
      renderVisibleContinuous();
      updateActivePageContinuous();
    } else {
      render();
    }
    writeLastLocation();
    return;
  }
  if (page === state.page) {
    return;
  }
  state.page = page;
  writeLastLocation();
  render();
}

function zoomTo(scale) {
  state.zoom = scale;
  render();
}

function zoomBy(direction) {
  const [width, height] = state.document ? state.document.pageSize(state.page) : [612, 792];
  const current = scaleFor(width, height);
  const candidates = ZOOM_STEPS.filter((step) =>
    direction > 0 ? step > current + 0.01 : step < current - 0.01,
  );
  if (candidates.length === 0) {
    return;
  }
  zoomTo(direction > 0 ? candidates[0] : candidates[candidates.length - 1]);
}

async function loadSample(index, page = 0) {
  const sample = SAMPLES[index]; if (!sample) return;
  const bytes = sample.generated ? buildMultilingualSample(module) : new Uint8Array(await (await fetch(sample.file)).arrayBuffer());
  const name = sample.file ? sample.file.split('/').pop() : `${sample.generated}.pdf`;
  await showDocument(bytes, name, sample.password ?? null, { sampleIndex: index });
  if (page > 0) setPage(page);
}

function fileChosen(file) {
  if (!file) {
    return;
  }
  const reader = new FileReader();
  reader.onload = () => showDocument(new Uint8Array(reader.result), file.name, null, {});
  reader.readAsArrayBuffer(file);
}

for (const [index, sample] of SAMPLES.entries()) {
  const option = document.createElement('option');
  option.value = String(index);
  option.textContent = sample.title;
  elements.sample.append(option);
}
const placeholder = document.createElement('option');
placeholder.value = '';
placeholder.textContent = 'Bundled samples…';
elements.sample.prepend(placeholder);

elements.sample.addEventListener('change', (event) => {
  const value = event.target.value;
  if (value !== '' && value !== 'custom') {
    loadSample(Number(value));
  }
});

elements.file.addEventListener('change', (event) => fileChosen(event.target.files[0]));

elements.download.addEventListener('click', () => {
  if (!state.bytes) {
    return;
  }
  const url = URL.createObjectURL(new Blob([state.bytes], { type: 'application/pdf' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = state.name === '–' ? 'document.pdf' : state.name;
  link.click();
  URL.revokeObjectURL(url);
});

elements.exportPng.addEventListener('click', async () => {
  if (!state.document) {
    return;
  }
  try {
    const [width, height] = state.document.pageSize(state.page);
    const scale = 2;
    const pixels = layerPixels(state.document, state.page, scale);
    const pixelWidth = Math.max(1, Math.round(width * scale));
    const pixelHeight = Math.max(1, Math.round(height * scale));
    if (pixels.length !== pixelWidth * pixelHeight * 4) {
      throw new Error(
        `renderPage returned ${pixels.length} bytes for ${pixelWidth}×${pixelHeight} pixels`,
      );
    }
    const canvas = document.createElement('canvas');
    canvas.width = pixelWidth;
    canvas.height = pixelHeight;
    const context = canvas.getContext('2d');
    context.putImageData(new ImageData(pixels, pixelWidth, pixelHeight), 0, 0);
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
    if (!blob) throw new Error('could not encode the page as PNG');
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `${state.name.replace(/\.pdf$/i, '')}-page-${state.page + 1}.png`;
    link.click();
    URL.revokeObjectURL(url);
    status(`exported ${pixelWidth}×${pixelHeight} PNG of page ${state.page + 1}`);
  } catch (error) {
    status(`PNG export: ${error.message || error}`, true);
  }
});

elements.fieldLookup.addEventListener('click', lookupFieldChoices);
elements.fieldName.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') {
    event.preventDefault();
    lookupFieldChoices();
  }
});
elements.fragmentLookup.addEventListener('click', resolveFragmentInput);
elements.fragmentUri.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') {
    event.preventDefault();
    resolveFragmentInput();
  }
});
window.addEventListener('hashchange', () => {
  if (location.hash) applyFragment(location.hash);
});

for (const [index, feature] of FEATURES.entries()) {
  const item = document.createElement('li');
  const button = document.createElement('button');
  button.type = 'button';
  const sample = SAMPLES[feature.sample];
  const where = sample.file ? sample.file.split('/').pop() : `${sample.generated}.pdf`;
  button.innerHTML = `${feature.label} <span class="where">${where}${
    feature.sample === 3 ? ` · page ${feature.page + 1}` : ''
  }</span>`;
  button.addEventListener('click', () => loadSample(feature.sample, feature.page));
  item.append(button);
  elements.features.append(item);
}

elements.prev.addEventListener('click', () => setPage(state.page - 1));
elements.next.addEventListener('click', () => setPage(state.page + 1));
elements.copySelection.addEventListener('click', async () => {
  const text = selectedText();
  if (!text) {
    return;
  }
  try {
    await navigator.clipboard.writeText(text);
    elements.selectionInfo.textContent = `copied ${text.length} character(s)`;
  } catch {
    elements.selectionInfo.textContent = 'the clipboard is not available';
  }
});

document.addEventListener('selectionchange', () => {
  const text = selectedText().trim();
  elements.copySelection.disabled = text.length === 0;
  elements.selectionInfo.textContent = text.length === 0 ? '' : text;
  paintSelection();
});

elements.find.addEventListener('input', () => {
  runFind(elements.find.value.trim());
});
elements.find.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') {
    event.preventDefault();
    runFind(elements.find.value.trim(), event.shiftKey ? -1 : 1);
  }
});
elements.findNext.addEventListener('click', () => runFind(elements.find.value.trim(), 1));
elements.findPrev.addEventListener('click', () => runFind(elements.find.value.trim(), -1));

elements.zoomIn.addEventListener('click', () => zoomBy(1));
elements.zoomOut.addEventListener('click', () => zoomBy(-1));
elements.fit.addEventListener('click', () => zoomTo('fit'));
elements.fitPage.addEventListener('click', () => zoomTo('page'));

elements.canvasWrap.addEventListener(
  'scroll',
  () => {
    if (state.continuous) {
      scheduleContinuousScroll();
    } else {
      updateViewport();
    }
  },
  { passive: true },
);

let draggingMinimap = false;
function gotoMinimap(event) {
  const canvas = elements.canvas;
  const wrap = elements.canvasWrap;
  const inner = elements.minimapInner.getBoundingClientRect();
  if (inner.width === 0 || inner.height === 0) {
    return;
  }
  const fx = Math.min(1, Math.max(0, (event.clientX - inner.left) / inner.width));
  const fy = Math.min(1, Math.max(0, (event.clientY - inner.top) / inner.height));
  const page = canvas.getBoundingClientRect();
  const view = wrap.getBoundingClientRect();
  // Move the point under the cursor to the middle of the viewer.
  wrap.scrollLeft += page.left + fx * page.width - (view.left + wrap.clientWidth / 2);
  wrap.scrollTop += page.top + fy * page.height - (view.top + wrap.clientHeight / 2);
  updateViewport();
}

elements.minimapInner.addEventListener('pointerdown', (event) => {
  draggingMinimap = true;
  elements.minimapInner.setPointerCapture(event.pointerId);
  gotoMinimap(event);
});
elements.minimapInner.addEventListener('pointermove', (event) => {
  if (draggingMinimap) {
    gotoMinimap(event);
  }
});
elements.minimapInner.addEventListener('pointerup', (event) => {
  draggingMinimap = false;
  elements.minimapInner.releasePointerCapture(event.pointerId);
});
elements.minimapInner.addEventListener('pointercancel', () => {
  draggingMinimap = false;
});

elements.password.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && state.pending) {
    const pending = state.pending;
    showDocument(pending.bytes, pending.name, elements.password.value, pending.source);
  }
});

window.addEventListener('keydown', (event) => {
  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLSelectElement) {
    return;
  }
  if (event.key === 'ArrowLeft') {
    setPage(state.page - 1);
  } else if (event.key === 'ArrowRight') {
    setPage(state.page + 1);
  } else if (event.key === '+' || event.key === '=') {
    zoomBy(1);
  } else if (event.key === '-') {
    zoomBy(-1);
  } else if (event.key === 'f') {
    zoomTo('fit');
  } else if (event.key === 'p') {
    zoomTo('page');
  }
});

let dragDepth = 0;
window.addEventListener('dragenter', (event) => {
  event.preventDefault();
  dragDepth += 1;
  elements.viewer.classList.add('dragging');
});
window.addEventListener('dragover', (event) => event.preventDefault());
window.addEventListener('dragleave', () => {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0) {
    elements.viewer.classList.remove('dragging');
  }
});
window.addEventListener('drop', (event) => {
  event.preventDefault();
  dragDepth = 0;
  elements.viewer.classList.remove('dragging');
  fileChosen(event.dataTransfer?.files?.[0]);
});

let resizeTimer = null;
let wrapWidth = elements.canvasWrap.clientWidth;
new ResizeObserver((entries) => {
  const box = entries[entries.length - 1].contentRect;
  const widthChanged = Math.abs(box.width - wrapWidth) > 0.5;
  if (widthChanged) {
    wrapWidth = box.width;
  }
  if (!state.document) {
    return;
  }
  if (state.continuous) {
    if (widthChanged) {
      clearTimeout(resizeTimer);
      resizeTimer = setTimeout(render, 120);
    }
    return;
  }
  if (typeof state.zoom === 'number') {
    updateViewport();
    return;
  }
  // Rendering changes the wrap's *height* in the fit modes, so a render that
  // re-renders on every resize chases its own output. Only a width change — the
  // window, the layout — needs a new page; a height change just moves the
  // minimap's rectangle.
  if (!widthChanged) {
    updateViewport();
    return;
  }
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(render, 120);
}).observe(elements.canvasWrap);

elements.pageInput.addEventListener('change', () => {
  const value = Number(elements.pageInput.value);
  if (Number.isFinite(value)) {
    setPage(Math.round(value) - 1);
  }
});
elements.pageInput.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') {
    event.preventDefault();
    const value = Number(elements.pageInput.value);
    if (Number.isFinite(value)) {
      setPage(Math.round(value) - 1);
    }
  }
});

const initialSettings = loadSettings();
state.continuous = initialSettings.continuous;
state.thumbnailsEnabled = initialSettings.thumbnails;
state.remember = initialSettings.remember;
elements.settingContinuous.checked = state.continuous;
elements.settingThumbnails.checked = state.thumbnailsEnabled;
elements.settingRemember.checked = state.remember;
elements.thumbnailSection.hidden = !state.thumbnailsEnabled;
elements.settingContinuous.addEventListener('change', updateSettingsFromControls);
elements.settingThumbnails.addEventListener('change', updateSettingsFromControls);
elements.settingRemember.addEventListener('change', updateSettingsFromControls);

let initialSample = 0;
let initialPage = 0;
if (state.remember) {
  const last = loadLastLocation();
  if (last && SAMPLES[last.sampleIndex]) {
    initialSample = last.sampleIndex;
    initialPage = last.page;
  }
}

// The binary gets the same stamp as the module: GitHub Pages serves both with
// a cache lifetime, so a browser that loaded the demo minutes ago can hold the
// previous `pdf2_wasm_bg.wasm` while `app.js` and `pdf2_wasm.js` refresh. The
// import stamp alone then pairs a new module with last week's binary, and the
// page renders the old build — the diagonal-stroke CFF glyphs a fix had already
// removed reappearing until the cache expired.
await init({ module_or_path: `./pkg/pdf2_wasm_bg.wasm?v=${encodeURIComponent(stamp.build)}` });
await loadSample(initialSample, initialPage);
