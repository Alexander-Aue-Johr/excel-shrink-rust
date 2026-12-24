import { test } from 'node:test';
import assert from 'node:assert/strict';
import { AtlasGallery } from '../gallery.js';

function galleryFixture() {
  return {
    bookEntries: new Map(),
    entries: new Map(),
    selected: new Set(),
    host: { clientWidth: 1200, clientHeight: 800 },
    camera: { aspect: 1.5, updateProjectionMatrix() {} },
    renderer: { sizes: [], setSize(width, height) { this.sizes.push([width, height]); } },
    mode: 'webgl',
    clears: 0,
    additions: 0,
    overviews: 0,
    clear() {
      this.clears += 1;
      this.bookEntries.clear();
    },
    addBook(item) {
      this.additions += 1;
      this.bookEntries.set(item.book.id, { book: item.book });
    },
    overview() {
      this.overviews += 1;
      this.focus = null;
    },
    setMode() {},
    setBooks: AtlasGallery.prototype.setBooks,
    resize: AtlasGallery.prototype.resize,
  };
}

function books() {
  return ['first', 'second'].map(id => ({ id, sheets: Array(2000).fill({}) }));
}

test('unchanged filtered page keeps its existing gallery entries and returns to overview', () => {
  const gallery = galleryFixture();
  const page = books();
  gallery.setBooks(page, new Set(['SheetShrink']));
  const originalEntry = gallery.bookEntries.get('first');
  gallery.focus = { book: 'first' };

  gallery.setBooks([...page], new Set(['SheetShrink']));

  assert.equal(gallery.clears, 1);
  assert.equal(gallery.additions, 2);
  assert.equal(gallery.overviews, 1);
  assert.equal(gallery.bookEntries.get('first'), originalEntry);
  assert.equal(gallery.focus, null);
});

test('a caller mutating its selected variants still causes a rebuild', () => {
  const gallery = galleryFixture();
  const page = books();
  const selected = new Set(['SheetShrink']);
  gallery.setBooks(page, selected);
  selected.add('other');

  assert.deepEqual([...gallery.selected], ['SheetShrink']);
  gallery.setBooks(page, selected);
  assert.equal(gallery.clears, 2);
  assert.deepEqual([...gallery.selected], ['SheetShrink', 'other']);
});

test('changed book objects rebuild even when their identifiers match', () => {
  const gallery = galleryFixture();
  const page = books();
  gallery.setBooks(page, new Set(['SheetShrink']));
  gallery.setBooks([{ ...page[0], sheets: [] }, page[1]], new Set(['SheetShrink']));
  assert.equal(gallery.clears, 2);
});

test('page order and membership changes rebuild the gallery', () => {
  const gallery = galleryFixture();
  const page = books();
  gallery.setBooks(page, new Set(['SheetShrink']));
  gallery.setBooks([...page].reverse(), new Set(['SheetShrink']));
  gallery.setBooks([page[0]], new Set(['SheetShrink']));
  assert.equal(gallery.clears, 3);
});

test('selection-only repaint also retains an independent variant snapshot', () => {
  const gallery = galleryFixture();
  const selected = new Set(['SheetShrink']);
  AtlasGallery.prototype.setSelected.call(gallery, selected);
  selected.clear();
  assert.deepEqual([...gallery.selected], ['SheetShrink']);
});

test('changing collection while the comparison hides the gallery keeps a finite overview', () => {
  const gallery = galleryFixture();
  gallery.setBooks(books(), new Set(['SheetShrink']));
  const visibleSpan = gallery.home.span;

  gallery.host.clientWidth = 0;
  gallery.host.clientHeight = 0;
  gallery.resize();
  gallery.setBooks(books(), new Set(['SheetShrink']));

  assert.equal(gallery.home.span, visibleSpan);
  assert.ok(Number.isFinite(gallery.view.span));
  assert.ok(Number.isFinite(gallery.target.span));
});

test('hidden resize preserves projection and rendering resumes with the visible viewport', () => {
  const gallery = galleryFixture();
  gallery.host.clientWidth = 0;
  gallery.host.clientHeight = 0;

  gallery.resize();

  assert.equal(gallery.camera.aspect, 1.5);
  assert.deepEqual(gallery.renderer.sizes, []);

  gallery.host.clientWidth = 900;
  gallery.host.clientHeight = 300;
  gallery.resize();

  assert.equal(gallery.camera.aspect, 3);
  assert.deepEqual(gallery.renderer.sizes, [[900, 300]]);
  assert.equal(gallery.needsRender, true);
});
