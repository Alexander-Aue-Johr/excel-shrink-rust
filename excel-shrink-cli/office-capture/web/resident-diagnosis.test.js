const assert = require('node:assert/strict');
const test = require('node:test');
const diagnosis = require('./resident-diagnosis.js');

function invalidPngError(status = 400) {
  return Object.assign(new Error('INVALID_CAPTURE_PNG: Truncated PNG chunk.'), {status});
}

test('a malformed batch image retries only its own range and keeps prior receipts', async () => {
  const geometry = {top: 0, left: 0, width: 10, height: 20};
  const requests = [];
  globalThis.TargetedDiagnosis = {run: async request => {
    requests.push(request);
    if (request.kind === 'capture_many') {
      return {images: [
        {range: 'A1', image_base64: 'first', geometry},
        {range: 'B1:C2', image_base64: 'bad', geometry},
      ]};
    }
    assert.equal(request.kind, 'capture');
    assert.equal(request.range, 'B1:C2');
    assert.equal(request.comparison_core_range, 'B1:B2');
    assert.equal(request.sheet, 'Data');
    assert.equal(request.ranges, undefined);
    return {image_base64: 'recovered', geometry};
  }};
  globalThis.ResidentCapture = {encoded: async value => ({bytes: new TextEncoder().encode(value)})};
  const uploads = [];
  const result = await diagnosis.run({id: 'batch', operation: 'targeted', request: {
    kind: 'capture_many', sheet: 'Data', ranges: [
      {range: 'A1'}, {range: 'B1:C2', comparison_core_range: 'B1:B2'},
    ],
  }}, {transport: {diagnosisImage: async (id, bytes, index) => {
    const text = new TextDecoder().decode(bytes);
    uploads.push({index, text});
    if (text === 'bad') throw invalidPngError();
    return {image_path: `owned/${index}-${text}.image`};
  }}});
  assert.equal(requests.length, 2);
  assert.deepEqual(uploads.map(item => item.index), [0, 1, 1]);
  assert.equal(result.images[0].image_path, 'owned/0-first.image');
  assert.equal(result.images[1].image_path, 'owned/1-recovered.image');
  assert.equal(result.images[1].capture_retry_count, 1);
  assert(result.images.every(image => image.image_base64 === undefined));
});

test('persistently malformed captures stop after three attempts without a success receipt', async () => {
  let captures = 0;
  let uploads = 0;
  globalThis.TargetedDiagnosis = {run: async () => {
    captures++;
    return {image_base64: 'bad', geometry: {top: 0, left: 0, width: 10, height: 20}};
  }};
  globalThis.ResidentCapture = {encoded: async () => ({bytes: new Uint8Array([1])})};
  const result = await diagnosis.run({id: 'one', operation: 'targeted', request: {kind: 'capture'}}, {
    transport: {diagnosisImage: async () => { uploads++; throw invalidPngError(); }},
  });
  assert.equal(captures, 3);
  assert.equal(uploads, 3);
  assert.match(result.diagnostic_error.message, /INVALID_CAPTURE_PNG/);
  assert.equal(result.image_path, undefined);
});

test('a recapture cannot silently replace the requested geometry', async () => {
  let captures = 0;
  let uploads = 0;
  globalThis.TargetedDiagnosis = {run: async () => ({
    image_base64: 'bad', geometry: {top: 0, left: 0, width: 10, height: ++captures},
  })};
  globalThis.ResidentCapture = {encoded: async () => ({bytes: new Uint8Array([1])})};
  const result = await diagnosis.run({id: 'one', operation: 'targeted', request: {kind: 'capture'}}, {
    transport: {diagnosisImage: async () => { uploads++; throw invalidPngError(); }},
  });
  assert.equal(captures, 2);
  assert.equal(uploads, 1);
  assert.match(result.diagnostic_error.message, /changed geometry/);
  assert.equal(result.image_path, undefined);
});

