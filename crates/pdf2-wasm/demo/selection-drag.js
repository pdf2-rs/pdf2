// Chromium's drag selection jumps to the start of the text layer when the
// pointer crosses a gap between glyph cells. Hold the last valid range while
// the pointer is in a gap, then continue when it reaches the next glyph.

let textDrag = null;

function textSpan(node) {
  const element = node && (node.nodeType === 1 ? node : node.parentElement);
  return element?.closest ? element.closest('.text-layer span') : null;
}

function rememberTextSelection(selection) {
  if (selection?.rangeCount && textSpan(selection.anchorNode) && textSpan(selection.focusNode)) {
    textDrag.last = [selection.anchorNode, selection.anchorOffset, selection.focusNode, selection.focusOffset];
  }
}

document.addEventListener('mousedown', (event) => {
  textDrag = event.button === 0 && textSpan(event.target) ? { gap: false, last: null, restore: false } : null;
}, true);

document.addEventListener('mousemove', (event) => {
  if (!textDrag || !(event.buttons & 1)) return;
  rememberTextSelection(globalThis.getSelection());
  textDrag.gap = !textSpan(document.elementFromPoint(event.clientX, event.clientY));
}, true);

document.addEventListener('mouseup', () => { textDrag = null; }, true);
window.addEventListener('blur', () => { textDrag = null; });

document.addEventListener('selectionchange', () => {
  if (!textDrag) return;
  if (textDrag.restore) {
    textDrag.restore = false;
  } else if (textDrag.gap && textDrag.last) {
    const [anchorNode, anchorOffset, focusNode, focusOffset] = textDrag.last;
    textDrag.restore = true;
    globalThis.getSelection().setBaseAndExtent(anchorNode, anchorOffset, focusNode, focusOffset);
  } else {
    rememberTextSelection(globalThis.getSelection());
  }
}, true);
