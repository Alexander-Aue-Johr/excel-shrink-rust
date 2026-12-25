const assert = require('node:assert/strict');
const test = require('node:test');
require('./capture-gridlines.js');
require('./targeted-diagnosis.js');

test('worksheet inventory preserves native visibility and includes formatting in very-hidden emptiness', async () => {
  let syncs = 0;
  let rangeReads = 0;
  const sheets = [
    {name: 'Visible', position: 0, visibility: 'Visible'},
    {name: 'Hidden', position: 1, visibility: 'Hidden'},
    {name: 'Empty', position: 2, visibility: 'VeryHidden', empty: true},
    {name: 'Formatted', position: 3, visibility: 'VeryHidden', empty: false},
  ].map(item => ({
    ...item,
    shapes: {getCount: () => ({value: item.name === 'Formatted' ? 1 : 0})},
    charts: {getCount: () => ({value: 0})},
    getUsedRangeOrNullObject(valuesOnly) {
      assert.equal(syncs, 1);
      assert.equal(valuesOnly, false);
      assert.equal(item.visibility, 'VeryHidden');
      rangeReads++;
      return {
        load: field => assert.equal(field, 'address'),
        get isNullObject() { assert.equal(syncs, 2); return item.empty; },
        get address() {
          assert.equal(syncs, 2);
          assert.equal(item.empty, false);
          return 'Formatted!A1';
        },
      };
    },
    getImage() { assert.fail('A property inventory must not render'); },
    activate() { assert.fail('A property inventory must not activate sheets'); },
  }));
  const context = {
    workbook: {
      name: 'one.xlsx',
      load: field => assert.equal(field, 'name'),
      worksheets: {
        items: sheets,
        load: fields => assert.equal(fields, 'items/name,items/position,items/visibility'),
      },
    },
    sync: async () => { syncs++; },
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'worksheet_inventory'}, action => action(context));
  assert.equal(syncs, 2);
  assert.equal(rangeReads, 2);
  assert.deepEqual(result, {
    version: 1, complete: true, collection: 'Excel.Workbook.worksheets',
    workbook_name: 'one.xlsx', count: 4,
    items: [
      {name: 'Visible', position: 0, visibility: 'Visible', used_range: null, drawing_objects: null},
      {name: 'Hidden', position: 1, visibility: 'Hidden', used_range: null, drawing_objects: null},
      {name: 'Empty', position: 2, visibility: 'VeryHidden',
        used_range: {includes_formatting: true, is_null: true, address: null},
        drawing_objects: {shapes: 0, charts: 0}},
      {name: 'Formatted', position: 3, visibility: 'VeryHidden',
        used_range: {includes_formatting: true, is_null: false, address: 'Formatted!A1'},
        drawing_objects: {shapes: 1, charts: 0}},
    ],
  });
});

test('worksheet inventory uses no second sync without very-hidden sheets and propagates failed reads', async () => {
  let syncs = 0;
  const context = {
    workbook: {name: 'one.xlsx', load() {}, worksheets: {
      items: [{name: 'Data', position: 0, visibility: 'Visible'}], load() {},
    }},
    sync: async () => { syncs++; },
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'worksheet_inventory'}, action => action(context));
  assert.equal(syncs, 1);
  assert.equal(result.items[0].used_range, null);
  context.sync = async () => { throw new Error('Native property read failed'); };
  await assert.rejects(globalThis.TargetedDiagnosis.run(
    {kind: 'worksheet_inventory'}, action => action(context)), /Native property read failed/);
});

test('reference object inventory reads pictures and charts together without rendering', async () => {
  let syncs = 0;
  const loads = [];
  const image = {id: '7', name: 'Logo', type: 'Image', rotation: 0, top: 1, left: 2, width: 30, height: 40};
  const chart = {name: 'Chart', top: 10, left: 20, width: 100, height: 80};
  const sheet = {
    shapes: {items: [image], load: fields => loads.push(fields)},
    charts: {items: [chart], load: fields => loads.push(fields)},
  };
  const context = {
    workbook: {worksheets: {getItem: name => {assert.equal(name, 'Data'); return sheet;}}},
    sync: async () => {syncs++;},
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'reference_objects', sheet: 'Data'}, action => action(context));
  assert.equal(syncs, 1);
  assert.equal(loads.length, 2);
  assert.equal(loads[0], 'items/id,items/name,items/type,items/top,items/left,items/width,items/height,items/rotation');
  assert.deepEqual(result.objects, [
    {shape_id: '7', name: 'Logo', kind: 'Image', rotation: 0, geometry: {top: 1, left: 2, width: 30, height: 40}},
    {name: 'Chart', kind: 'Chart', rotation: 0, geometry: {top: 10, left: 20, width: 100, height: 80}},
  ]);
});

