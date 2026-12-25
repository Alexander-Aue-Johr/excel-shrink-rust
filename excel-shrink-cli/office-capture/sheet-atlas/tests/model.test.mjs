import { test } from 'node:test';
import assert from 'node:assert/strict';
import { gzipSync } from 'node:zlib';
import { readGzip, contextKey, assetUrl, candidatePair, sheetSummary, recordedOutcome, groupOutcome } from '../model.js';
import { bookLayout } from '../gallery.js';
import { catalogCollections, reductionMatches, reviewAppearance } from '../model.js';
import { verifiedCaptureWindow, expandedCaptureContexts } from '../model.js';

function nativeContextCheck() {
  return { expanded_range: 'A1:Q54', outcome: 'capture_window_difference_proven',
    left_png: 'evidence/context-left.png', right_png: 'evidence/context-right.png',
    proof: { same_measured_origin: true, expanded_common_contains_originals: true,
      original_images_exact_prefixes: [true, true], expanded_common_pixels_equal: true,
      exterior_nonblank_pixels: [0, 0] } };
}

test('expanded context proof is separate from the retained raw difference', () => {
  const finding = { pixels_differ: true, geometry_differs: true,
    capture_context_checks: [nativeContextCheck()] };
  assert.equal(verifiedCaptureWindow(finding.capture_context_checks[0]), true);
  assert.equal(recordedOutcome(finding), 'different');
  const contexts = expandedCaptureContexts(finding, 'runs/control/');
  assert.equal(contexts.length, 1);
  assert.equal(contexts[0].proven, true);
  assert.match(contexts[0].original, /runs\/control\/evidence\/context-left.png$/);
  assert.equal('review_status' in contexts[0], false);
});

test('a label alone or incomplete context proof never establishes the explanation', () => {
  for (const mutate of [
    check => { delete check.proof; },
    check => { check.proof.same_measured_origin = false; },
    check => { check.proof.expanded_common_contains_originals = false; },
    check => { check.proof.original_images_exact_prefixes = [true]; },
    check => { check.proof.original_images_exact_prefixes[1] = false; },
    check => { check.proof.expanded_common_pixels_equal = false; },
    check => { check.proof.exterior_nonblank_pixels = [0, 1]; },
    check => { check.proof.exterior_nonblank_pixels = [0]; },
    check => { check.outcome = 'not_proven'; },
  ]) {
    const check = nativeContextCheck(); mutate(check);
    assert.equal(verifiedCaptureWindow(check), false);
  }
});

test('invalid optional context records do not remove access to the primary capture', () => {
  assert.deepEqual(expandedCaptureContexts({ capture_context_checks: {} }, ''), []);
  assert.deepEqual(expandedCaptureContexts({ capture_context_checks: [null, {},
    { expanded_range: 'A1:Q54', left_png: '', right_png: 'right.png' }] }, ''), []);
});

test('expanded pixel differences remain distinct from an unproved causal explanation', () => {
  const check = nativeContextCheck();
  check.outcome = 'not_proven';
  check.proof.expanded_common_pixels_equal = false;
  let context = expandedCaptureContexts({ capture_context_checks: [check] }, '')[0];
  assert.equal(context.proven, false);
  assert.equal(context.pixelDifferenceRecorded, true);
  check.proof.expanded_common_pixels_equal = true;
  check.proof.original_images_exact_prefixes[1] = false;
  context = expandedCaptureContexts({ capture_context_checks: [check] }, '')[0];
  assert.equal(context.proven, false);
  assert.equal(context.pixelDifferenceRecorded, false);
});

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

test('JSON transport enforces its expansion boundary for gzip and host-decoded bytes', async () => {
  const savedFetch = globalThis.fetch;
  try {
    for (const encode of [text => gzipSync(text), text => Buffer.from(text)]) {
      const atLimit = JSON.stringify({ p: 'a'.repeat(56) });
      assert.equal(Buffer.byteLength(atLimit), 64);
      globalThis.fetch = async () => new Response(encode(atLimit));
      assert.deepEqual(await readGzip('at-limit.json.gz', { maxBytes: 64 }), JSON.parse(atLimit));

      const overLimit = JSON.stringify({ p: 'a'.repeat(57) });
      assert.equal(Buffer.byteLength(overLimit), 65);
      globalThis.fetch = async () => new Response(encode(overLimit));
      await assert.rejects(readGzip('over-limit.json.gz', { maxBytes: 64 }), /Expanded report exceeds/);
    }
    globalThis.fetch = async () => new Response(new Uint8Array(64 + 65536 + 1));
    await assert.rejects(readGzip('receive-limit.json.gz', { maxBytes: 64 }), /Compressed report exceeds/);
    for (const maxBytes of [0, -1, NaN, Infinity, 256 * 1024 * 1024 + 1]) {
      await assert.rejects(readGzip('invalid-limit.json.gz', { maxBytes }), /Invalid Atlas JSON size limit/);
    }
  } finally {
    globalThis.fetch = savedFetch;
  }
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
  assert.equal(recordedOutcome({ capture_extent_ignored: true, pixels_compared: true }), 'different');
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

test('a researcher can clear a source-bound finding without inventing its cause', () => {
  const source = 'c'.repeat(64);
  const book = {
    reduction: { candidate_sha256: 'a'.repeat(64) },
    observations: [{ variant: 'sheetshrink', report_sha256: source,
      sheets: { Data: { differences: 1 } } }],
    review: { candidate_sha256: 'a'.repeat(64), sheets: { Data: {
      category: 'no_regression', review_status: 'researcher_reviewed',
      source_report_sha256: source,
    } } },
  };
  const evidence = { differences: 1, captures: 1, selectedVariantIds: ['sheetshrink'] };
  const appearance = reviewAppearance(book, { name: 'Data' }, evidence);
  assert.equal(appearance.category, 'no_regression');
  assert.equal(appearance.reviewLabel, 'Researcher reviewed');
  assert.match(appearance.label, /cause unclassified/);
  book.observations[0].report_sha256 = 'd'.repeat(64);
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).category, 'review_required');
  book.observations[0].report_sha256 = source;
  book.review.sheets.Data.review_status = 'visual_review_required';
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).category, 'review_required');
});

