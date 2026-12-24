import { processTimings, seconds, xmlAuditDurationText, xmlAuditTimings } from './process-metrics-model.js';

const node = (tag, className = '', text) => {
  const element = document.createElement(tag);
  element.className = className;
  if (text != null) element.textContent = text;
  return element;
};

/** Retain details nodes while live clocks update; opening a section never resets it. */
export function createProcessMetrics() {
  const root = node('div', 'process-metrics');
  const details = node('details', 'process-timings');
  const summary = node('summary', '', 'Timings');
  const explanation = node('p', 'process-metrics-note', 'Wall times may overlap. Upload includes PNG byte preparation. Missing timings were not recorded by that runner.');
  const rows = node('div', 'process-timing-rows');
  const entries = new Map();
  details.append(summary, explanation, rows);
  root.append(details);
  return {
    element: root,
    update(comparison, lane) {
      const timings = processTimings(comparison, lane.id);
      const labels = new Map((comparison.columns || []).map(column => [column.id, column.label]));
      const values = timings.phases.map(phase => ({
        key: `phase/${phase.id}`, label: labels.get(phase.id) || phase.id,
        text: `${seconds(phase.elapsed_ms)}${phase.running ? ' · running' : ''}`,
      }));
      for (const operation of timings.operations) {
        values.push({
          key: `operation/${operation.lane}/${operation.sheet}/${operation.operation}`,
          label: `${operation.sheet || 'Workbook'} · ${operation.operation.replaceAll('_', ' ')}`,
          text: `${seconds(operation.elapsed_ms)} · ${operation.calls} calls${operation.running ? ' · running' : ''}`
            + ` · geometry ${seconds(operation.geometry_ms)} · render ${seconds(operation.render_ms)}`
            + ` · upload ${seconds(operation.upload_ms)}`,
        });
      }
      const elapsed = kind => timings.operations.filter(item => item.operation === kind)
        .reduce((total, item) => total + item.elapsed_ms, 0);
      const audits = xmlAuditTimings(comparison);
      for (const [index, audit] of audits.entries()) {
        const duration = audit.timings_ms;
        values.push({
          key: `xml-audit/${index}`,
          label: `Shared XML audit · ${audit.label}`,
          text: `${seconds(duration.total)} · ${audit.change_count.toLocaleString()} changes`
            + xmlAuditDurationText(duration),
        });
      }
      summary.textContent = timings.operations.length
        ? `Timings · geometry ${seconds(elapsed('measure_batch'))} · captures ${seconds(elapsed('capture_many'))}`
        : 'Timings · awaiting operation measurements';
      if (audits.length) {
        summary.textContent += ` · shared XML ${seconds(audits.reduce((total, audit) => total + audit.timings_ms.total, 0))}`;
      }
      const keys = new Set(values.map(item => item.key));
      for (const [key, row] of entries) if (!keys.has(key)) { row.remove(); entries.delete(key); }
      for (const item of values) {
        let row = entries.get(item.key);
        if (!row) {
          row = node('p', 'process-timing-row');
          row.append(node('span'), node('span'));
          entries.set(item.key, row);
          rows.append(row);
        }
        row.children[0].textContent = item.label;
        row.children[1].textContent = item.text;
      }
    },
  };
}
