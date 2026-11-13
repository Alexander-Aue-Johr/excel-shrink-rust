import { test } from 'node:test';
import assert from 'node:assert/strict';
import { gzipSync } from 'node:zlib';
import { readGzip, contextKey, assetUrl, candidatePair, sheetSummary, recordedOutcome, groupOutcome } from '../model.js';
import { bookLayout } from '../gallery.js';
import { catalogCollections, reductionMatches, reviewAppearance } from '../model.js';

test('formula suspicions preserve review requirements and candidate identity', () => {
  const book = {
    reduction: { candidate_sha256: 'current' },
    review: {
      candidate_sha256: 'current',
      sheets: { Data: { category: 'formula_suspected', review_status: 'visual_review_required' } },
    },
  };
  const sheet = { name: 'Data' };
  const evidence = { differences: 1, captures: 2 };
  const appearance = reviewAppearance(book, sheet, evidence);
  assert.equal(appearance.category, 'formula_suspected');
  assert.equal(appearance.pattern, 'dots');
  assert.equal(appearance.reviewLabel, 'Visual review required');
  assert.match(appearance.label, /Suspected/);
  assert.equal(reviewAppearance(book, sheet, { differences: 0, captures: 2 }).category, 'unchanged');
  book.review.candidate_sha256 = 'older';
  assert.equal(reviewAppearance(book, sheet, evidence).category, 'review_required');
});

test('line-continuation suspicions retain review status and candidate binding', () => {
  const book = {
    reduction: { candidate_sha256: 'current' },
    review: {
      candidate_sha256: 'current',
      sheets: { Data: { category: 'empty_clip_suspected', review_status: 'visual_review_required' } },
    },
  };
  const sheet = { name: 'Data' };
  const evidence = { differences: 63, captures: 126 };
  const appearance = reviewAppearance(book, sheet, evidence);
  assert.equal(appearance.category, 'empty_clip_suspected');
  assert.equal(appearance.pattern, 'edge');
  assert.equal(appearance.reviewLabel, 'Visual review required');
  assert.match(appearance.label, /Suspected/);
  assert.equal(reviewAppearance(book, sheet, { differences: 0, captures: 2 }).category, 'unchanged');
  book.review.candidate_sha256 = 'older';
  assert.equal(reviewAppearance(book, sheet, evidence).category, 'review_required');
});

test('optional cohorts match original identities while retaining source corpora and missing members', () => {
  const original = 'a'.repeat(64);
  const normalized = 'b'.repeat(64);
  const first = { corpus: 'destatis', original_identity: original };
  const second = { corpus: 'enron', original_identity: original };
  const catalog = {
    books: [first, second, { corpus: 'destatis', original_identity: normalized }],
    cohorts: [{ id: 'opening-memory', label: 'Opening and memory case study', members: [
      { corpus: 'destatis', original_identity: original },
      { corpus: 'enron', original_identity: original },
      { corpus: 'datagov', original_identity: 'c'.repeat(64) },
    ] }],
  };
  const snapshot = structuredClone(catalog);
  const collections = catalogCollections(catalog);
  assert.deepEqual(collections.map(entry => entry.value), ['destatis', 'enron', 'cohort/opening-memory']);
  assert.deepEqual(collections[2].books, [first, second]);
  assert.equal(collections[2].missing.length, 1);
  assert.deepEqual(catalog, snapshot);
  assert.deepEqual(catalogCollections({ books: [first] })[0].books, [first]);
});

test('cohorts reject ambiguous identifiers and duplicate member declarations', () => {
  const member = { corpus: 'destatis', original_identity: 'a'.repeat(64) };
  const cohort = { id: 'case', label: 'Case', members: [member] };
  assert.throws(() => catalogCollections({ books: [], cohorts: [cohort, cohort] }), /unique/);
  assert.throws(() => catalogCollections({ books: [], cohorts: [{ ...cohort, members: [member, member] }] }), /duplicate/);
  assert.throws(() => catalogCollections({ books: [], cohorts: [{ ...cohort, members: [{ corpus: 'destatis' }] }] }), /SHA-256/);
});
import { difference, nativeZoomRegion } from '../comparison.js';
import { sheetEvidence } from '../model.js';

