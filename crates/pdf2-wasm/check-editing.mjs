// Node-side smoke tests for the wasm editing surface. Imported by check.mjs
// after pkg-node has been prepared so the CommonJS bindgen glue can be loaded.

import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

function expect(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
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
  let out = '%PDF-2.0\n', offsets = [];
  objects.forEach((body, index) => { offsets.push(out.length); out += `${index + 1} 0 obj\n${body}\nendobj\n`; });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

const original = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
const added = original.addPage('0 0 1 rg 10 10 50 50 re f');
expect(added instanceof Uint8Array && added.length > original.fileSize(), 'addPage returns updated PDF bytes');
const edited = wasm.open(added, undefined);
expect(edited.pageCount() === 2, 'addPage appends a second page');
expect(edited.text(0).includes('Hello, PDF 2.0'), 'addPage preserves the original page');
expect(edited.pageContentCount(1) === 1, 'addPage gives the new page one content stream');
const duplicated = wasm.open(original.duplicatePage(0), undefined);
expect(duplicated.pageCount() === 2 && duplicated.text(1).includes('Hello, PDF 2.0'), 'duplicatePage inserts a copy');
const moved = wasm.open(edited.movePage(1, 0), undefined);
expect(moved.pageCount() === 2 && !moved.text(0).includes('Hello, PDF 2.0'), 'movePage reorders pages');
const removed = wasm.open(edited.removePage(1), undefined);
expect(removed.pageCount() === 1, 'removePage drops the selected page');
expect(removed.text(0).includes('Hello, PDF 2.0'), 'removePage preserves the remaining page');
const form = wasm.open(readFileSync(join(fixtures, 'forms-fill.pdf')), undefined);
expect(form.formFieldCount() === form.formFields().length && original.formFieldCount() === 0, 'formFieldCount counts resolved fields');
expect(form.formFieldNames().includes('Name.First') && form.formFieldNames().length === form.formFields().length, 'formFieldNames lists qualified field names');
const oneField = form.formField('Name.First');
expect(oneField && oneField.name === 'Name.First' && oneField.kind === 'Tx', 'formField finds one field');
expect(form.formField('Missing.Field') === null, 'formField returns null for an unknown field');
const filled = wasm.open(form.fillText('Name.First', 'Ada', true), undefined);
expect(JSON.stringify(filled.formFields()).includes('"value":"Ada"'), 'fillText stores the field value');
expect(filled.pageCount() === 1, 'fillText keeps the document pages');
const button = wasm.open(form.setButton('Agree', 'On'), undefined);
expect(JSON.stringify(button.formFields()).includes('"value":"On"'), 'setButton chooses the button state');
const formData = wasm.open(wasm.open(wasm.open(form.fillText('Name.First', 'Ada', true), undefined).setButton('Agree', 'On'), undefined).setChoice('Choice', 'alpha'), undefined).exportFormData();
expect(Array.isArray(formData.fields) && formData.fields.find((field) => field.name === 'Name.First')?.value === 'Ada' && formData.fields.find((field) => field.name === 'Choice')?.choices?.some((choice) => choice.export === 'alpha'), 'exportFormData carries field values and choices');
const importedForm = wasm.open(form.importFormData(formData), undefined);
expect(importedForm.formFields().find((field) => field.name === 'Name.First')?.value === 'Ada' && importedForm.formFields().find((field) => field.name === 'Agree')?.value === 'On' && importedForm.formFields().find((field) => field.name === 'Choice')?.value === 'alpha', 'importFormData applies text, button and choice values');
refuses(() => form.importFormData({ fields: [{ name: 'Missing', kind: 'Tx', value: 'x', values: [] }] }), 'importFormData refuses unknown fields');
const info = wasm.open(
  original.setInfoFields({ title: 'Info Title', author: 'Ada', keywords: null }),
  undefined,
);
const infoObject = info.infoFields();
expect(infoObject.title === 'Info Title' && infoObject.author === 'Ada', 'setInfoFields writes supplied fields');
expect(infoObject.subject === null || infoObject.subject === undefined, 'setInfoFields preserves or clears null fields');
expect(original.pageAt(10, 10) === 0, 'pageAt finds the page containing a point');
expect(original.pageAt(-1000, -1000) === -1, 'pageAt returns -1 outside every page');
expect(original.documentOutlineCount() === 0, 'documentOutlineCount counts outline items');
const labeledDoc = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /D >>] >> >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
]), undefined);
expect(labeledDoc.hasPageLabels() === true && original.hasPageLabels() === false, 'hasPageLabels reports label presence');
const requiredDoc = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /Requirements [<< /S /O >>] >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
]), undefined);
expect(requiredDoc.hasRequirements() === true && original.hasRequirements() === false, 'hasRequirements reports requirement presence');
const pieced = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /PieceInfo << /Writer << /LastModified (D:20260102030405Z) /Private (blob) >> >> >>',
]), undefined);
expect(pieced.pagePieceCount(0) === 1 && original.pagePieceCount(0) === 0, 'pagePieceCount counts PieceInfo entries');
expect(pieced.pageHasPieceInfo(0) === true && original.pageHasPieceInfo(0) === false, 'pageHasPieceInfo reports PieceInfo presence');
const measuredDoc = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Measure << /Type /Measure /Subtype /RL /R (1:100) >> >>',
]), undefined);
expect(measuredDoc.pageHasMeasurements(0) === true && original.pageHasMeasurements(0) === false, 'pageHasMeasurements reports /Measure presence');
const geoDoc = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Measure << /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /EPSG 4326 >> /GPTS [1 2] >> >>',
]), undefined);
expect(geoDoc.pageHasGeospatial(0) === true && original.pageHasGeospatial(0) === false, 'pageHasGeospatial reports GEO measure presence');
const partsDoc = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /DPartRoot << /DPartRootNode 4 0 R >> >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  '<< /Type /DPart /DParts [5 0 R] >>',
  '<< /Type /DPart /Parent 4 0 R >>',
]), undefined);
expect(partsDoc.documentPartCount() === 2 && original.documentPartCount() === 0, 'documentPartCount counts DPart nodes');
expect(partsDoc.documentPartLeafCount() === 1 && original.documentPartLeafCount() === 0, 'documentPartLeafCount counts leaf parts');
const nestedOutline = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  '<< /Type /Outlines /First 5 0 R >>',
  '<< /Title (Top) /Dest [3 0 R /Fit] /First 6 0 R >>',
  '<< /Title (Child) /Dest [3 0 R /Fit] >>',
]), undefined);
expect(nestedOutline.documentOutlineDepth() === 2 && original.documentOutlineDepth() === 0, 'documentOutlineDepth counts nesting levels');
expect(nestedOutline.outlineTitles().join(',') === 'Top,Child' && original.outlineTitles().length === 0, 'outlineTitles returns depth-first titles');
const destNames = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [(beta) [3 0 R /Fit] (alpha) [3 0 R /Fit]] >> >> >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
]), undefined);
expect(destNames.namedDestinationNames().join(',') === 'alpha,beta' && original.namedDestinationNames().length === 0, 'namedDestinationNames returns sorted names');
const openedAt = wasm.open(destNames.setOpenActionDestination('alpha'), undefined);
const openAt = openedAt.openAction();
expect(openAt && openAt.action === 'goto' && openAt.page === 1, 'setOpenActionDestination points at the named page');
const limits = original.limits();
expect(limits.decoded > 0 && limits.objects > 0 && limits.pages > 0 && typeof limits.repaired === 'boolean', 'limits reports reader limits');
const summary = original.xrefSummary();
expect(summary.total === summary.free + summary.inUse + summary.compressed && summary.total > 0, 'xrefSummary counts entries');
const stream = new TextDecoder().decode(original.streamData(4));
expect(stream.includes('Hello, PDF 2.0'), 'streamData decodes object stream bytes');
const streams = original.pageContentStreams(0);
expect(Array.isArray(streams) && streams.length === 1 && streams[0].length > 0, 'pageContentStreams reports content streams');
expect(original.pageHasContent(0) === true, 'pageHasContent reports page content');
expect(original.pageContentByteCount(0) > 0 && labeledDoc.pageContentByteCount(0) === 0, 'pageContentByteCount returns decoded content length');
expect(original.pageResourceCount(0) > 0, 'pageResourceCount counts resources');
expect(original.pageHasResources(0) === true, 'pageHasResources reports resources');
const attached = wasm.open(
  original.attachFile('note.txt', new Uint8Array([104, 105]), 'Note'),
  undefined,
);
expect(attached.attachments().length === 1, 'attachFile adds an attachment');
expect(new TextDecoder().decode(attached.attachmentData('note.txt')) === 'hi', 'attachFile payload reads back');
const detached = wasm.open(attached.removeAttachment('note.txt'), undefined);
expect(detached.attachments().length === 0, 'removeAttachment drops the named entry');
const defaulted = wasm.open(form.setDefault('Name.First', 'Ada'), undefined);
expect(JSON.stringify(defaulted.formFields()).includes('"default":"Ada"'), 'setDefault stores the default value');
const flagged = wasm.open(form.setFieldFlag('Name.First', 'required', true), undefined);
const required = flagged.formFields().find((field) => field.name === 'Name.First');
expect((required.flags & 2) === 2, 'setFieldFlag sets the required bit');
const password = wasm.open(form.setFieldPassword('Name.First', true), undefined);
const passwordField = password.formFields().find((field) => field.name === 'Name.First');
expect((passwordField.flags & (1 << 13)) !== 0, 'setFieldPassword sets the password bit');
const marked = wasm.open(original.setMarked(true), undefined);
expect(marked.isTagged(), 'setMarked marks the document');
const readOnly = wasm.open(form.setFieldReadOnly('Name.First', true), undefined);
const readOnlyField = readOnly.formFields().find((field) => field.name === 'Name.First');
expect((readOnlyField.flags & 1) !== 0, 'setFieldReadOnly sets the read-only bit');
const requiredAfter = wasm.open(form.setFieldRequired('Name.First', true), undefined);
const requiredField = requiredAfter.formFields().find((field) => field.name === 'Name.First');
expect((requiredField.flags & 2) === 2, 'setFieldRequired sets the required bit');
const noExport = wasm.open(form.setFieldNoExport('Name.First', true), undefined);
const noExportField = noExport.formFields().find((field) => field.name === 'Name.First');
expect((noExportField.flags & 4) === 4, 'setFieldNoExport sets the no-export bit');
const multiline = wasm.open(form.setFieldMultiline('Name.First', true), undefined);
const multilineField = multiline.formFields().find((field) => field.name === 'Name.First');
expect((multilineField.flags & (1 << 12)) !== 0, 'setFieldMultiline sets the multiline bit');
const comb = wasm.open(form.setFieldComb('Name.First', true), undefined);
const combField = comb.formFields().find((field) => field.name === 'Name.First');
expect((combField.flags & (1 << 24)) !== 0, 'setFieldComb sets the comb bit');
const editable = wasm.open(form.setFieldEditable('Choice', true), undefined);
const choiceField = editable.formFields().find((field) => field.name === 'Choice');
expect((choiceField.flags & (1 << 18)) !== 0, 'setFieldEditable sets the editable bit');
const multi = wasm.open(form.setFieldMultiSelect('Choice', true), undefined);
const multiField = multi.formFields().find((field) => field.name === 'Choice');
expect((multiField.flags & (1 << 21)) !== 0, 'setFieldMultiSelect sets the multi-select bit');
const limited = form.setFieldMaxLength('Name.First', 12);
expect(new TextDecoder().decode(limited).includes('/MaxLen 12'), 'setFieldMaxLength writes /MaxLen');
const aligned = form.setFieldQuadding('Name.First', 1);
expect(new TextDecoder().decode(aligned).includes('/Q 1'), 'setFieldQuadding writes /Q');
const styled = form.setFieldDefaultAppearance('Name.First', '0 g');
expect(new TextDecoder().decode(styled).includes('/DA (0 g)'), 'setFieldDefaultAppearance writes /DA');
const transitioned = original.setPageTransition(0, 'Fade', 2);
expect(new TextDecoder().decode(transitioned).includes('/Trans'), 'setPageTransition writes /Trans');
const opened = original.setOpenActionPage(0);
expect(new TextDecoder().decode(opened).includes('/OpenAction'), 'setOpenActionPage writes /OpenAction');
const uriAction = original.setOpenActionUri('https://example.test/');
expect(new TextDecoder().decode(uriAction).includes('/URI'), 'setOpenActionUri writes a URI OpenAction');
const clearedAction = wasm.open(wasm.open(uriAction, undefined).clearOpenAction(), undefined);
expect(clearedAction.openAction() === null, 'clearOpenAction removes OpenAction');
const replaced = wasm.open(
  original.replacePageContent(0, new TextEncoder().encode('0 0 1 rg 10 10 50 50 re f')),
  undefined,
);
expect(replaced.pageCount() === 1 && replaced.text(0).trim() === '', 'replacePageContent replaces page content');
const appendedContent = wasm.open(
  original.appendPageContent(0, new TextEncoder().encode('0 0 1 rg 1 1 1 re f')),
  undefined,
);
expect(appendedContent.pageContentCount(0) === original.pageContentCount(0) + 1, 'appendPageContent adds a stream');
expect(appendedContent.text(0).includes('Hello, PDF 2.0'), 'appendPageContent preserves page content');
const prependedContent = wasm.open(
  original.prependPageContent(0, new TextEncoder().encode('0 0 1 rg 1 1 1 re f')),
  undefined,
);
expect(prependedContent.pageContentCount(0) === original.pageContentCount(0) + 1, 'prependPageContent adds a stream');
expect(prependedContent.text(0).includes('Hello, PDF 2.0'), 'prependPageContent preserves page content');
const clearedContent = wasm.open(original.clearPageContent(0), undefined);
expect(clearedContent.pageContentCount(0) === 0, 'clearPageContent removes page content');
expect(clearedContent.text(0).trim() === '', 'clearPageContent empties page text');
const signed = form.setFormSignatureFlags(3);
expect(new TextDecoder().decode(signed).includes('/SigFlags 3'), 'setFormSignatureFlags writes /SigFlags');
const entry = original.xrefEntry(1);
expect(entry && entry.kind === 'in-use' && typeof entry.offset === 'number', 'xrefEntry reports an in-use object');
expect(original.xrefEntry(9999) === null, 'xrefEntry returns null for a missing object');
const pageObject = original.pageObjectId(0);
expect(typeof pageObject === 'string' && pageObject.includes(' '), 'pageObjectId reports the page object id');
const pageSummary = original.pageSummary(0);
expect(pageSummary.width > 0 && pageSummary.height > 0 && pageSummary.contentCount === 1, 'pageSummary reports page geometry');
const report = original.renderReport(0, 1);
expect(typeof report === 'string' && report.startsWith('{'), 'renderReport returns a JSON report');
const inserted = wasm.open(original.insertPage(0, '0 0 1 rg 10 10 50 50 re f'), undefined);
expect(inserted.pageCount() === 2 && inserted.text(1).includes('Hello, PDF 2.0'), 'insertPage places a page at the chosen index');
const appearances = wasm.open(form.setFormNeedAppearances(true), undefined);
expect(appearances.pageCount() === 1, 'setFormNeedAppearances keeps the form document readable');
const localized = wasm.open(original.setDocumentLanguage('de-DE'), undefined);
expect(localized.pageCount() === 1, 'setDocumentLanguage keeps the document readable');
const ordered = original.setPageTabOrder(0, 'R');
expect(new TextDecoder().decode(ordered).includes('/Tabs /R'), 'setPageTabOrder writes /Tabs');
const timed = original.setPageDuration(0, 15);
expect(new TextDecoder().decode(timed).includes('/Dur'), 'setPageDuration writes /Dur');
const viewer = wasm.open(original.setViewerPreferences({ displayDocTitle: true, hideToolbar: true }), undefined);
expect(viewer.viewerPreferences().displayDocTitle && viewer.viewerPreferences().hideToolbar, 'setViewerPreferences writes preferences');
const clearedPrefs = wasm.open(viewer.clearViewerPreferences(), undefined);
expect(clearedPrefs.hasViewerPreferences() === false, 'clearViewerPreferences removes preferences');
const rtlBytes = original.setViewerPreferences({ directionRightToLeft: true });
const rtl = wasm.open(rtlBytes, undefined);
expect(rtl.viewerPreferences().directionRightToLeft === true && new TextDecoder().decode(rtlBytes).includes('/R2L'), 'setViewerPreferences writes /R2L direction');
const paged = original.setDocumentPageMode('UseOutlines');
expect(new TextDecoder().decode(paged).includes('/PageMode /UseOutlines'), 'setDocumentPageMode writes /PageMode');
const laidOut = original.setDocumentPageLayout('TwoColumnLeft');
expect(new TextDecoder().decode(laidOut).includes('/PageLayout /TwoColumnLeft'), 'setDocumentPageLayout writes /PageLayout');
const scaled = wasm.open(original.setPageUserUnit(0, 2.5), undefined);
expect(scaled.pageUserUnit(0) === 2.5, 'setPageUserUnit writes the page user unit');
const resized = wasm.open(original.setPageMediaBox(0, [10, 20, 210, 320]), undefined);
expect(Math.round(resized.pageBoxes(0).mediaBox[2]) === 210, 'setPageMediaBox writes the media box');
expect(Math.round(resized.pageBoxes(0).mediaBox[3]) === 320, 'setPageMediaBox writes the media height');
const cropped = wasm.open(original.setPageCropBox(0, [20, 30, 190, 300]), undefined);
expect(Math.round(cropped.pageBoxes(0).cropBox[2]) === 190, 'setPageCropBox writes the crop box');
const rotated = wasm.open(original.setPageRotation(0, 90), undefined);
expect(Math.round(rotated.pageRotation(0)) === 90, 'setPageRotation writes the page rotation');
const xmp = new TextEncoder().encode('<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"></rdf:RDF></x:xmpmeta>');
const metadata = wasm.open(original.setMetadata(xmp), undefined);
expect(metadata.hasMetadata() && metadata.metadata().includes('x:xmpmeta'), 'setMetadata writes XMP metadata');
const clearedMetadata = wasm.open(metadata.clearMetadata(), undefined);
expect(!clearedMetadata.hasMetadata(), 'clearMetadata removes XMP metadata');
const trimmed = wasm.open(original.setPageTrimBox(0, [30, 40, 180, 290]), undefined);
expect(Math.round(trimmed.pageBoxes(0).trimBox[3]) === 290, 'setPageTrimBox writes the trim box');
const bled = wasm.open(original.setPageBleedBox(0, [15, 25, 195, 305]), undefined);
expect(Math.round(bled.pageBoxes(0).bleedBox[2]) === 195, 'setPageBleedBox writes the bleed box');
const titled = wasm.open(original.setTitle('Titel'), undefined);
expect(titled.infoFields().title === 'Titel', 'setTitle writes /Title');
const authored = wasm.open(original.setAuthor('Ada'), undefined);
expect(authored.infoFields().author === 'Ada', 'setAuthor writes /Author');
const subject = wasm.open(original.setSubject('Report'), undefined);
expect(subject.infoFields().subject === 'Report', 'setSubject writes /Subject');
const keywords = wasm.open(original.setKeywords('one, two'), undefined);
expect(keywords.infoFields().keywords === 'one, two', 'setKeywords writes /Keywords');
const creator = wasm.open(original.setCreator('pdf2'), undefined);
expect(creator.infoFields().creator === 'pdf2', 'setCreator writes /Creator');
const producer = wasm.open(original.setProducer('pdf2-wasm'), undefined);
expect(producer.infoFields().producer === 'pdf2-wasm', 'setProducer writes /Producer');
const created = wasm.open(original.setCreationDate('D:20261218030000Z'), undefined);
expect(created.infoFields().creationDate === 'D:20261218030000Z', 'setCreationDate writes /CreationDate');
const modified = wasm.open(original.setModDate('D:20261218030100Z'), undefined);
expect(modified.infoFields().modificationDate === 'D:20261218030100Z', 'setModDate writes /ModDate');
const art = wasm.open(original.setPageArtBox(0, [25, 35, 185, 295]), undefined);
expect(Math.round(art.pageBoxes(0).artBox[2]) === 185, 'setPageArtBox writes the art box');
const labeled = wasm.open(original.setPageLabels([{ start: 0, style: 'D', prefix: 'p-', first: 1 }]), undefined);
expect(labeled.pageLabel(0) === 'p-1', 'setPageLabels writes the page label');
let oversizedLabelError = '';
try {
  original.setPageLabels(new Array(2 ** 32 - 1));
} catch (error) {
  oversizedLabelError = String(error && error.message ? error.message : error);
}
expect(
  oversizedLabelError.includes('too many entries'),
  `setPageLabels refuses a sparse oversized array before allocating: ${oversizedLabelError}`,
);
const unlabeled = wasm.open(labeled.clearPageLabels(), undefined);
expect(unlabeled.pageLabels().length === 0, 'clearPageLabels removes page labels');
const described = attached.attachmentDescription('note.txt');
expect(described && described.filename === 'note.txt' && described.description === 'Note', 'attachmentDescription reads file metadata');
const pageMode = wasm.open(original.setDocumentPageMode('UseOutlines'), undefined);
expect(pageMode.documentPageMode() === 'UseOutlines', 'setDocumentPageMode round-trips through documentPageMode');
const pageLayout = wasm.open(original.setDocumentPageLayout('TwoColumnLeft'), undefined);
expect(pageLayout.documentPageLayout() === 'TwoColumnLeft', 'setDocumentPageLayout round-trips through documentPageLayout');
const langSet = wasm.open(original.setDocumentLanguage('en'), undefined);
const langCleared = wasm.open(langSet.clearDocumentLanguage(), undefined);
expect(langSet.documentLanguage() === 'en' && langCleared.documentLanguage() == null, 'clearDocumentLanguage removes /Lang');
const language = wasm.open(original.setDocumentLanguage('de-DE'), undefined);
expect(language.documentLanguage() === 'de-DE', 'setDocumentLanguage round-trips through documentLanguage');
const tabbed = wasm.open(original.setPageTabOrder(0, 'R'), undefined);
expect(tabbed.pageTabOrder(0) === 'R', 'setPageTabOrder round-trips through pageTabOrder');
const paused = wasm.open(original.setPageDuration(0, 5), undefined);
expect(paused.pageDuration(0) === 5, 'setPageDuration round-trips through pageDuration');
expect(paused.pageHasDuration(0) === true && original.pageHasDuration(0) === false, 'pageHasDuration reports page durations');
const clearedDuration = wasm.open(paused.clearPageDuration(0), undefined);
expect(clearedDuration.pageHasDuration(0) === false, 'clearPageDuration removes /Dur');
const transitionRead = wasm.open(original.setPageTransition(0, 'Fade', 2), undefined).pageTransition(0);
expect(transitionRead && transitionRead.style === 'Fade' && transitionRead.duration === 2, 'setPageTransition round-trips through pageTransition');
const transitionDoc = wasm.open(original.setPageTransition(0, 'Fade', 2), undefined);
expect(transitionDoc.pageHasTransition(0) === true && original.pageHasTransition(0) === false, 'pageHasTransition reports transitions');
const clearedTransition = wasm.open(transitionDoc.clearPageTransition(0), undefined);
expect(clearedTransition.pageHasTransition(0) === false, 'clearPageTransition removes /Trans');
expect(original.pageAnnotationCount(0) === original.annotations(0).length, 'pageAnnotationCount matches annotations');
const annotated = wasm.open(readFileSync(join(fixtures, 'annotations.pdf')), undefined);
expect(annotated.pageHasAnnotations(0) === true && original.pageHasAnnotations(0) === false, 'pageHasAnnotations reflects annotation presence');
expect(original.pageHasLinks(0) === (original.links(0).length > 0), 'pageHasLinks matches links');
const flaggedAnnots = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /F 1 >>',
  '<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /F 4 >>',
]), undefined);
expect(flaggedAnnots.pageAnnotationFlags(0).join(',') === '1,4' && original.pageAnnotationFlags(0).length === 0, 'pageAnnotationFlags returns /F values');
const mixedLinks = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://example.test/) >> >>',
  '<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo /D [3 0 R /Fit] >> >>',
]), undefined);
expect(mixedLinks.pageLinkUriCount(0) === 1 && original.pageLinkUriCount(0) === 0, 'pageLinkUriCount counts URI links');
expect(mixedLinks.pageLinkGotoCount(0) === 1 && original.pageLinkGotoCount(0) === 0, 'pageLinkGotoCount counts GoTo links');
const uriLinked = wasm.open(original.addUriLinkAnnotation(0, [1, 1, 20, 20], 'https://example.test/'), undefined);
expect(uriLinked.links(0).length === 1 && uriLinked.links(0)[0].action === 'uri' && uriLinked.links(0)[0].target === 'https://example.test/', 'addUriLinkAnnotation adds a URI link');
expect(original.pageLinkCount(0) === original.links(0).length, 'pageLinkCount matches links');
expect(annotated.pageWidgetCount(0) === 1, 'pageWidgetCount counts widget annotations');
const subtypes = annotated.pageAnnotationSubtypes(0);
expect(Array.isArray(subtypes) && subtypes.length === annotated.pageAnnotationCount(0) && subtypes.includes('Widget'), 'pageAnnotationSubtypes lists subtypes');
expect(annotated.pageHasWidgets(0) === true && original.pageHasWidgets(0) === false, 'pageHasWidgets reports widget annotations');
const widgets = annotated.pageWidgets(0);
expect(Array.isArray(widgets) && widgets.length === 1 && widgets[0].subtype === 'Widget', 'pageWidgets lists widget annotations');
const clearedAnnotations = wasm.open(annotated.clearPageAnnotations(0), undefined);
expect(clearedAnnotations.pageAnnotationCount(0) === 0, 'clearPageAnnotations removes annotations');
const clearedDests = wasm.open(original.clearNamedDestinations(), undefined);
expect(clearedDests.hasNamedDestinations() === false, 'clearNamedDestinations clears named destinations');
const fewerAnnotations = wasm.open(annotated.removePageAnnotation(0, 0), undefined);
expect(fewerAnnotations.pageAnnotationCount(0) === annotated.pageAnnotationCount(0) - 1, 'removePageAnnotation drops one annotation');
const rected = wasm.open(annotated.setPageAnnotationRect(0, 0, [5, 6, 7, 8]), undefined);
const rect0 = rected.annotations(0)[0].rect;
expect(rect0[0] === 5 && rect0[1] === 6 && rect0[2] === 7 && rect0[3] === 8, 'setPageAnnotationRect writes the rectangle');
expect(JSON.stringify(rected.pageAnnotationRects(0)[0]) === JSON.stringify([5, 6, 7, 8]), 'pageAnnotationRects returns annotation rectangles');
const titledBytes = annotated.setPageAnnotationTitle(0, 0, 'Note title');
expect(new TextDecoder().decode(titledBytes).includes('Note title'), 'setPageAnnotationTitle writes /T');
const faded = annotated.setPageAnnotationOpacity(0, 0, 0.5);
const fadedText = new TextDecoder().decode(faded);
expect(fadedText.includes('/CA') && fadedText.includes('0.5'), 'setPageAnnotationOpacity writes /CA');
const subjectBytes = annotated.setPageAnnotationSubject(0, 0, 'Subject line');
expect(new TextDecoder().decode(subjectBytes).includes('Subject line'), 'setPageAnnotationSubject writes /Subj');
const captioned = wasm.open(annotated.setAnnotationContents(0, 0, 'Updated note'), undefined);
expect(captioned.annotations(0)[0].contents === 'Updated note', 'setAnnotationContents writes /Contents');
expect(captioned.pageAnnotationContents(0)[0] === 'Updated note', 'pageAnnotationContents returns annotation contents');
const hiddenNote = wasm.open(annotated.setAnnotationHidden(0, 0, true), undefined);
expect((hiddenNote.annotations(0)[0].flags & 2) === 2, 'setAnnotationHidden sets the hidden flag');
const reflagged = wasm.open(annotated.setPageAnnotationFlags(0, 0, 7), undefined);
expect(reflagged.annotations(0)[0].flags === 7, 'setPageAnnotationFlags replaces annotation flags');
const linked = wasm.open(original.addLinkAnnotation(0, [5, 5, 25, 25], 0), undefined);
expect(linked.pageLinkCount(0) === 1 && linked.pageAnnotationCount(0) === 1, 'addLinkAnnotation adds a link annotation');
expect(JSON.stringify(linked.pageLinkPages(0)) === JSON.stringify([1]), 'pageLinkPages reports destination pages');
expect(Array.isArray(linked.pageLinkUris(0)) && linked.pageLinkUris(0).length === 0, 'pageLinkUris lists URI links');
// Authoring parity: annotation authoring with generated appearances.
const highlightDoc = wasm.open(original.addHighlightAnnotation(0, [10, 10, 100, 30], [1, 0, 0], 'mark'), undefined);
expect(highlightDoc.annotations(0)[0].subtype === 'Highlight' && highlightDoc.annotations(0)[0].contents === 'mark', 'addHighlightAnnotation adds a Highlight annotation');
const underlineDoc = wasm.open(original.addUnderlineAnnotation(0, [10, 40, 100, 60], [0, 0, 1]), undefined);
expect(underlineDoc.annotations(0)[0].subtype === 'Underline' && underlineDoc.annotations(0)[0].contents == null, 'addUnderlineAnnotation adds an Underline annotation');
const strikeDoc = wasm.open(original.addStrikeoutAnnotation(0, [10, 70, 100, 90], [0, 0.5, 0], 'strike'), undefined);
expect(strikeDoc.annotations(0)[0].subtype === 'StrikeOut' && strikeDoc.annotations(0)[0].contents === 'strike', 'addStrikeoutAnnotation adds a StrikeOut annotation');
const textNoteDoc = wasm.open(original.addTextAnnotation(0, [10, 100, 40, 130], 'note', [1, 0.8, 0]), undefined);
expect(textNoteDoc.annotations(0)[0].subtype === 'Text' && textNoteDoc.annotations(0)[0].contents === 'note', 'addTextAnnotation adds a Text annotation');
const freeTextDoc = wasm.open(original.addFreeTextAnnotation(0, [10, 150, 160, 180], 'Hello', 12, [0.1, 0.2, 0.3]), undefined);
expect(freeTextDoc.annotations(0)[0].subtype === 'FreeText' && freeTextDoc.annotations(0)[0].contents === 'Hello', 'addFreeTextAnnotation adds a FreeText annotation');
const squareBytes = original.addSquareAnnotation(0, [10, 190, 80, 230], [0, 0, 1], null, 2);
const squareDoc = wasm.open(squareBytes, undefined);
expect(squareDoc.annotations(0)[0].subtype === 'Square', 'addSquareAnnotation adds a Square annotation');
const circleBytes = original.addCircleAnnotation(0, [10, 250, 80, 290], [0, 1, 0], [1, 1, 0], 2);
const circleDoc = wasm.open(circleBytes, undefined);
expect(circleDoc.annotations(0)[0].subtype === 'Circle' && new TextDecoder().decode(circleBytes).includes('/IC'), 'addCircleAnnotation adds a filled Circle annotation');
const lineDoc = wasm.open(original.addLineAnnotation(0, [50, 300], [150, 330], [0.5, 0, 0.5], 3), undefined);
expect(lineDoc.annotations(0)[0].subtype === 'Line', 'addLineAnnotation adds a Line annotation');
const flattenBytes = highlightDoc.flattenPageAnnotations(0);
const flattenedDoc = wasm.open(flattenBytes, undefined);
expect(highlightDoc.pageAnnotationCount(0) === 1 && flattenedDoc.pageAnnotationCount(0) === 0, 'flattenPageAnnotations folds annotation appearances into page content');
expect(new TextDecoder().decode(flattenBytes).includes('/Pdf2Flat'), 'flattenPageAnnotations registers a flattened XObject');
// Authoring parity: page content editing accepts strings and Uint8Arrays.
const stringAppended = wasm.open(original.appendPageContent(0, '0 0 1 rg 1 1 1 re f'), undefined);
expect(stringAppended.pageContentCount(0) === original.pageContentCount(0) + 1 && stringAppended.text(0).includes('Hello, PDF 2.0'), 'appendPageContent accepts a string');
const stringPrepended = wasm.open(original.prependPageContent(0, '0 0 1 rg 1 1 1 re f'), undefined);
expect(stringPrepended.pageContentCount(0) === original.pageContentCount(0) + 1 && stringPrepended.text(0).includes('Hello, PDF 2.0'), 'prependPageContent accepts a string');
const stringReplaced = wasm.open(original.replacePageContent(0, 'BT /F1 12 Tf 72 700 Td (Replaced) Tj ET'), undefined);
expect(stringReplaced.text(0).includes('Replaced'), 'replacePageContent accepts a string');
const contentPayload = new TextEncoder().encode('0 0 1 rg 2 2 2 re f');
const contentSnapshot = Uint8Array.from(contentPayload);
const byteAppended = wasm.open(original.appendPageContent(0, contentPayload), undefined);
expect(byteAppended.pageContentCount(0) === original.pageContentCount(0) + 1, 'appendPageContent accepts a Uint8Array');
expect(contentPayload.length === contentSnapshot.length && contentPayload.every((value, index) => value === contentSnapshot[index]), 'appendPageContent leaves input bytes unchanged');
// Authoring parity: attachment associations, updates and relationships.
const relatedBytes = original.attachFileWithRelationship('rel.txt', new Uint8Array([97]), 'Related', 'Data');
const relatedDoc = wasm.open(relatedBytes, undefined);
expect(relatedDoc.attachments().length === 1 && new TextDecoder().decode(relatedDoc.attachmentData('rel.txt')) === 'a', 'attachFileWithRelationship attaches the file');
expect(new TextDecoder().decode(relatedBytes).includes('/AFRelationship /Data'), 'attachFileWithRelationship writes /AFRelationship');
const pageAttachedBytes = original.attachFileToPage(0, 'page.txt', new Uint8Array([112]), 'Page file', 'Data');
const pageAttached = wasm.open(pageAttachedBytes, undefined);
const association = pageAttached.associatedFiles()[0];
expect(association && association.page === 1 && association.filename === 'page.txt' && association.description === 'Page file' && association.relationship === 'Data', 'attachFileToPage associates the file with the page');
expect(new TextDecoder().decode(pageAttached.associatedFileData(0)) === 'p', 'attachFileToPage writes the payload');
const updatedDoc = wasm.open(pageAttached.updateAttachment('page.txt', new Uint8Array([113]), 'Updated', 'Source'), undefined);
const updatedAssociation = updatedDoc.associatedFiles()[0];
expect(updatedAssociation && updatedAssociation.description === 'Updated' && updatedAssociation.relationship === 'Source', 'updateAttachment rewrites metadata and relationship');
expect(new TextDecoder().decode(updatedDoc.associatedFileData(0)) === 'q', 'updateAttachment replaces the payload');
const detachedPageDoc = wasm.open(updatedDoc.removePageAttachment(0, 'page.txt'), undefined);
expect(detachedPageDoc.associatedFiles().length === 0 && detachedPageDoc.attachments().length === 1, 'removePageAttachment keeps the embedded file but drops the page association');
// Refusals: bad rectangles, pages, colours and states throw without mutating input bytes.
const guardedBytes = readFileSync(join(fixtures, 'text.pdf'));
const guardedSnapshot = Uint8Array.from(guardedBytes);
const guarded = wasm.open(guardedBytes, undefined);
refuses(() => guarded.addHighlightAnnotation(0, [0, 0, 0, 0], [1, 0, 0]), 'a zero-size annotation rectangle is refused');
refuses(() => guarded.addHighlightAnnotation(0, [10, 10, 60, 40], [2, 0, 0]), 'an out-of-range annotation colour is refused');
refuses(() => guarded.addTextAnnotation(0, [10, 10, 60, 40], 'x', [0, 0]), 'a short colour array is refused');
refuses(() => guarded.addTextAnnotation(9, [10, 10, 60, 40], 'x', [0, 0, 0]), 'an annotation page past the end is refused');
refuses(() => guarded.addFreeTextAnnotation(0, [10, 10, 60, 40], 'x', 0, [0, 0, 0]), 'a non-positive free-text font size is refused');
refuses(() => guarded.addSquareAnnotation(0, [10, 10, 60, 40], [0, 0, 0], [2, 0, 0], 1), 'an out-of-range square fill is refused');
refuses(() => guarded.addLineAnnotation(0, [10, 10], [10, 10], [0, 0, 0], 1), 'coincident line endpoints are refused');
refuses(() => guarded.addLinkAnnotation(0, [1, 1, 10, 10], 9), 'a link target page past the end is refused');
refuses(() => guarded.appendPageContent(0, 42), 'a non-string non-Uint8Array content value is refused');
refuses(() => guarded.replacePageContent(0, {}), 'an object content value is refused');
refuses(() => guarded.prependPageContent(9, '0 0 1 rg 1 1 1 re f'), 'a content page past the end is refused');
refuses(() => guarded.clearPageContent(9), 'clearing content on a missing page is refused');
refuses(() => guarded.setPageDuration(0, -1), 'a negative page duration is refused');
refuses(() => guarded.setPageTransition(0, 'Nope', 1), 'an unknown transition style is refused');
refuses(() => guarded.setPageTransition(0, null, 1), 'a transition duration without a style is refused');
refuses(() => guarded.setPageUserUnit(0, 0), 'a non-positive user unit is refused');
refuses(() => guarded.setPageTabOrder(0, 'X'), 'an unknown tab order is refused');
refuses(() => guarded.setPageDuration(9, 1), 'a page metadata page past the end is refused');
refuses(() => guarded.attachFileToPage(9, 'x.txt', new Uint8Array([120]), undefined, undefined), 'an attachment page past the end is refused');
refuses(() => guarded.attachFileToPage(0, 'dir/x.txt', new Uint8Array([120]), undefined, undefined), 'a directory-like attachment name is refused');
refuses(() => relatedDoc.updateAttachment('missing.txt', new Uint8Array([120]), undefined, undefined), 'updating an unknown attachment is refused');
refuses(() => relatedDoc.removePageAttachment(0, 'rel.txt'), 'removing a missing page association is refused');
refuses(() => pageAttached.attachFileToPage(0, 'page.txt', new Uint8Array([120]), undefined, undefined), 'a duplicate page attachment is refused');
expect(guardedBytes.length === guardedSnapshot.length && guardedBytes.every((value, index) => value === guardedSnapshot[index]), 'refused edits leave the input bytes unchanged');
expect(guarded.pageCount() === 1 && guarded.pageContentCount(0) === original.pageContentCount(0) && guarded.pageAnnotationCount(0) === 0, 'refused edits leave the receiver unchanged');