test('reference object inventory retains native identifiers, rotations and signed offsets', async () => {
  const shape = {
    id: '53', name: 'Elbow Connector 52', type: 'Line', rotation: 90,
    top: -53.25, left: 1051.125, width: 21.75, height: 264.75,
  };
  const sheet = {shapes: {items: [shape], load() {}}, charts: {items: [], load() {}}};
  const context = {
    workbook: {worksheets: {getItem: () => sheet}}, sync: async () => {},
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'reference_objects', sheet: 'Heat Pump'}, action => action(context));
  assert.deepEqual(result.objects, [{
    shape_id: '53', name: 'Elbow Connector 52', kind: 'Line', rotation: 90,
    geometry: {top: -53.25, left: 1051.125, width: 21.75, height: 264.75},
  }]);
  context.sync = async () => { throw new Error('Native object property read failed'); };
  await assert.rejects(globalThis.TargetedDiagnosis.run(
    {kind: 'reference_objects', sheet: 'Heat Pump'}, action => action(context)),
    /Native object property read failed/);
});

test('chart inventory reads live geometry without rendering any images', async () => {
  let syncs = 0;
  const chart = {name: 'Chart 1', top: 10, left: 20, width: 400, height: 200,
    getImage() {assert.fail('Inventory must not render');}};
  const sheets = {items: [{name: 'Data', charts: {items: [chart], load(properties) {
    assert.equal(syncs, 1);
    assert.equal(properties, 'items/name,items/top,items/left,items/width,items/height');
  }}}], load() {assert.equal(syncs, 0);}};
  const context = {workbook: {worksheets: sheets}, sync: async () => {syncs++;}};
  const result = await globalThis.TargetedDiagnosis.run({kind: 'charts'}, action => action(context));
  assert.equal(syncs, 2);
  assert.deepEqual(result.charts, [{sheet: 'Data', name: 'Chart 1', index: 0,
    geometry: {top: 10, left: 20, width: 400, height: 200}}]);
});

test('multiple captures share two syncs and preserve zero-area observations and order', async () => {
  let syncs = 0;
  const reads = [];
  const context = {
    workbook: {worksheets: {getItem: () => ({getRange: address => ({
      top: 0, left: 0, width: 100, height: address === 'A2' ? 0 : 100,
      load() { assert.equal(syncs, 0); },
      getImage() {
        assert.equal(syncs, 1);
        reads.push(address);
        return {get value() {assert.equal(syncs, 2); return address;}};
      }
    })})}},
    sync: async () => { syncs++; }
  };
  const result = await globalThis.TargetedDiagnosis.run({kind: 'capture_many', sheet: 'Data',
    ranges: ['A1', 'A2', 'A3'].map(range => ({range}))}, action => action(context));
  assert.equal(syncs, 2);
  assert.deepEqual(reads, ['A1', 'A3']);
  assert.deepEqual(result.images.map(image => image.range), ['A1', 'A2', 'A3']);
  assert.equal(result.images[1].non_rendering, true);
  assert.equal(result.images[2].image_base64, 'A3');
});

test('oversized combined captures fail before queuing any images', async () => {
  const context = {workbook: {worksheets: {getItem: () => ({getRange: () => ({
    top: 0, left: 0, width: 2500, height: 2500, load() {},
    getImage() {assert.fail('Combined budget must be checked first');}
  })})}}, sync: async () => {}};
  await assert.rejects(globalThis.TargetedDiagnosis.run({kind: 'capture_many', sheet: 'Data',
    ranges: [{range:'A1:P128'}, {range:'A129:P256'}]}, action => action(context)), /combined pixel budget/);
});

