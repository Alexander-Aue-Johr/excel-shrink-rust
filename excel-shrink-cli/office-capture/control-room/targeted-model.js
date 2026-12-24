/** Project the original/transformed checklist without changing retained telemetry. */
export function checklistView(comparison) {
  const lanes = comparison.lanes.filter(lane => !['CP', 'CPR'].includes(lane.id));
  const inplace = comparison.execution_strategy === 'paired-inplace-rebuild-v1';
  const beforeWasUsed = lanes.some(lane => ['running', 'done', 'failed'].includes(lane.steps?.capture_before)
    || ['O', 'SD'].includes(lane.id) && lane.captures_done > 0);
  const columns = (comparison.columns || []).filter(column =>
    !['optimize', 'inspect_optimization'].includes(column.id)
      && !(column.id === 'capture_before' && inplace && !beforeWasUsed));
  const rebuiltIds = { O: 'OR', SD: 'SDR' };
  const consumed = new Set();
  const mergedRows = new Map();
  for (const lane of lanes) {
    const rebuilt = lanes.find(candidate => candidate.id === rebuiltIds[lane.id]);
    if (rebuilt && sharesProcessRow(lane, rebuilt, inplace)) {
      mergedRows.set(lane.id, mergeProcessRow(lane, rebuilt, columns));
      consumed.add(rebuilt.id);
    }
  }
  return {
    ...comparison,
    columns,
    lanes: lanes.filter(lane => !consumed.has(lane.id)).map(lane => mergedRows.get(lane.id) || lane),
  };
}

function sharesProcessRow(source, rebuilt, inplace) {
  if (source.pid && rebuilt.pid) {
    return source.pid === rebuilt.pid && Number.isFinite(source.process_started_at)
      && source.process_started_at === rebuilt.process_started_at;
  }
  // This strategy transfers the existing session. Its unused future lane has no process yet.
  return inplace && !rebuilt.pid && (rebuilt.lifecycle === 'not_started'
    || source.lifecycle === 'skipped' && rebuilt.lifecycle === 'skipped');
}

function mergeProcessRow(source, rebuilt, columns) {
  const latest = rebuilt.pid ? rebuilt : source;
  const steps = {};
  const stepDetails = {};
  for (const column of columns) {
    const phase = column.id;
    const sourceStatus = source.steps?.[phase] || 'pending';
    const rebuiltStatus = rebuilt.steps?.[phase] || 'pending';
    let statuses = [sourceStatus, rebuiltStatus];
    if (rebuilt.lifecycle === 'not_started' && ['discover', 'open', 'save', 'inspect_save'].includes(phase)) {
      statuses = [sourceStatus];
    } else if (['measure_heights', 'recalculate', 'capture_after', 'compare', 'close'].includes(phase)
      && !['running', 'done', 'failed'].includes(sourceStatus)) {
      statuses = [rebuiltStatus];
    }
    // Unfinished or failed applicable work must never become a completed checkbox.
    steps[phase] = ['failed', 'running', 'pending', 'done', 'skipped', 'unavailable']
      .find(status => statuses.includes(status)) || 'pending';
    stepDetails[phase] = [source, rebuilt].map(lane => {
      const status = lane.steps?.[phase] || 'pending';
      const reason = status === 'skipped' && lane.decision_note ? ` (${lane.decision_note})` : '';
      return `${lane.label || lane.id}: ${status}${reason}`;
    }).join('\n');
  }
  return { ...latest, id: source.id, label: source.label || source.id, steps, step_details: stepDetails };
}

/** A finished report alone cannot certify that its Excel processes exited. */
export function comparisonFinished(comparison) {
  return Number.isFinite(comparison.finished_at) && comparison.status !== 'running'
    && comparison.lanes.every(lane => !lane.pid || lane.lifecycle === 'closed' && lane.process_alive !== true);
}

/** Preserve the real event time; repeated snapshots never restart an afterglow. */
export function iconActivity(lane, kind, now = Date.now()) {
  if (kind === 'process') {
    return { level: lane.process_alive === true ? 1 : decay(lane.closed_at, now), pulse: false };
  }
  if (kind === 'excel') {
    if (lane.process_alive === false || lane.lifecycle === 'closed') return { level: decay(lane.closed_at, now), pulse: false };
    if (lane.lifecycle === 'opening') return { level: 1, pulse: true };
    if (lane.lifecycle === 'open') return { level: 1, pulse: false };
    return { level: decay(lane.closed_at, now), pulse: false };
  }
  if (Number.isFinite(lane.xml_started_at) && lane.xml_started_at <= now && lane.xml_finished_at == null) return { level: 1, pulse: false };
  return { level: decay(lane.xml_finished_at, now), pulse: false };
}

