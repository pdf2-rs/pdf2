// End-to-end optional-content layer checks for the demo, called from
// demo-test.mjs so the browser test covers the Layers panel and repainting.

export async function checkLayerToggle({ evaluate, waitFor, check, pick }) {
  // Documents without optional content omit the panel entirely.
  await pick('/Text and accents/');
  await waitFor(`document.querySelector('#factName').textContent === 'text.pdf'`, 'the text sample before layers');
  check(
    await evaluate(`return document.querySelector('#layerSection') === null;`),
    'documents without layers have no Layers panel',
  );

  await pick('/Optional-content layers/');
  await waitFor(
    `document.querySelector('#factName').textContent === 'optional-content.pdf'`,
    'the optional-content sample',
  );
  await waitFor(
    `document.querySelectorAll('#layerSection input[type="checkbox"]').length === 2`,
    'the Layers panel to list two layers',
  );
  await waitFor(
    `document.querySelector('#canvas').width > 100 &&
     document.querySelector('#thumbnails canvas')?.dataset.rendered === '1'`,
    'the layered page and its thumbnail to render',
  );
  const counts = () =>
    evaluate(`
      const count = (canvas) => {
        const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
        let red = 0, green = 0, blue = 0, yellow = 0;
        for (let i = 0; i < data.length; i += 4) {
          const r = data[i], g = data[i + 1], b = data[i + 2];
          if (r > 200 && g < 60 && b < 60) red += 1;
          else if (g > 200 && r < 60 && b < 60) green += 1;
          else if (b > 200 && r < 60 && g < 60) blue += 1;
          else if (r > 200 && g > 200 && b < 60) yellow += 1;
        }
        return { red, green, blue, yellow };
      };
      const inputs = [...document.querySelectorAll('#layerSection input[type="checkbox"]')];
      const thumb = document.querySelector('#thumbnails canvas');
      return {
        main: count(document.querySelector('#canvas')),
        thumb: thumb ? count(thumb) : null,
        layers: inputs.map((input) => ({
          id: input.dataset.layerId,
          name: input.dataset.layerName,
          checked: input.checked,
        })),
      };
    `);
  const initial = await counts();
  check(
    initial.layers.length === 2 &&
      initial.layers[0].name === 'Visible Layer' &&
      initial.layers[0].checked === true &&
      initial.layers[1].name === 'Hidden Layer' &&
      initial.layers[1].checked === false,
    `the panel lists the layers with their default visibility: ${JSON.stringify(initial.layers)}`,
  );
  check(
    initial.main.red > 0 &&
      initial.main.green > 0 &&
      initial.main.blue === 0 &&
      initial.main.yellow === 0,
    `the default render paints only the visible layer: ${JSON.stringify(initial.main)}`,
  );
  check(
    initial.thumb && initial.thumb.red > 0 && initial.thumb.blue === 0,
    `the thumbnail matches the default configuration: ${JSON.stringify(initial.thumb)}`,
  );

  const toggle = async (name) => {
    await evaluate(`
      const input = [...document.querySelectorAll('#layerSection input[type="checkbox"]')]
        .find((element) => element.dataset.layerName === ${JSON.stringify(name)});
      input.click();
    `);
    await waitFor(
      `document.querySelector('#thumbnails canvas')?.dataset.rendered === '1'`,
      `the thumbnail to repaint after toggling ${name}`,
    );
  };

  await toggle('Hidden Layer');
  const hiddenShown = await counts();
  check(
    hiddenShown.main.red > 0 &&
      hiddenShown.main.green > 0 &&
      hiddenShown.main.blue > 0 &&
      hiddenShown.main.yellow > 0,
    `checking Hidden Layer paints it on the page: ${JSON.stringify(hiddenShown.main)}`,
  );
  check(
    hiddenShown.thumb && hiddenShown.thumb.blue > 0 && hiddenShown.thumb.yellow > 0,
    `the thumbnail repaints with the hidden layer: ${JSON.stringify(hiddenShown.thumb)}`,
  );

  await toggle('Visible Layer');
  const visibleHidden = await counts();
  check(
    visibleHidden.main.red === 0 &&
      visibleHidden.main.green === 0 &&
      visibleHidden.main.blue > 0 &&
      visibleHidden.main.yellow > 0,
    `unchecking Visible Layer hides its content: ${JSON.stringify(visibleHidden.main)}`,
  );
  check(
    visibleHidden.thumb && visibleHidden.thumb.red === 0 && visibleHidden.thumb.blue > 0,
    `the thumbnail follows the hidden visible layer: ${JSON.stringify(visibleHidden.thumb)}`,
  );

  // Continuous mode repaints visible page canvases when a layer changes.
  await evaluate(`document.querySelector('#settingContinuous').click();`);
  await waitFor(
    `document.querySelector('#canvasWrap').classList.contains('continuous') &&
     document.querySelector('.continuous-page canvas')?.dataset.rendered === '1'`,
    'continuous mode with the layered page',
  );
  await toggle('Hidden Layer');
  const continuous = await evaluate(`
    const canvas = document.querySelector('.continuous-page canvas');
    const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    let blue = 0, yellow = 0;
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i], g = data[i + 1], b = data[i + 2];
      if (b > 200 && r < 60 && g < 60) blue += 1;
      else if (r > 200 && g > 200 && b < 60) yellow += 1;
    }
    return { blue, yellow };
  `);
  check(
    continuous.blue === 0 && continuous.yellow === 0,
    `continuous pages repaint with the layer overrides: ${JSON.stringify(continuous)}`,
  );
  await evaluate(`document.querySelector('#settingContinuous').click();`);
  await waitFor(
    `!document.querySelector('#canvasWrap').classList.contains('continuous')`,
    'continuous mode to toggle back off',
  );
}