test('one researcher decision covers only the explicitly reviewed source reports', () => {
  const first = 'c'.repeat(64), second = 'd'.repeat(64);
  const annotation = { category: 'rendering', review_status: 'researcher_reviewed',
    source_report_sha256: first, source_report_sha256s: [first, second] };
  const book = {
    reduction: { candidate_sha256: 'a'.repeat(64) },
    observations: [first, second].map(report_sha256 => ({ variant: 'sheetshrink',
      report_sha256, sheets: { Data: { differences: 1 } } })),
    review: { candidate_sha256: 'a'.repeat(64), sheets: { Data: annotation } },
  };
  const evidence = { differences: 2, captures: 2, selectedVariantIds: ['sheetshrink'] };
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).reviewLabel, 'Researcher reviewed');
  book.observations[1].report_sha256 = 'e'.repeat(64);
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).reviewLabel, 'Visual review required');
  book.observations[1].report_sha256 = second;
  annotation.source_report_sha256s = [first, second, second];
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).reviewLabel, 'Visual review required');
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


test('legacy overlap-only captures require review instead of an equality outcome', () => {
  const legacy = {
    pixels_compared: true,
    pixels_differ: false,
    geometry_differs: false,
    capture_extent_ignored: true,
  };
  assert.equal(recordedOutcome(legacy), 'different');
  assert.equal(recordedOutcome({ ...legacy, capture_extent_ignored: false }), 'equal');
  assert.equal(recordedOutcome({ pixels_compared: true, blank_margin_ignored: true }), 'equal');
});


test('native exterior ink is highlighted while white and transparent padding remain unmarked', async () => {
  const { markExteriorInk } = await import('../comparison.js');
  const pixels = new Uint8ClampedArray(3 * 3 * 4).fill(255);
  pixels.set([254, 254, 254, 255], 2 * 4);
  pixels.set([0, 0, 0, 255], 6 * 4);
  pixels.set([0, 0, 0, 0], 7 * 4);
  const mask = new Uint8Array(9);
  markExteriorInk(mask, pixels, 3, 3, 3, 2, 2);
  assert.deepEqual([...mask], [0, 0, 1, 0, 0, 0, 1, 0, 0]);
});


test('input identity is scoped to the current pair and one selected producer', async () => {
  const { verifiedInputIdentity } = await import('../model.js');
  const hash = '1'.repeat(64);
  const book = { original_identity: hash, reduction: { candidate_sha256: hash },
    cohort_entry: { original_sha256: hash, input_identity: {
      status: 'identical', original_sha256: hash, candidate_sha256: hash, variant_id: 'ss',
      native_original_opening_and_rebuild_verified: false,
    } } };
  assert.ok(verifiedInputIdentity(book, ['ss']));
  assert.equal(verifiedInputIdentity(book, ['cp']), null);
  assert.equal(verifiedInputIdentity(book, ['ss', 'cp']), null);
  assert.equal(verifiedInputIdentity(book), null);
  const evidence = sheetEvidence([], book, ['ss']);
  assert.equal(evidence.outcome, 'excluded');
  assert.equal(evidence.captures, 0);
  assert.match(evidence.label, /no paired pixels/);
  assert.equal(reviewAppearance(book, { name: 'Data' }, evidence).reviewLabel, '');
  assert.match(reviewAppearance(book, { name: 'Data' }, evidence).label, /no paired pixels/);
  assert.equal(sheetEvidence([{ differences: 1 }], book, ['ss']).outcome, 'difference');
  assert.equal(sheetEvidence([{ captures: 2 }], book, ['ss']).outcome, 'checked');
  book.reduction.candidate_sha256 = '2'.repeat(64);
  assert.equal(sheetEvidence([], book, ['ss']).outcome, 'unknown');
});

test('validation notices bind original and candidate, including missing outputs', async () => {
  const { boundValidationException } = await import('../model.js');
  const book = { original_identity: 'original', reduction: { candidate_sha256: 'current' },
    cohort_entry: { original_sha256: 'original', validation_exception: {
      candidate_sha256: 'current', reason: 'Opening requires investigation',
    } } };
  assert.equal(boundValidationException(book).reason, 'Opening requires investigation');
  book.cohort_entry.validation_exception.candidate_sha256 = 'old';
  assert.equal(boundValidationException(book), null);
  book.reduction.candidate_sha256 = null;
  book.cohort_entry.validation_exception.candidate_sha256 = null;
  assert.ok(boundValidationException(book));
  book.cohort_entry.original_sha256 = 'another';
  assert.equal(boundValidationException(book), null);
});


