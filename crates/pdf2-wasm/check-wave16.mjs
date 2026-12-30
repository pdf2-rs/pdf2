// Node-side tests for wave 16 annotation properties: review state, highlight
// mode, line endings, popup links and optional-content assignment.

import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

function expect(condition, message) {
  if (!condition) throw new Error(message);
}
function refuses(action, message) {
  let threw = false;
  try {
    action();
  } catch {
    threw = true;
  }
  expect(threw, message);
}
function simplePdf(objects) {
  let out = '%PDF-2.0\n';
  const offsets = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

function fixture() {
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /OCProperties 7 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>',
    '<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] >>',
    '<< /Type /Annot /Subtype /Popup /Rect [60 10 160 80] >>',
    '<< /Type /Annot /Subtype /Line /Rect [10 50 80 80] /L [10 50 80 80] >>',
    '<< /OCGs [8 0 R] /D << /BaseState /ON /ON [8 0 R] >> >>',
    '<< /Type /OCG /Name (Layer A) >>',
  ]);
}

const doc = wasm.open(fixture(), undefined);
expect(doc.pageAnnotationReviewStates(0).every((value) => value === null), 'initial states');
expect(doc.pageAnnotationHighlightModes(0).every((value) => value === null), 'initial modes');
expect(doc.pageAnnotationLineEndings(0).every((value) => value === null), 'initial endings');
expect(doc.pageAnnotationPopups(0).every((value) => value === null), 'initial popups');
expect(doc.pageAnnotationOptionalContent(0).every((value) => value === null), 'initial layers');

const withState = wasm.open(doc.setAnnotationReviewState(0, 0, 'Review', 'Accepted'), undefined);
const state = withState.pageAnnotationReviewStates(0)[0];
expect(
  state && state.model === 'Review' && state.state === 'Accepted',
  `setAnnotationReviewState: ${JSON.stringify(state)}`,
);
expect(withState.pageAnnotationReviewStates(0)[1] === null, 'other states stay null');
refuses(
  () => doc.setAnnotationReviewState(0, 0, 'Review', 'Marked'),
  'setAnnotationReviewState refuses a state outside its model',
);
refuses(
  () => doc.setAnnotationReviewState(0, 0, 'Review', null),
  'setAnnotationReviewState refuses a half pair',
);
const clearedState = wasm.open(
  withState.setAnnotationReviewState(0, 0, null, null),
  undefined,
);
expect(clearedState.pageAnnotationReviewStates(0)[0] === null, 'clears the review state');