test('unrelated upload errors and immutable-publication conflicts do not recapture', async () => {
  for (const error of [Object.assign(new Error('Bad request'), {status: 400}), invalidPngError(409), invalidPngError(500)]) {
    let captures = 0;
    globalThis.TargetedDiagnosis = {run: async () => { captures++; return {image_base64: 'bad'}; }};
    globalThis.ResidentCapture = {encoded: async () => ({bytes: new Uint8Array([1])})};
    const result = await diagnosis.run({id: 'one', operation: 'targeted', request: {kind: 'capture'}}, {
      transport: {diagnosisImage: async () => { throw error; }},
    });
    assert.equal(captures, 1);
    assert.equal(result.diagnostic_error.message, error.message);
  }
});

test('capture packages upload distinct indexed receipts and omit zero-area images', async () => {
  globalThis.TargetedDiagnosis = {run: async () => ({images: [
    {range:'A1', image_base64:'YWJj'},
    {range:'A2', non_rendering:true, geometry:{height:0}},
    {range:'A3', image_base64:'YWJj'}
  ]})};
  globalThis.ResidentCapture = {encoded: async () => ({bytes:new Uint8Array([97,98,99])})};
  const uploaded = [];
  const result = await diagnosis.run({id:'batch',operation:'targeted',request:{kind:'capture_many'}}, {
    transport:{diagnosisImage:async (id, bytes, index) => {
      uploaded.push(index);
      return {image_path:`owned/${id}-${index}.image`};
    }}
  });
  assert.deepEqual(uploaded, [0,2]);
  assert(result.images.every(image => image.image_base64 === undefined));
  assert.equal(result.images[2].image_path, 'owned/batch-2.image');
});

test('a partial package upload cannot publish a successful image package', async () => {
  globalThis.TargetedDiagnosis = {run: async () => ({images:[
    {range:'A1',image_base64:'YWJj'},{range:'A2',image_base64:'YWJj'}
  ]})};
  globalThis.ResidentCapture = {encoded: async () => ({bytes:new Uint8Array([1])})};
  const result = await diagnosis.run({id:'batch',operation:'targeted',request:{kind:'capture_many'}}, {
    transport:{diagnosisImage:async (id, bytes, index) => {
      if (index === 1) throw new Error('Second upload failed');
      return {image_path:'owned/first.image'};
    }}
  });
  assert.match(result.diagnostic_error.message, /Second upload failed/);
  assert.equal(result.images, undefined);
});

test('targeted captures upload binary bytes and publish only the receipt', async () => {
  globalThis.TargetedDiagnosis = {run: async () => ({image_base64: 'YWJj', geometry: {width: 10}})};
  globalThis.ResidentCapture = {encoded: async (base64, hash) => {
    assert.equal(hash, false);
    return {bytes: new Uint8Array(Buffer.from(base64, 'base64'))};
  }};
  const result = await diagnosis.run({id: 'capture-1', operation: 'targeted', request: {kind: 'capture'}}, {
    transport: {diagnosisImage: async (id, bytes) => {
      assert.equal(id, 'capture-1');
      assert.deepEqual([...bytes], [97, 98, 99]);
      return {image_path: 'owned/session/capture-1.image', sha256: 'receipt'};
    }}
  });
  assert.equal(result.image_base64, undefined);
  assert.equal(result.image_path, 'owned/session/capture-1.image');
  assert.deepEqual(result.geometry, {width: 10});
});

test('a failed upload cannot publish successful capture evidence', async () => {
  globalThis.TargetedDiagnosis = {run: async () => ({image_base64: 'YWJj'})};
  const result = await diagnosis.run({id: 'capture-2', operation: 'targeted', request: {kind: 'capture'}}, {
    transport: {diagnosisImage: async () => {throw new Error('Upload failed');}}
  });
  assert.match(result.diagnostic_error.message, /Upload failed/);
  assert.equal(result.image_path, undefined);
});

test('zero-area chart observations do not upload invented pixels', async () => {
  globalThis.TargetedDiagnosis = {run: async () => ({non_rendering: true, reason: 'zero-area-chart'})};
  const result = await diagnosis.run({id: 'capture-3', operation: 'targeted', request: {kind: 'capture_chart'}}, {});
  assert.equal(result.non_rendering, true);
  assert.equal(result.image_path, undefined);
});
