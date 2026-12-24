// Interaction checks for the demo form editor and in-browser PDF creation.
// Imported by demo-test.mjs, which owns the browser session and helpers.

export async function checkEditor({ evaluate, waitFor, check, pick }) {
  // The preceding persistence check leaves continuous mode on; use single-page
  // mode for predictable page changes in the editor checks.
  const wasContinuous = await evaluate(
    `return document.querySelector('#settingContinuous')?.checked === true;`,
  );
  if (wasContinuous) {
    await evaluate(`document.querySelector('#settingContinuous').click();`);
    await waitFor(
      `!document.querySelector('#canvasWrap').classList.contains('continuous')`,
      'single-page mode for the editor checks',
    );
  }
  // The bundled AcroForm sample exposes its fields in the editing panel.
  await pick('/AcroForm fields/');
  await waitFor(
    `document.querySelector('#factName')?.textContent === 'forms.pdf' &&
     document.querySelector('#formSection') &&
     !document.querySelector('#formSection').hidden`,
    'the form editor panel for forms.pdf',
  );
  const initial = await evaluate(`
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    return {
      labels: [...document.querySelectorAll('#formEditor .form-label')].map((node) => node.textContent),
      controls: controls.map((node) => ({
        name: node.dataset.fieldName,
        kind: node.dataset.fieldKind,
        disabled: node.disabled,
      })),
      status: document.querySelector('#formStatus')?.textContent ?? '',
    };
  `);
  const hasControl = (name, kind) =>
    initial.controls.some((control) => control.name === name && control.kind === kind);
  check(hasControl('Name.First', 'Tx'), `text field control exists: ${JSON.stringify(initial.controls)}`);
  check(hasControl('Notes', 'Tx') && hasControl('Code', 'Tx'), 'multiline and comb text controls exist');
  check(hasControl('Agree', 'Btn'), 'checkbox control exists');
  check(hasControl('Choice', 'Ch'), 'choice control exists');
  check(
    initial.labels.some((label) => label.includes('Seal')) &&
      initial.labels.some((label) => label.includes('Bare')),
    `signature and widgetless fields are listed read-only: ${JSON.stringify(initial.labels)}`,
  );

  // Fill several kinds of field in one Apply action and re-read the result.
  await evaluate(`
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    const find = (name) => controls.find((node) => node.dataset.fieldName === name);
    find('Name.First').value = 'Ada Lovelace';
    find('Notes').value = 'Line one\\nLine two';
    find('Code').value = 'AB12CD';
    find('Agree').checked = true;
    find('Choice').value = 'alpha';
    document.querySelector('#formEditor').requestSubmit();
  `);
  await waitFor(
    `document.querySelector('#formStatus')?.textContent.includes('Applied')`,
    'the form edits to apply',
  );
  const filled = await evaluate(`
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    const find = (name) => controls.find((node) => node.dataset.fieldName === name);
    return {
      name: find('Name.First')?.value,
      notes: find('Notes')?.value,
      code: find('Code')?.value,
      agree: find('Agree')?.checked,
      choice: find('Choice')?.value,
      status: document.querySelector('#formStatus')?.textContent ?? '',
      page: document.querySelector('#pageInfo')?.textContent,
      download: document.querySelector('#download')?.textContent,
    };
  `);
  check(
    filled.name === 'Ada Lovelace' &&
      filled.notes.includes('Line one') &&
      filled.notes.includes('Line two') &&
      filled.code === 'AB12CD',
    `text edits persist in the edited PDF: ${JSON.stringify(filled)}`,
  );
  check(
    filled.agree === true && filled.choice === 'alpha',
    `button and choice edits persist: ${JSON.stringify(filled)}`,
  );
  check(
    filled.page === '1 / 1' && filled.download === 'Download forms.pdf',
    `editing keeps the document open and downloadable: ${JSON.stringify(filled)}`,
  );

  // Rebuilding appearances keeps every value and leaves the document usable.
  await evaluate(`document.querySelector('#regenForm').click();`);
  await waitFor(
    `document.querySelector('#formStatus')?.textContent.includes('Rebuilt')`,
    'form appearances to rebuild',
  );
  const rebuilt = await evaluate(`
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    return {
      name: controls.find((node) => node.dataset.fieldName === 'Name.First')?.value,
      agree: controls.find((node) => node.dataset.fieldName === 'Agree')?.checked,
      choice: controls.find((node) => node.dataset.fieldName === 'Choice')?.value,
    };
  `);
  check(
    rebuilt.name === 'Ada Lovelace' && rebuilt.agree === true && rebuilt.choice === 'alpha',
    `rebuilding appearances keeps values: ${JSON.stringify(rebuilt)}`,
  );

  // Create a new two-page PDF in the browser, including form fields.
  await evaluate(`document.querySelector('#newDocument').click();`);
  await waitFor(
    `document.querySelector('#createPdfDialog')?.open === true`,
    'the Create PDF dialog to open',
  );
  await evaluate(`
    document.querySelector('#createTitle').value = 'Browser Notes';
    document.querySelector('#createAuthor').value = 'Ada Lovelace';
    document.querySelector('#createPageSize').value = 'a4';
    document.querySelector('#createContent').value =
      'Hello from the browser\\nCreated with PdfBuilder\\n---\\nSecond page\\nMore text on page two';
    document.querySelector('#createPdfForm').requestSubmit();
  `);
  await waitFor(
    `document.querySelector('#factName')?.textContent === 'browser-notes.pdf' &&
     document.querySelector('#pageInfo')?.textContent === '1 / 2'`,
    'the created PDF to open',
    30000,
  );
  const created = await evaluate(`
    const facts = JSON.parse(document.querySelector('#documentJson').textContent);
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    return {
      version: document.querySelector('#factVersion')?.textContent,
      text: document.querySelector('#text')?.textContent ?? '',
      fields: controls.map((node) => node.dataset.fieldName),
      info: facts.info,
      dialogOpen: document.querySelector('#createPdfDialog')?.open,
      size: document.querySelector('#factSize')?.textContent,
      download: document.querySelector('#download')?.textContent,
    };
  `);
  check(
    created.version === '2.0' && created.size?.includes('595') && created.size?.includes('842'),
    `created document is PDF 2.0 A4: ${JSON.stringify(created)}`,
  );
  check(
    created.text.includes('Hello from the browser') &&
      created.text.includes('Created with PdfBuilder'),
    `created page text is extractable: ${created.text}`,
  );
  check(
    created.fields.includes('Name') &&
      created.fields.includes('Agree') &&
      created.fields.includes('Topics'),
    `created document carries editable form fields: ${JSON.stringify(created.fields)}`,
  );
  check(
    created.info?.title === 'Browser Notes' && created.info?.author === 'Ada Lovelace',
    `created document keeps title and author: ${JSON.stringify(created.info)}`,
  );
  check(
    created.dialogOpen === false && created.download === 'Download browser-notes.pdf',
    `created document replaces the viewer and is downloadable: ${JSON.stringify(created)}`,
  );

  // The explicit page break produced a second page.
  await evaluate(`
    const input = document.querySelector('#pageInput');
    input.value = '2';
    input.dispatchEvent(new Event('change', { bubbles: true }));
  `);
  await waitFor(
    `document.querySelector('#pageInfo')?.textContent.startsWith('2 / 2') &&
     document.querySelector('#text')?.textContent.includes('Second page')`,
    'page two of the created PDF',
  );
  check(true, 'a --- line creates a second page');

  // A multi-select choice with two preselected options must keep both when an
  // unrelated field is edited, and adding a third must round-trip all three.
  const topicsBefore = await evaluate(`
    const topics = [...document.querySelectorAll('#formEditor [data-field-name]')]
      .find((node) => node.dataset.fieldName === 'Topics');
    return {
      selected: [...(topics?.selectedOptions ?? [])].map((option) => option.value),
      disabled: topics?.disabled,
    };
  `);
  check(
    !topicsBefore.disabled &&
      JSON.stringify(topicsBefore.selected) === JSON.stringify(['Alpha', 'Beta']),
    `multi-select fields expose every preselected value: ${JSON.stringify(topicsBefore)}`,
  );

  // Edit the form fields on the created document while staying on page two.
  await evaluate(`
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    const find = (name) => controls.find((node) => node.dataset.fieldName === name);
    find('Name').value = 'Grace Hopper Привет 你好 مرحبا';
    find('Agree').checked = true;
    const topics = find('Topics');
    topics.options[2].selected = true;
    document.querySelector('#formEditor').requestSubmit();
  `);
  await waitFor(
    `document.querySelector('#formStatus')?.textContent.includes('Applied')`,
    'edits to the created form to apply',
  );
  const editedCreated = await evaluate(`
    const controls = [...document.querySelectorAll('#formEditor [data-field-name]')];
    const find = (name) => controls.find((node) => node.dataset.fieldName === name);
    return {
      name: find('Name')?.value,
      agree: find('Agree')?.checked,
      topics: [...(find('Topics')?.selectedOptions ?? [])].map((option) => option.value),
      page: document.querySelector('#pageInfo')?.textContent,
    };
  `);
  check(
    editedCreated.name === 'Grace Hopper Привет 你好 مرحبا' &&
      editedCreated.agree === true &&
      JSON.stringify(editedCreated.topics) === JSON.stringify(['Alpha', 'Beta', 'Gamma']) &&
      editedCreated.page === '2 / 2',
    `created document's fields are editable and keep multi-select values: ${JSON.stringify(editedCreated)}`,
  );

  // The generated multilingual sample renders and extracts five scripts on one page.
  await pick('/Multilingual/');
  await waitFor(
    `document.querySelector('#factName')?.textContent === 'multilingual.pdf' &&
     document.querySelector('#text')?.textContent.includes('Привет')`,
    'the multilingual sample to open',
  );
  const multilingual = await evaluate(`
    return {
      text: document.querySelector('#text')?.textContent ?? '',
      page: document.querySelector('#pageInfo')?.textContent ?? '',
      status: document.querySelector('#status')?.textContent ?? '',
    };
  `);
  const scripts = ['Привет', '你好', 'こんにちは', 'مرحبا', 'नमस्ते'];
  check(
    scripts.every((script) => multilingual.text.includes(script)) &&
      multilingual.page.startsWith('1 / 1'),
    `multilingual page extracts Russian, Chinese, Japanese, Arabic and Hindi: ${JSON.stringify(multilingual)}`,
  );
  check(!multilingual.status.includes('error'), `multilingual sample renders: ${multilingual.status}`);
}