test('incomplete notices explain the evidence gap without exposing internal status keys', async () => {
  const { boundValidationException } = await import('../model.js');
  const book = { original_identity: 'source', reduction: { candidate_sha256: 'candidate' },
    cohort_entry: { original_sha256: 'source', validation_exception: {
      candidate_sha256: 'candidate', code: 'awaiting_evidence_or_native_comparison',
      reason: 'Internal coverage status',
    } } };
  const notice = boundValidationException(book);
  assert.match(notice.message, /No completed native comparison/);
  assert.equal(notice.reason, 'Internal coverage status');
});

test('a later retained normal comparison presents an earlier bound failure as history', async () => {
  const { boundValidationException } = await import('../model.js');
  const exception = { candidate_sha256: 'candidate', code: 'native_attempt_requires_investigation',
    status: 'unverified', title: 'SheetShrink validation incomplete' };
  const book = { original_identity: 'source', reduction: { candidate_sha256: 'candidate' },
    cohort_entry: { original_sha256: 'source',
      coverage_status: 'native_current_workflow_completed_with_findings', validation_exception: exception },
    observations: [{ status: 'completed_with_limitations', report_sha256: 'a'.repeat(64) }] };
  const notice = boundValidationException(book);
  assert.equal(notice.status, 'historical');
  assert.equal(notice.title, 'Earlier comparison attempt');
  assert.match(notice.message, /Remaining scope limitations and findings/);
  assert.equal(exception.status, 'unverified');
  assert.equal(exception.title, 'SheetShrink validation incomplete');
});

test('history presentation never supersedes missing completion or unresolved scope', async () => {
  const { boundValidationException } = await import('../model.js');
  const baseline = { original_identity: 'source', reduction: { candidate_sha256: 'candidate' },
    cohort_entry: { original_sha256: 'source',
      coverage_status: 'native_current_workflow_completed_no_differences', validation_exception: {
        candidate_sha256: 'candidate', code: 'native_attempt_requires_investigation', status: 'unverified',
      } }, observations: [{ status: 'completed', report_sha256: 'a'.repeat(64) }] };
  for (const change of [
    book => { book.observations = []; },
    book => { book.observations[0].status = 'failed'; },
    book => { book.observations[0].report_sha256 = 'invalid'; },
    book => { book.cohort_entry.coverage_status = 'native_attempt_requires_investigation'; },
    book => { book.cohort_entry.validation_exception.code = 'native_comparison_done_sheet_declarations_unresolved'; },
  ]) {
    const book = structuredClone(baseline);
    change(book);
    assert.equal(boundValidationException(book).status, 'unverified');
  }
  for (const field of ['original_sha256', 'candidate_sha256']) {
    const book = structuredClone(baseline);
    if (field === 'original_sha256') book.cohort_entry[field] = 'other';
    else book.cohort_entry.validation_exception[field] = 'other';
    assert.equal(boundValidationException(book), null);
  }
});

test('repeated lower edges remain differences with an unclassified cause', () => {
  const summary = { differences: 1, captures: 1, observationComplete: true,
    repeated_bottom_extent_observations: 1 };
  const evidence = sheetEvidence([summary]);
  assert.equal(evidence.outcome, 'difference');
  assert.equal(evidence.differences, 1);
  assert.equal(evidence.repeatedBottomExtentObserved, true);
  assert.equal(evidence.uniformBackgroundExtentSuspected, false);
  const appearance = reviewAppearance({}, { name: 'Deal Sheet' }, evidence);
  assert.equal(appearance.category, 'edge_repeat_observed');
  assert.equal(appearance.label, 'Repeated lower edge · cause unclassified');
  assert.equal(appearance.reviewLabel, 'Visual review required');
  assert.equal(evidence.deterministicallyExcluded, false);
  for (const changed of [
    { ...summary, repeated_bottom_extent_observations: -1 },
    { ...summary, repeated_bottom_extent_observations: 2 },
    { ...summary, repeated_bottom_extent_observations: 0.5 },
    { ...summary, observationComplete: false },
    { ...summary, differences: 2 },
  ]) {
    const invalid = sheetEvidence([changed]);
    assert.equal(invalid.repeatedBottomExtentObserved, false);
    assert.equal(reviewAppearance({}, { name: 'Deal Sheet' }, invalid).category, 'review_required');
  }
  const candidate = 'a'.repeat(64);
  const reviewed = { reduction: { candidate_sha256: candidate }, review: {
    candidate_sha256: candidate, sheets: { 'Deal Sheet': {
      category: 'regression', review_status: 'researcher_reviewed' } } } };
  assert.equal(reviewAppearance(reviewed, { name: 'Deal Sheet' }, evidence).category, 'regression');
});

