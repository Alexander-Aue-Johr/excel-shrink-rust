import assert from 'node:assert/strict';
import { openingComparison, createOpeningComparison } from '../opening-comparison.js';

const comparison = lanes => ({ lanes, candidate_label: 'SheetShrink' });
const lane = (id, measurements) => ({ id, measurements });
const property = 'startup_seconds';
assert.equal(openingComparison(comparison([
  lane('O', { startup_seconds: 8.85 }), lane('SD', { startup_seconds: 2.55 }),
]), property).difference, '↓ 6.30 s · −71.2%');
assert.equal(openingComparison(comparison([
  lane('O', { startup_memory_working_set_bytes: 535.7 * 1048576 }),
  lane('SD', { startup_memory_working_set_bytes: 361.5 * 1048576 }),
]), 'startup_memory_working_set_bytes').difference, '↓ 174.2 MiB · −32.5%');
assert.deepEqual(openingComparison(comparison([]), property).values, [null, null]);
assert.deepEqual(openingComparison(comparison([lane('O', { startup_seconds: 8 })]), property).values, [8, null]);
assert.deepEqual(openingComparison(comparison([
  lane('SD', { startup_memory_working_set_bytes: 10 }),
  lane('SDR', { startup_seconds: 2 }),
]), property).values, [null, 2]);
assert.deepEqual(openingComparison(comparison([
  lane('O', { startup_seconds: -1 }), lane('OR', { startup_seconds: NaN }),
  lane('SD', { startup_seconds: Infinity }),
]), property).values, [null, null]);
for (const [original, transformed, tone] of [[8, 2, 'lower-strong'], [8, 7, 'lower'],
  [8, 8, 'equal'], [8, 9, 'higher'], [8, 10, 'higher-strong'], [0, 0, 'equal'], [0, 2, 'higher-strong']]) {
  const result = openingComparison(comparison([lane('O', { startup_seconds: original }),
    lane('SD', { startup_seconds: transformed })]), property);
  assert.equal(result.tone, tone);
  assert.ok(!result.difference.includes('Infinity'));
}

class Element {
  children = [];
  dataset = {};
  style = { setProperty() {} };
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
}
globalThis.document = { createElement: () => new Element() };
const view = createOpeningComparison();
const openingPlot = view.element.children[0].children[1];
const memoryPlot = view.element.children[1].children[1];
view.update(comparison([lane('O', { startup_seconds: 8 })]));
assert.equal(openingPlot.children.length, 1);
assert.equal(memoryPlot.children.length, 0);
view.update(comparison([lane('O', { startup_seconds: 8 }), lane('SD', { startup_seconds: 2 })]));
assert.equal(openingPlot.children.length, 2);
assert.equal(openingPlot.children[1].children[1].children[0].style.width, '25%');
const retained = openingPlot.children[0];
view.update(comparison([lane('O', { startup_seconds: 8 }), lane('SD', { startup_seconds: 2 })]));
assert.equal(openingPlot.children[0], retained);
console.log('Shared opening comparison and measurement arrival verified');
