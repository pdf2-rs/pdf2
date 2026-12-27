// Node-side tests for the PdfBuilder PDF 2.0 metadata and attachment API.
// Imported by check.mjs at the end of the smoke run.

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
const bytes = (text) => new TextEncoder().encode(text);

// Attachments and page associated files.
const attachmentBuilder = new wasm.PdfBuilder();
attachmentBuilder.addPage();
attachmentBuilder.addPage();
attachmentBuilder.attachFile('notes.txt', bytes('hello'), 'A note');
attachmentBuilder.attachFileWithRelationship('data.csv', bytes('1,2'), undefined, 'Data');
attachmentBuilder.attachFileToPage(1, 'page.bin', bytes('page data'), 'Page file', 'Source');
const attachmentDoc = wasm.open(attachmentBuilder.save(), undefined);
const attachments = attachmentDoc.attachments();
expect(
  attachmentDoc.hasAttachments() &&
    attachments.length === 3 &&
    attachments.map((entry) => entry.name).join(',') === 'data.csv,notes.txt,page.bin' &&
    new TextDecoder().decode(attachmentDoc.attachmentData('notes.txt')) === 'hello' &&
    attachmentDoc.attachments().find((entry) => entry.name === 'notes.txt').description === 'A note',
  `PdfBuilder attachments round-trip: ${JSON.stringify(attachments)}`,
);
const associations = attachmentDoc.associatedFiles();
expect(
  associations.length === 1 &&
    associations[0].page === 2 &&
    associations[0].filename === 'page.bin' &&
    associations[0].description === 'Page file' &&
    associations[0].relationship === 'Source' &&
    new TextDecoder().decode(attachmentDoc.associatedFileData(0)) === 'page data',
  `PdfBuilder page associations round-trip: ${JSON.stringify(associations)}`,
);
for (const [label, action] of [
  ['empty name', () => attachmentBuilder.attachFile('', bytes('x'))],
  ['path separator', () => attachmentBuilder.attachFile('a/b', bytes('x'))],
  ['duplicate name', () => attachmentBuilder.attachFile('notes.txt', bytes('x'))],
  ['empty relationship', () => attachmentBuilder.attachFileWithRelationship('rel.bin', bytes('x'), undefined, '')],
  ['out-of-range page', () => attachmentBuilder.attachFileToPage(4, 'far.bin', bytes('x'))],
  ['duplicate page association', () => attachmentBuilder.attachFileToPage(1, 'page.bin', bytes('x'))],
]) {
  refuses(action, `PdfBuilder refuses attachment ${label}`);
}
expect(
  wasm.open(attachmentBuilder.save(), undefined).attachments().length === 3,
  'refused attachment calls leave earlier attachments unchanged',
);