test('uniform background diagnostics stay different and require visual review', () => {
  const summary = { differences: 255, captures: 259, observationComplete: true,
    uniform_background_extent_observations: 255 };
  const evidence = sheetEvidence([summary]);
  assert.equal(evidence.outcome, 'difference');
  assert.equal(evidence.differences, 255);
  assert.equal(evidence.uniformBackgroundExtentSuspected, true);
  const appearance = reviewAppearance({}, { name: 'DASHBOARD' }, evidence);
  assert.equal(appearance.category, 'empty_clip_suspected');
  assert.equal(appearance.reviewLabel, 'Visual review required');
  assert.equal(evidence.deterministicallyExcluded, false);
});

test('partial, malformed and incomplete background hints cannot classify other differences', () => {
  const summary = { differences: 3, captures: 3, observationComplete: true,
    uniform_background_extent_observations: 3 };
  for (const changed of [
    { ...summary, uniform_background_extent_observations: 2 },
    { ...summary, uniform_background_extent_observations: 4 },
    { ...summary, uniform_background_extent_observations: -1 },
    { ...summary, uniform_background_extent_observations: 2.5 },
    { ...summary, observationComplete: false },
  ]) {
    const evidence = sheetEvidence([changed]);
    assert.equal(evidence.uniformBackgroundExtentSuspected, false);
    assert.equal(reviewAppearance({}, { name: 'Data' }, evidence).category, 'review_required');
  }
  const evidence = sheetEvidence([summary, { differences: 1, captures: 1, observationComplete: true }]);
  assert.equal(evidence.uniformBackgroundExtentSuspected, false);
  assert.equal(reviewAppearance({}, { name: 'Data' }, evidence).category, 'review_required');
});

test('actual researcher classification takes priority over background suspicion', () => {
  const candidate = 'a'.repeat(64);
  const book = { reduction: { candidate_sha256: candidate }, review: {
    candidate_sha256: candidate, sheets: { Data: {
      category: 'regression', review_status: 'researcher_reviewed' } } } };
  const evidence = sheetEvidence([{ differences: 1, captures: 1, observationComplete: true,
    uniform_background_extent_observations: 1 }]);
  const appearance = reviewAppearance(book, { name: 'Data' }, evidence);
  assert.equal(appearance.category, 'regression');
  assert.equal(appearance.reviewLabel, 'Researcher reviewed');
});

test('complete formula dependency hints remain differences requiring review', () => {
  const summary = { differences: 2, captures: 2, observationComplete: true,
    formula_dependency_observations: 2 };
  const evidence = sheetEvidence([summary]);
  assert.equal(evidence.outcome, 'difference');
  assert.equal(evidence.formulaDependencySuspected, true);
  const appearance = reviewAppearance({}, { name: 'Exec Summ' }, evidence);
  assert.equal(appearance.category, 'formula_suspected');
  assert.equal(appearance.reviewLabel, 'Visual review required');
  assert.equal(evidence.deterministicallyExcluded, false);
  for (const changed of [
    { ...summary, formula_dependency_observations: 1 },
    { ...summary, formula_dependency_observations: 3 },
    { ...summary, formula_dependency_observations: -1 },
    { ...summary, formula_dependency_observations: 0.5 },
    { ...summary, formula_dependency_observations: NaN },
    { ...summary, observationComplete: false },
  ]) {
    const invalid = sheetEvidence([changed]);
    assert.equal(invalid.formulaDependencySuspected, false);
    assert.equal(reviewAppearance({}, { name: 'Exec Summ' }, invalid).category, 'review_required');
  }
  const mixed = sheetEvidence([summary, { differences: 1, captures: 1, observationComplete: true }]);
  assert.equal(mixed.formulaDependencySuspected, false);
  const candidate = 'a'.repeat(64);
  const book = { reduction: { candidate_sha256: candidate }, review: {
    candidate_sha256: candidate, sheets: { 'Exec Summ': {
      category: 'regression', review_status: 'researcher_reviewed' } } } };
  assert.equal(reviewAppearance(book, { name: 'Exec Summ' }, evidence).category, 'regression');
});

test('explicit worksheet views remain distinct from stored-default captures', async () => {
  const { observationContextLabel } = await import('../model.js');
  const view = {
    version: 1, policy: 'explicit-hidden-worksheet-view-v1', worksheet: 'Hidden data',
    stored_visibility: 'veryHidden',
    original: { source_sha256: 'a'.repeat(64), prepared_sha256: 'b'.repeat(64) },
  };
  const capture = {
    id: 'one', variant: 'tool-a', range: 'A1:C9', state: 'OR → SDR',
    original: 'https://example.test/a/hash.png', finding: { left_geometry: { width: 90 } },
  };
  const explicit = { ...capture, observationContext: view };
  assert.notEqual(contextKey(capture), contextKey(explicit));
  assert.equal(contextKey(explicit), contextKey({ ...explicit, variant: 'tool-b' }));
  assert.notEqual(contextKey(explicit), contextKey({
    ...explicit, observationContext: { ...view, worksheet: 'Another sheet' },
  }));
  assert.notEqual(contextKey(explicit), contextKey({
    ...explicit, observationContext: { ...view, original: { ...view.original, prepared_sha256: 'c'.repeat(64) } },
  }));
  assert.equal(observationContextLabel(null), null);
  assert.match(observationContextLabel(view), /Hidden data.*stored veryHidden/);
  assert.match(observationContextLabel({ ...view, version: true }), /Unrecognized/);
  const unknown = { ...capture, observationContext: { version: 99 } };
  assert.notEqual(contextKey(unknown), contextKey({ ...unknown, id: 'two' }));
  assert.notEqual(contextKey(unknown), contextKey({ ...unknown, variant: 'tool-b' }));
});

