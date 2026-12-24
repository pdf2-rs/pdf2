// In-browser form editing and document creation for the demo.
//
// The module uses only the public pdf2-wasm API: `PdfDocument` editing methods
// return updated bytes, and `PdfBuilder` creates a new PDF 2.0 document.

const STYLE = `
  .form-editor { display: grid; gap: 0.55rem; margin-top: 0.45rem; }
  .form-row { display: grid; gap: 0.2rem; }
  .form-label { display: flex; align-items: baseline; justify-content: space-between; gap: 0.4rem; font-size: 0.86rem; }
  .form-kind { color: var(--muted); font-size: 0.72rem; font-weight: 400; }
  .form-row input[type="text"], .form-row input[type="password"], .form-row select, .form-row textarea {
    font: inherit; color: inherit; background: var(--panel); border: 1px solid var(--line);
    border-radius: 6px; padding: 0.3rem 0.45rem; width: 100%; min-width: 0;
  }
  .form-row textarea { resize: vertical; min-height: 3.2rem; }
  .form-row input:disabled, .form-row select:disabled, .form-row textarea:disabled { opacity: 0.6; }
  .form-static { color: var(--muted); font-size: 0.82rem; }
  .form-actions { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; margin-top: 0.6rem; }
  .form-actions button, .dialog-actions button, #newDocument {
    font: inherit; color: inherit; background: var(--panel); border: 1px solid var(--line);
    border-radius: 8px; padding: 0.4rem 0.65rem; cursor: pointer;
  }
  .form-actions button:hover:not(:disabled), .dialog-actions button:hover, #newDocument:hover { background: var(--accent-soft); }
  .form-actions button:disabled { opacity: 0.4; cursor: default; }
  .editor-note, .editor-status { margin: 0.35rem 0 0; color: var(--muted); font-size: 0.82rem; }
  .editor-status.error { color: #c0392b; }
  @media (prefers-color-scheme: dark) { .editor-status.error { color: #ff8b7e; } }
  dialog.create-dialog { border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel); color: var(--ink); padding: 0; width: min(34rem, calc(100vw - 2rem)); box-shadow: var(--shadow); }
  dialog.create-dialog::backdrop { background: rgba(0, 0, 0, 0.45); }
  .dialog-body { display: grid; gap: 0.65rem; padding: 1rem; }
  .dialog-body h2 { margin: 0; font-size: 1.05rem; }
  .dialog-body label { display: grid; gap: 0.2rem; font-size: 0.86rem; }
  .dialog-body input[type="text"], .dialog-body select, .dialog-body textarea {
    font: inherit; color: inherit; background: var(--bg); border: 1px solid var(--line);
    border-radius: 6px; padding: 0.35rem 0.45rem; width: 100%; min-width: 0;
  }
  .dialog-body textarea { min-height: 9rem; resize: vertical; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.86rem; }
  .dialog-check { display: flex !important; align-items: center; gap: 0.45rem; }
  .dialog-check input { width: auto; }
  .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 0.3rem; }
`;

const PAGE_SIZES = {
  letter: [612, 792],
  a4: [595, 842],
  legal: [612, 1008],
};

function installStyle() {
  if (document.querySelector('#editorStyle')) return;
  const style = document.createElement('style');
  style.id = 'editorStyle';
  style.textContent = STYLE;
  document.head.append(style);
}

function fieldKindLabel(field) {
  switch (field.kind) {
    case 'Tx': return 'text';
    case 'Ch': return 'choice';
    case 'Btn': return checkboxOnState(field) ? 'checkbox' : 'button';
    case 'Sig': return 'signature';
    default: return String(field.kind || 'field');
  }
}

function checkboxOnState(field) {
  const states = Array.isArray(field.states) ? field.states.map(String) : [];
  return states.length === 2 && states.includes('Off') ? states.find((state) => state !== 'Off') ?? null : null;
}

function safeCall(label, action) {
  try {
    return action();
  } catch (error) {
    return { error: String(error.message || error) };
  }
}

function isWide(code) { return (code >= 0x1100 && code <= 0x115f) || (code >= 0x2e80 && code <= 0xa4cf) || (code >= 0xac00 && code <= 0xd7a3) || (code >= 0xf900 && code <= 0xfaff) || (code >= 0xfe30 && code <= 0xfe4f) || (code >= 0xff00 && code <= 0xff60) || (code >= 0xffe0 && code <= 0xffe6); }
function charWidth(character, size) {
  if (/\p{M}/u.test(character)) return 0;
  return isWide(character.codePointAt(0)) ? size : size * 0.5;
}

