const assert = require('node:assert/strict');
const test = require('node:test');
require('./targeted-diagnosis.js');

globalThis.Excel = {PictureFormat: {png: 'Png'}, GeometricShapeType: {rectangle: 'Rectangle'}};

function fixture(options = {}) {
  const events = [];
  const shape = (name, type, extras = {}) => ({
    name, type, left: 20, top: 20, width: 100, height: 50, rotation: 0,
    load() {}, getAsImage() { return {value: 'cG5n'}; }, ...extras,
  });
  const arrow = shape('Arrow', 'GeometricShape', {rotation: 270});
  const original = shape('Original group', 'Group', options.original);
  function collection(items) {
    return {items, load() {}, getItemAt(index) { return this.items[index]; },
      getItem(name) { return this.items.find(item => item.name === name); }};
  }
  original.group = {shapes: collection([arrow])};
  const shapes = collection([original]);
  shapes.addGeometricShape = () => {
    events.push('add-rectangle');
    const rectangle = shape('Padding', 'GeometricShape', {
      fill: {clear() { events.push('clear-fill'); }}, lineFormat: {},
      delete() { shapes.items = shapes.items.filter(item => item !== rectangle); events.push('delete-rectangle'); },
    });
    shapes.items.push(rectangle);
    return rectangle;
  };
  shapes.addGroup = ([group, rectangle]) => {
    assert.equal(rectangle.lineFormat.visible, false);
    assert.equal(group, original);
    events.push('group');
    const wrapper = shape('Wrapper', 'Group', {
      left: rectangle.left + (options.wrapperOffset || 0), top: rectangle.top, width: rectangle.width, height: rectangle.height,
      group: {shapes: collection([group, rectangle]), ungroup() {
        shapes.items = [group, rectangle]; events.push('ungroup');
      }},
      getAsImage() {
        events.push('export-wrapper');
        if (options.exportFails) throw new Error('Native padded export failure');
        return {value: options.image || 'cGFkZGVk'};
      },
    });
    shapes.items = [wrapper];
    if (options.mutate) arrow.left += 1;
    return wrapper;
  };
  const context = {workbook: {worksheets: {getItem() { return {shapes}; }}}, sync: async () => {}};
  return {events, original, arrow, shapes, office: action => action(context)};
}

const command = {kind: 'reference_objects', sheet: 'Sheet', diagnostic_images: true,
  diagnostic_padded_group: 'Original group'};

test('exports a padded group and removes the wrapper without changing original objects', async () => {
  const f = fixture();
  const result = await TargetedDiagnosis.run(command, f.office);
  assert.equal(result.coverage_qualified, false);
  assert.equal(result.padded_group.wrapper_removed, true);
  assert.deepEqual(result.padded_group.geometry, {left: 12, top: 12, width: 116, height: 66});
  assert.equal(result.padded_group.restored_objects.length, 2);
  assert.equal(result.padded_group.image_base64, 'cGFkZGVk');
  assert.deepEqual(f.shapes.items, [f.original]);
  assert.deepEqual(f.events, ['add-rectangle', 'clear-fill', 'group', 'export-wrapper', 'ungroup', 'delete-rectangle']);
});

test('rejects changed child geometry and still removes the diagnostic objects', async () => {
  const f = fixture({mutate: true});
  await assert.rejects(TargetedDiagnosis.run(command, f.office), /changed original shape/);
  assert.deepEqual(f.shapes.items, [f.original]);
  assert.ok(!f.events.includes('export-wrapper'));
});

test('removes diagnostic objects when the padded export fails', async () => {
  const f = fixture({exportFails: true});
  await assert.rejects(TargetedDiagnosis.run(command, f.office), /Native padded export failure/);
  assert.deepEqual(f.shapes.items, [f.original]);
});

test('rejects insufficient padding room and oversized frames before adding objects', async () => {
  for (const original of [{left: 7}, {width: 30000}]) {
    const f = fixture({original});
    await assert.rejects(TargetedDiagnosis.run(command, f.office), /geometry or object budget/);
    assert.deepEqual(f.events, []);
  }
});

test('rejects an oversized encoded supplement and cleans up', async () => {
  const f = fixture({image: 'a'.repeat(8 * 1024 * 1024 + 1)});
  await assert.rejects(TargetedDiagnosis.run(command, f.office), /encoded-byte budget/);
  assert.deepEqual(f.shapes.items, [f.original]);
});


test('frame rejection records expected and observed scalars without relaxing the guard', async () => {
  const f = fixture({wrapperOffset: 1});
  await assert.rejects(TargetedDiagnosis.run(command, f.office), error => {
    assert.match(error.message, /does not match padded frame/);
    const detail = JSON.parse(error.message.slice(error.message.indexOf('{')));
    assert.equal(detail.expected.left, 12);
    assert.equal(detail.observed.geometry.left, 13);
    return true;
  });
  assert.deepEqual(f.shapes.items, [f.original]);
  assert.ok(!f.events.includes('export-wrapper'));
});


test('fractional original geometry gets an outward whole-point frame with the full margin', async () => {
  const f = fixture({original: {left: 20.160629, top: 20.142834, width: 100.922834, height: 50.785669}});
  const result = await TargetedDiagnosis.run(command, f.office);
  assert.deepEqual(result.padded_group.requested_frame, {left: 12, top: 12, width: 118, height: 67});
  const geometry = result.padded_group.geometry;
  const original = result.padded_group.original_group.geometry;
  assert.ok(original.left - geometry.left >= 8);
  assert.ok(geometry.left + geometry.width - original.left - original.width >= 8);
  assert.ok(original.top - geometry.top >= 8);
  assert.ok(geometry.top + geometry.height - original.top - original.height >= 8);
  assert.deepEqual(f.shapes.items, [f.original]);
});
