import { test } from 'node:test';
import assert from 'node:assert/strict';
import { recordedFindingGroups } from '../model.js';

function workbook(name, observations) {
  return { name, sheets: [{ name: 'Data' }], observations };
}

test('finding groups respect the selected producer and retain navigation identities', () => {
  const first = workbook('First.xlsx', [
    { variant: 'shrink', sheets: { Data: { differences: 2 } } },
    { variant: 'other', sheets: { Data: { differences: 7 } } },
  ]);
  const equal = workbook('Equal.xlsx', [
    { variant: 'shrink', sheets: { Data: { differences: 0 } } },
  ]);
  const second = workbook('Second.xlsx', [
    { variant: 'shrink', sheets: { Data: { differences: 3 } } },
    { variant: 'shrink', sheets: { Data: { differences: 1 } } },
  ]);
  const groups = recordedFindingGroups([first, equal, second], ['shrink']);
  assert.deepEqual(groups.map(group => [group.book.name, group.sheet.name, group.count]), [
    ['First.xlsx', 'Data', 2],
    ['Second.xlsx', 'Data', 4],
  ]);
  assert.equal(groups[0].book, first);
  assert.equal(groups[0].sheet, first.sheets[0]);
  assert.deepEqual(recordedFindingGroups([first, second], []), []);
});

test('recorded differences from a partial report stay visible without promoting its status', () => {
  const book = workbook('Partial.xlsx', [{
    variant: 'shrink', status: 'failed', error: 'Capture interrupted',
    sheets: { Data: { differences: 1 } },
  }]);
  const before = structuredClone(book);
  assert.equal(recordedFindingGroups([book], ['shrink'])[0].count, 1);
  assert.deepEqual(book, before);
});

test('unknown, nonnumeric and nonpositive counts do not become findings', () => {
  for (const differences of [undefined, '3', -1, 0, NaN, Infinity]) {
    const book = workbook('Unknown.xlsx', [{
      variant: 'shrink', sheets: { Data: { differences } },
    }]);
    assert.deepEqual(recordedFindingGroups([book], ['shrink']), []);
  }
  assert.deepEqual(recordedFindingGroups([workbook('Missing.xlsx', [])], ['shrink']), []);
});

test('finding selection includes books beyond the first 49 overview tiles', () => {
  const books = Array.from({ length: 60 }, (_, index) => workbook(`${index}.xlsx`, [{
    variant: 'shrink', sheets: { Data: { differences: index === 59 ? 1 : 0 } },
  }]));
  const groups = recordedFindingGroups(books, ['shrink']);
  assert.equal(groups.length, 1);
  assert.equal(groups[0].book, books[59]);
});