// Line annotation geometry and caption options.
const initialLine = doc.pageLineAnnotations(0);
expect(
  initialLine.length === 1 &&
    initialLine[0].start[0] === 10 &&
    initialLine[0].start[1] === 50 &&
    initialLine[0].end[0] === 80 &&
    initialLine[0].end[1] === 80 &&
    initialLine[0].leaderLength === null &&
    initialLine[0].leaderExtension === null &&
    initialLine[0].leaderOffset === null &&
    initialLine[0].caption === false &&
    initialLine[0].captionPosition === null &&
    initialLine[0].captionOffset === null,
  `pageLineAnnotations defaults: ${JSON.stringify(initialLine)}`,
);
const withLine = wasm.open(
  doc.setLineAnnotationProperties(0, 2, {
    start: [20, 30],
    end: [180, 170],
    leaderLength: 10,
    leaderExtension: 5,
    leaderOffset: 2,
    caption: true,
    captionPosition: 'Top',
    captionOffset: [1, -2],
  }),
  undefined,
);
const line = withLine.pageLineAnnotations(0)[0];
expect(
  line &&
    line.start[0] === 20 &&
    line.start[1] === 30 &&
    line.end[0] === 180 &&
    line.end[1] === 170 &&
    line.leaderLength === 10 &&
    line.leaderExtension === 5 &&
    line.leaderOffset === 2 &&
    line.caption === true &&
    line.captionPosition === 'Top' &&
    line.captionOffset[0] === 1 &&
    line.captionOffset[1] === -2,
  `setLineAnnotationProperties: ${JSON.stringify(line)}`,
);
refuses(
  () => doc.setLineAnnotationProperties(0, 0, { start: [1, 2], end: [3, 4] }),
  'setLineAnnotationProperties refuses a non-Line annotation',
);
refuses(
  () => doc.setLineAnnotationProperties(0, 2, { start: [1, 2], end: [3, 4], captionPosition: 'Center' }),
  'setLineAnnotationProperties refuses an unknown caption position',
);
refuses(
  () => doc.setLineAnnotationProperties(0, 2, { start: [1, 2], end: [3, 4], leaderExtension: 2 }),
  'setLineAnnotationProperties requires leaderLength with leaderExtension',
);
const clearedLine = wasm.open(
  withLine.setLineAnnotationProperties(0, 2, { start: [25, 35], end: [175, 165] }),
  undefined,
);
const clearedLineItem = clearedLine.pageLineAnnotations(0)[0];
expect(
  clearedLineItem &&
    clearedLineItem.start[0] === 25 &&
    clearedLineItem.end[1] === 165 &&
    clearedLineItem.leaderLength === null &&
    clearedLineItem.leaderExtension === null &&
    clearedLineItem.leaderOffset === null &&
    clearedLineItem.caption === false &&
    clearedLineItem.captionPosition === null &&
    clearedLineItem.captionOffset === null,
  `cleared line annotation: ${JSON.stringify(clearedLineItem)}`,
);

const withMode = wasm.open(doc.setAnnotationHighlightMode(0, 0, 'I'), undefined);
expect(withMode.pageAnnotationHighlightModes(0)[0] === 'I', 'setAnnotationHighlightMode round-trip');
refuses(() => doc.setAnnotationHighlightMode(0, 0, 'X'), 'setAnnotationHighlightMode refuses X');
expect(
  wasm.open(withMode.setAnnotationHighlightMode(0, 0, null), undefined).pageAnnotationHighlightModes(0)[0] ===
    null,
  'clears the highlight mode',
);

const withEndings = wasm.open(
  doc.setAnnotationLineEndings(0, 2, 'ClosedArrow', 'Circle'),
  undefined,
);
const endings = withEndings.pageAnnotationLineEndings(0)[2];
expect(
  Array.isArray(endings) && endings[0] === 'ClosedArrow' && endings[1] === 'Circle',
  `setAnnotationLineEndings: ${JSON.stringify(endings)}`,
);
refuses(
  () => doc.setAnnotationLineEndings(0, 2, 'Arrow', 'None'),
  'setAnnotationLineEndings refuses unknown styles',
);
expect(
  wasm.open(withEndings.setAnnotationLineEndings(0, 2, null, null), undefined)
    .pageAnnotationLineEndings(0)[2] === null,
  'clears the line endings',
);

const withPopup = wasm.open(doc.setAnnotationPopup(0, 0, 1), undefined);
const links = withPopup.pageAnnotationPopups(0);
expect(
  links[0] &&
    links[0].popupIndex === 1 &&
    links[0].popup === '5 0' &&
    links[1].parentIndex === 0 &&
    links[1].parent === '4 0',
  `setAnnotationPopup: ${JSON.stringify(links)}`,
);
refuses(() => doc.setAnnotationPopup(0, 0, 2), 'setAnnotationPopup refuses a non-popup target');
refuses(() => doc.setAnnotationPopup(0, 0, 0), 'setAnnotationPopup refuses self');
expect(
  wasm.open(withPopup.setAnnotationPopup(0, 0, null), undefined).pageAnnotationPopups(0).every(
    (value) => value === null,
  ),
  'clears both popup links',
);

