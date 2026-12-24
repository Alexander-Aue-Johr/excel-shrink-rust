const test = require('node:test');
const assert = require('node:assert/strict');
require('./targeted-diagnosis.js');

async function runStateScenario(states, timeoutSeconds) {
  const previousExcel = globalThis.Excel;
  const previousNow = Date.now;
  const previousTimeout = globalThis.setTimeout;
  const actions = [];
  let now = 0;
  let queuedState;
  let saved = false;
  const application = {
    calculate(kind) { actions.push(['calculate', kind]); },
    load(property) {
      actions.push(['load', property]);
      queuedState = states.length > 1 ? states.shift() : states[0];
    }
  };
  const context = {
    workbook: {
      application,
      save(kind) { saved = true; actions.push(['save', kind]); }
    },
    async sync() {
      actions.push(['sync']);
      now += 100;
      if (queuedState !== undefined) application.calculationState = queuedState;
    }
  };
  try {
    globalThis.Excel = {
      CalculationType: {fullRebuild: 'FullRebuild'},
      CalculationState: {done: 'Done', pending: 'Pending', calculating: 'Calculating'},
      SaveBehavior: {save: 'Save'}
    };
    Date.now = () => now;
    globalThis.setTimeout = callback => { callback(); return 0; };
    try {
      const result = await globalThis.TargetedDiagnosis.run(
        {kind: 'recalculate', timeout_seconds: timeoutSeconds}, action => action(context)
      );
      return {result, actions, saved};
    } catch (error) {
      return {error, actions, saved};
    }
  } finally {
    globalThis.Excel = previousExcel;
    Date.now = previousNow;
    globalThis.setTimeout = previousTimeout;
  }
}

test('Done from the calculate batch is consumed only after calculate/load/sync', async () => {
  const actual = await runStateScenario(['Done'], 1);
  assert.equal(actual.error, undefined);
  assert.equal(actual.saved, true);
  assert.deepEqual(actual.actions, [
    ['calculate', 'FullRebuild'], ['load', 'calculationState'], ['sync'],
    ['save', 'Save'], ['sync']
  ]);
  assert.equal(actual.result.rebuild_completion.completion_basis, 'done_in_calculate_batch');
});

test('Pending from the calculate batch still requires a later observed Done', async () => {
  const actual = await runStateScenario(['Pending', 'Calculating', 'Done'], 1);
  assert.equal(actual.error, undefined);
  assert.equal(actual.saved, true);
  assert.equal(actual.result.rebuild_completion.state_from_dispatch, 'Pending');
  assert.equal(actual.result.rebuild_completion.done_observed_in_dispatch_batch, false);
  assert.equal(actual.result.rebuild_completion.completion_basis, 'done_after_poll');
  assert.equal(actual.actions.filter(action => action[0] === 'load').length, 3);
});

test('Persistent Pending and unknown states never produce a save or completion', async () => {
  for (const state of ['Pending', 'Calculating', 'Unknown']) {
    const actual = await runStateScenario([state], 1);
    assert.match(actual.error.message, /Targeted rebuild did not finish/);
    assert.equal(actual.saved, false);
    assert.equal(actual.result, undefined);
  }
});
