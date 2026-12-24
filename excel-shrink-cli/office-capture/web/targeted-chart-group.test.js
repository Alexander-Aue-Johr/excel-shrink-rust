const assert = require('node:assert/strict');
const test = require('node:test');
require('./targeted-diagnosis.js');
globalThis.Excel = {PictureFormat: {png: 'PNG'}};

function fixture() {
  const descriptor = {
    version: 1, chart_name: 'Chart 5', native_pid: 123, native_started_ms: 1700000000000,
    chain: [
      {name: 'Chart 5', id: 6, type: 3, child: -1, visible: -1,
        top: 916.8, left: 0, width: 405.5, height: 257.8, rotation: 0},
      {name: 'Group 4', id: 5, type: 6, child: 0, visible: -1,
        top: 900.7, left: 0, width: 405.5, height: 274, rotation: 0},
    ],
  };
  let renders = 0;
  let syncs = 0;
  const shape = {
    name: 'Group 4', type: 'Group', top: 900.70002, left: 0, width: 405.5, height: 274, rotation: 0,
    load() {},
    getAsImage(format) {
      assert.equal(format, 'PNG');
      assert.equal(syncs, 1);
      renders++;
      return {get value() { assert.equal(syncs, 2); return 'image-payload'; }};
    },
  };
  const context = {
    workbook: {worksheets: {getItem(sheet) {
      assert.equal(sheet, 'Data');
      return {shapes: {getItem(name) { assert.equal(name, 'Group 4'); return shape; }}};
    }}},
    async sync() { syncs++; },
  };
  const command = {kind: 'capture_chart', chart: 'Chart 5', sheet: 'Data', group_capture: descriptor};
  return {command, descriptor, shape, office: action => action(context), renders: () => renders};
}

test('parent-group capture records the complete native chain and live image frame', async () => {
  const f = fixture();
  const result = await TargetedDiagnosis.run(f.command, f.office);
  assert.equal(f.renders(), 1);
  assert.equal(result.image_base64, 'image-payload');
  assert.equal(result.geometry.export_method, 'officejs-parent-group-v1');
  assert.deepEqual(result.geometry.group_capture.native_chain, f.descriptor.chain);
  assert.equal(result.geometry.top, f.shape.top);
  assert.equal(result.geometry.group_capture.observed_root.name, 'Group 4');
});

for (const [name, mutate] of [
  ['wrong chart', f => { f.descriptor.chart_name = 'Other'; }],
  ['unknown version', f => { f.descriptor.version = 2; }],
  ['boolean pid', f => { f.descriptor.native_pid = true; }],
  ['duplicate ids', f => { f.descriptor.chain[1].id = 6; }],
  ['hidden child', f => { f.descriptor.chain[0].visible = 0; }],
  ['boolean visibility', f => { f.descriptor.chain[1].visible = true; }],
  ['unfinished ancestry', f => { f.descriptor.chain[1].child = -1; }],
  ['rotated group', f => { f.descriptor.chain[1].rotation = 1; }],
  ['nonfinite geometry', f => { f.descriptor.chain[1].top = Infinity; }],
  ['oversized group', f => { f.descriptor.chain[1].width = 40000; }],
  ['different live type', f => { f.shape.type = 'Chart'; }],
  ['different live geometry', f => { f.shape.top += 0.1; }],
]) {
  test(`reject ${name} before rendering`, async () => {
    const f = fixture();
    mutate(f);
    await assert.rejects(TargetedDiagnosis.run(f.command, f.office));
    assert.equal(f.renders(), 0);
  });
}