test('zero-capture views retain a visible context without inventing image equality', async () => {
  const { loadSheet } = await import('../model.js');
  const savedFetch = globalThis.fetch;
  const view = {
    version: 1, policy: 'explicit-hidden-worksheet-view-v1', worksheet: 'Hidden data',
    stored_visibility: 'hidden',
    original: { source_sha256: 'a'.repeat(64), prepared_sha256: 'b'.repeat(64) },
  };
  globalThis.fetch = async () => new Response(JSON.stringify({
    schema: 1, image_base: 'pairs/view/', report: { observation_view: view, comparisons: [] },
  }));
  try {
    const result = await loadSheet({
      id: 'book', observations: [{ id: 'view', variant: 'tool', detail: 'atlas-data/zero-capture-view-1423.json.gz' }],
    }, { id: 'sheet', name: 'Hidden data', state: 'hidden' }, new Set(['tool']));
    assert.equal(result.state, 'hidden');
    assert.equal(result.captures.length, 0);
    assert.equal(result.changes.length, 0);
    assert.equal(result.observationContexts.length, 1);
    assert.deepEqual(result.observationContexts[0].view, view);
    assert.equal(result.previewImage, undefined);
  } finally {
    globalThis.fetch = savedFetch;
  }
});

test('grouped views label their limited scope and keep complete context identities', async () => {
  const { observationContextLabel } = await import('../model.js');
  const view = {
    version: 2, policy: 'explicit-hidden-worksheet-group-view-v2',
    displayed_visibility: 'visible', capture_scope: 'requested_worksheets',
    request_sha256: 'c'.repeat(64),
    worksheets: [
      { name: 'First target', stored_visibility: 'hidden', index: 2 },
      { name: 'Second target', stored_visibility: 'veryHidden', index: 3 },
    ],
    original: { source_sha256: 'a'.repeat(64), prepared_sha256: 'b'.repeat(64) },
    default: { source_sha256: 'd'.repeat(64), prepared_sha256: 'e'.repeat(64) },
  };
  const capture = {
    id: 'group-one', variant: 'tool', range: 'A1:C9', state: 'OR → SDR',
    original: 'https://example.test/a/hash.webp', finding: { left_geometry: { width: 90 } },
    observationContext: view,
  };
  assert.match(observationContextLabel(view), /First target, Second target.*2 targets shown together.*target captures only/);
  assert.notEqual(contextKey(capture), contextKey({ ...capture, observationContext: null }));
  assert.equal(contextKey(capture), contextKey({ ...capture, id: 'another-observation' }));
  for (const changed of [
    { ...view, request_sha256: 'f'.repeat(64) },
    { ...view, worksheets: view.worksheets.slice(0, 1) },
    { ...view, worksheets: [...view.worksheets].reverse() },
    { ...view, original: { ...view.original, prepared_sha256: 'f'.repeat(64) } },
  ]) {
    assert.notEqual(contextKey(capture), contextKey({ ...capture, observationContext: changed }));
  }
  for (const changed of [
    { ...view, capture_scope: 'all_worksheets' },
    { ...view, worksheets: [] },
    { ...view, worksheets: [view.worksheets[0], view.worksheets[0]] },
    { ...view, request_sha256: 'unknown' },
    { ...view, worksheets: [{ ...view.worksheets[0], index: true }] },
  ]) {
    assert.match(observationContextLabel(changed), /Unrecognized/);
    const unknown = { ...capture, observationContext: changed };
    assert.notEqual(contextKey(unknown), contextKey({ ...unknown, id: 'different' }));
  }
  const larger = { ...view, worksheets: [1, 2, 3, 4].map(index => ({
    name: `Target ${index}`, stored_visibility: 'hidden', index,
  })) };
  assert.match(observationContextLabel(larger), /Target 1, Target 2, Target 3, \+1 more.*4 targets/);
});

test('explicit views never inherit a review from a different or unknown source report', () => {
  const source = 'b'.repeat(64);
  const view = {
    version: 2, policy: 'explicit-hidden-worksheet-group-view-v2',
    displayed_visibility: 'visible', capture_scope: 'requested_worksheets',
    request_sha256: 'c'.repeat(64),
    worksheets: [{name: 'Target', stored_visibility: 'hidden', index: 2}],
    original: {source_sha256: 'd'.repeat(64), prepared_sha256: 'e'.repeat(64)},
    default: {source_sha256: 'f'.repeat(64), prepared_sha256: 'a'.repeat(64)},
  };
  const book = {
    reduction: {candidate_sha256: 'candidate'},
    review: {candidate_sha256: 'candidate', sheets: {Target: {
      review_status: 'researcher_reviewed', category: 'rendering', source_report_sha256: source,
    }}},
    observations: [{variant: 'tool', observation_view: view, report_sha256: 'a'.repeat(64)}],
  };
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  const appearance = () => reviewAppearance(book, {name: 'Target'}, evidence);
  assert.equal(appearance().category, 'review_required');
  assert.equal(appearance().reviewLabel, 'Visual review required');
  delete book.observations[0].report_sha256;
  assert.equal(appearance().category, 'review_required');
  book.observations[0].report_sha256 = source;
  assert.equal(appearance().reviewLabel, 'Researcher reviewed');
  book.review.sheets.Target.review_status = 'visual_review_required';
  assert.equal(appearance().reviewLabel, 'Visual review required');
  book.review.sheets.Target.review_status = 'researcher_reviewed';
  delete book.review.sheets.Target.source_report_sha256;
  assert.equal(appearance().category, 'review_required');
});