// Page measurements, geospatial data and piece info.
const pageMetaBuilder = new wasm.PdfBuilder();
pageMetaBuilder.addPage();
pageMetaBuilder.addPage();
pageMetaBuilder.setPageMeasurement(0, { subtype: 'RL', scaleRatio: '1 in = 1 ft' });
const geospatial = {
  bounds: [0, 0, 1, 0, 1, 1, 0, 1],
  gcs: { type: 'GEOGCS', epsg: 4326, wkt: 'WGS 84' },
  dcs: { type: 'PROJCS', epsg: 3857 },
  pdu: ['M', 'SQM'],
  gpts: [51.5, -0.12, 48.85, 2.35],
  lpts: [0, 0, 1, 1],
  pcsm: [1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
};
pageMetaBuilder.setPageGeospatial(1, geospatial);
pageMetaBuilder.setPagePiece(0, 'Writer', {
  lastModified: 'D:20261221120000Z',
  private: { X: 1 },
});
pageMetaBuilder.setPagePiece(1, 'Binary', { private: new Uint8Array([1, 2]) });
const pageMetaDoc = wasm.open(pageMetaBuilder.save(), undefined);
const measures = pageMetaDoc.measurements(0);
expect(
  measures.length === 1 && measures[0].subtype === 'RL' && measures[0].scaleRatio === '1 in = 1 ft',
  `PdfBuilder measurement round-trips: ${JSON.stringify(measures)}`,
);
const geo = pageMetaDoc.geospatial(1);
expect(
  geo &&
    geo.gcs.epsg === 4326 &&
    geo.dcs.epsg === 3857 &&
    geo.pdu.join(' ') === 'M SQM' &&
    geo.gpts.length === 4 &&
    geo.pcsm.length === 12,
  `PdfBuilder geospatial round-trips: ${JSON.stringify(geo)}`,
);
const pieces = pageMetaDoc.pagePieceInfo(0);
const streamPieces = pageMetaDoc.pagePieceInfo(1);
expect(
  pieces.length === 1 &&
    pieces[0].application === 'Writer' &&
    pieces[0].lastModified === 'D:20261221120000Z' &&
    pieces[0].privateType === 'dictionary' &&
    streamPieces[0].privateType === 'stream',
  `PdfBuilder piece info round-trips: ${JSON.stringify(pieces)} / ${JSON.stringify(streamPieces)}`,
);
const pageMetaBefore = pageMetaBuilder.save();
refuses(() => pageMetaBuilder.setPageMeasurement(0, { subtype: '' }), 'PdfBuilder refuses an empty measurement subtype');
refuses(() => pageMetaBuilder.setPageMeasurement(5, { subtype: 'RL' }), 'PdfBuilder refuses an out-of-range measurement page');
refuses(
  () => pageMetaBuilder.setPageGeospatial(1, { gcs: {}, pcsm: [1, 2] }),
  'PdfBuilder refuses a short geospatial pcsm',
);
refuses(() => pageMetaBuilder.setPageGeospatial(1, { gcs: { epsg: 4.5 } }), 'PdfBuilder refuses a fractional epsg');
refuses(() => pageMetaBuilder.setPagePiece(0, '', null), 'PdfBuilder refuses an empty piece application');
refuses(() => pageMetaBuilder.setPagePiece(5, 'App', null), 'PdfBuilder refuses an out-of-range piece page');
expect(
  pageMetaBuilder.save().length === pageMetaBefore.length,
  'refused PDF 2.0 metadata calls leave the builder unchanged',
);
pageMetaBuilder.clearPageMeasurement(0);
pageMetaBuilder.clearPageGeospatial(1);
pageMetaBuilder.clearPagePiece(0, 'Writer');
pageMetaBuilder.clearPagePiece(1, 'Binary');
const clearedPageMeta = wasm.open(pageMetaBuilder.save(), undefined);
expect(
  clearedPageMeta.measurements(0).length === 0 &&
    clearedPageMeta.geospatial(1) === null &&
    !clearedPageMeta.pageHasPieceInfo(0) &&
    !clearedPageMeta.pageHasPieceInfo(1),
  'clear methods remove authored page metadata',
);

// Catalog requirements.
const requirementBuilder = new wasm.PdfBuilder();
requirementBuilder.addPage();
requirementBuilder.setRequirements([
  { requirementType: 'Requirement', subtype: 'PDFA', version: '1', info: 'Archive' },
  { subtype: 'Other' },
]);
const requirementDoc = wasm.open(requirementBuilder.save(), undefined);
const requirements = requirementDoc.requirements();
expect(
  requirementDoc.hasRequirements() &&
    requirements.length === 2 &&
    requirements[0].subtype === 'PDFA' &&
    requirements[0].info === 'Archive' &&
    requirements[1].subtype === 'Other',
  `PdfBuilder requirements round-trip: ${JSON.stringify(requirements)}`,
);
refuses(() => requirementBuilder.setRequirements('nope'), 'PdfBuilder refuses non-array requirements');
refuses(() => requirementBuilder.setRequirements([{ subtype: '' }]), 'PdfBuilder refuses an empty requirement subtype');
expect(
  wasm.open(requirementBuilder.save(), undefined).requirements().length === 2,
  'refused requirements leave earlier requirements unchanged',
);
requirementBuilder.clearRequirements();
expect(
  wasm.open(requirementBuilder.save(), undefined).hasRequirements() === false,
  'clearRequirements removes the catalog array from a built document',
);

// Language, marked flag and open action.
const catalogBuilder = new wasm.PdfBuilder();
catalogBuilder.addPage();
catalogBuilder.addPage();
catalogBuilder.setDocumentLanguage('de-DE');
catalogBuilder.setMarked(true);
catalogBuilder.setOpenActionPage(1);
const catalogDoc = wasm.open(catalogBuilder.save(), undefined);
expect(
  catalogDoc.documentLanguage() === 'de-DE' && catalogDoc.isTagged() === true,
  'PdfBuilder language and marked flag round-trip',
);
const pageAction = catalogDoc.openAction();
expect(
  pageAction && pageAction.action === 'goto' && pageAction.page === 2,
  `PdfBuilder open action page round-trips: ${JSON.stringify(pageAction)}`,
);
refuses(() => catalogBuilder.setOpenActionPage(9), 'PdfBuilder refuses an out-of-range open-action page');
catalogBuilder.setOpenActionUri('https://example.org/');
const uriAction = wasm.open(catalogBuilder.save(), undefined).openAction();
expect(
  uriAction && uriAction.action === 'uri' && uriAction.target === 'https://example.org/',
  'PdfBuilder open action URI round-trips',
);
catalogBuilder.setDocumentLanguage(null);
catalogBuilder.setMarked(false);
catalogBuilder.clearOpenAction();
const clearedCatalog = wasm.open(catalogBuilder.save(), undefined);
expect(
  clearedCatalog.documentLanguage() == null &&
    clearedCatalog.isTagged() === false &&
    clearedCatalog.openAction() === null,
  'PdfBuilder clear methods remove language, marked and open action',
);

// Named destinations and a named-destination catalog open action.
const namedBuilder = new wasm.PdfBuilder();
namedBuilder.addPage();
namedBuilder.addPage();
namedBuilder.setNamedDestinations([
  { name: 'chapter', destination: { page: 2, view: 'fit-h', top: 100 } },
  { name: 'cover', page: 1 },
]);
namedBuilder.setOpenActionDestination('chapter');
const namedBuilt = wasm.open(namedBuilder.save(), undefined);
expect(
  namedBuilt.hasNamedDestinations() &&
    namedBuilt.namedDestinationNames().join(',') === 'chapter,cover',
  `PdfBuilder named destinations round-trip: ${JSON.stringify(namedBuilt.namedDestinationNames())}`,
);
const chapter = namedBuilt.namedDestination('chapter');
expect(
  chapter && chapter.page === 2 && chapter.kind === 'fitHorizontally',
  `PdfBuilder named destination view round-trips: ${JSON.stringify(chapter)}`,
);
const builtAction = namedBuilt.openAction();
expect(
  builtAction && builtAction.action === 'goto' && builtAction.page === 2 &&
    builtAction.kind === 'fitHorizontally',
  `PdfBuilder open action destination round-trips: ${JSON.stringify(builtAction)}`,
);
refuses(
  () => namedBuilder.setNamedDestinations([{ name: 'x', page: 3 }]),
  'PdfBuilder refuses a named destination page past the end',
);
refuses(
  () => namedBuilder.setNamedDestinations([{ name: 'dup', page: 1 }, { name: 'dup', page: 2 }]),
  'PdfBuilder refuses duplicate named destinations',
);
refuses(
  () => namedBuilder.setNamedDestinations([{ name: 'x' }]),
  'PdfBuilder refuses a named destination without a page',
);
refuses(
  () => namedBuilder.setOpenActionDestination('missing'),
  'PdfBuilder refuses an unknown open action destination',
);
const namedUnchanged = wasm.open(namedBuilder.save(), undefined);
expect(
  namedUnchanged.namedDestinationNames().join(',') === 'chapter,cover',
  'refused named destination calls leave earlier destinations unchanged',
);
namedBuilder.setNamedDestinations([]);
const emptyNamed = wasm.open(namedBuilder.save(), undefined);
expect(!emptyNamed.hasNamedDestinations(), 'PdfBuilder setNamedDestinations with an empty array clears');
namedBuilder.setNamedDestinations([{ name: 'again', page: 1 }]);
namedBuilder.clearNamedDestinations();
namedBuilder.clearOpenAction();
const clearedNamed = wasm.open(namedBuilder.save(), undefined);
expect(
  !clearedNamed.hasNamedDestinations() && clearedNamed.openAction() === null,
  'PdfBuilder clearNamedDestinations and clearOpenAction remove both entries',
);

// Developer extensions, output intents, catalog AF and page presentation.
const extraBuilder = new wasm.PdfBuilder();
extraBuilder.addPage();
extraBuilder.addPage();
extraBuilder.setDeveloperExtensions([
  { developer: 'X', baseVersion: '2.0' },
  { developer: 'ADBE', baseVersion: '1.7', extensionLevel: 3 },
]);
const profileBytes = new Uint8Array([1, 2, 3, 4]);
extraBuilder.setOutputIntents([
  {
    subtype: 'GTS_PDFA1',
    outputConditionIdentifier: 'FOGRA39',
    outputCondition: 'Coated FOGRA39',
    registryName: 'http://www.color.org',
    info: 'Press profile',
    profile: profileBytes,
    profileComponents: 4,
  },
]);
extraBuilder.attachFileToDocument('policy.xml', bytes('<policy/>'), 'Policy', 'Data');
extraBuilder.setPageTransition(0, 'Split', 1.5);
extraBuilder.setPageDuration(1, 4);
extraBuilder.setPageTabOrder(0, 'S');
const extraBuilt = wasm.open(extraBuilder.save(), undefined);
const extraExtensions = extraBuilt.extensions();
expect(
  extraBuilt.hasExtensions() &&
    extraExtensions.length === 2 &&
    extraExtensions[0].developer === 'ADBE' &&
    extraExtensions[0].baseVersion === '1.7' &&
    extraExtensions[0].extensionLevel === 3 &&
    extraExtensions[1].developer === 'X',
  `PdfBuilder extensions round-trip: ${JSON.stringify(extraExtensions)}`,
);
const extraIntents = extraBuilt.outputIntents();
const extraProfile = extraBuilt.outputIntentProfile(0);
expect(
  extraBuilt.hasOutputIntents() &&
    extraIntents.length === 1 &&
    extraIntents[0].subtype === 'GTS_PDFA1' &&
    extraIntents[0].outputConditionIdentifier === 'FOGRA39' &&
    extraProfile instanceof Uint8Array &&
    extraProfile.join(',') === '1,2,3,4',
  `PdfBuilder output intents round-trip: ${JSON.stringify(extraIntents)}`,
);
const extraAssociations = extraBuilt.associatedFiles();
expect(
  extraAssociations.length === 1 &&
    extraAssociations[0].page === null &&
    extraAssociations[0].filename === 'policy.xml' &&
    extraAssociations[0].description === 'Policy' &&
    extraAssociations[0].relationship === 'Data' &&
    new TextDecoder().decode(extraBuilt.associatedFileData(0)) === '<policy/>',
  `PdfBuilder catalog associated file round-trip: ${JSON.stringify(extraAssociations)}`,
);
for (const [label, action] of [
  ['duplicate extension', () => extraBuilder.setDeveloperExtensions([
    { developer: 'ADBE', baseVersion: '1.7' },
    { developer: 'ADBE', extensionLevel: 1 },
  ])],
  ['negative extension level', () => extraBuilder.setDeveloperExtensions([
    { developer: 'X', extensionLevel: -1 },
  ])],
  ['missing profile components', () => extraBuilder.setOutputIntents([
    { subtype: 'GTS_PDFA1', profile: profileBytes },
  ])],
  ['bad profile components', () => extraBuilder.setOutputIntents([
    { subtype: 'GTS_PDFA1', profile: profileBytes, profileComponents: 2 },
  ])],
  ['duplicate catalog association', () => extraBuilder.attachFileToDocument(
    'policy.xml', bytes('x'), undefined, undefined,
  )],
  ['bad transition style', () => extraBuilder.setPageTransition(0, 'Bogus', undefined)],
  ['negative duration', () => extraBuilder.setPageDuration(0, -1)],
  ['bad tab order', () => extraBuilder.setPageTabOrder(0, 'X')],
  ['out-of-range page', () => extraBuilder.setPageTransition(5, 'Fade', undefined)],
]) {
  refuses(action, `PdfBuilder refuses ${label}`);
}
expect(
  wasm.open(extraBuilder.save(), undefined).outputIntents().length === 1,
  'refused extra authoring calls leave the builder unchanged',
);
extraBuilder.setDeveloperExtensions([]);
extraBuilder.setOutputIntents([]);
extraBuilder.clearPageTransition(0);
extraBuilder.clearPageDuration(1);
extraBuilder.clearPageTabOrder(0);
const extraCleared = wasm.open(extraBuilder.save(), undefined);
expect(
  !extraCleared.hasExtensions() &&
    !extraCleared.hasOutputIntents() &&
    extraCleared.outputIntents().length === 0,
  'PdfBuilder clears remove extensions and output intents',
);
extraBuilder.setDeveloperExtensions([{ developer: 'TMP', baseVersion: '2.0' }]);
extraBuilder.clearDeveloperExtensions();
extraBuilder.setOutputIntents([
  { subtype: 'GTS_PDFA1', profile: profileBytes, profileComponents: 3 },
]);
extraBuilder.clearOutputIntents();
const extraClearedAgain = wasm.open(extraBuilder.save(), undefined);
expect(
  !extraClearedAgain.hasExtensions() && !extraClearedAgain.hasOutputIntents(),
  'PdfBuilder clearDeveloperExtensions and clearOutputIntents remove both entries',
);

// Encryption on save: AES-256 passwords, /P permissions and reuse.
const encryptedBuilder = new wasm.PdfBuilder();
encryptedBuilder.addPage(200, 120, 'BT /F1 12 Tf 20 60 Td (Encrypted Builder) Tj ET');
encryptedBuilder.encrypt('user', 'owner', -276);
const encryptedBytes = encryptedBuilder.save();
let wrongPasswordRejected = false;
try {
  wasm.open(encryptedBytes, 'wrong');
} catch {
  wrongPasswordRejected = true;
}
expect(wrongPasswordRejected, 'PdfBuilder encrypted file refuses a wrong password');
const encryptedUser = wasm.open(encryptedBytes, 'user');
const encryptedOwner = wasm.open(encryptedBytes, 'owner');
expect(
  encryptedUser.isEncrypted() &&
    encryptedOwner.isEncrypted() &&
    encryptedUser.text(0).includes('Encrypted Builder') &&
    encryptedOwner.text(0).includes('Encrypted Builder'),
  'PdfBuilder encrypted file opens with the user and owner passwords',
);
const encryptedPermissions = encryptedUser.permissions();
expect(
  encryptedPermissions !== null &&
    encryptedPermissions.print === true &&
    encryptedPermissions.modify === true &&
    encryptedPermissions.copy === false &&
    encryptedPermissions.annotate === true &&
    encryptedPermissions.fillForms === false &&
    encryptedPermissions.accessibility === true &&
    encryptedPermissions.assemble === true &&
    encryptedPermissions.highQualityPrint === true,
  `PdfBuilder encrypted permissions round-trip: ${JSON.stringify(encryptedPermissions)}`,
);
expect(
  Buffer.compare(Buffer.from(encryptedBuilder.save()), Buffer.from(encryptedBytes)) === 0,
  'PdfBuilder encrypted saves are deterministic and reusable',
);
encryptedBuilder.addPage();
expect(
  wasm.open(encryptedBuilder.save(), 'user').pageCount() === 2,
  'PdfBuilder remains usable after an encrypted save',
);

const emptyPasswordBuilder = new wasm.PdfBuilder();
emptyPasswordBuilder.addPage();
emptyPasswordBuilder.encrypt('', 'owner', -4);
const openedWithoutPassword = wasm.open(emptyPasswordBuilder.save(), undefined);
expect(
  openedWithoutPassword.isEncrypted() &&
    openedWithoutPassword.permissions() !== null &&
    openedWithoutPassword.permissions().print === true,
  'PdfBuilder with an empty user password opens without a password',
);

const binaryPasswordBuilder = new wasm.PdfBuilder();
binaryPasswordBuilder.addPage();
binaryPasswordBuilder.encrypt(bytes('user'), bytes('owner'), -4);
expect(
  wasm.open(binaryPasswordBuilder.save(), 'user').isEncrypted(),
  'PdfBuilder encrypt accepts Uint8Array passwords',
);

const refusalEncryptBuilder = new wasm.PdfBuilder();
refusalEncryptBuilder.addPage();
refusalEncryptBuilder.encrypt('user', 'owner', -4);
const stableEncrypted = refusalEncryptBuilder.save();
for (const [label, action] of [
  ['fractional permissions', () => refusalEncryptBuilder.encrypt('user', 'owner', 1.5)],
  ['out-of-range permissions', () => refusalEncryptBuilder.encrypt('user', 'owner', 2147483648)],
  ['non-numeric permissions', () => refusalEncryptBuilder.encrypt('user', 'owner', '4')],
  ['non-string user password', () => refusalEncryptBuilder.encrypt(5, 'owner', -4)],
  ['non-string owner password', () => refusalEncryptBuilder.encrypt('user', {}, -4)],
]) {
  refuses(action, `PdfBuilder refuses ${label}`);
}
const stableEncryptDoc = wasm.open(refusalEncryptBuilder.save(), 'user');
expect(
  stableEncryptDoc.isEncrypted() &&
    stableEncryptDoc.permissions() !== null &&
    stableEncryptDoc.permissions().copy === true &&
    Buffer.compare(
      Buffer.from(stableEncrypted),
      Buffer.from(refusalEncryptBuilder.save()),
    ) === 0,
  'PdfBuilder refused encrypt calls leave the builder encryption unchanged',
);
// Linearized output: single-page PDF 2.0 metadata, XMP overlay, reopenability
// and refusals for features needing conditional hint tables.
const linearPdf2 = new wasm.PdfBuilder();
linearPdf2.addPage(200, 200, 'BT /F1 12 Tf 10 100 Td (Linear PDF 2) Tj ET');
linearPdf2.setPageMeasurement(0, { subtype: 'RL', scaleRatio: '1 in = 1 ft' });
linearPdf2.setPagePiece(0, 'Writer', {
  lastModified: 'D:20261221120000Z',
  private: new Uint8Array([7, 8]),
});
linearPdf2.setMetadata(
  '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title><rdf:Alt><rdf:li xml:lang="x-default">Linear XMP</rdf:li></rdf:Alt></dc:title></rdf:Description></rdf:RDF></x:xmpmeta>',
);
const linearPdf2Doc = wasm.open(linearPdf2.saveLinearized(), undefined);
const linearMeasure = linearPdf2Doc.measurements(0);
const linearPieces = linearPdf2Doc.pagePieceInfo(0);
expect(
  linearPdf2Doc.isLinearized() &&
    linearPdf2Doc.text(0).includes('Linear PDF 2') &&
    linearPdf2Doc.metadata().includes('Linear XMP'),
  'saveLinearized reopens a single PDF 2.0 page with its XMP metadata',
);
expect(
  linearMeasure.length === 1 &&
    linearMeasure[0].scaleRatio === '1 in = 1 ft' &&
    linearPieces.length === 1 &&
    linearPieces[0].privateType === 'stream',
  `linearized PDF 2.0 page metadata round-trips: ${JSON.stringify(linearMeasure)} / ${JSON.stringify(linearPieces)}`,
);
const linearAttached = new wasm.PdfBuilder();
linearAttached.addPage();
linearAttached.attachFile('note.txt', bytes('linearized'));
refuses(
  () => linearAttached.saveLinearized(),
  'saveLinearized refuses embedded files without an embedded-file hint table',
);
const linearLabels = new wasm.PdfBuilder();
linearLabels.addPage();
linearLabels.setPageLabels([{ start: 0, style: 'D' }]);
refuses(
  () => linearLabels.saveLinearized(),
  'saveLinearized refuses page labels without a page-label hint table',
);
const linearDestinations = new wasm.PdfBuilder();
linearDestinations.addPage();
linearDestinations.setNamedDestinations([{ name: 'start', page: 1 }]);
refuses(
  () => linearDestinations.saveLinearized(),
  'saveLinearized refuses named destinations without a named-destination hint table',
);
const linearInfo = new wasm.PdfBuilder();
linearInfo.addPage();
linearInfo.setTitle('Linear Info');
refuses(
  () => linearInfo.saveLinearized(),
  'saveLinearized refuses Info fields without an information hint table',
);
expect(
  wasm.open(linearAttached.save(), undefined).attachments().length === 1 &&
    wasm.open(linearLabels.save(), undefined).pageLabels()[0] === '1' &&
    wasm.open(linearDestinations.save(), undefined).namedDestinationNames().join(',') === 'start' &&
    wasm.open(linearInfo.save(), undefined).infoFields().title === 'Linear Info',
  'refused saveLinearized calls leave the builders reusable for save',
);

console.log('builder PDF 2.0 checks passed');
