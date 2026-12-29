// Node-side tests for wave 22: push-button fields, AcroForm defaults,
// annotation rectangle differences and FreeText details.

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

const formPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>',
  '<< /Fields [5 0 R] >>',
  '<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>',
]);

// Push-button field.
const form = wasm.open(formPdf, undefined);
const pushed = wasm.open(
  form.addPushButtonField(0, {
    name: 'Submit',
    rect: [10, 60, 150, 100],
    caption: 'Send',
    required: true,
  }),
  undefined,
);
const fields = pushed.formFields();
expect(
  fields.some((field) => field.name === 'Submit' && field.kind === 'Btn'),
  `addPushButtonField: ${JSON.stringify(fields)}`,
);
refuses(
  () => pushed.addPushButtonField(0, { name: 'Submit', rect: [10, 10, 50, 50] }),
  'addPushButtonField refuses a duplicate name',
);

// Form field flags.
const flagged = wasm.open(
  form.setFieldFlag('Name', 'do-not-scroll', true),
  undefined,
);
expect((flagged.formFields()[0].flags & (1 << 23)) !== 0, 'setFieldFlag do-not-scroll');
const flagged2 = wasm.open(
  wasm.open(flagged.setFieldFileSelect('Name', true), undefined)
    .setFieldDoNotSpellCheck('Name', true),
  undefined,
);
expect(
  (flagged2.formFields()[0].flags & (1 << 20)) !== 0 &&
    (flagged2.formFields()[0].flags & (1 << 22)) !== 0,
  'explicit field flag bindings',
);

// AcroForm defaults.
expect(form.formDefaultAppearance() == null, 'initial default appearance is null');
expect(form.formDefaultQuadding() == null, 'initial default quadding is null');
const defaults = wasm.open(
  wasm.open(form.setFormDefaultAppearance('/Helv 14 Tf 0 g'), undefined)
    .setFormDefaultQuadding(1),
  undefined,
);
expect(defaults.formDefaultAppearance() === '/Helv 14 Tf 0 g', 'setFormDefaultAppearance');
expect(defaults.formDefaultQuadding() === 1, 'setFormDefaultQuadding');
refuses(() => form.setFormDefaultQuadding(3), 'quadding must be 0..=2');

// AcroForm default resources (/DR).
const resourcePdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>',
  '<< /Type /Pages /Kids [] /Count 0 >>',
  '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>',
  '<< /Fields [] /DR << /Font << /Helv 3 0 R >> /ColorSpace << /CS0 /DeviceRGB >> >> >>',
]);
const resourceDoc = wasm.open(resourcePdf, undefined);
const resourceDefaults = resourceDoc.formDefaultResources();
expect(
  resourceDefaults.fonts.length === 1 &&
    resourceDefaults.fonts[0].alias === 'Helv' &&
    resourceDefaults.fonts[0].objectId === '3 0' &&
    resourceDefaults.fonts[0].subtype === 'Type1' &&
    resourceDefaults.fonts[0].baseFont === 'Helvetica' &&
    resourceDefaults.fonts[0].encoding === 'WinAnsiEncoding' &&
    resourceDefaults.colorSpaces[0] === 'CS0',
  `formDefaultResources: ${JSON.stringify(resourceDefaults)}`,
);
const authoredDefaults = wasm.open(
  resourceDoc.setFormDefaultFontAlias('Body', 'Courier'),
  undefined,
);
const afterAuthor = authoredDefaults.formDefaultResources();
expect(
  afterAuthor.fonts.some(
    (font) =>
      font.alias === 'Body' &&
      font.subtype === 'Type1' &&
      font.baseFont === 'Courier' &&
      font.encoding === 'WinAnsiEncoding',
  ) && afterAuthor.colorSpaces[0] === 'CS0',
  `setFormDefaultFontAlias: ${JSON.stringify(afterAuthor)}`,
);
const removedDefaults = wasm.open(
  authoredDefaults.removeFormDefaultFontAlias('Helv'),
  undefined,
);
const afterRemove = removedDefaults.formDefaultResources();
expect(
  afterRemove.fonts.length === 1 && afterRemove.fonts[0].alias === 'Body',
  `removeFormDefaultFontAlias: ${JSON.stringify(afterRemove)}`,
);
refuses(
  () => resourceDoc.setFormDefaultFontAlias('', 'Helvetica'),
  'setFormDefaultFontAlias refuses an empty alias',
);
refuses(
  () => resourceDoc.setFormDefaultFontAlias('Body', 'Unknown'),
  'setFormDefaultFontAlias refuses an unknown standard font',
);