test('unselected variants and unrelated explicit target sheets do not erase existing reviews', () => {
  const source = 'b'.repeat(64);
  const book = {
    reduction: {candidate_sha256: 'candidate'},
    review: {candidate_sha256: 'candidate', sheets: {Target: {
      review_status: 'researcher_reviewed', category: 'regression', source_report_sha256: source,
    }}},
    observations: [
      {variant: 'tool', report_sha256: source, sheets: {Target: {differences: 1}}},
      {variant: 'other', observation_view: {version: 99}},
    ],
  };
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  assert.equal(reviewAppearance(book, {name: 'Target'}, evidence).category, 'regression');
  book.observations[1] = {
    variant: 'tool', observation_view: {
      version: 1, policy: 'explicit-hidden-worksheet-view-v1',
      worksheet: 'Other target', stored_visibility: 'hidden',
      original: {source_sha256: 'a'.repeat(64), prepared_sha256: 'b'.repeat(64)},
    },
  };
  assert.equal(reviewAppearance(book, {name: 'Target'}, evidence).category, 'regression');
  book.observations[1].observation_view.worksheet = 'Target';
  assert.equal(reviewAppearance(book, {name: 'Target'}, evidence).category, 'review_required');
  book.observations[1].observation_view = {version: 99};
  assert.equal(reviewAppearance(book, {name: 'Target'}, evidence).category, 'review_required');
});

function bookWithMixedAssessment() {
  const source = 'b'.repeat(64);
  return {
    reduction: {candidate_sha256: 'candidate'},
    review: {candidate_sha256: 'candidate', sheets: {Target: {
      category: 'empty_clip_suspected', review_status: 'visual_review_required',
      source_report_sha256: source,
      note: 'Filename pixels differ; five additional bottom rows are opaque white.',
      secondary_categories: ['formula_suspected', 'formula_suspected', 'regression', 'unknown', 'empty_clip_suspected'],
    }}},
    observations: [{variant: 'tool', report_sha256: source, observation_view: {
      version: 2, policy: 'explicit-hidden-worksheet-group-view-v2',
      displayed_visibility: 'visible', capture_scope: 'requested_worksheets',
      request_sha256: 'c'.repeat(64),
      worksheets: [{name: 'Target', stored_visibility: 'hidden', index: 2}],
      original: {source_sha256: 'd'.repeat(64), prepared_sha256: 'e'.repeat(64)},
      default: {source_sha256: 'f'.repeat(64), prepared_sha256: 'a'.repeat(64)},
    }}],
  };
}

test('mixed assessment explanations retain independent suspected indicators without granting review', () => {
  const book = bookWithMixedAssessment();
  const before = structuredClone(book);
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  const appearance = reviewAppearance(book, {name: 'Target'}, evidence);
  assert.equal(appearance.category, 'empty_clip_suspected');
  assert.equal(appearance.note, book.review.sheets.Target.note);
  assert.deepEqual(appearance.secondaryIndicators.map(indicator => indicator.category), ['formula_suspected']);
  assert.equal(appearance.secondaryIndicators[0].pattern, 'dots');
  assert.equal(appearance.reviewLabel, 'Visual review required');
  assert.deepEqual(book, before);
  const equalSelection = reviewAppearance(book, {name: 'Target'}, {...evidence, differences: 0});
  assert.equal(equalSelection.note, '');
  assert.deepEqual(equalSelection.secondaryIndicators, []);
});

test('explanations and secondary indicators cannot leak from another source or candidate', () => {
  const book = bookWithMixedAssessment();
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  const appearance = () => reviewAppearance(book, {name: 'Target'}, evidence);
  book.observations[0].report_sha256 = 'a'.repeat(64);
  assert.equal(appearance().note, '');
  assert.deepEqual(appearance().secondaryIndicators, []);
  book.observations[0].report_sha256 = 'b'.repeat(64);
  book.review.candidate_sha256 = 'another-candidate';
  assert.equal(appearance().note, '');
  assert.deepEqual(appearance().secondaryIndicators, []);
  book.review.candidate_sha256 = 'candidate';
  book.review.sheets.Target.note = {};
  book.review.sheets.Target.secondary_categories = 'formula_suspected';
  assert.equal(appearance().note, '');
  assert.deepEqual(appearance().secondaryIndicators, []);
});