function textWidth(text, size) {
  let width = 0;
  for (const character of String(text)) width += charWidth(character, size);
  return width;
}

function wrapLine(line, maxWidth, size) {
  const text = line.trimEnd();
  if (!text) return [''];
  const lines = [];
  let current = '';
  let width = 0;
  for (const character of text) {
    const advance = charWidth(character, size);
    if (current && width + advance > maxWidth) {
      const space = current.lastIndexOf(' ');
      if (space > 0) {
        lines.push(current.slice(0, space));
        current = current.slice(space + 1);
        width = textWidth(current, size);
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

function buildPageItems(content, width, height, title, includeFields) {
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
    for (const line of wrapLine(rawLine, maxWidth, 12)) {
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

function fileNameFor(title) {
  const slug = String(title)
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, '-')
    .replace(/^-+|-+$/g, '');
  return `${slug || 'created'}.pdf`;
}

export function attachEditor({ module, showDocument, getState, status }) {
  installStyle();
  const toolbar = document.querySelector('.toolbar');
  const aside = document.querySelector('aside');
  const newButton = document.createElement('button');
  newButton.id = 'newDocument';
  newButton.type = 'button';
  newButton.textContent = 'New PDF';
  newButton.title = 'Create a PDF 2.0 document in this tab';
  const toolbarAnchor = document.querySelector('#exportPng') || toolbar.lastElementChild;
  toolbarAnchor.before(newButton);

  const section = document.createElement('section');
  section.id = 'formSection';
  section.hidden = true;
  section.innerHTML = `
    <h2>Form fields</h2>
    <p class="editor-note">Edit values, then apply. Changes stay in this tab; use Download to save.</p>
    <form id="formEditor" class="form-editor" autocomplete="off"></form>
    <div class="form-actions">
      <button id="applyForm" type="submit" form="formEditor">Apply changes</button>
      <button id="regenForm" type="button">Rebuild appearances</button>
    </div>
    <p id="formStatus" class="editor-status" role="status"></p>
  `;
  const settings = document.querySelector('#settingsBox');
  if (settings) settings.after(section); else aside.prepend(section);
  const form = section.querySelector('#formEditor');
  const formStatus = section.querySelector('#formStatus');

  const dialog = document.createElement('dialog');
  dialog.id = 'createPdfDialog';
  dialog.className = 'create-dialog';
  dialog.innerHTML = `
    <form id="createPdfForm" class="dialog-body">
      <h2>Create a PDF</h2>
      <label>Title <input id="createTitle" type="text" value="Untitled document" /></label>
      <label>Author <input id="createAuthor" type="text" /></label>
      <label>Page size
        <select id="createPageSize">
          <option value="letter">US Letter (612 x 792 pt)</option>
          <option value="a4">A4 (595 x 842 pt)</option>
          <option value="legal">US Legal (612 x 1008 pt)</option>
        </select>
      </label>
      <label>Content (Unicode; a line containing --- starts a new page)
        <textarea id="createContent">Hello from pdf2-wasm
This PDF was created entirely in your browser.
---
Second page
Use the form fields on page one and edit them before downloading.</textarea>
      </label>
      <label class="dialog-check"><input id="createFields" type="checkbox" checked /> Add sample text, checkbox and multi-select fields to page 1</label>
      <p id="createStatus" class="editor-status" role="status"></p>
      <div class="dialog-actions">
        <button id="createCancel" type="button">Cancel</button>
        <button id="createSubmit" type="submit">Create PDF</button>
      </div>
    </form>
  `;
  document.body.append(dialog);
  const createForm = dialog.querySelector('#createPdfForm');
  const createStatus = dialog.querySelector('#createStatus');
  const createTitle = dialog.querySelector('#createTitle');
  const createAuthor = dialog.querySelector('#createAuthor');
  const createPageSize = dialog.querySelector('#createPageSize');
  const createContent = dialog.querySelector('#createContent');
  const createFields = dialog.querySelector('#createFields');

  function setFormStatus(message, isError = false) {
    formStatus.textContent = message;
    formStatus.classList.toggle('error', isError);
  }

  function buildControl(document_, field) {
    const flags = Number(field.flags || 0);
    const readOnly = (flags & 1) !== 0;
    const hasWidget = Array.isArray(field.widgets) && field.widgets.length > 0;
    const value = field.value ?? field.default ?? '';
    if (field.kind === 'Tx') {
      if (!hasWidget) return null;
      const multiline = (flags & (1 << 12)) !== 0;
      const control = document.createElement(multiline ? 'textarea' : 'input');
      if (!multiline) {
        control.type = (flags & (1 << 13)) !== 0 ? 'password' : 'text';
      } else {
        control.rows = 3;
      }
      control.value = String(value);
      control.dataset.fieldName = field.name;
      control.dataset.fieldKind = 'Tx';
      control.dataset.original = String(value);
      control.disabled = readOnly;
      return control;
    }
    if (field.kind === 'Ch') {
      if (!hasWidget) return null;
      const choices = safeCall(`choices ${field.name}`, () => document_.fieldChoices(field.name));
      const select = document.createElement('select');
      const multiple = (flags & (1 << 21)) !== 0;
      select.multiple = multiple;
      select.dataset.fieldName = field.name;
      select.dataset.fieldKind = 'Ch';
      const options = Array.isArray(choices) ? choices : [];
      const selectedValues = multiple && Array.isArray(field.values) ? field.values.map(String) : [String(value)].filter(Boolean);
      if (multiple) select.size = Math.max(2, Math.min(options.length, 4));
      if (!multiple) {
        const blank = document.createElement('option');
        blank.value = '';
        blank.textContent = '—';
        select.append(blank);
      }
      for (const choice of options) {
        const option = document.createElement('option');
        option.value = choice.export ?? choice.display ?? '';
        option.textContent = choice.display || choice.export || '';
        if (multiple ? selectedValues.includes(option.value) : String(value) === option.value) option.selected = true;
        select.append(option);
      }
      const selected = [...select.selectedOptions].map((option) => option.value).filter(Boolean);
      select.dataset.original = JSON.stringify(multiple ? selected : selected[0] ?? '');
      select.disabled = readOnly || options.length === 0 || (multiple && !Array.isArray(field.values));
      return select;
    }
    if (field.kind === 'Btn') {
      if (!hasWidget) return null;
      const onState = checkboxOnState(field);
      if (!onState) return null;
      const control = document.createElement('input');
      control.type = 'checkbox';
      control.checked = Boolean(value) && String(value) !== 'Off';
      control.dataset.fieldName = field.name;
      control.dataset.fieldKind = 'Btn';
      control.dataset.onState = onState;
      control.dataset.originalChecked = String(control.checked);
      control.disabled = readOnly;
      return control;
    }
    return null;
  }

  function renderFields(document_, fields) {
    form.replaceChildren();
    let index = 0;
    for (const field of fields) {
      const row = document.createElement('div');
      row.className = 'form-row';
      const label = document.createElement('label');
      label.className = 'form-label';
      label.textContent = field.name;
      const kind = document.createElement('span');
      kind.className = 'form-kind';
      kind.textContent = fieldKindLabel(field);
      label.append(kind);
      const control = buildControl(document_, field);
      if (control) {
        const id = `formField${index++}`;
        control.id = id;
        label.htmlFor = id;
        row.append(label, control);
      } else {
        const note = document.createElement('span');
        note.className = 'form-static';
        note.textContent = field.kind === 'Sig' ? 'signature — not editable in the browser' : field.kind === 'Btn' ? 'button — not editable here' : 'no widget in this document';
        row.append(label, note);
      }
      form.append(row);
    }
  }

  function sync() {
    const state = getState();
    const document_ = state.document;
    let fields = [];
    if (document_) {
      const result = safeCall('form fields', () => document_.formFields());
      fields = Array.isArray(result) ? result : [];
    }
    if (!document_ || fields.length === 0) {
      section.hidden = true;
      form.replaceChildren();
      setFormStatus('');
      return;
    }
    section.hidden = false;
    renderFields(document_, fields);
    setFormStatus(`${fields.length} field(s) in this document.`);
  }

  async function applyForm() {
    const state = getState();
    const document_ = state.document;
    if (!document_) return;
    let bytes = state.bytes;
    let current = document_;
    let changed = 0;
    try {
      for (const control of form.querySelectorAll('[data-field-name]')) {
        if (control.disabled) continue;
        const name = control.dataset.fieldName;
        const kind = control.dataset.fieldKind;
        if (kind === 'Tx') {
          if (control.value === control.dataset.original) continue;
          bytes = current.fillText(name, control.value, undefined);
          current = module.open(bytes, state.password ?? null);
          changed += 1;
        } else if (kind === 'Ch') {
          const values = [...control.selectedOptions].map((option) => option.value).filter(Boolean);
          const original = JSON.parse(control.dataset.original || '""');
          const now = control.multiple ? values : values[0] ?? '';
          if (JSON.stringify(now) === JSON.stringify(original)) continue;
          bytes = current.setChoice(name, control.multiple || values.length === 0 ? values : values[0]);
          current = module.open(bytes, state.password ?? null);
          changed += 1;
        } else if (kind === 'Btn') {
          const original = control.dataset.originalChecked === 'true';
          if (control.checked === original) continue;
          bytes = current.setButton(name, control.checked ? control.dataset.onState || 'On' : 'Off');
          current = module.open(bytes, state.password ?? null);
          changed += 1;
        }
      }
      if (changed === 0) {
        setFormStatus('No changed fields to apply.');
        return;
      }
      await showDocument(bytes, state.name, state.password ?? null, {
        sampleIndex: state.sampleIndex,
        page: state.page,
      });
      setFormStatus(`Applied ${changed} change(s). Use Download to save the PDF.`);
    } catch (error) {
      setFormStatus(`Form edit failed: ${error.message || error}`, true);
    }
  }

  async function regenerateAppearances() {
    const state = getState();
    if (!state.document) return;
    try {
      const bytes = state.document.regenerateFormAppearances();
      await showDocument(bytes, state.name, state.password ?? null, {
        sampleIndex: state.sampleIndex,
        page: state.page,
      });
      setFormStatus('Rebuilt field appearances. Use Download to save the PDF.');
    } catch (error) {
      setFormStatus(`Appearance rebuild failed: ${error.message || error}`, true);
    }
  }

  function openCreateDialog() {
    createStatus.textContent = '';
    createStatus.classList.remove('error');
    if (typeof dialog.showModal === 'function') dialog.showModal();
    else dialog.setAttribute('open', '');
    createTitle.focus();
  }

  async function createDocument() {
    try {
      const title = createTitle.value.trim();
      const author = createAuthor.value.trim();
      const [width, height] = PAGE_SIZES[createPageSize.value] || PAGE_SIZES.letter;
      const includeFields = createFields.checked;
      const pages = buildPageItems(createContent.value, width, height, title, includeFields);
      const builder = new module.PdfBuilder();
      for (const items of pages) builder.addTextPage(width, height, items);
      const info = { creator: 'pdf2-wasm demo', producer: 'pdf2-wasm' };
      if (title) info.title = title;
      if (author) info.author = author;
      builder.setInfoFields(info);
      let bytes = builder.save();
      if (includeFields) {
        let document_ = module.open(bytes, undefined);
        bytes = document_.addTextField(0, {
          name: 'Name',
          rect: [56, 52, width - 56, 82],
          tooltip: 'Your name',
        });
        document_ = module.open(bytes, undefined);
        bytes = document_.addCheckboxField(0, {
          name: 'Agree',
          rect: [56, 18, 72, 34],
          exportValue: 'On',
          tooltip: 'Agree',
        });
        document_ = module.open(bytes, undefined);
        bytes = document_.addChoiceField(0, {
          name: 'Topics',
          rect: [56, 104, width - 56, 132],
          options: ['Alpha', 'Beta', 'Gamma'],
          selected: ['Alpha', 'Beta'],
          multiSelect: true,
          tooltip: 'Topics',
        });
      }
      const name = fileNameFor(title);
      await showDocument(bytes, name, null, { sampleIndex: null, page: 0 });
      if (typeof dialog.close === 'function') dialog.close();
      else dialog.removeAttribute('open');
      status(`created ${name} in the browser with PdfBuilder`);
    } catch (error) {
      createStatus.textContent = `Could not create PDF: ${error.message || error}`;
      createStatus.classList.add('error');
    }
  }

  form.addEventListener('submit', (event) => {
    event.preventDefault();
    applyForm();
  });
  section.querySelector('#regenForm').addEventListener('click', regenerateAppearances);
  newButton.addEventListener('click', openCreateDialog);
  dialog.querySelector('#createCancel').addEventListener('click', () => {
    if (typeof dialog.close === 'function') dialog.close();
    else dialog.removeAttribute('open');
  });
  createForm.addEventListener('submit', (event) => {
    event.preventDefault();
    createDocument();
  });

  return { sync };
}