test('native empty-extent proofs receive grey markings only for complete observations', () => {
  const summary = { observationComplete: true, differences: 0, captures: 0, empty_extent_observations: 1 };
  const evidence = sheetEvidence([summary]);
  assert.equal(evidence.outcome, 'empty-extent');
  assert.equal(evidence.emptyExtentVariation, true);
  const appearance = reviewAppearance({}, { name: 'Empty' }, evidence);
  assert.equal(appearance.category, 'empty_clip');
  assert.equal(appearance.pattern, 'edge');
  assert.equal(appearance.reviewLabel, '');
  assert.equal(sheetEvidence([{ ...summary, observationComplete: false }]).emptyExtentVariation, false);
  assert.equal(sheetEvidence([{ ...summary, differences: 1 }]).emptyExtentVariation, false);
  assert.equal(sheetEvidence([summary, {}]).emptyExtentVariation, false);
  assert.equal(sheetEvidence([{ observationComplete: true, captures: 1 }]).emptyExtentVariation, false);
});
import { atlasColors } from '../card-painter.js';

test('sheet badges preserve unknown causes and limit equality to retained captures', () => {
  assert.equal(sheetEvidence([]).outcome, 'unknown');
  assert.equal(sheetEvidence([{ native_drawing_bounds: [{ qualified: false }] }]).drawingFallback, true);
  assert.equal(sheetEvidence([{ native_drawing_bounds: [{ qualified: true }] }]).drawingFallback, false);
  assert.equal(sheetEvidence([{ planning: { selected_capture_regions: 1000 } }]).drawingFallback, false);
  assert.equal(sheetEvidence([{ captures: 1 }]).outcome, 'checked');
  assert.equal(sheetEvidence([{ differences: 1, volatile_formula: true }]).outcome, 'difference');
  assert.match(sheetEvidence([{ differences: 1 }]).label, /unclassified/);
  assert.equal(sheetEvidence([{ planning: { selected_capture_regions: 2 } }]).planned, true);
  assert.equal(sheetEvidence([{ captures: 1 }]).planned, false);
  const rules = [{ conditional_formatting: [
    { outcome: 'partial', formula_input_observations: 2 },
    { outcome: 'capture', reason: 'unsupported-rule-semantics' },
  ] }];
  assert.equal(sheetEvidence(rules).indirect, true);
  assert.equal(sheetEvidence(rules).conservative, true);
  assert.equal(sheetEvidence([{ conditional_formatting: [
    { outcome: 'excluded', formula_input_observations: 2 },
  ] }]).indirect, false);
});

test('light and dark palettes preserve the native white capture paper', () => {
  assert.notEqual(atlasColors('light').text, atlasColors('dark').text);
  assert.equal(atlasColors('light').paper, '#ffffff');
  assert.equal(atlasColors('dark').paper, '#ffffff');
});

