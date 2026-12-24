// Page layout for the demo's New PDF dialog. Widths come from the wasm
// unicodeTextWidth helper (the same shaped metrics the PDF authoring uses), so
// Arabic, Devanagari and CJK wrapping stays in step with the rendered page.

function textWidth(module, text, size) {
  return module.unicodeTextWidth(String(text), size);
}

function wrapLine(module, line, maxWidth, size) {
  const text = line.trimEnd();
  if (!text) return [''];
  const lines = [];
  let current = '';
  let width = 0;
  for (const character of text) {
    const advance = textWidth(module, character, size);
    if (current && width + advance > maxWidth) {
      const space = current.lastIndexOf(' ');
      if (space > 0) {
        lines.push(current.slice(0, space));
        current = current.slice(space + 1);
        width = textWidth(module, current, size);
      } else {
        lines.push(current);
        current = '';
        width = 0;
      }
    }
    current += character;
    width += advance;
  }
  lines.push(current);
  return lines;
}

export function buildPageItems(module, content, width, height, title, includeFields) {
  const margin = 56;
  const heading = String(title).replace(/\r\n?/g, '\n').replace(/\n/g, ' ').trim();
  const topReserve = heading ? 34 : 0;
  const bottomReserve = includeFields ? 142 : 0;
  const maxLines = Math.max(1, Math.floor((height - margin * 2 - topReserve - bottomReserve) / 18));
  const maxWidth = Math.max(24, width - margin * 2);
  const rawPages = [[]];
  for (const rawLine of String(content).replace(/\r\n?/g, '\n').split('\n')) {
    if (rawLine.trim() === '---') {
      rawPages.push([]);
      continue;
    }
    for (const line of wrapLine(module, rawLine, maxWidth, 12)) {
      rawPages[rawPages.length - 1].push(line);
    }
  }
  const pages = [];
  for (const lines of rawPages) {
    if (lines.length === 0) {
      pages.push([]);
      continue;
    }
    for (let at = 0; at < lines.length; at += maxLines) {
      pages.push(lines.slice(at, at + maxLines));
    }
  }
  if (pages.length === 0) pages.push([]);
  return pages.map((lines, index) => {
    const items = [];
    let y = height - margin;
    if (index === 0 && heading) {
      items.push({ text: heading, x: margin, y, size: 18 });
      y -= 30;
    }
    for (const line of lines) {
      if (line) items.push({ text: line, x: margin, y, size: 12 });
      y -= 18;
    }
    if (includeFields) {
      items.push({ text: 'Topics:', x: margin, y: 136, size: 10 });
      items.push({ text: 'Name:', x: margin, y: 86, size: 10 });
      items.push({ text: 'Agree:', x: margin + 32, y: 24, size: 10 });
    }
    return items;
  });
}
