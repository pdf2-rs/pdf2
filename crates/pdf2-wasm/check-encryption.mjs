// Node-side checks for `doc.encryptionInfo()`. Imported by check.mjs at the
// end of the smoke run.

import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');

function expect(condition, message) {
  if (!condition) throw new Error(message);
}

const infoKeys = [
  'cryptFilters',
  'embeddedCipher',
  'encryptMetadata',
  'keyLength',
  'revision',
  'streamCipher',
  'stringCipher',
  'version',
].join(',');

function expectR6(info, label) {
  expect(info !== null && typeof info === 'object', `${label}: encryptionInfo object`);
  expect(Object.keys(info).sort().join(',') === infoKeys, `${label}: shapes ${JSON.stringify(info)}`);
  expect(
    info.version === 5 &&
      info.revision === 6 &&
      info.keyLength === 256 &&
      info.encryptMetadata === true &&
      info.stringCipher === 'AES-256' &&
      info.streamCipher === 'AES-256' &&
      info.embeddedCipher === 'AES-256',
    `${label}: R6 AES-256 fields: ${JSON.stringify(info)}`,
  );
  expect(
    JSON.stringify(info.cryptFilters) === JSON.stringify({ StdCF: 'AES-256' }),
    `${label}: R6 crypt filters: ${JSON.stringify(info.cryptFilters)}`,
  );
  expect(!JSON.stringify(info).toLowerCase().includes('647eea44'), `${label}: no key material`);
}

const text = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
expect(text.encryptionInfo() === null, 'text.pdf: encryptionInfo is null');

expectR6(wasm.open(readFileSync(join(fixtures, 'encrypted-r6.pdf')), 'user').encryptionInfo(), 'encrypted-r6.pdf');

for (const [name, cipher] of [
  ['encrypted-r4-rc4.pdf', 'RC4'],
  ['encrypted-r4-aes.pdf', 'AES-128'],
]) {
  const info = wasm.open(readFileSync(join(fixtures, name)), 'user').encryptionInfo();
  expect(
    info.version === 4 &&
      info.revision === 4 &&
      info.keyLength === 128 &&
      info.encryptMetadata === true &&
      info.stringCipher === cipher &&
      info.streamCipher === cipher &&
      info.embeddedCipher === cipher &&
      JSON.stringify(info.cryptFilters) === JSON.stringify({ StdCF: cipher }),
    `${name}: legacy fields: ${JSON.stringify(info)}`,
  );
}

const filters = wasm.open(readFileSync(join(fixtures, 'crypt-r6.pdf')), 'user').encryptionInfo().cryptFilters;
expect(
  filters.StdCF === 'AES-256' && filters.AltCF === 'Identity' && Object.keys(filters).length === 2,
  `crypt-r6.pdf: named crypt filters: ${JSON.stringify(filters)}`,
);

const builder = new wasm.PdfBuilder();
builder.addPage();
builder.encrypt('user', 'owner', -3904);
expectR6(wasm.open(builder.save(), 'user').encryptionInfo(), 'PdfBuilder encrypted document');