test('native change masks ignore padded edges and retain changed common pixels', () => {
  const original = new Uint8ClampedArray(4 * 3 * 4).fill(255);
  const candidate = new Uint8ClampedArray(original);
  for (const index of [3, 7, 8, 9, 10, 11]) candidate.fill(0, index * 4, index * 4 + 4);
  candidate[5 * 4] = 128;
  const mask = difference(original, candidate, 4, 3, 2);
  assert.deepEqual([...mask], [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
});

test('static gzip transport accepts compressed bytes and host-decoded JSON', async () => {
  const savedFetch = globalThis.fetch;
  try {
    for (const bytes of [gzipSync('{"schema":1}'), Buffer.from('{"schema":1}')]) {
      globalThis.fetch = async () => new Response(bytes);
      assert.deepEqual(await readGzip('atlas-data/catalog.json.gz'), { schema: 1 });
    }
    globalThis.fetch = async () => new Response('missing', { status: 404 });
    await assert.rejects(readGzip('atlas-data/missing.json.gz'), /404/);
  } finally { globalThis.fetch = savedFetch; }
});

test('independent capture contexts require matching original pixels, range and states', () => {
  const capture = { range: 'A1:C9', state: 'OR → SDR', original: 'https://example.test/a/hash.png',
    finding: { left_geometry: { left: 0, top: 0, width: 90, height: 100 } }, signature: { policy: 'v11' } };
  assert.equal(contextKey(capture), contextKey({ ...capture, original: 'https://example.test/b/hash.png' }));
  assert.notEqual(contextKey(capture), contextKey({ ...capture, range: 'B1:D9' }));
  assert.notEqual(contextKey(capture), contextKey({ ...capture, state: 'O → SD' }));
  assert.notEqual(contextKey(capture), contextKey({ ...capture, original: 'https://example.test/a/other.png' }));
  assert.notEqual(contextKey(capture), contextKey({ ...capture, signature: { policy: 'v12' } }));
  assert.equal(candidatePair({ left: 'O', right: 'OR' }), false);
});

test('layout retains all sheet slots, including workbooks without findings', () => {
  const books = [{ id: 'one', sheets: [{ id: 1 }, { id: 2 }] }, { id: 'two', sheets: Array.from({ length: 215 }, (_, id) => ({ id })) }];
  const layout = bookLayout(books);
  assert.equal(layout.layouts.length, 2);
  assert.equal(layout.layouts[0].book.sheets.length, 2);
  assert.equal(layout.layouts[1].book.sheets.length, 215);
  assert.ok(layout.layouts[1].rows * layout.layouts[1].sheetColumns >= 215);
  assert.ok(Number.isFinite(layout.width) && layout.width > 0);
});

test('static report paths cannot escape the exported directory', () => {
  assert.throws(() => assetUrl('https://outside.invalid/report.json.gz'), /escapes/);
  assert.throws(() => assetUrl('../outside.json.gz'), /escapes/);
});

test('report stages use square workbook grids from three through seven columns', () => {
  for (const side of [3, 4, 5, 6, 7]) {
    const books = Array.from({ length: side * side }, (_, id) => ({
      id,
      sheets: [{ name: 'Sheet1' }],
    }));
    const { layouts } = bookLayout(books);
    assert.equal(layouts.length, side * side);
    assert.equal(new Set(layouts.map(item => item.x)).size, side);
    assert.equal(new Set(layouts.map(item => item.y)).size, side);
    assert.equal(new Set(layouts.map(item => `${item.x},${item.y}`)).size, side * side);
  }
});

test('worksheet names cannot resolve inherited JavaScript object properties', () => {
  assert.equal(sheetSummary({ sheets: {} }, 'constructor'), undefined);
  const sheets = JSON.parse('{"__proto__":{"differences":2}}');
  assert.equal(sheetSummary({ sheets }, '__proto__').differences, 2);
});

test('native magnifiers contain a changed pixel when separated changes surround an empty center', () => {
  const mask = new Uint8Array(1000 * 700);
  mask[600 * 1000 + 100] = 1; mask[650 * 1000 + 900] = 1;
  const region = nativeZoomRegion(mask, 1000, 700);
  assert.ok(region.x <= 100 && region.x + region.w > 100);
  assert.ok(region.y <= 600 && region.y + region.h > 600);
  assert.equal(region.h, 120);
  assert.deepEqual(nativeZoomRegion(new Uint8Array(4), 2, 2), { x: 0, y: 0, w: 2, h: 2 });
});

test('comparison header colors follow recorded verdicts and preserve unknown outcomes', () => {
  assert.equal(recordedOutcome({ pixels_compared: true }), 'equal');
  assert.equal(recordedOutcome({ pixels_compared: true, geometry_differs: true }), 'different');
  assert.equal(recordedOutcome({ capture_extent_ignored: true, pixels_compared: true }), 'equal');
  assert.equal(recordedOutcome({}), 'unknown');
  assert.equal(groupOutcome(['original', 'same'], { original: 'equal', same: 'equal' }), 'equal');
  assert.equal(groupOutcome(['original', 'changed'], { original: 'equal', changed: 'different' }), 'different');
  assert.equal(groupOutcome(['original', 'missing'], { original: 'equal' }), 'unknown');
});

test('reduction filters preserve interval boundaries and distinguish workbook from worksheet rates', () => {
  const book = { reduction: { workbook_percent: 70, worksheet_percent_by_name: { Data: 95, Summary: 99.5 } } };
  assert.equal(reductionMatches(book, { scope: 'workbook', min: 95, max: 100, exclusiveMin: true }), false);
  assert.equal(reductionMatches(book, { scope: 'worksheet', min: 95, max: 100, exclusiveMin: true }), true);
  assert.equal(reductionMatches(book, { scope: 'worksheet', min: 99.6, max: 100 }), false);
  assert.equal(reductionMatches(book, { scope: 'worksheet', min: 90, max: 95 }), true);
  assert.equal(reductionMatches(book, { scope: 'workbook', min: 50, max: 70, exclusiveMax: true }), false);
  assert.equal(reductionMatches({}, { scope: 'worksheet', min: 0, max: 100 }), false);
  assert.equal(reductionMatches({}, { scope: 'all' }), true);
});

test('review markings require an explicit researcher decision for the current candidate', () => {
  const book = { reduction: { candidate_sha256: 'a'.repeat(64) }, review: { candidate_sha256: 'a'.repeat(64), sheets: { Data: { category: 'regression', review_status: 'visual_review_required' } } } };
  const evidence = { differences: 1, captures: 1 };
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).category, 'review_required');
  book.review.sheets.Data = { category: 'rendering_suspected', review_status: 'visual_review_required' };
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).reviewLabel, 'Visual review required');
  book.review.sheets.Data = { category: 'regression', review_status: 'researcher_reviewed' };
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).pattern, 'cross');
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).reviewLabel, 'Researcher reviewed');
  book.review.candidate_sha256 = 'b'.repeat(64);
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).category, 'review_required');
  assert.equal(reviewAppearance({}, { name: 'Data' }, { captures: 0, differences: 0 }).category, 'unavailable');
});