const popupBytes = doc.addPopupAnnotation(0, 0, [60, 10, 160, 80], true);
const popupDoc = wasm.open(popupBytes, undefined);
const createdLinks = popupDoc.pageAnnotationPopups(0);
expect(
  createdLinks.length === 4 &&
    createdLinks[0].popupIndex === 3 &&
    createdLinks[0].popup === '9 0' &&
    createdLinks[3].parentIndex === 0 &&
    createdLinks[3].parent === '4 0',
  `addPopupAnnotation links reciprocally: ${JSON.stringify(createdLinks)}`,
);
expect(
  popupDoc.annotations(0)[3].subtype === 'Popup' &&
    new TextDecoder().decode(popupBytes).includes('/Open true'),
  'addPopupAnnotation writes /Subtype /Popup and /Open true',
);
refuses(
  () => popupDoc.addPopupAnnotation(0, 0, [60, 10, 160, 80], false),
  'addPopupAnnotation refuses a parent that already has /Popup',
);
refuses(
  () => popupDoc.addPopupAnnotation(0, 3, [60, 10, 160, 80], false),
  'addPopupAnnotation refuses a Popup parent',
);
refuses(
  () => doc.addPopupAnnotation(0, 9, [60, 10, 160, 80], false),
  'addPopupAnnotation refuses an out-of-range parent',
);
refuses(
  () => doc.addPopupAnnotation(0, 0, [0, 0, 0, 0], false),
  'addPopupAnnotation refuses a zero-size rectangle',
);

const withLayer = wasm.open(doc.setAnnotationOptionalContent(0, 0, 'Layer A'), undefined);
expect(
  withLayer.pageAnnotationOptionalContent(0)[0] === '8 0',
  `setAnnotationOptionalContent: ${JSON.stringify(withLayer.pageAnnotationOptionalContent(0))}`,
);
refuses(
  () => doc.setAnnotationOptionalContent(0, 0, 'Missing'),
  'setAnnotationOptionalContent refuses an unknown layer',
);
expect(
  wasm.open(withLayer.setAnnotationOptionalContent(0, 0, null), undefined)
    .pageAnnotationOptionalContent(0)[0] === null,
  'clears the optional-content assignment',
);

const appearancePdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /AS /On /AP << /N << /On 6 0 R /Off 7 0 R >> /R << /On 7 0 R /Off 6 0 R >> /D << /On 6 0 R >> >> >>',
  '<< /Type /Annot /Subtype /Square /Rect [60 10 100 50] /AP << /N 6 0 R /R 7 0 R >> >>',
  '<< /Length 23 /Type /XObject /Subtype /Form /BBox [0 0 10 10] >>\nstream\n0 1 0 rg 0 0 10 10 re f\nendstream',
  '<< /Length 23 /Type /XObject /Subtype /Form /BBox [0 0 10 10] >>\nstream\n1 0 0 rg 0 0 10 10 re f\nendstream',
]);
const appearanceDoc = wasm.open(appearancePdf, undefined);
expect(
  JSON.stringify(appearanceDoc.pageAnnotationAppearanceStates(0)) === JSON.stringify(['On', null]),
  `initial appearance states: ${JSON.stringify(appearanceDoc.pageAnnotationAppearanceStates(0))}`,
);
const withAppearanceState = wasm.open(
  appearanceDoc.setAnnotationAppearanceState(0, 0, 'Off'),
  undefined,
);
expect(
  withAppearanceState.pageAnnotationAppearanceStates(0)[0] === 'Off',
  'setAnnotationAppearanceState round-trip',
);
refuses(
  () => appearanceDoc.setAnnotationAppearanceState(0, 0, 'Missing'),
  'setAnnotationAppearanceState refuses an absent state',
);
refuses(
  () => appearanceDoc.setAnnotationAppearanceState(0, 1, 'On'),
  'setAnnotationAppearanceState refuses a direct stream /N',
);
expect(
  wasm.open(withAppearanceState.setAnnotationAppearanceState(0, 0, null), undefined)
    .pageAnnotationAppearanceStates(0)[0] === null,
  'clears the appearance state',
);