function decay(ended, now) {
  return Number.isFinite(ended) && ended <= now ? Math.exp(-(now - ended) / 6500) : 0;
}

/** Unknown and invalid capture totals stay indeterminate rather than becoming 100%. */
export function captureProgress(lane) {
  if (lane.lifecycle === 'skipped') {
    return { known: true, total: 0, done: 0, remaining: 0, text: lane.decision_note || 'State omitted with recorded proof' };
  }
  if (lane.capture_selection_complete === false) {
    return { known: false, text: 'Checking XML and capture requirements' };
  }
  const total = lane.captures_total;
  const done = lane.captures_done;
  if (!Number.isSafeInteger(total) || total < 0 || !Number.isSafeInteger(done) || done < 0 || done > total) {
    return { known: false, text: 'Candidate discovery in progress' };
  }
  if (total === 0 && lane.capture_selection_complete) {
    return { known: true, total, done, remaining: 0, text: 'No capture candidates found' };
  }
  const skipped = lane.skipped_zero_area_regions || 0;
  const skipText = skipped ? ` · ${skipped} skipped: no visible area` : '';
  return { known: true, total, done, remaining: total - done,
    text: `${done} / ${total} regions · ${total - done} remaining${skipText}` };
}

/** Only Office.js messages received by the resident host drive the heart trace. */
export function heartbeatRow(comparison, lane) {
  return {
    id: `targeted/${comparison.run_id}/${lane.id}/${lane.pid || 'pending'}/${lane.process_started_at || 0}`,
    runId: comparison.run_id,
    kind: 'Excel / Office.js', active: !comparisonFinished(comparison), alive: lane.process_alive,
    processStarted: lane.process_started_at,
    heartbeat: lane.addin_heartbeat_at,
    heartbeatCount: lane.addin_heartbeat_at == null ? undefined : lane.addin_heartbeat_count,
    heartbeatSource: 'Office.js heartbeat received by host · not calculation progress',
    state: lane.lifecycle,
    events: (lane.recent_captures || []).map(capture => ({
      kind: 'image_received', at: capture.at, sequence: capture.id,
      details: { sheet_name: capture.sheet, range: capture.range, capture_id: capture.id },
    })),
  };
}

/** Keep the latest server revision so a slow response cannot reverse a lifecycle. */
export function acceptComparison(current, incoming) {
  if (!incoming?.run_id || !Array.isArray(incoming.lanes)) return current;
  if (current && (incoming.revision ?? 0) < (current.revision ?? 0)) return current;
  return incoming;
}

/** A column is complete only when every applicable lane has completed it. */
export function phaseComplete(lanes, phase) {
  const statuses = lanes.filter(lane => lane.lifecycle !== 'unavailable')
    .map(lane => lane.steps?.[phase] || 'pending')
    .filter(status => status !== 'skipped' && status !== 'unavailable');
  return statuses.length > 0 && statuses.every(status => status === 'done');
}

/** Keep each resident process card stable as it advances to its rebuilt state. */
export function processCards(lanes, candidateLabel = 'Default') {
  const rebuiltIds = { O: 'OR', SD: 'SDR', CP: 'CPR' };
  const labels = { O: 'Original', SD: candidateLabel, CP: 'Check Performance' };
  return lanes.filter(lane => {
    if (['unavailable', 'skipped'].includes(lane.lifecycle)) return false;
    if (Object.values(rebuiltIds).includes(lane.id)) {
      return lane.pid && !lanes.some(source => rebuiltIds[source.id] === lane.id && source.pid === lane.pid);
    }
    return lane.pid || ['O', 'SD'].includes(lane.id);
  }).map(lane => {
    const rebuilt = lanes.find(candidate => candidate.id === rebuiltIds[lane.id]);
    if (rebuilt?.pid && rebuilt.pid === lane.pid) {
      return { ...rebuilt, id: lane.id, label: `${labels[lane.id]} · After rebuild` };
    }
    return rebuiltIds[lane.id] ? { ...lane, label: `${labels[lane.id]} · Before rebuild` } : lane;
  });
}

/** Application labels are a view of retained evidence; lane IDs and raw records stay intact. */
export function comparisonPresentation(comparison, candidateLabel) {
  if (!candidateLabel) return comparison;
  return {
    ...comparison,
    candidate_label: candidateLabel,
    lanes: comparison.lanes.map(lane => {
      if (lane.id === 'SD') return { ...lane, label: candidateLabel };
      if (lane.id === 'SDR') return { ...lane, label: `${candidateLabel} (rebuilt copy)` };
      return lane;
    }),
  };
}
