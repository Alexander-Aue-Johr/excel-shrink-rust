import { test } from 'node:test';
import assert from 'node:assert/strict';
import { boundScopeLimitations, observationContextAppliesToSheet } from '../model.js';

const original = 'a'.repeat(64);
const candidate = 'b'.repeat(64);
const report = 'c'.repeat(64);

function bookWithObligation() {
  return {
    original_identity: original,
    reduction: { candidate_sha256: candidate },
    observations: [{ report_sha256: report }],
    cohort_entry: {
      original_sha256: original,
      current_candidate_sha256: candidate,
      unresolved_embedded_activation_obligations: [{
        status: 'open', category: 'embedded_document_activation_unverified',
        worksheet: 'Invoice', bindings: { 'pairs/current/report.json': report },
      }],
    },
  };
}

test('current grid completion keeps the bound embedded-document obligation visible', () => {
  const book = bookWithObligation();
  const before = JSON.stringify(book);
  assert.equal(boundScopeLimitations(book).length, 1);
  assert.match(boundScopeLimitations(book, 'Invoice')[0].message, /scope remains open/);
  assert.deepEqual(boundScopeLimitations(book, 'Other worksheet'), []);
  assert.equal(JSON.stringify(book), before);
});

test('notices do not follow a different candidate, original or retained report', () => {
  for (const change of [
    book => { book.reduction.candidate_sha256 = 'd'.repeat(64); },
    book => { book.original_identity = 'd'.repeat(64); },
    book => { book.observations[0].report_sha256 = 'd'.repeat(64); },
  ]) {
    const book = bookWithObligation();
    change(book);
    assert.deepEqual(boundScopeLimitations(book), []);
  }
});

test('closed and unbound obligations do not masquerade as current open scope', () => {
  const book = bookWithObligation();
  book.cohort_entry.unresolved_embedded_activation_obligations[0].status = 'closed';
  assert.deepEqual(boundScopeLimitations(book), []);
  book.cohort_entry.unresolved_embedded_activation_obligations[0].status = 'open';
  book.cohort_entry.unresolved_embedded_activation_obligations[0].bindings = {};
  assert.deepEqual(boundScopeLimitations(book), []);
});

test('grouped view labels apply only to their declared worksheet targets', () => {
  const view = {
    version: 2, policy: 'explicit-hidden-worksheet-group-view-v2',
    displayed_visibility: 'visible', capture_scope: 'requested_worksheets',
    request_sha256: report,
    original: { source_sha256: original, prepared_sha256: report },
    default: { source_sha256: candidate, prepared_sha256: report },
    worksheets: [{ name: 'Hidden target', stored_visibility: 'hidden', index: 2 }],
  };
  assert.equal(observationContextAppliesToSheet(view, 'Hidden target'), true);
  assert.equal(observationContextAppliesToSheet(view, 'Equipment'), false);
});

test('unknown view metadata remains visible for assessment', () => {
  assert.equal(observationContextAppliesToSheet({ version: 'unknown' }, 'Equipment'), true);
});


function bookWithPendingContext() {
  const book = bookWithObligation();
  delete book.cohort_entry.unresolved_embedded_activation_obligations;
  const context = { name: 'Dialog', kind: 'dialogsheet', state: 'hidden', order: 2 };
  book.cohort_entry.sheets = [{ ...context }];
  book.cohort_entry.current_normal_supplemental_contexts_pending = [{ ...context }];
  return book;
}

test('current declared supplemental context remains explicitly pending', () => {
  const book = bookWithPendingContext();
  const before = JSON.stringify(book);
  assert.match(boundScopeLimitations(book, 'Dialog')[0].message, /remain open/);
  assert.deepEqual(boundScopeLimitations(book, 'Other worksheet'), []);
  assert.equal(JSON.stringify(book), before);
});

test('pending notices require matching current source identities', () => {
  for (const change of [
    book => { book.original_identity = 'd'.repeat(64); },
    book => { book.reduction.candidate_sha256 = 'd'.repeat(64); },
  ]) {
    const book = bookWithPendingContext();
    change(book);
    assert.deepEqual(boundScopeLimitations(book), []);
  }
});

test('pending context must match declared name type visibility and position', () => {
  for (const change of [
    context => { context.name = 'Other'; },
    context => { context.kind = 'chartsheet'; },
    context => { context.state = 'visible'; },
    context => { context.order = 3; },
  ]) {
    const book = bookWithPendingContext();
    change(book.cohort_entry.current_normal_supplemental_contexts_pending[0]);
    assert.deepEqual(boundScopeLimitations(book), []);
  }
});

test('visible ordinary worksheets cannot be labeled supplemental by this field', () => {
  const book = bookWithPendingContext();
  for (const context of [book.cohort_entry.sheets[0], book.cohort_entry.current_normal_supplemental_contexts_pending[0]]) {
    context.kind = 'worksheet';
    context.state = 'visible';
  }
  assert.deepEqual(boundScopeLimitations(book), []);
});
