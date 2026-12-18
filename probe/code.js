figma.showUI(__html__, { width: 320, height: 200 });

const report = { documentAccess: 'dynamic-page', file: figma.root.name };

async function probe() {
  try {
    const body = new Function('figma', '"use strict"; return (async () => {'
      + ' const p = await figma.getNodeByIdAsync(figma.currentPage.id); return p.name; })()');
    report.newFunction = 'ok';
    report.asyncResult = await body(figma);
  } catch (e) {
    report.newFunction = 'error: ' + String((e && e.message) || e);
  }
  try {
    report.eval = String((0, eval)('1 + 1'));
  } catch (e) {
    report.eval = 'error: ' + String((e && e.message) || e);
  }
  try {
    figma.commitUndo();
    report.commitUndo = 'ok';
  } catch (e) {
    report.commitUndo = 'error: ' + String((e && e.message) || e);
  }
  report.setTimeout = typeof setTimeout;
  figma.ui.postMessage(report);
}

probe();
