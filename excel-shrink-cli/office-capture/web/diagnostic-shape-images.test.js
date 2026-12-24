const assert = require('node:assert/strict');
const test = require('node:test');
require('./targeted-diagnosis.js');

function fixture(objects, exported) {
  const shapes = {
    items: objects,
    load() {},
    getItemAt(index) {
      return {...objects[index], load() {}, getAsImage(format) {
        assert.equal(format, 'Png');
        exported.push(index);
        if (objects[index].fail) throw Object.assign(new Error('Unsupported shape'), {code: 'InvalidOperation'});
        return {value: objects[index].image || 'cG5n'};
      }};
    },
  };
  const context = {workbook: {worksheets: {getItem(name) {
    assert.equal(name, 'Anhang 3');
    return {shapes};
  }}}, sync: async () => {}};
  return action => action(context);
}

const shape = (name, extras = {}) => ({
  name, type: 'GeometricShape', rotation: 0, top: 0, left: 0, width: 72, height: 72, ...extras,
});
const command = {kind: 'reference_objects', sheet: 'Anhang 3', diagnostic_images: true};
globalThis.Excel = {PictureFormat: {png: 'Png'}};

test('exports each bounded object and preserves unsupported-object failures explicitly', async () => {
  const exported = [];
  const result = await TargetedDiagnosis.run(command, fixture([
    shape('Rectangle'), shape('PDF', {type: 'Unsupported', fail: true}), shape('Textbox'),
  ], exported));
  assert.deepEqual(exported, [0, 1, 2]);
  assert.equal(result.diagnostic_only, true);
  assert.equal(result.coverage_qualified, false);
  assert.equal(result.objects[0].export.image_base64, 'cG5n');
  assert.equal(result.objects[1].export.status, 'failed');
  assert.equal(result.objects[1].export.code, 'InvalidOperation');
  assert.equal(result.objects[2].export.status, 'exported');
});

test('rejects invalid and oversized geometry before rendering', async () => {
  const exported = [];
  const result = await TargetedDiagnosis.run(command, fixture([
    shape('Invalid', {width: NaN}), shape('Oversized', {width: 100000}),
  ], exported));
  assert.deepEqual(exported, []);
  assert.ok(result.objects.every(object => object.export.status === 'not_attempted'));
});

test('refuses oversized collections before rendering', async () => {
  const exported = [];
  await assert.rejects(TargetedDiagnosis.run(command,
    fixture(Array.from({length: 33}, (_, index) => shape(String(index))), exported)), /32 objects/);
  assert.deepEqual(exported, []);
});

test('does not retain an image above the individual encoded byte budget', async () => {
  const exported = [];
  const result = await TargetedDiagnosis.run(command,
    fixture([shape('Large result', {image: 'a'.repeat(8 * 1024 * 1024 + 1)})], exported));
  assert.equal(result.objects[0].export.status, 'not_retained');
  assert.equal(result.objects[0].export.image_base64, undefined);
});

test('does not export an object whose native identity changes after enumeration', async () => {
  const objects = [shape('Before')];
  let calls = 0;
  const exported = [];
  const office = fixture(objects, exported);
  const result = await TargetedDiagnosis.run(command, async action => {
    if (++calls === 2) objects[0] = shape('After');
    return office(action);
  });
  assert.deepEqual(exported, []);
  assert.equal(result.objects[0].export.status, 'failed');
  assert.match(result.objects[0].export.message, /identity or geometry changed/);
});

function treeFixture(nodes, exported) {
  function collection(items, parent = []) {
    const proxies = items.map((item, index) => {
      const path = [...parent, index];
      const proxy = {...item, load() {}, getAsImage(format) {
        assert.equal(format, 'Png');
        exported.push(path.join('.'));
        return {value: proxy.image || 'cG5n'};
      }};
      if (item.type === 'Group') proxy.group = {shapes: collection(item.children || [], path)};
      return proxy;
    });
    return {items: proxies, load() {}, getItemAt(index) { return proxies[index]; }};
  }
  const shapes = collection(nodes);
  const context = {workbook: {worksheets: {getItem() { return {shapes}; }}}, sync: async () => {}};
  return {shapes, office: action => action(context)};
}

test('exports nested children using unique preorder indices and checked ancestor paths', async () => {
  const exported = [];
  const tree = treeFixture([
    shape('Group', {type: 'Group', children: [
      shape('Arrow'), shape('Nested', {type: 'Group', children: [shape('Label')]}),
    ]}),
    shape('Outside'),
  ], exported);
  const result = await TargetedDiagnosis.run(command, tree.office);
  assert.deepEqual(exported, ['0', '0.0', '0.1', '0.1.0', '1']);
  assert.deepEqual(result.objects.map(object => object.index), [0, 1, 2, 3, 4]);
  assert.deepEqual(result.objects.map(object => object.index_path), [[0], [0, 0], [0, 1], [0, 1, 0], [1]]);
  assert.deepEqual(result.objects[3].ancestors.map(object => object.name), ['Group', 'Nested']);
  assert.equal(result.traversal, 'group-preorder-v1');
  assert.equal(result.coverage_qualified, false);
});

test('enforces the object budget across group children before any export', async () => {
  const exported = [];
  const tree = treeFixture([shape('Group', {type: 'Group',
    children: Array.from({length: 32}, (_, index) => shape(String(index))),
  })], exported);
  await assert.rejects(TargetedDiagnosis.run(command, tree.office), /32 objects/);
  assert.deepEqual(exported, []);
});

test('refuses a child export if its ancestor changes even when the child stays unchanged', async () => {
  const exported = [];
  const tree = treeFixture([shape('Group', {type: 'Group', children: [shape('Arrow')]})], exported);
  let calls = 0;
  const result = await TargetedDiagnosis.run(command, async action => {
    if (++calls === 3) tree.shapes.items[0].name = 'Changed parent';
    return tree.office(action);
  });
  assert.deepEqual(exported, ['0']);
  assert.equal(result.objects[1].export.status, 'failed');
  assert.match(result.objects[1].export.message, /identity or geometry changed/);
});

test('refuses excessive group depth before rendering', async () => {
  const exported = [];
  let item = shape('Leaf');
  for (let index = 0; index < 18; index++) item = shape(String(index), {type: 'Group', children: [item]});
  const tree = treeFixture([item], exported);
  await assert.rejects(TargetedDiagnosis.run(command, tree.office), /16 group levels/);
  assert.deepEqual(exported, []);
});

test('preserves the combined encoded budget across roots and descendants', async () => {
  const exported = [];
  const image = 'a'.repeat(8 * 1024 * 1024);
  const tree = treeFixture([
    shape('Group', {type: 'Group', image,
      children: [shape('A', {image}), shape('B', {image}), shape('C', {image})],
    }),
    shape('After budget', {image}),
  ], exported);
  const result = await TargetedDiagnosis.run(command, tree.office);
  assert.deepEqual(exported, ['0', '0.0', '0.1', '0.2']);
  assert.equal(result.objects[4].export.status, 'not_attempted');
  assert.equal(result.objects[4].export.reason, 'diagnostic-encoded-byte-budget');
});
