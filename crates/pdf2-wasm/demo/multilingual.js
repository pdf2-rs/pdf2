// Generated demo sample: one page with Russian, Chinese, Japanese, Arabic and
// Hindi text, authored in the browser with Unicode Type 3 fallback fonts.

export function buildMultilingualSample(module) {
  const width = 612;
  const height = 792;
  const lines = [
    ['Multilingual text in pdf2', 724, 20],
    ['Russian: Привет, мир! Москва', 666, 17],
    ['Chinese: 你好，世界！北京', 626, 17],
    ['Japanese: こんにちは世界！東京', 586, 17],
    ['Arabic: مرحبا بالعالم! القاهرة', 546, 17],
    ['Hindi: नमस्ते दुनिया! भारत', 506, 17],
    ['All of these are selectable text extracted with /ActualText.', 446, 12],
  ];
  const builder = new module.PdfBuilder();
  builder.addTextPage(
    width,
    height,
    lines.map(([text, y, size]) => ({ text, x: 56, y, size })),
  );
  builder.setInfoFields({
    title: 'Multilingual text',
    subject: 'Russian, Chinese, Japanese, Arabic and Hindi on one page',
    creator: 'pdf2-wasm demo',
    producer: 'pdf2-wasm',
  });
  return builder.save();
}
