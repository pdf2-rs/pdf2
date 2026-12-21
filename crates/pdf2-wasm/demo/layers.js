// Optional-content layer controls for the demo: a panel of the active
// document's groups, and the render helpers every page path goes through so a
// toggle repaints the current page, thumbnails and continuous pages alike.
//
// Overrides are only sent while a checkbox differs from the document default,
// so an untouched document keeps the original cached render path untouched.

let currentDocument = null;
let activeRules = [];

function removePanel() {
  document.getElementById('layerSection')?.remove();
}

function buildRules(layers, inputs) {
  const rules = [];
  for (let index = 0; index < layers.length; index += 1) {
    const layer = layers[index];
    const visible = inputs[index].checked;
    if (visible === Boolean(layer.visibleByDefault)) {
      continue;
    }
    rules.push({ id: layer.id, visible });
  }
  return rules;
}

/// Rebuild the Layers panel for `document_` (or remove it when the document
/// has no optional-content groups) and call `onChange` whenever a checkbox
/// changes the effective selection.
export function syncLayerPanel(document_, onChange) {
  currentDocument = document_ ?? null;
  activeRules = [];
  removePanel();
  if (!document_) {
    return;
  }
  let layers;
  try {
    layers = document_.layers();
  } catch {
    return;
  }
  if (!Array.isArray(layers) || layers.length === 0) {
    return;
  }
  const aside = document.querySelector('aside');
  if (!aside) {
    return;
  }
  const section = document.createElement('section');
  section.id = 'layerSection';
  const heading = document.createElement('h2');
  heading.textContent = 'Layers';
  const list = document.createElement('div');
  list.id = 'layers';
  list.className = 'section-body';
  section.append(heading, list);
  const inputs = [];
  const refresh = () => {
    activeRules = buildRules(layers, inputs);
    if (typeof onChange === 'function') {
      onChange();
    }
  };
  for (const layer of layers) {
    const label = document.createElement('label');
    label.style.display = 'flex';
    label.style.alignItems = 'center';
    label.style.gap = '0.45rem';
    label.style.padding = '0.22rem 0';
    label.style.fontSize = '0.88rem';
    label.style.cursor = 'pointer';
    const input = document.createElement('input');
    input.type = 'checkbox';
    input.checked = Boolean(layer.visibleByDefault);
    input.dataset.layerId = layer.id;
    input.dataset.layerName = layer.name ?? '';
    input.setAttribute('aria-label', `Show layer ${layer.name ?? layer.id}`);
    const name = document.createElement('span');
    name.textContent = layer.name ?? `Layer ${layer.id}`;
    label.title = `Object ${layer.id}${layer.intent?.length ? ` · ${layer.intent.join(', ')}` : ''}`;
    label.append(input, name);
    input.addEventListener('change', refresh);
    inputs.push(input);
    list.append(label);
  }
  const sections = [...aside.querySelectorAll(':scope > section')];
  const documentSection = sections.find(
    (node) => node.querySelector(':scope > h2')?.textContent === 'Document',
  );
  if (documentSection) {
    aside.insertBefore(section, documentSection);
  } else {
    aside.append(section);
  }
}

function overridesFor(document_) {
  if (document_ === currentDocument && activeRules.length > 0) {
    return activeRules.slice();
  }
  return null;
}

/// Render a page onto a canvas, using the active layer overrides when any.
export function layerCanvas(document_, index, scale, canvas) {
  const overrides = overridesFor(document_);
  return overrides
    ? document_.renderPageToCanvasWithLayers(index, scale, canvas, overrides)
    : document_.renderPageToCanvas(index, scale, canvas);
}

/// Render a page to RGBA pixels, using the active layer overrides when any.
export function layerPixels(document_, index, scale) {
  const overrides = overridesFor(document_);
  return overrides
    ? document_.renderPageWithLayers(index, scale, overrides)
    : document_.renderPage(index, scale);
}