// AcroForm document settings.
expect(form.formNeedAppearances() === false, 'initial formNeedAppearances is false');
expect(form.formSignatureFlags() === 0, 'initial formSignatureFlags is 0');
const settings = wasm.open(
  wasm.open(form.setFormNeedAppearances(true), undefined).setFormSignatureFlags(3),
  undefined,
);
expect(settings.formNeedAppearances() === true, 'setFormNeedAppearances round-trip');
expect(settings.formSignatureFlags() === 3, 'setFormSignatureFlags round-trip');
const badSettings = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>',
    '<< /Type /Pages /Kids [] /Count 0 >>',
    '<< /Fields [] /NeedAppearances 1 >>',
  ]),
  undefined,
);
refuses(() => badSettings.formNeedAppearances(), 'formNeedAppearances refuses a non-boolean');

// Annotation rectangle differences and FreeText details.
const annotated = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /Contents (Note) >>',
  '<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>',
]);
const annotationDoc = wasm.open(annotated, undefined);
expect(annotationDoc.pageAnnotationRectDifferences(0)[0] === null, 'initial RD is null');
const rd = wasm.open(
  annotationDoc.setAnnotationRectDifferences(0, 1, [1, 2, 3, 4]),
  undefined,
);
expect(
  rd.pageAnnotationRectDifferences(0)[1].join(',') === '1,2,3,4',
  'setAnnotationRectDifferences round-trip',
);
refuses(() => annotationDoc.setAnnotationRectDifferences(0, 1, [1, 2, 3]), 'RD needs four numbers');
const freeText = annotationDoc.freeTextAnnotations(0);
expect(
  freeText.length === 1 && freeText[0].contents === 'Note' && freeText[0].callout.length === 0,
  `freeTextAnnotations: ${JSON.stringify(freeText)}`,
);
const updated = wasm.open(
  annotationDoc.setFreeTextAnnotation(0, 0, {
    defaultAppearance: '/Helv 12 Tf 0 g',
    quadding: 1,
    intent: 'FreeTextCallout',
    callout: [10, 10, 60, 70],
  }),
  undefined,
);
const item = updated.freeTextAnnotations(0)[0];
expect(
  item &&
    item.defaultAppearance === '/Helv 12 Tf 0 g' &&
    item.quadding === 1 &&
    item.intent === 'FreeTextCallout' &&
    item.callout.length === 2 &&
    item.callout[1][0] === 60 &&
    item.callout[1][1] === 70,
  `setFreeTextAnnotation: ${JSON.stringify(item)}`,
);
refuses(
  () => annotationDoc.setFreeTextAnnotation(0, 1, { quadding: 1 }),
  'setFreeTextAnnotation refuses a non-FreeText annotation',
);
refuses(
  () => annotationDoc.setFreeTextAnnotation(0, 0, { quadding: 4 }),
  'FreeText quadding must be 0..=2',
);
// Annotation /Measure authoring (rectilinear and geospatial).
const measuredPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Measure << /Type /Measure /Subtype /RL /R (page ratio) >> /Annots [4 0 R 5 0 R 6 0 R] >>',
  '<< /Type /Annot /Subtype /Square /Rect [10 10 60 60] /Contents (keep) >>',
  '<< /Type /Annot /Subtype /FreeText /Rect [10 80 120 120] /Contents (Note) >>',
  '<< /Type /Annot /Rect [120 120 140 140] >>',
]);
const measureDoc = wasm.open(measuredPdf, undefined);
expect(measureDoc.annotationMeasure(0, 0) === null, 'initial annotation measure is null');
expect(measureDoc.annotationGeospatial(0, 0) === null, 'initial annotation geospatial is null');
const measured = wasm.open(
  measureDoc.setAnnotationMeasure(0, 0, { subtype: 'RL', scaleRatio: '1 in = 1 ft' }),
  undefined,
);
const annotationMeasure = measured.annotationMeasure(0, 0);
expect(
  annotationMeasure &&
    annotationMeasure.subtype === 'RL' &&
    annotationMeasure.scaleRatio === '1 in = 1 ft',
  `setAnnotationMeasure: ${JSON.stringify(annotationMeasure)}`,
);
expect(
  measured.measurements(0).length === 2 &&
    measured.measurements(0)[0].scaleRatio === 'page ratio',
  `annotation measure preserves the page measure: ${JSON.stringify(measured.measurements(0))}`,
);
const geoSet = wasm.open(
  measured.setAnnotationGeospatial(0, 1, {
    gcs: { type: 'GEOGCS', epsg: 4326, wkt: 'WGS 84' },
    gpts: [1, 2, 3, 4],
    bounds: [0, 0, 1, 1],
    lpts: [0, 0, 1, 1],
    pdu: ['M'],
  }),
  undefined,
);
const geoItem = geoSet.annotationGeospatial(0, 1);
expect(
  geoItem &&
    geoItem.gcs.epsg === 4326 &&
    geoItem.gcs.type === 'GEOGCS' &&
    geoItem.gpts.join(',') === '1,2,3,4' &&
    geoItem.bounds.join(',') === '0,0,1,1' &&
    geoItem.lpts.join(',') === '0,0,1,1' &&
    geoItem.pdu.join(',') === 'M' &&
    geoItem.pcsm === null,
  `setAnnotationGeospatial: ${JSON.stringify(geoItem)}`,
);
expect(
  geoSet.annotationMeasure(0, 1).subtype === 'GEO' &&
    geoSet.measurements(0).length === 3,
  'geospatial annotation measure is visible to the measurement readers',
);
const clearedGeo = wasm.open(geoSet.clearAnnotationMeasure(0, 1), undefined);
expect(
  clearedGeo.annotationMeasure(0, 1) === null &&
    clearedGeo.annotationGeospatial(0, 1) === null &&
    clearedGeo.measurements(0).length === 2,
  'clearAnnotationMeasure removes only the selected annotation measure',
);
const keptRectilinear = wasm.open(
  measured.setAnnotationGeospatial(0, 0, null),
  undefined,
);
expect(
  keptRectilinear.annotationMeasure(0, 0).scaleRatio === '1 in = 1 ft',
  'setAnnotationGeospatial null leaves a rectilinear annotation measure',
);
const cleared = wasm.open(measured.setAnnotationMeasure(0, 0, null), undefined);
expect(cleared.annotationMeasure(0, 0) === null, 'setAnnotationMeasure null clears');
refuses(
  () => measureDoc.setAnnotationMeasure(0, 2, { subtype: 'RL' }),
  'setAnnotationMeasure refuses a non-annotation target',
);
refuses(
  () => measureDoc.setAnnotationMeasure(0, 0, { subtype: 'GEO' }),
  'setAnnotationMeasure refuses the GEO subtype as rectilinear',
);
refuses(
  () => measureDoc.setAnnotationGeospatial(0, 0, { gcs: {}, gpts: [Number.NaN] }),
  'setAnnotationGeospatial refuses non-finite numbers',
);
refuses(
  () => measureDoc.setAnnotationGeospatial(0, 0, { gcs: {}, gpts: [1, 2], pcsm: [1, 2, 3] }),
  'setAnnotationGeospatial requires a 12-number pcsm',
);
refuses(
  () => measureDoc.clearAnnotationMeasure(0, 2),
  'clearAnnotationMeasure refuses a non-annotation target',
);