// Named destinations and named-destination link annotations.
const namedDoc = wasm.open(original.setNamedDestinations([
  { name: 'end', destination: { page: 1, view: 'xyz', left: 10, top: 20, zoom: 1.5 } },
  { name: 'start', page: 1 },
]), undefined);
expect(
  namedDoc.hasNamedDestinations() &&
    namedDoc.namedDestinationNames().join(',') === 'end,start' &&
    namedDoc.hasNamedDestination('start'),
  'setNamedDestinations writes named destinations',
);
const endDestination = namedDoc.namedDestination('end');
expect(
  endDestination && endDestination.page === 1 && endDestination.kind === 'xyz',
  `named destination view round-trips: ${JSON.stringify(endDestination)}`,
);
const namedLinkDoc = wasm.open(namedDoc.addNamedDestinationLinkAnnotation(0, [5, 5, 25, 25], 'start'), undefined);
expect(
  namedLinkDoc.pageLinkCount(0) === 1 &&
    JSON.stringify(namedLinkDoc.pageLinkPages(0)) === JSON.stringify([1]),
  'addNamedDestinationLinkAnnotation resolves a named destination',
);
const clearedNamed = wasm.open(namedDoc.setNamedDestinations([]), undefined);
expect(!clearedNamed.hasNamedDestinations(), 'setNamedDestinations with an empty array clears');
refuses(() => original.setNamedDestinations([{ name: '', page: 1 }]), 'setNamedDestinations refuses an empty name');
refuses(() => original.setNamedDestinations([{ name: 'x', page: 9 }]), 'setNamedDestinations refuses a page past the end');
refuses(() => original.setNamedDestinations([{ name: 'x', page: 1 }, { name: 'x', page: 1 }]), 'setNamedDestinations refuses duplicate names');
refuses(() => original.setNamedDestinations([{ name: 'x' }]), 'setNamedDestinations refuses a missing destination');
refuses(() => original.setNamedDestinations([{ name: 'x', page: 1, destination: { page: 1 } }]), 'setNamedDestinations refuses both page forms');
refuses(() => original.setNamedDestinations('nope'), 'setNamedDestinations refuses a non-array');
refuses(() => original.addNamedDestinationLinkAnnotation(0, [5, 5, 25, 25], ''), 'addNamedDestinationLinkAnnotation refuses an empty name');

// Advanced authoring checks: choices, form appearances, outlines, PDF 2.0 metadata.
await import('./check-advanced.mjs');