test('explicit package budget permits multiple individually bounded large images', async () => {
  let images = 0;
  const context = {workbook: {worksheets: {getItem: () => ({getRange: () => ({
    top: 0, left: 0, width: 2500, height: 2500, load() {},
    getImage() {images++; return {value: 'image'};}
  })})}}, sync: async () => {}};
  const request = {kind: 'capture_many', sheet: 'Data', batch_megapixels: 64,
    ranges: [{range: 'A1'}, {range: 'A2'}]};
  await globalThis.TargetedDiagnosis.run(request, action => action(context));
  assert.equal(images, 2);
  for (const invalid of [0, 31, 257, 32.5, '64']) {
    await assert.rejects(globalThis.TargetedDiagnosis.run({...request, batch_megapixels: invalid},
      action => action(context)), /package budget/);
  }
});

test('geometry batches load every range before one synchronization', async () => {
  let synchronized = false;
  let synchronizations = 0;
  const loaded = [];
  const addresses = Array.from({length: 64}, (_, index) => `A${index + 1}:P${index + 1}`);
  const context = {
    workbook: {worksheets: {getItem: sheet => {
      assert.equal(sheet, 'Data');
      return {getRange: address => ({
        load(properties) {
          assert.equal(properties, 'top,left,width,height');
          assert.equal(synchronized, false);
          loaded.push(address);
        },
        get top() { assert.equal(synchronized, true); return 15; },
        left: 0, width: 300, height: 0
      })};
    }}},
    sync: async () => {
      assert.deepEqual(loaded, addresses);
      synchronizations++;
      synchronized = true;
    }
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'measure_batch', sheet: 'Data', ranges: addresses}, action => action(context));
  assert.equal(synchronizations, 1);
  assert.deepEqual(result.ranges.map(item => item.range), addresses);
  assert(result.ranges.every(item => item.height === 0 && item.top === 15));
});

test('invalid geometry batches never load ranges or synchronize', async () => {
  const context = {workbook: {worksheets: {getItem() {assert.fail('Invalid batch');}}},
    sync() {assert.fail('Invalid batch');}};
  for (const ranges of [[], [''], [null], Array(4097).fill('A1')]) {
    await assert.rejects(globalThis.TargetedDiagnosis.run(
      {kind: 'measure_batch', sheet: 'Data', ranges}, action => action(context)), /1\.\.4096/);
  }
});

test('reference view preparation settles the capture view without rendering or recalculating', async () => {
  const savedHide = globalThis.CaptureGridlines.hide;
  const calls = [];
  const worksheet = {getRange() {assert.fail('Preparation must not read or render a range');}};
  const context = {
    workbook: {worksheets: {getItem: name => {
      assert.equal(name, 'Cash Schedule');
      return worksheet;
    }}},
    sync: async () => {calls.push('sync');}
  };
  globalThis.CaptureGridlines.hide = async (receivedContext, receivedWorksheet) => {
    assert.equal(receivedContext, context);
    assert.equal(receivedWorksheet, worksheet);
    calls.push('capture-view');
    return {scope: 'all_windows', window_count: 1};
  };
  try {
    const result = await globalThis.TargetedDiagnosis.run(
      {kind: 'prepare_capture_view', sheet: 'Cash Schedule'}, action => action(context));
    assert.deepEqual(calls, ['capture-view', 'sync']);
    assert.equal(result.capture_view_prepared, true);
    assert.equal(result.gridlines.scope, 'all_windows');
  } finally {
    globalThis.CaptureGridlines.hide = savedHide;
  }
});

test('capture checks visible geometry before rendering', async () => {
  let synchronizations = 0;
  const range = {
    top: 10, left: 20, width: 300, height: 400,
    load() {},
    getImage() { return {value: 'encoded-image'}; }
  };
  const context = {
    workbook: {worksheets: {getItem: () => ({getRange: () => range})}},
    sync: async () => { synchronizations++; }
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'capture', sheet: 'Data', range: 'A1:P128'}, action => action(context));
  assert.equal(synchronizations, 2);
  assert.equal(result.image_base64, 'encoded-image');
  assert.deepEqual(result.geometry, {top: 10, left: 20, width: 300, height: 400});
});

test('a zero-height chart records geometry without calling the failing image API', async () => {
  const chart = {
    top: 350.25, left: 176.66, width: 1072.7, height: 0,
    load() {},
    getImage() { assert.fail('Zero-area charts have no image to export'); }
  };
  const context = {
    workbook: {worksheets: {getItem: () => ({charts: {getItem: () => chart}})}},
    sync: async () => {}
  };
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'capture_chart', sheet: 'Data', chart: 'Chart 11'}, action => action(context));
  assert.equal(result.non_rendering, true);
  assert.equal(result.reason, 'zero-area-chart');
  assert.equal(result.geometry.height, 0);
  assert.equal(result.image_base64, undefined);
});

