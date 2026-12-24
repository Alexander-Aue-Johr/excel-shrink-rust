import { test } from 'node:test';
import assert from 'node:assert/strict';
import { changed, independentObservation, recordedOutcome, reportComparisons,
  candidatePair, comparisonWorkflowNotice } from '../model.js';

function recoveredFinding() {
  return {
    source_audit: 'scope-proofs/independent-raster.json',
    source_audit_sha256: 'a'.repeat(64),
    native_verdict_available: false,
    native_flags: null,
    independent_observation: { full_rgba_equal: true, geometry_equal: true },
  };
}

test('independent equality does not invent a native comparator verdict', () => {
  const finding = recoveredFinding();
  const before = structuredClone(finding);
  assert.equal(recordedOutcome(finding), 'equal');
  assert.equal(changed(finding), false);
  assert.deepEqual(finding, before);
  assert.equal('pixels_compared' in finding, false);
  assert.equal(finding.native_flags, null);
});

test('full-image and native-geometry differences both remain visible', () => {
  for (const field of ['full_rgba_equal', 'geometry_equal']) {
    const finding = recoveredFinding();
    finding.independent_observation[field] = false;
    assert.equal(changed(finding), true);
    assert.equal(recordedOutcome(finding), 'different');
  }
});

test('incomplete independent records stay unknown rather than equal', () => {
  for (const mutate of [
    finding => { delete finding.source_audit; },
    finding => { finding.source_audit_sha256 = 'not-a-digest'; },
    finding => { delete finding.independent_observation.geometry_equal; },
    finding => { finding.independent_observation.full_rgba_equal = 'true'; },
  ]) {
    const finding = recoveredFinding();
    mutate(finding);
    assert.equal(independentObservation(finding), null);
    assert.equal(recordedOutcome(finding), 'unknown');
  }
});

test('independent equality cannot override a retained native difference', () => {
  const finding = recoveredFinding();
  finding.native_flags = { pixels_differ: true, pixels_compared: true };
  assert.equal(recordedOutcome(finding), 'different');
  finding.native_flags = null;
  finding.capture_extent_ignored = true;
  assert.equal(recordedOutcome(finding), 'different');
});

test('lane aliases are limited to the explicit retained independent CP schema', () => {
  const pair = { transformer: 'Check Performance', findings: [recoveredFinding()] };
  const report = { schema: 'deltasieve-retained-independent-comparison/1', comparisons: [pair] };
  const before = structuredClone(report);
  assert.equal(candidatePair(reportComparisons(report)[0]), true);
  assert.deepEqual(report, before);
  assert.equal(candidatePair(reportComparisons({ comparisons: [pair] })[0]), false);
  assert.equal(candidatePair(reportComparisons({ ...report,
    comparisons: [{ ...pair, transformer: 'Other' }] })[0]), false);
  assert.deepEqual(reportComparisons({ ...report,
    comparisons: [{ ...pair, left: 'O', right: 'SD' }] })[0],
  { ...pair, left: 'O', right: 'SD' });
});

test('completed native reference regions keep their flags and measured frames', () => {
  const region = { sheet: 'Swap', range: 'A1:P32', pixels_compared: true,
    pixels_differ: false, geometry_differs: true, rendering_differs: false,
    original_geometry: { top: 0, left: 0, width: 10, height: 20 },
    default_geometry: { top: 0, left: 0, width: 10, height: 21 },
    images: [{ file: 'reference-0-O.png' }, { file: 'reference-0-SD.png' }] };
  const report = { version: 1, status: 'completed', regions: [region],
    original_sha256: 'a'.repeat(64), default_sha256: 'b'.repeat(64),
    original_rebuilt_sha256: 'c'.repeat(64), default_rebuilt_sha256: 'd'.repeat(64) };
  const before = structuredClone(report);
  const pair = reportComparisons(report)[0];
  assert.equal(candidatePair(pair), true);
  const finding = pair.findings[0];
  assert.equal(finding.cell, 'A1:P32');
  assert.deepEqual(finding.left_geometry, region.original_geometry);
  assert.deepEqual(finding.right_geometry, region.default_geometry);
  assert.equal(finding.left_png, 'reference-0-O.png');
  assert.equal(finding.right_png, 'reference-0-SD.png');
  assert.equal(recordedOutcome(finding), 'different');
  assert.deepEqual(report, before);
  assert.deepEqual(reportComparisons({ ...report, status: 'failed' }), []);
  assert.deepEqual(reportComparisons({ ...report, default_rebuilt_sha256: null }), []);
});

test('conditioned and open CP workflow notices retain raw limitations and input binding', () => {
  const book = { original_identity: 'a'.repeat(64), tool_comparison_coverage: {
    check_performance: { original_sha256: 'a'.repeat(64), raw_workflow_closed: false,
      conditioned_comparison_complete: true, comparison_scope_still_open: false },
  } };
  assert.match(comparisonWorkflowNotice(book).title, /conditioned/);
  assert.match(comparisonWorkflowNotice(book).message, /raw opening\/scope limitation remains/);
  const coverage = book.tool_comparison_coverage.check_performance;
  coverage.conditioned_comparison_complete = false;
  coverage.comparison_scope_still_open = true;
  assert.match(comparisonWorkflowNotice(book).title, /scope open/);
  coverage.original_sha256 = 'b'.repeat(64);
  assert.equal(comparisonWorkflowNotice(book), null);
  coverage.original_sha256 = book.original_identity;
  coverage.raw_workflow_closed = true;
  assert.equal(comparisonWorkflowNotice(book), null);
});
