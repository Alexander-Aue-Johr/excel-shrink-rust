/* Normalize the presentation of owned capture windows without changing cells. */
(function (root) {
  'use strict';

  async function hide(context, worksheet) {
    worksheet.showGridlines = false;
    const desktopWindows = root.Office?.context?.requirements
      ?.isSetSupported('ExcelApiDesktop', '1.1') === true;
    if (!desktopWindows) return {scope: 'worksheet', window_count: null};

    worksheet.activate();
    await context.sync();
    const windows = context.workbook.application.windows;
    windows.load('items/showGridlines');
    await context.sync();
    if (!windows.items.length) throw new Error('Capture window inventory missing');
    for (const window of windows.items) {
      window.showGridlines = false;
      window.load('showGridlines');
    }
    await context.sync();
    if (windows.items.some(window => window.showGridlines !== false)) {
      throw new Error('Capture window gridlines remain visible');
    }
    worksheet.showGridlines = false;
    return {scope: 'all_windows', window_count: windows.items.length};
  }

  root.CaptureGridlines = {hide};
}(typeof window !== 'undefined' ? window : globalThis));
