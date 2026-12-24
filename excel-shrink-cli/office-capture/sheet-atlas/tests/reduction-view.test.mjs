import { test } from 'node:test';
import assert from 'node:assert/strict';
import { booksMatchingReduction, reductionMatches } from '../model.js';

function cohort() {
  return [10, 65, 92, 99].map(value => ({
    reduction: { workbook_percent: value, worksheet_percent_by_name: { Sheet1: value } },
  }));
}

test('paired-tool workbook filters use the declared union without changing SheetShrink measurements', () => {
  const book = { reduction: { workbook_percent: 12, union_workbook_percent: 99,
    worksheet_percent_by_name: { Sheet1: 20 } } };
  assert.equal(reductionMatches(book, { scope: 'workbook', min: 95, max: 100 }), true);
  assert.equal(reductionMatches(book, { scope: 'worksheet', min: 95, max: 100 }), false);
  assert.equal(book.reduction.workbook_percent, 12);
  book.reduction.union_workbook_percent = 50;
  assert.equal(reductionMatches(book, { scope: 'workbook', min: 50, max: 80 }), true);
  book.reduction.union_workbook_percent = null;
  assert.equal(reductionMatches(book, { scope: 'workbook', min: 0, max: 100 }), false);
});

test('repeated sidebar reads scan the collection once for unchanged criteria', () => {
  let reads = 0;
  const books = cohort();
  for (const book of books) {
    const values = book.reduction.worksheet_percent_by_name;
    Object.defineProperty(book.reduction, 'worksheet_percent_by_name', {
      get() { reads += 1; return values; },
    });
  }
  const filter = { scope: 'either', min: 90, max: 100 };
  const first = booksMatchingReduction(books, filter);
  for (let index = 0; index < 49; index += 1) {
    assert.equal(booksMatchingReduction(books, { ...filter }), first);
  }
  assert.equal(reads, books.length);
  assert.deepEqual(first, books.slice(2));
});

test('mutating an existing filter invalidates its cached result', () => {
  const books = cohort();
  const filter = { scope: 'workbook', min: 90, max: 100 };
  assert.equal(booksMatchingReduction(books, filter).length, 2);
  filter.min = 95;
  assert.deepEqual(booksMatchingReduction(books, filter), [books[3]]);
  filter.exclusiveMin = true;
  filter.min = 99;
  assert.deepEqual(booksMatchingReduction(books, filter), []);
});

test('replacement collections cannot reuse another snapshot result', () => {
  const first = cohort();
  const second = cohort().reverse();
  const filter = { scope: 'workbook', min: 90, max: 100 };
  assert.deepEqual(booksMatchingReduction(first, filter), first.slice(2));
  assert.deepEqual(booksMatchingReduction(second, filter), second.slice(0, 2));
});

test('cache preserves interval behavior for all scopes and non-finite bounds', () => {
  const books = cohort();
  for (const scope of ['all', 'workbook', 'worksheet', 'either']) {
    for (const min of [0, 50, 90, 99, NaN, Infinity, null]) {
      const filter = { scope, min, max: 100, exclusiveMin: true };
      assert.deepEqual(booksMatchingReduction(books, filter), books.filter(book => reductionMatches(book, filter)));
    }
  }
  assert.equal(booksMatchingReduction(books, null), books);
  assert.deepEqual(booksMatchingReduction(books, {}), []);
});
