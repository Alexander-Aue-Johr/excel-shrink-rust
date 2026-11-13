const assert = require('node:assert/strict');
const test = require('node:test');
require('./capture-gridlines.js');

function desktopFixture(windows) {
  let synchronizations = 0;
  let activations = 0;
  const worksheet = {showGridlines: true, activate() { activations++; }};
  const context = {
    workbook: {application: {windows: {items: windows, load() {}}}},
    async sync() { synchronizations++; }
  };
  return {worksheet, context, counts: () => ({synchronizations, activations})};
}

test('normalizes and verifies every native window before rendering', async () => {
  globalThis.Office = {context: {requirements: {isSetSupported: () => true}}};
  try {
    const windows = [1, 2].map(() => ({showGridlines: true, load() {}}));
    const fixture = desktopFixture(windows);
    const result = await CaptureGridlines.hide(fixture.context, fixture.worksheet);
    assert.deepEqual(result, {scope: 'all_windows', window_count: 2});
    assert.ok(windows.every(window => window.showGridlines === false));
    assert.equal(fixture.worksheet.showGridlines, false);
    assert.deepEqual(fixture.counts(), {synchronizations: 3, activations: 1});
  } finally {
    delete globalThis.Office;
  }
});

test('missing windows and a rejected visibility change remain errors', async () => {
  globalThis.Office = {context: {requirements: {isSetSupported: () => true}}};
  try {
    let fixture = desktopFixture([]);
    await assert.rejects(CaptureGridlines.hide(fixture.context, fixture.worksheet), /inventory missing/);
    const blocked = {get showGridlines() { return true; }, set showGridlines(value) {}, load() {}};
    fixture = desktopFixture([blocked]);
    await assert.rejects(CaptureGridlines.hide(fixture.context, fixture.worksheet), /remain visible/);
  } finally {
    delete globalThis.Office;
  }
});

test('older hosts retain worksheet normalization without a desktop API call', async () => {
  globalThis.Office = {context: {requirements: {isSetSupported: () => false}}};
  try {
    const worksheet = {showGridlines: true};
    const result = await CaptureGridlines.hide({}, worksheet);
    assert.deepEqual(result, {scope: 'worksheet', window_count: null});
    assert.equal(worksheet.showGridlines, false);
  } finally {
    delete globalThis.Office;
  }
});