const normalAppearance = appearanceDoc.pageAnnotationAppearance(0, 0);
expect(
  normalAppearance &&
    normalAppearance.state === 'On' &&
    normalAppearance.stream === '6 0' &&
    new TextDecoder().decode(normalAppearance.data) === '0 1 0 rg 0 0 10 10 re f',
  `pageAnnotationAppearance: ${JSON.stringify(normalAppearance)}`,
);
const normalRole = appearanceDoc.pageAnnotationAppearanceRole(0, 0, 'normal');
expect(
  normalRole &&
    normalRole.state === normalAppearance.state &&
    normalRole.stream === normalAppearance.stream,
  `pageAnnotationAppearanceRole normal matches pageAnnotationAppearance: ${JSON.stringify(normalRole)}`,
);
const rolloverAppearance = appearanceDoc.pageAnnotationAppearanceRole(0, 0, 'rollover');
expect(
  rolloverAppearance &&
    rolloverAppearance.state === 'On' &&
    rolloverAppearance.stream === '7 0' &&
    new TextDecoder().decode(rolloverAppearance.data) === '1 0 0 rg 0 0 10 10 re f',
  `pageAnnotationAppearanceRole rollover: ${JSON.stringify(rolloverAppearance)}`,
);
const downAppearance = appearanceDoc.pageAnnotationAppearanceRole(0, 0, 'down');
expect(
  downAppearance &&
    downAppearance.state === 'On' &&
    downAppearance.stream === '6 0' &&
    new TextDecoder().decode(downAppearance.data) === '0 1 0 rg 0 0 10 10 re f',
  `pageAnnotationAppearanceRole down: ${JSON.stringify(downAppearance)}`,
);
expect(
  appearanceDoc.pageAnnotationAppearanceRole(0, 1, 'rollover').stream === '7 0',
  'pageAnnotationAppearanceRole reads a direct role stream',
);
expect(
  appearanceDoc.pageAnnotationAppearanceRole(0, 1, 'down') === null,
  'pageAnnotationAppearanceRole returns null for an absent role',
);
const offRollover = withAppearanceState.pageAnnotationAppearanceRole(0, 0, 'rollover');
expect(
  offRollover && offRollover.state === 'Off' && offRollover.stream === '6 0',
  `pageAnnotationAppearanceRole follows /AS: ${JSON.stringify(offRollover)}`,
);
expect(
  withAppearanceState.pageAnnotationAppearanceRole(0, 0, 'down') === null,
  'pageAnnotationAppearanceRole returns null when /AS misses a role state',
);
refuses(
  () => appearanceDoc.pageAnnotationAppearanceRole(0, 0, 'sideways'),
  'pageAnnotationAppearanceRole refuses an unknown role',
);