test('deterministic exclusions require a complete observation and an exhaustive exclusion receipt', () => {
  const observation = {
    status: 'completed_with_limitations', errors: [], detail: 'retained-report.json.gz',
    sheets: { Data: { captures: 0, differences: 0, planning: {
      reason: 'outside-content-envelope', requested_candidates: 3,
      skipped_outside_content: 3, selected_capture_regions: 0, selected_grid_tiles: 0,
    } } },
  };
  const summary = () => sheetSummary(observation, 'Data');
  const evidence = sheetEvidence([summary()]);
  assert.equal(evidence.outcome, 'excluded');
  assert.equal(reviewAppearance({}, { name: 'Data' }, evidence).marker, 'shield');
  observation.status = 'failed';
  assert.equal(sheetEvidence([summary()]).outcome, 'unknown');
  observation.status = 'completed_with_limitations';
  observation.sheets.Data.planning.skipped_outside_content = 2;
  assert.equal(sheetEvidence([summary()]).outcome, 'unknown');
  observation.sheets.Data.planning.skipped_outside_content = 3;
  observation.sheets.Data.planning.selected_grid_tiles = 1;
  assert.equal(sheetEvidence([summary()]).outcome, 'unknown');
  observation.sheets.Data.planning.selected_grid_tiles = 0;
  assert.equal(sheetEvidence([summary(), {}]).outcome, 'unknown');
  observation.errors = ['capture failed'];
  assert.equal(sheetEvidence([summary()]).outcome, 'unknown');
});