test('a zero-height cell range is observed without exporting an image', async () => {
  const range = {top: 15, left: 0, width: 866.25, height: 0,
    load() {}, getImage() { assert.fail('Hidden ranges must not be exported'); }};
  const context = {workbook: {worksheets: {getItem: () => ({getRange: () => range})}},
    sync: async () => {}};
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'capture', sheet: 'Data', range: 'A129:P256'}, action => action(context));
  assert.equal(result.reason, 'zero-area-range');
  assert.equal(result.geometry.height, 0);
  assert.equal(result.image_base64, undefined);
});


test('capture measures its unpadded core without extra synchronization and disables gridlines', async () => {
  let synchronizations = 0;
  const core = {top:0,left:0,width:280,height:380,load() {}};
  const range = {top:0,left:0,width:300,height:400,load() {},
    getImage() { assert.equal(worksheet.showGridlines,false); return {value:'png'}; }};
  const worksheet = {showGridlines:true,getRange: address => address === 'A1:H6' ? core : range};
  const context = {workbook:{worksheets:{getItem:()=>worksheet}},
    sync:async()=>{synchronizations++;}};
  const result = await globalThis.TargetedDiagnosis.run({kind:'capture',sheet:'Deals',
    range:'A1:I7',comparison_core_range:'A1:H6'},action=>action(context));
  assert.equal(synchronizations,2);
  assert.deepEqual(result.geometry.comparison_core,{top:0,left:0,width:280,height:380});
});

test('rebuild telemetry distinguishes dispatch, calculation wait and saving', async () => {
  globalThis.Excel = {CalculationType: {fullRebuild: 'FullRebuild'},
    CalculationState: {done: 'Done'}, SaveBehavior: {save: 'Save'}};
  const stages = [];
  const context = {workbook: {
    application: {calculate() {}, load() {}, calculationState: 'Done'},
    save() {}
  }, sync: async () => {}};
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'recalculate'}, action => action(context), stage => stages.push(stage));
  assert.deepEqual(stages, ['rebuild_dispatch', 'rebuild_waiting_for_calculation',
    'saving_workbook', 'workbook_saved']);
  assert.equal(result.saved, true);
});

test('a blocked save does not publish completion', async () => {
  const stages = [];
  const context = {workbook: {save() {throw new Error('Save blocked');}}, sync: async () => {}};
  await assert.rejects(globalThis.TargetedDiagnosis.run(
    {kind: 'save'}, action => action(context), stage => stages.push(stage)), /Save blocked/);
  assert.deepEqual(stages, ['saving_workbook']);
});

test('rebuild records live iteration settings without changing them or adding a sync', async () => {
  const previousOffice = globalThis.Office;
  const previousExcel = globalThis.Excel;
  try {
    globalThis.Office = {context: {requirements: {
      isSetSupported: (api, version) => api === 'ExcelApi' && version === '1.9'
    }}};
    globalThis.Excel = {CalculationType: {fullRebuild: 'FullRebuild'},
      CalculationState: {done: 'Done'}, SaveBehavior: {save: 'Save'}};
    let syncs = 0;
    const calls = [];
    const iteration = Object.freeze({
      enabled: true, maxIteration: 250, maxChange: 0.00001,
      load: fields => calls.push(['iteration', fields]),
    });
    const context = {workbook: {
      application: {iterativeCalculation: iteration, calculationState: 'Done',
        calculate: type => calls.push(['calculate', type]), load() {}},
      save() {},
    }, sync: async () => { syncs++; }};
    const progress = [];
    const result = await globalThis.TargetedDiagnosis.run({kind: 'recalculate'},
      action => action(context), (stage, details) => progress.push({stage, details}));
    assert.deepEqual(calls, [['iteration', 'enabled,maxIteration,maxChange'],
      ['calculate', 'FullRebuild']]);
    assert.equal(syncs, 2);
    const expected = {supported: true, enabled: true, max_iteration: 250, max_change: 0.00001};
    assert.deepEqual(result.rebuild_completion.iteration_settings, expected);
    assert.deepEqual(progress.find(event => event.stage === 'rebuild_waiting_for_calculation')
      .details.iteration_settings, expected);
  } finally {
    globalThis.Office = previousOffice;
    globalThis.Excel = previousExcel;
  }
});

