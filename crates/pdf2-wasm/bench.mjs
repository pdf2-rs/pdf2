// Wasm render benchmark and render-time history report.
//
//   node --no-warnings crates/pdf2-wasm/bench.mjs [--runs N] [--json]
//   node --no-warnings crates/pdf2-wasm/bench.mjs --report docs --readme README.md
//
// Loads the built web artifact in `pkg/` (after `cargo xtask wasm-package`
// has run `wasm-opt`) and times one render pass over every page of the
// committed fixtures and Tier A corpus. The report mirrors the native corpus
// render-time report: history JSON, Markdown/SVG graphs and a README block.
// Timing is recorded on the release host (and CI as an artifact), never gated
// across machines.

import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { cpus, hostname, platform as nodePlatform, release, type as nodeType, arch as nodeArch } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..');
const fixturesDir = join(repo, 'tests', 'fixtures');
const corpusDir = join(repo, 'corpus', 'tier-a');
const pkgDir = join(here, 'pkg');
const wasmPath = join(pkgDir, 'pdf2_wasm_bg.wasm');
const gluePath = join(pkgDir, 'pdf2_wasm.js');

const HISTORY_FILE = 'wasm-render-time-history.json';
const CURRENT_FILE = 'wasm-render-time-current.json';
const REPORT_FILE = 'wasm-render-time-report.md';
const GRAPH_FILE = 'wasm-render-time.svg';
const README_START = '<!-- wasm-render-history:start -->';
const README_END = '<!-- wasm-render-history:end -->';
const MAX_HISTORY = 520;
const RENDER_SCALE = 1.0;
const PASSWORD = 'user';
// `corpus/tier-a/encrypted-attachment.pdf` is attachment-only encrypted with
// the pdf.js test password; its strings and streams stay clear.
const ATTACHMENT_PASSWORD = '000000';

function openFixture(open, bytes) {
  try {
    return open(bytes, PASSWORD);
  } catch (error) {
    if (!String(error?.message ?? error).includes('wrong password')) throw error;
    return open(bytes, ATTACHMENT_PASSWORD);
  }
}

function parseArgs(argv) {
  const options = { runs: 7, json: false, report: null, readme: null };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const value = () => {
      if (index + 1 >= argv.length) throw new Error(`${arg} needs a value`);
      index += 1;
      return argv[index];
    };
    if (arg === '--runs') {
      options.runs = Number(value());
      if (!Number.isInteger(options.runs) || options.runs < 1) throw new Error('--runs must be a positive integer');
    } else if (arg === '--json') {
      options.json = true;
    } else if (arg === '--report') {
      options.report = value();
    } else if (arg === '--readme') {
      options.readme = value();
    } else if (arg === '--help' || arg === '-h') {
      options.help = true;
    } else {
      throw new Error(`unknown option ${arg}`);
    }
  }
  if (options.readme && !options.report) throw new Error('--readme needs --report');
  return options;
}

function loadFiles(directory, skip = new Set()) {
  const names = readdirSync(directory)
    .filter((name) => name.endsWith('.pdf') && !skip.has(name))
    .sort();
  return names.map((name) => ({ name, bytes: readFileSync(join(directory, name)) }));
}