// Text annotation icon and open state.
const textAnnotated = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /Text /Rect [10 10 50 50] /Contents (Sticky) >>',
  '<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>',
]);
const textStateDoc = wasm.open(textAnnotated, undefined);
const textStates = textStateDoc.pageTextAnnotationStates(0);
expect(
  textStates.length === 2 &&
    textStates[0] &&
    textStates[0].icon === 'Note' &&
    textStates[0].open === false &&
    textStates[1] === null,
  `pageTextAnnotationStates defaults: ${JSON.stringify(textStates)}`,
);
const textStateUpdated = wasm.open(
  textStateDoc.setTextAnnotationState(0, 0, { icon: 'Comment', open: true }),
  undefined,
);
const updatedTextState = textStateUpdated.pageTextAnnotationStates(0)[0];
expect(
  updatedTextState && updatedTextState.icon === 'Comment' && updatedTextState.open === true,
  `setTextAnnotationState: ${JSON.stringify(updatedTextState)}`,
);
expect(
  textStateUpdated.annotations(0)[0].contents === 'Sticky',
  'setTextAnnotationState preserves /Contents',
);
refuses(
  () => textStateDoc.setTextAnnotationState(0, 0, { icon: 'Bogus', open: true }),
  'setTextAnnotationState refuses an unknown icon',
);
refuses(
  () => textStateDoc.setTextAnnotationState(0, 1, { icon: 'Comment', open: true }),
  'setTextAnnotationState refuses a non-Text annotation',
);
const textStateCleared = wasm.open(
  textStateUpdated.setTextAnnotationState(0, 0, null),
  undefined,
);
const clearedTextState = textStateCleared.pageTextAnnotationStates(0)[0];
expect(
  clearedTextState && clearedTextState.icon === 'Note' && clearedTextState.open === false,
  `cleared text annotation state: ${JSON.stringify(clearedTextState)}`,
);

