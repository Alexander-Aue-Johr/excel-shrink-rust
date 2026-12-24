import assert from 'node:assert/strict';
import { checklistView } from '../targeted-model.js';

const phases = ['discover', 'open', 'save', 'inspect_save', 'optimize', 'inspect_optimization',
  'measure_heights', 'capture_before', 'recalculate', 'capture_after', 'compare', 'close'];
const inputSteps = Object.fromEntries(phases.map(phase => [phase,
  ['discover', 'open', 'save', 'inspect_save'].includes(phase) ? 'done' : 'skipped']));
inputSteps.close = 'pending';
const rebuiltSteps = Object.fromEntries(phases.map(phase => [phase,
  ['discover', 'measure_heights', 'recalculate', 'capture_after', 'compare', 'close'].includes(phase)
    ? 'done' : 'skipped']));

function fixture() {
  return {
    execution_strategy: 'paired-inplace-rebuild-v1',
    columns: phases.map(id => ({ id })),
    lanes: [
      { id: 'O', label: 'Original', pid: 10, process_started_at: 100, lifecycle: 'closed', steps: { ...inputSteps } },
      { id: 'SD', label: 'Transformed', pid: 20, process_started_at: 200, lifecycle: 'closed', steps: { ...inputSteps } },
      { id: 'CP', label: 'Check Performance', lifecycle: 'unavailable' },
      { id: 'OR', label: 'Original rebuilt', pid: 10, process_started_at: 100, lifecycle: 'closed', steps: { ...rebuiltSteps } },
      { id: 'SDR', label: 'Transformed rebuilt', pid: 20, process_started_at: 200, lifecycle: 'closed', steps: { ...rebuiltSteps } },
      { id: 'CPR', label: 'Check Performance rebuilt', lifecycle: 'unavailable' },
    ],
  };
}

const source = fixture();
const before = JSON.stringify(source);
const view = checklistView(source);
assert.deepEqual(view.lanes.map(lane => lane.id), ['O', 'SD']);
assert.equal(view.columns.length, 9);
assert.equal(view.columns.some(column => column.id === 'capture_before'), false);
assert.equal(JSON.stringify(source), before, 'Projection must preserve original evidence');
for (const row of view.lanes) {
  for (const column of view.columns) assert.equal(row.steps[column.id], 'done');
}
assert.match(view.lanes[0].step_details.open, /Original: done/);
assert.match(view.lanes[0].step_details.open, /Original rebuilt: skipped/);

const running = fixture();
running.lanes[3].steps.recalculate = 'running';
assert.equal(checklistView(running).lanes[0].steps.recalculate, 'running');
running.lanes[3].steps.capture_after = 'pending';
assert.equal(checklistView(running).lanes[0].steps.capture_after, 'pending');
running.lanes[0].steps.recalculate = 'failed';
assert.equal(checklistView(running).lanes[0].steps.recalculate, 'failed');

for (const change of [{ pid: 30 }, { process_started_at: 101 }, { process_started_at: undefined }]) {
  const separate = fixture();
  Object.assign(separate.lanes[3], change);
  assert.equal(checklistView(separate).lanes.length, 3, 'Separate or unconfirmed processes keep separate rows');
}
const startup = fixture();
startup.lanes[0].lifecycle = 'opening';
startup.lanes[0].steps.open = 'running';
Object.assign(startup.lanes[3], { pid: null, process_started_at: null, lifecycle: 'not_started',
  steps: Object.fromEntries(phases.map(phase => [phase, 'pending'])) });
assert.equal(checklistView(startup).lanes.length, 2);
assert.equal(checklistView(startup).lanes[0].steps.open, 'running');
assert.equal(checklistView(startup).lanes[0].steps.save, 'done');
assert.equal(checklistView(startup).lanes[0].steps.capture_after, 'pending');

for (const status of ['running', 'done', 'failed']) {
  const captures = fixture();
  captures.lanes[0].steps.capture_before = status;
  assert.equal(checklistView(captures).columns.some(column => column.id === 'capture_before'), true);
}
const historical = fixture();
historical.execution_strategy = 'historical-strategy';
assert.equal(checklistView(historical).columns.some(column => column.id === 'capture_before'), true);
const reordered = fixture();
reordered.lanes.reverse();
assert.deepEqual(checklistView(reordered).lanes.map(lane => lane.id).sort(), ['O', 'SD']);
console.log('PASS process-row identity, phase aggregation, pending/failure preservation and capture-before history');