test('default-view explanations require every relevant selected source report', () => {
  const book = bookWithMixedAssessment();
  delete book.observations[0].observation_view;
  book.observations[0].sheets = {Target: {differences: 1}};
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  const appearance = () => reviewAppearance(book, {name: 'Target'}, evidence);
  book.review.sheets.Target.source_report_sha256 = 'c'.repeat(64);
  assert.equal(appearance().note, '');
  assert.deepEqual(appearance().secondaryIndicators, []);
  book.review.sheets.Target.source_report_sha256 = 'b'.repeat(64);
  assert.equal(appearance().note, book.review.sheets.Target.note);
  book.observations.push({variant: 'other', report_sha256: 'a'.repeat(64), sheets: {Target: {differences: 1}}});
  evidence.selectedVariantIds = ['tool', 'other'];
  assert.equal(appearance().note, '');
  assert.deepEqual(appearance().secondaryIndicators, []);
  evidence.selectedVariantIds = ['tool'];
  assert.equal(appearance().note, book.review.sheets.Target.note);
  delete book.observations[0].report_sha256;
  assert.equal(appearance().note, '');
});


test('default-view review categories require the selected report identity', () => {
  const book = bookWithMixedAssessment();
  const observation = book.observations[0];
  delete observation.observation_view;
  observation.sheets = {Target: {differences: 1}};
  const annotation = book.review.sheets.Target;
  annotation.category = 'rendering';
  annotation.review_status = 'researcher_reviewed';
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  const appearance = () => reviewAppearance(book, {name: 'Target'}, evidence);

  observation.report_sha256 = 'c'.repeat(64);
  assert.equal(appearance().category, 'review_required');
  assert.equal(appearance().reviewLabel, 'Visual review required');
  observation.report_sha256 = annotation.source_report_sha256;
  assert.equal(appearance().category, 'rendering');
  assert.equal(appearance().reviewLabel, 'Researcher reviewed');

  book.observations.push({variant: 'other', report_sha256: 'a'.repeat(64),
    sheets: {Target: {differences: 1}}});
  evidence.selectedVariantIds = ['tool', 'other'];
  assert.equal(appearance().category, 'review_required');
  assert.equal(appearance().reviewLabel, 'Visual review required');
  evidence.selectedVariantIds = ['tool'];
  assert.equal(appearance().category, 'rendering');
  delete observation.report_sha256;
  assert.equal(appearance().category, 'review_required');
  observation.report_sha256 = annotation.source_report_sha256;
  delete observation.sheets;
  assert.equal(appearance().category, 'review_required');
  observation.sheets = {Target: {differences: 1}};
  delete annotation.source_report_sha256;
  assert.equal(appearance().category, 'review_required');
});

test('mismatched default reviews cannot label an unchanged or uncaptured selection', () => {
  const book = bookWithMixedAssessment();
  const observation = book.observations[0];
  delete observation.observation_view;
  observation.sheets = {Target: {differences: 1}};
  const annotation = book.review.sheets.Target;
  annotation.source_report_sha256 = 'c'.repeat(64);
  const evidence = {differences: 1, captures: 1, selectedVariantIds: ['tool']};
  assert.equal(reviewAppearance(book, {name: 'Target'}, evidence).category, 'review_required');
  assert.equal(reviewAppearance(book, {name: 'Target'},
    {...evidence, formulaDependencySuspected: true}).category, 'formula_suspected');

  annotation.category = 'deterministic_exclusion';
  assert.equal(reviewAppearance(book, {name: 'Target'},
    {...evidence, differences: 0, captures: 0}).category, 'unavailable');
  annotation.category = 'regression';
  annotation.review_status = 'researcher_reviewed';
  const equalSelection = reviewAppearance(book, {name: 'Target'},
    {...evidence, differences: 0, captures: 2});
  assert.equal(equalSelection.category, 'unchanged');
  assert.equal(equalSelection.reviewLabel, '');

  annotation.category = 'rendering_suspected';
  annotation.review_status = 'visual_review_required';
  observation.report_sha256 = annotation.source_report_sha256;
  assert.equal(reviewAppearance(book, {name: 'Target'}, evidence).category, 'rendering_suspected');
});


test('identified zero-difference sources add no unreviewed finding to a mixed selection', () => {
  const book = bookWithMixedAssessment();
  book.observations[0].sheets = {Target: {differences: 1}};
  const other = {variant: 'tool', report_sha256: 'c'.repeat(64),
    sheets: {Target: {differences: 0, captures: 5}}};
  book.observations.push(other);
  const evidence = {differences: 1, captures: 6, selectedVariantIds: ['tool']};
  const appearance = () => reviewAppearance(book, {name: 'Target'}, evidence);
  assert.equal(appearance().category, 'empty_clip_suspected');
  assert.equal(appearance().note, book.review.sheets.Target.note);
  assert.equal(appearance().reviewLabel, 'Visual review required');

  for (const differences of [1, undefined, -1, 0.5, NaN]) {
    other.sheets.Target.differences = differences;
    assert.equal(appearance().category, 'review_required');
    assert.equal(appearance().note, '');
  }
  other.sheets.Target.differences = 0;
  delete other.report_sha256;
  assert.equal(appearance().category, 'review_required');
  other.report_sha256 = 'c'.repeat(64);
  book.review.sheets.Target.review_status = 'researcher_reviewed';
  book.review.sheets.Target.category = 'rendering';
  assert.equal(appearance().category, 'rendering');
  assert.equal(appearance().reviewLabel, 'Researcher reviewed');
  other.sheets.Target.differences = 1;
  assert.equal(appearance().category, 'review_required');
  assert.equal(appearance().reviewLabel, 'Visual review required');
});