test('rebuild labels unavailable iteration telemetry without reading an unsupported API', async () => {
  const previousOffice = globalThis.Office;
  const previousExcel = globalThis.Excel;
  try {
    globalThis.Office = {context: {requirements: {isSetSupported: () => false}}};
    globalThis.Excel = {CalculationType: {fullRebuild: 'FullRebuild'},
      CalculationState: {done: 'Done'}, SaveBehavior: {save: 'Save'}};
    const context = {workbook: {
      application: {get iterativeCalculation() { assert.fail('Unsupported API accessed'); },
        calculate() {}, load() {}, calculationState: 'Done'}, save() {},
    }, sync: async () => {}};
    const result = await globalThis.TargetedDiagnosis.run({kind: 'recalculate'},
      action => action(context));
    assert.deepEqual(result.rebuild_completion.iteration_settings,
      {supported: false, required_api: 'ExcelApi 1.9'});
  } finally {
    globalThis.Office = previousOffice;
    globalThis.Excel = previousExcel;
  }
});

test('duplicate chart names retain distinct indices and export the requested object', async () => {
  const items = [0, 1].map(index => ({
    name: 'Chart 1', top: index * 200, left: 0, width: 100, height: 80,
    load() {}, getImage() { return {value: `image-${index}`}; }
  }));
  const charts = {
    items, load() {}, getItemAt: index => items[index],
    getItem() { assert.fail('Name lookup would select the first duplicate'); }
  };
  const sheet = {name: 'Summary', charts};
  const context = {
    workbook: {worksheets: {items: [sheet], load() {}, getItem: () => sheet}},
    sync: async () => {}
  };
  const inventory = await globalThis.TargetedDiagnosis.run(
    {kind: 'charts'}, action => action(context));
  assert.deepEqual(inventory.charts.map(chart => [chart.name, chart.index]),
    [['Chart 1', 0], ['Chart 1', 1]]);
  const result = await globalThis.TargetedDiagnosis.run(
    {kind: 'capture_chart', sheet: 'Summary', chart: 'Chart 1', chart_index: 1},
    action => action(context));
  assert.equal(result.image_base64, 'image-1');
  assert.equal(result.geometry.top, 200);
  await assert.rejects(globalThis.TargetedDiagnosis.run(
    {kind: 'capture_chart', sheet: 'Summary', chart: 'Renamed', chart_index: 1},
    action => action(context)), /order changed/);
  await assert.rejects(globalThis.TargetedDiagnosis.run(
    {kind: 'capture_chart', sheet: 'Summary', chart: 'Chart 1', chart_index: -1},
    action => action(context)), /Invalid chart collection index/);
});


test('linked-workbook deadline counts continuous Pending time and leaves active calculation alone', async () => {
  const originalNow = Date.now;
  const originalTimeout = globalThis.setTimeout;
  const originalExcel = globalThis.Excel;
  try {
    globalThis.Excel = {
      CalculationType: {fullRebuild: 'FullRebuild'},
      CalculationState: {done: 'Done', pending: 'Pending', calculating: 'Calculating'},
      SaveBehavior: {save: 'Save'}
    };
    globalThis.setTimeout = callback => { callback(); return 0; };
    const cases = [
      {name: 'blocked links', links: 2, states: ['Pending'], rejected: true},
      {name: 'active calculation', links: 2, states: [...Array(40).fill('Calculating'), 'Done']},
      {name: 'pending interval resets', links: 2, states: [...Array(20).fill('Pending'), 'Calculating', ...Array(20).fill('Pending'), 'Done']},
      {name: 'no external-link evidence', links: 0, states: [...Array(40).fill('Pending'), 'Done']},
      {name: 'Office.js blocked by opening', links: 2, interval: 10000, states: ['Pending', 'Pending', 'Pending', 'Done']}
    ];
    for (const scenario of cases) {
      let now = 0;
      let saved = false;
      const states = [...scenario.states];
      let state = states[0];
      Date.now = () => now;
      const application = {
        calculate() {},
        load() { state = states.shift() || state; this.calculationState = state; }
      };
      const context = {
        workbook: {application, save() { saved = true; }},
        sync: async () => { now += scenario.interval || 500; }
      };
      const operation = globalThis.TargetedDiagnosis.run({kind: 'recalculate',
        external_link_parts: scenario.links, linked_pending_timeout_ms: 15000},
        action => action(context));
      if (scenario.rejected) {
        await assert.rejects(operation, error => error.code === 'RebuildPendingExternalLinks', scenario.name);
        assert.equal(saved, false);
      } else {
        assert.equal((await operation).saved, true, scenario.name);
        assert.equal(saved, true);
      }
    }
  } finally {
    Date.now = originalNow;
    globalThis.setTimeout = originalTimeout;
    globalThis.Excel = originalExcel;
  }
});