// Watermark annotations.
const watermarkAppearance = '0 0 1 rg 0 0 10 10 re f\n';
const watermarkPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>',
  '<< /Type /Annot /Subtype /Watermark /Rect [10 20 110 80] /FixedPrint << /Matrix [0 1 -1 0 5 7] /H 3 /V -2 >> /AP << /N 5 0 R >> >>',
  `<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length ${watermarkAppearance.length} >>\nstream\n${watermarkAppearance}endstream`,
]);
const watermarkDoc = wasm.open(watermarkPdf, undefined);
const watermarks = watermarkDoc.watermarkAnnotations(0);
expect(
  watermarks.length === 1 &&
    watermarks[0].hasAppearance === true &&
    watermarks[0].matrix.join(',') === '0,1,-1,0,5,7' &&
    watermarks[0].horizontal === 3 &&
    watermarks[0].vertical === -2,
  `watermarkAnnotations: ${JSON.stringify(watermarks)}`,
);
const blankPagePdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>',
]);
const blankPageDoc = wasm.open(blankPagePdf, undefined);
const addedWatermark = wasm.open(
  blankPageDoc.addWatermarkAnnotation(
    0,
    [20, 30, 220, 130],
    'CONFIDENTIAL',
    [0.9, 0.1, 0.1],
    { opacity: 0.5, matrix: [0, 1, -1, 0, 5, 7], horizontal: 3, vertical: -2 },
  ),
  undefined,
);
const addedWatermarks = addedWatermark.watermarkAnnotations(0);
expect(
  addedWatermarks.length === 1 &&
    addedWatermarks[0].hasAppearance === true &&
    addedWatermarks[0].matrix.join(',') === '0,1,-1,0,5,7' &&
    addedWatermarks[0].horizontal === 3 &&
    addedWatermarks[0].vertical === -2,
  `addWatermarkAnnotation: ${JSON.stringify(addedWatermarks)}`,
);
const defaultWatermark = wasm.open(
  blankPageDoc.addWatermarkAnnotation(0, [20, 30, 220, 130], 'DRAFT', [1, 0, 0]),
  undefined,
);
const defaultWatermarks = defaultWatermark.watermarkAnnotations(0);
expect(
  defaultWatermarks.length === 1 &&
    defaultWatermarks[0].matrix.join(',') === '1,0,0,1,0,0' &&
    defaultWatermarks[0].horizontal === 0 &&
    defaultWatermarks[0].vertical === 0,
  `default watermark FixedPrint: ${JSON.stringify(defaultWatermarks)}`,
);
refuses(
  () => blankPageDoc.addWatermarkAnnotation(0, [20, 30, 220, 130], '', [1, 0, 0]),
  'addWatermarkAnnotation refuses empty text',
);
refuses(
  () =>
    blankPageDoc.addWatermarkAnnotation(0, [20, 30, 220, 130], 'DRAFT', [1, 0, 0], {
      opacity: 2,
    }),
  'addWatermarkAnnotation refuses opacity outside 0..=1',
);
refuses(
  () =>
    blankPageDoc.addWatermarkAnnotation(0, [20, 30, 220, 130], 'DRAFT', [1, 0, 0], {
      matrix: [1, 0, 0, 1, 0],
    }),
  'addWatermarkAnnotation refuses a short matrix',
);