test('a clicked comparison reviews its source without reviewing another differing context', async () => {
  const {reviewForComparison} = await import('../model.js');
  const book = bookWithMixedAssessment();
  const source = book.review.sheets.Target.source_report_sha256;
  book.observations[0].sheets = {Target: {differences: 1, captures: 1}};
  book.observations.push({variant: 'tool', report_sha256: 'c'.repeat(64),
    sheets: {Target: {differences: 3, captures: 5}}});
  const context = {variants: ['original', 'tool'], sourceReportSha256s: [source]};
  const sheet = {name: 'Target'};
  assert.equal(reviewAppearance(book, sheet,
    {differences: 4, captures: 6, selectedVariantIds: ['tool']}).category, 'review_required');
  assert.equal(reviewForComparison(book, sheet, context).category, 'empty_clip_suspected');
  assert.equal(reviewForComparison(book, sheet, context).note, book.review.sheets.Target.note);
  context.sourceReportSha256s = ['c'.repeat(64)];
  assert.equal(reviewForComparison(book, sheet, context).category, 'review_required');
  assert.equal(reviewForComparison(book, sheet, context).note, '');
  context.sourceReportSha256s = [];
  assert.equal(reviewForComparison(book, sheet, context).category, 'review_required');
  book.review.sheets.Target.review_status = 'researcher_reviewed';
  book.review.sheets.Target.category = 'rendering';
  context.sourceReportSha256s = [source];
  assert.equal(reviewForComparison(book, sheet, context).reviewLabel, 'Researcher reviewed');
  context.sourceReportSha256s = [source, 'c'.repeat(64)];
  assert.equal(reviewForComparison(book, sheet, context).category, 'review_required');
  assert.equal(reviewForComparison(book, sheet, context).reviewLabel, 'Visual review required');
});

test('loaded capture contexts carry their own report identity into the comparison', async () => {
  const {loadSheet, comparisonContext} = await import('../model.js');
  const savedFetch = globalThis.fetch;
  const view = {version: 2, policy: 'explicit-hidden-worksheet-group-view-v2',
    displayed_visibility: 'visible', capture_scope: 'requested_worksheets',
    request_sha256: 'c'.repeat(64),
    worksheets: [{name: 'Target', stored_visibility: 'hidden', index: 2}],
    original: {source_sha256: 'd'.repeat(64), prepared_sha256: 'e'.repeat(64)},
    default: {source_sha256: 'f'.repeat(64), prepared_sha256: 'a'.repeat(64)}};
  globalThis.fetch = async input => new Response(JSON.stringify({schema: 1,
    image_base: 'pairs/source-context-test/', report: {
      ...(String(input).includes('explicit-source-context') ? {observation_view: view} : {}),
      comparisons: [{left: 'OR', right: 'SDR', findings: [{sheet: 'Target', cell: 'A1:C1',
        rendering_differs: true, left_geometry: {left: 0, top: 0, width: 20, height: 20},
        right_geometry: {left: 0, top: 0, width: 20, height: 20}}]}]}}));
  try {
    const detail = await loadSheet({id: 'source-context-test', observations: [
      {id: 'default-source-context', variant: 'tool', report_sha256: 'a'.repeat(64),
        detail: 'atlas-data/default-source-context-3008.json.gz', page: 'pairs/default/index.html'},
      {id: 'explicit-source-context', variant: 'tool', report_sha256: 'b'.repeat(64),
        detail: 'atlas-data/explicit-source-context-3008.json.gz', page: 'pairs/explicit/index.html'},
    ]}, {id: 'target', name: 'Target'}, new Set(['tool']));
    assert.deepEqual(detail.captures.map(capture => capture.sourceReportSha256),
      ['a'.repeat(64), 'b'.repeat(64)]);
    const explicit = detail.changes.find(change => change.observationContext);
    const context = await comparisonContext(detail, explicit, {tool: 'Tool'});
    assert.deepEqual(context.sourceReportSha256s, ['b'.repeat(64)]);
  } finally {
    globalThis.fetch = savedFetch;
  }
});

test('controlled revalidation remains distinct from researcher review and binds its source', () => {
  const book = bookWithMixedAssessment();
  const annotation = book.review.sheets.Target;
  Object.assign(annotation, {category: 'not_reproduced', review_status: 'controlled_revalidation',
    control_equality_verified: true, control_report_sha256: 'd'.repeat(64)});
  const evidence = {differences: 1, captures: 2, selectedVariantIds: ['tool']};
  const appearance = () => reviewAppearance(book, {name: 'Target'}, evidence);
  assert.equal(appearance().category, 'not_reproduced');
  assert.equal(appearance().reviewLabel, 'Controlled revalidation');
  annotation.control_equality_verified = false;
  assert.equal(appearance().category, 'review_required');
  annotation.control_equality_verified = true;
  annotation.control_report_sha256 = 'invalid';
  assert.equal(appearance().category, 'review_required');
  annotation.control_report_sha256 = 'd'.repeat(64);
  book.observations[0].report_sha256 = 'e'.repeat(64);
  assert.equal(appearance().category, 'review_required');
  assert.equal(appearance().reviewLabel, 'Visual review required');
});