test('calculation diagnostics retain state transitions and bounded periodic sync observations', async () => {
  const originalNow = Date.now;
  const originalTimeout = globalThis.setTimeout;
  const originalExcel = globalThis.Excel;
  try {
    globalThis.Excel = {
      CalculationType: {fullRebuild: 'FullRebuild'},
      CalculationState: {done: 'Done', pending: 'Pending', calculating: 'Calculating'},
      SaveBehavior: {save: 'Save'}
    };
    globalThis.setTimeout = callback => { callback(); return 0; };
    let now = 0;
    let observations = 0;
    let saved = false;
    Date.now = () => now;
    const events = [];
    const application = {
      calculate() {},
      load() {
        observations++;
        this.calculationState = observations < 30 ? 'Calculating' : 'Pending';
      }
    };
    const context = {
      workbook: {application, save() { saved = true; }},
      sync: async () => { now += observations === 35 ? 10000 : 100; }
    };
    await assert.rejects(globalThis.TargetedDiagnosis.run(
      {kind: 'recalculate', timeout_seconds: 120}, action => action(context),
      (stage, facts) => { if (facts) events.push({stage, ...facts}); }
    ), /Targeted rebuild did not finish/);
    assert.equal(saved, false);
    assert.equal(events[0].calculation_state, 'Calculating');
    assert.equal(events[1].calculation_state, 'Pending');
    assert.equal(events[1].observation_count, 30);
    assert.equal(events.at(-1).calculation_state, 'Pending');
    assert.equal(events.at(-1).max_sync_ms, 10000);
    assert.ok(events.length < 30, 'Periodic observations must not emit on every polling iteration');
    assert.ok(observations > 1000);
    assert.ok(events.every(event => event.calculation_elapsed_ms >= 0));
  } finally {
    Date.now = originalNow;
    globalThis.setTimeout = originalTimeout;
    globalThis.Excel = originalExcel;
  }
});

test('rebuild honors short work budgets and rejects invalid budgets before calling Excel', async () => {
  const originalNow = Date.now;
  const originalTimeout = globalThis.setTimeout;
  const originalExcel = globalThis.Excel;
  let now = 0;
  let calculations = 0;
  let observations = 0;
  let saved = false;
  try {
    Date.now = () => now;
    globalThis.setTimeout = callback => { callback(); return 0; };
    globalThis.Excel = {
      CalculationType: {fullRebuild: 'FullRebuild'},
      CalculationState: {done: 'Done', pending: 'Pending'},
      SaveBehavior: {save: 'Save'}
    };
    const application = {
      calculate() { calculations++; },
      load() { observations++; this.calculationState = 'Pending'; }
    };
    const context = {
      workbook: {application, save() { saved = true; }},
      sync: async () => { now += 100; }
    };
    await assert.rejects(globalThis.TargetedDiagnosis.run(
      {kind: 'recalculate', timeout_seconds: 1}, action => action(context)
    ), /Targeted rebuild did not finish/);
    assert.equal(calculations, 1);
    assert.ok(observations <= 11, 'A one-second budget must not become two minutes');
    assert.equal(saved, false);

    for (const timeout of [0, -1, NaN, Infinity]) {
      await assert.rejects(globalThis.TargetedDiagnosis.run(
        {kind: 'recalculate', timeout_seconds: timeout}, action => action(context)
      ), /Invalid rebuild timeout/);
    }
    assert.equal(calculations, 1, 'Invalid work budgets must not trigger calculation');
  } finally {
    Date.now = originalNow;
    globalThis.setTimeout = originalTimeout;
    globalThis.Excel = originalExcel;
  }
});