// Annotation /AA additional actions.
const aaPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /Highlight /Rect [10 10 50 30] /Contents (keep) >>',
  '<< /Type /Annot /Subtype /Widget /Rect [60 10 160 30] /T (Field) /FT /Tx >>',
]);
const aaDoc = wasm.open(aaPdf, undefined);
expect(
  aaDoc.pageAnnotationAdditionalActions(0).every((value) => value === null),
  'initial additional actions',
);
const aaSet = wasm.open(
  aaDoc.setAnnotationAdditionalActions(0, 1, {
    enter: { action: 'uri', target: 'https://example.com/enter' },
    exit: { action: 'goto', page: 1 },
    mouseDown: { action: 'hide', fields: ['Field'], hidden: false },
    focus: { action: 'uri', target: 'https://example.com/focus' },
    blur: { action: 'hide', fields: ['Field'], hidden: true },
  }),
  undefined,
);
const aa = aaSet.pageAnnotationAdditionalActions(0);
expect(aa[0] === null, 'highlight /AA remains null');
expect(
  aa[1] &&
    aa[1].enter?.action === 'uri' &&
    aa[1].enter?.target === 'https://example.com/enter' &&
    aa[1].exit?.action === 'goto' &&
    aa[1].exit?.page === 1 &&
    aa[1].mouseDown?.action === 'hide' &&
    aa[1].mouseDown?.hidden === false &&
    aa[1].focus?.action === 'uri' &&
    aa[1].blur?.action === 'hide' &&
    aa[1].blur?.hidden === true,
  `setAnnotationAdditionalActions: ${JSON.stringify(aa)}`,
);
expect(
  aaSet.annotations(0)[0].contents === 'keep',
  'additional actions preserve unrelated annotation keys',
);
refuses(
  () =>
    aaDoc.setAnnotationAdditionalActions(0, 0, {
      focus: { action: 'uri', target: 'https://example.com' },
    }),
  'setAnnotationAdditionalActions refuses focus on a non-widget annotation',
);
refuses(
  () => aaDoc.setAnnotationAdditionalActions(0, 1, { exit: { action: 'goto', page: 99 } }),
  'setAnnotationAdditionalActions refuses an out-of-range destination',
);
refuses(
  () =>
    aaDoc.setAnnotationAdditionalActions(0, 1, {
      enter: { action: 'javascript', target: 'x' },
    }),
  'setAnnotationAdditionalActions refuses an unmodelled action',
);
const aaCleared = wasm.open(aaSet.setAnnotationAdditionalActions(0, 1, null), undefined);
expect(
  aaCleared.pageAnnotationAdditionalActions(0).every((value) => value === null),
  'setAnnotationAdditionalActions(null) clears /AA',
);

// Annotation /RC rich-text strings.
expect(
  doc.pageAnnotationRichText(0).every((value) => value === null),
  'initial rich text',
);
const richDoc = wasm.open(doc.setAnnotationRichText(0, 0, '<p>rich</p>'), undefined);
expect(
  richDoc.pageAnnotationRichText(0)[0] === '<p>rich</p>',
  `setAnnotationRichText: ${JSON.stringify(richDoc.pageAnnotationRichText(0))}`,
);
refuses(
  () => doc.setAnnotationRichText(0, 0, 'x'.repeat(4097)),
  'setAnnotationRichText refuses over-cap text',
);
expect(
  wasm.open(richDoc.setAnnotationRichText(0, 0, null), undefined)
    .pageAnnotationRichText(0)[0] === null,
  'clears the rich text',
);
// Annotation /BE border effects.
const beDoc = wasm.open(fixture(), undefined);
expect(
  beDoc.pageAnnotationBorderEffects(0).every((value) => value === null),
  'initial border effects',
);
const beSet = wasm.open(beDoc.setAnnotationBorderEffect(0, 0, 'C', 1.5), undefined);
const effect = beSet.pageAnnotationBorderEffects(0)[0];
expect(
  effect && effect.style === 'C' && effect.intensity === 1.5,
  `setAnnotationBorderEffect: ${JSON.stringify(effect)}`,
);
expect(beSet.pageAnnotationBorderEffects(0)[1] === null, 'other border effects stay null');
expect(
  beSet.annotations(0)[0].contents === undefined || beSet.annotations(0)[0].contents === null,
  'setAnnotationBorderEffect keeps annotations readable',
);
refuses(
  () => beDoc.setAnnotationBorderEffect(0, 0, 'D', 1),
  'setAnnotationBorderEffect refuses an unknown style',
);
refuses(
  () => beDoc.setAnnotationBorderEffect(0, 0, 'C', 2.5),
  'setAnnotationBorderEffect refuses an out-of-range intensity',
);
expect(
  wasm.open(beSet.setAnnotationBorderEffect(0, 0, null, null), undefined)
    .pageAnnotationBorderEffects(0)[0] === null,
  'setAnnotationBorderEffect(null, null) clears /BE',
);