function median(values) {
  const sorted = [...values].sort((left, right) => left - right);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

function platformName() {
  const os = nodePlatform() === 'darwin' ? 'macos' : nodePlatform() === 'win32' ? 'windows' : nodePlatform();
  const arch = nodeArch() === 'arm64' ? 'aarch64' : nodeArch() === 'x64' ? 'x86_64' : nodeArch();
  return `${os}-${arch}`;
}

function hostName() {
  const configured = process.env.PDF2_WASM_BENCH_HOST?.trim();
  if (configured) return configured;
  const model = cpus()[0]?.model?.trim();
  return `${hostname()} ${nodeType()}/${nodeArch()}${model ? ` ${model}` : ''}`;
}

function commitLabel() {
  const configured = process.env.PDF2_WASM_BENCH_LABEL?.trim();
  if (configured) return configured;
  return 'local';
}

function formatLabel(entry) {
  const text = String(entry.commit ?? '').trim();
  if (text.startsWith('1.') || /^\d+\./.test(text)) return text;
  if (!text || text === 'local') return entry.date;
  return text.slice(0, 7);
}

function escapeXml(text) {
  return String(text).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
}

function seriesFor(entry, entries) {
  const same = entries.filter((item) => item.platform === entry.platform && item.host === entry.host);
  return same.length > 0 ? same : entries;
}

function niceMax(value) {
  if (!Number.isFinite(value) || value <= 0) return 1;
  const magnitude = 10 ** Math.floor(Math.log10(value));
  const scaled = value / magnitude;
  const step = scaled <= 1 ? 1 : scaled <= 2 ? 2 : scaled <= 5 ? 5 : 10;
  return step * magnitude;
}

function markdownReport(entry, entries) {
  const lines = [];
  lines.push('# Wasm render time', '');
  lines.push(`**Total render time: ${entry.total_render_ms.toFixed(1)} ms** across ${entry.total_pages} pages.`);
  lines.push(`_${entry.date} · ${entry.platform} · commit ${formatLabel(entry)} · Node ${entry.node} · wasm ${entry.wasm_bytes} B raw / ${entry.wasm_gzip_bytes} B gzip · load ${entry.load_ms.toFixed(2)} ms_`);
  lines.push('', `_Host: ${entry.host}_`, '');
  lines.push('| Group | Pages | Render time (ms) |', '| --- | ---: | ---: |');
  for (const group of entry.groups) lines.push(`| ${group.name} | ${group.pages} | ${group.render_ms.toFixed(1)} |`);
  lines.push(`| **Total** | **${entry.total_pages}** | **${entry.total_render_ms.toFixed(1)}** |`);
  const series = seriesFor(entry, entries);
  const labels = series.map((item) => formatLabel(item));
  const values = series.map((item) => item.total_render_ms.toFixed(1));
  const maximum = series.reduce((max, item) => Math.max(max, item.total_render_ms), 0);
  lines.push('', '## History', '', '```mermaid');
  lines.push('%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%');
  lines.push('xychart-beta', '    title "Wasm total render time (ms)"');
  lines.push(`    x-axis [${labels.join(', ')}]`);
  lines.push(`    y-axis "Render time (ms)" 0 --> ${niceMax(maximum)}`);
  lines.push(`    line [${values.join(', ')}]`, '```');
  lines.push('', '## By group', '', '```mermaid');
  lines.push('%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%');
  lines.push('xychart-beta', '    title "Render time by group (ms)"');
  lines.push(`    x-axis [${entry.groups.map((group) => group.name).join(', ')}]`);
  lines.push(`    y-axis "Render time (ms)" 0 --> ${niceMax(Math.max(...entry.groups.map((group) => group.render_ms), 1))}`);
  lines.push(`    bar [${entry.groups.map((group) => group.render_ms.toFixed(1)).join(', ')}]`, '```', '');
  return lines.join('\n');
}

function svgGraph(entry, entries) {
  const series = seriesFor(entry, entries);
  const width = 900;
  const height = 320;
  const left = 64;
  const right = width - 24;
  const top = 42;
  const bottom = height - 54;
  const maximum = niceMax(series.reduce((max, item) => Math.max(max, item.total_render_ms), 0));
  const xAt = (index) => series.length <= 1 ? (left + right) / 2 : left + ((right - left) * index) / (series.length - 1);
  const yAt = (value) => bottom - ((bottom - top) * value) / maximum;
  const out = [];
  out.push(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" role="img" aria-label="Wasm total render time">`);
  out.push('  <title>Wasm total render time (ms)</title>');
  out.push('  <style>text{font-family:system-ui,sans-serif;fill:#1f2937;font-size:12px} .axis{stroke:#374151;stroke-width:1.2} .grid{stroke:#d1d5db;stroke-width:1} .plot{fill:none;stroke:#1e40af;stroke-width:3;stroke-linejoin:round;stroke-linecap:round} .point{fill:#1d4ed8;stroke:#ffffff;stroke-width:2} .value{font-size:12px;font-weight:600;fill:#111827;paint-order:stroke;stroke:#ffffff;stroke-width:3px} .title{font-size:16px;font-weight:600;fill:#111827}</style>');
  out.push(`  <text class="title" x="${left}" y="24">Wasm total render time (ms)</text>`);
  for (let step = 0; step <= 8; step += 1) {
    const value = (maximum * step) / 8;
    const y = yAt(value).toFixed(1);
    out.push(`  <line class="grid" x1="${left}" y1="${y}" x2="${right}" y2="${y}"/>`);
    out.push(`  <text x="${left - 8}" y="${(yAt(value) + 4).toFixed(1)}" text-anchor="end">${Math.round(value)}</text>`);
  }
  out.push(`  <line class="axis" x1="${left}" y1="${bottom.toFixed(1)}" x2="${right}" y2="${bottom.toFixed(1)}"/>`);
  out.push(`  <line class="axis" x1="${left}" y1="${top}" x2="${left}" y2="${bottom.toFixed(1)}"/>`);
  const points = series.map((item, index) => `${xAt(index).toFixed(1)},${yAt(item.total_render_ms).toFixed(1)}`).join(' ');
  out.push(`  <polyline class="plot" points="${points}"/>`);
  series.forEach((item, index) => {
    const x = xAt(index).toFixed(1);
    const y = yAt(item.total_render_ms).toFixed(1);
    out.push(`  <circle class="point" cx="${x}" cy="${y}" r="4"><title>${escapeXml(item.date)}: ${item.total_render_ms.toFixed(1)} ms</title></circle>`);
    out.push(`  <text class="value" x="${x}" y="${(Number(y) - 9).toFixed(1)}" text-anchor="middle">${item.total_render_ms.toFixed(1)}</text>`);
    if (index === 0 || index === series.length - 1 || index % 5 === 0) {
      out.push(`  <text x="${x}" y="${(bottom + 18).toFixed(1)}" text-anchor="middle">${escapeXml(item.date)}</text>`);
    }
  });
  out.push('</svg>', '');
  return out.join('\n');
}

function readmeBlock(entry, entries) {
  const lines = [README_START, ''];
  lines.push(`**Latest wasm render wall time: ${entry.total_render_ms.toFixed(1)} ms** across ${entry.total_pages} pages (${formatLabel(entry)} · ${entry.date} · ${entry.platform}; Node ${entry.node}; wasm ${(entry.wasm_bytes / 1024).toFixed(1)} KiB raw / ${(entry.wasm_gzip_bytes / 1024).toFixed(1)} KiB gzip; load ${entry.load_ms.toFixed(2)} ms).`);
  lines.push('', `_Measured on: ${entry.host}._`, '');
  lines.push('| Release / commit | Date | Platform | Host | Pages | Load (ms) | Wasm gzip (B) | Render time (ms) |');
  lines.push('| --- | --- | --- | --- | ---: | ---: | ---: | ---: |');
  for (const item of [...entries].reverse().slice(0, 20)) {
    lines.push(`| ${formatLabel(item)} | ${item.date} | ${item.platform} | ${item.host} | ${item.total_pages} | ${Number(item.load_ms ?? 0).toFixed(1)} | ${item.wasm_gzip_bytes ?? 0} | ${item.total_render_ms.toFixed(1)} |`);
  }
  const series = seriesFor(entry, entries);
  const labels = series.map((item) => formatLabel(item));
  const values = series.map((item) => item.total_render_ms.toFixed(1));
  const maximum = series.reduce((max, item) => Math.max(max, item.total_render_ms), 0);
  lines.push('', '```mermaid');
  lines.push('%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%');
  lines.push('xychart-beta', '    title "Wasm total render wall time (ms)"');
  lines.push(`    x-axis [${labels.join(', ')}]`);
  lines.push(`    y-axis "Render time (ms)" 0 --> ${niceMax(maximum)}`);
  lines.push(`    line [${values.join(', ')}]`, '```', '');
  lines.push('Full history: [`docs/wasm-render-time-history.json`](docs/wasm-render-time-history.json) · report: [`docs/wasm-render-time-report.md`](docs/wasm-render-time-report.md) · graph: [`docs/wasm-render-time.svg`](docs/wasm-render-time.svg)', '', README_END, '');
  return lines.join('\n');
}

function loadHistory(path) {
  if (!existsSync(path)) return [];
  const text = readFileSync(path, 'utf8').trim();
  if (!text) return [];
  const parsed = JSON.parse(text);
  return Array.isArray(parsed.entries) ? parsed.entries : [];
}

function writeReport(directory, entry) {
  mkdirSync(directory, { recursive: true });
  const historyPath = join(directory, HISTORY_FILE);
  let entries = loadHistory(historyPath);
  entries = entries.filter((existing) => !(
    existing.date === entry.date
    && existing.commit === entry.commit
    && existing.platform === entry.platform
    && existing.host === entry.host
  ));
  entries.push(entry);
  entries.sort((left, right) => String(left.date).localeCompare(String(right.date)));
  if (entries.length > MAX_HISTORY) entries = entries.slice(entries.length - MAX_HISTORY);
  writeFileSync(historyPath, `${JSON.stringify({ entries }, null, 2)}\n`);
  writeFileSync(join(directory, CURRENT_FILE), `${JSON.stringify(entry, null, 2)}\n`);
  writeFileSync(join(directory, REPORT_FILE), markdownReport(entry, entries));
  writeFileSync(join(directory, GRAPH_FILE), svgGraph(entry, entries));
  return { historyPath, entries };
}

function updateReadme(path, historyPath, entry, entries) {
  const text = readFileSync(path, 'utf8');
  const start = text.indexOf(README_START);
  const end = text.indexOf(README_END, start + README_START.length);
  if (start < 0 || end < 0) throw new Error(`${path}: missing ${README_START} / ${README_END}`);
  const block = readmeBlock(entry, entries);
  const updated = `${text.slice(0, start)}${block}${text.slice(end + README_END.length)}`;
  if (updated !== text) writeFileSync(path, updated);
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log('usage: node crates/pdf2-wasm/bench.mjs [--runs N] [--json] [--report DIR] [--readme FILE]');
    return;
  }
  if (!existsSync(wasmPath) || !existsSync(gluePath)) {
    throw new Error('missing crates/pdf2-wasm/pkg; run `cargo xtask wasm-package` first');
  }
  const wasmBytes = readFileSync(wasmPath);
  const wasmGzip = gzipSync(wasmBytes, { level: 9 }).length;
  const { initSync, open } = await import('./pkg/pdf2_wasm.js');
  const loadStart = performance.now();
  initSync({ module: new WebAssembly.Module(wasmBytes) });
  const loadMs = performance.now() - loadStart;

  const groups = [
    { name: 'fixtures', files: loadFiles(fixturesDir, new Set(['encrypted-r6.pdf'])) },
    { name: 'corpus', files: loadFiles(corpusDir) },
  ];
  const measured = [];
  for (const group of groups) {
    const sample = () => {
      const start = performance.now();
      let pages = 0;
      for (const file of group.files) {
        const doc = openFixture(open, file.bytes);
        try {
          const count = doc.pageCount();
          pages += count;
          for (let page = 0; page < count; page += 1) {
            const pixels = doc.renderPage(page, RENDER_SCALE);
            if (!pixels || pixels.length === 0) throw new Error(`${group.name}/${file.name}#${page}: empty render`);
          }
        } finally {
          doc.free();
        }
      }
      return { ms: performance.now() - start, pages };
    };
    const warm = sample();
    const times = [];
    for (let run = 0; run < options.runs; run += 1) times.push(sample().ms);
    const renderMs = median(times);
    measured.push({ name: group.name, pages: warm.pages, render_ms: renderMs });
    console.log(`group ${group.name}: ${warm.pages} pages, ${renderMs.toFixed(2)} ms`);
  }
  const totalRender = measured.reduce((sum, group) => sum + group.render_ms, 0);
  const totalPages = measured.reduce((sum, group) => sum + group.pages, 0);
  const entry = {
    date: new Date().toISOString().slice(0, 10),
    commit: commitLabel(),
    platform: platformName(),
    host: hostName(),
    node: process.version,
    total_render_ms: totalRender,
    total_pages: totalPages,
    load_ms: loadMs,
    wasm_bytes: wasmBytes.length,
    wasm_gzip_bytes: wasmGzip,
    groups: measured,
  };
  console.log(`wasm total: ${totalPages} pages, ${totalRender.toFixed(2)} ms, load ${loadMs.toFixed(2)} ms, ${wasmBytes.length} B raw / ${wasmGzip} B gzip`);
  if (options.report) {
    const { historyPath, entries } = writeReport(options.report, entry);
    console.log(`wrote wasm render-time report to ${options.report}`);
    if (options.readme) updateReadme(options.readme, historyPath, entry, entries);
  }
  if (options.json) console.log(JSON.stringify(entry, null, 2));
}

main().catch((error) => {
  console.error(`bench: ${error.message || error}`);
  process.exit(2);
});
