import { test } from 'node:test';
import assert from 'node:assert/strict';
import { inspectionCapture } from '../model.js';

test('unchanged retained pairs can be opened without adding findings or mutating evidence', () => {
  const capture = { id: 'equal', range: 'A1:C9', state: 'OR → SDR', original: 'left.webp', candidate: 'right.webp', finding: { pixels_compared: true, pixels_differ: false } };
  const detail = { captures: [capture], changes: [] };
  const before = JSON.stringify(detail);
  const selected = inspectionCapture(detail);
  assert.equal(selected.id, 'equal');
  assert.equal(selected.label, 'A1:C9 · OR → SDR');
  assert.equal(selected.finding.pixels_differ, false);
  assert.equal(inspectionCapture(detail, 'equal').id, 'equal');
  assert.equal(JSON.stringify(detail), before);
});

test('recorded differences retain priority and their original labels', () => {
  const equal = { id: 'equal', original: 'left', candidate: 'right' };
  const changed = { id: 'changed', label: 'Recorded difference' };
  const detail = { captures: [equal, changed], changes: [changed] };
  assert.equal(inspectionCapture(detail).id, 'changed');
  assert.equal(inspectionCapture(detail).label, 'Recorded difference');
  assert.equal(inspectionCapture(detail, 'equal').id, 'equal');
});

test('missing pairs and unknown requested IDs do not open unrelated captures', () => {
  assert.equal(inspectionCapture(null), null);
  assert.equal(inspectionCapture({ captures: [{ id: 'missing', original: 'left' }], changes: [] }), null);
  assert.equal(inspectionCapture({ captures: [{ id: 'equal', original: 'left', candidate: 'right' }], changes: [] }, 'unknown'), null);
});
