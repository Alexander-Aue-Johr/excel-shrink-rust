import { processFamily } from './process-metrics-model.js';

function measurement(comparison, family, property) {
  for (const lane of comparison.lanes || []) {
    const value = lane.measurements?.[property];
    if (processFamily(family).includes(lane.id) && Number.isFinite(value) && value >= 0) return value;
  }
  return null;
}

export function openingComparison(comparison, property) {
  const values = ['O', 'SD'].map(family => measurement(comparison, family, property));
  const [original, transformed] = values;
  let tone = 'unknown';
  let difference = 'Awaiting both measurements';
  if (original !== null && transformed !== null) {
    if (original === transformed) {
      tone = 'equal';
      difference = '= Same';
    } else {
      const improvement = transformed < original;
      const fraction = original > 0 ? (transformed - original) / original : null;
      const strong = fraction === null || Math.abs(fraction) >= 0.2;
      tone = `${improvement ? 'lower' : 'higher'}${strong ? '-strong' : ''}`;
      const absolute = Math.abs(transformed - original);
      const amount = property === 'startup_memory_working_set_bytes'
        ? `${(absolute / 1048576).toFixed(1)} MiB` : `${absolute.toFixed(2)} s`;
      difference = `${improvement ? '↓' : '↑'} ${amount}`;
      if (fraction !== null) difference += ` · ${improvement ? '−' : '+'}${Math.abs(fraction * 100).toFixed(1)}%`;
    }
  }
  return { values, tone, difference };
}

function node(tag, className, text) {
  const element = document.createElement(tag);
  element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

function createChart(label, property, vertical, format) {
  const element = node('section', 'opening-chart');
  const heading = node('header', 'opening-chart-heading');
  const delta = node('span', 'opening-chart-delta');
  const plot = node('div', `opening-chart-plot ${vertical ? 'is-vertical' : 'is-horizontal'}`);
  const baseline = node('span', 'opening-chart-baseline', '0');
  const pending = node('span', 'opening-chart-pending', 'Awaiting measurement');
  const legend = node('div', 'opening-chart-key');
  heading.append(node('strong', '', label), delta);
  element.append(heading, plot, baseline, pending);
  if (vertical) element.append(legend);
  let signature;
  return {
    element,
    update(comparison) {
      const data = openingComparison(comparison, property);
      const labels = ['Original', comparison.candidate_label || 'Transformed'];
      const next = JSON.stringify([data, labels]);
      if (next === signature) return;
      signature = next;
      element.dataset.tone = data.tone;
      delta.textContent = data.difference;
      const maximum = Math.max(...data.values.filter(value => value !== null), 0);
      const rows = [];
      const keys = [];
      data.values.forEach((value, index) => {
        if (value === null) return;
        const row = node('div', 'opening-chart-row');
        row.dataset.series = index === 0 ? 'original' : 'transformed';
        row.title = `${labels[index]} · ${format(value)}`;
        const track = node('div', 'opening-chart-track');
        const bar = node('div', 'opening-chart-bar');
        const percentage = `${maximum > 0 ? value / maximum * 100 : 0}%`;
        bar.style[vertical ? 'height' : 'width'] = percentage;
        if (vertical) row.style.setProperty('--opening-bar-height', percentage);
        track.append(bar);
        const shortLabel = index === 0 ? 'O' : 'T';
        row.append(node('span', 'opening-chart-label', vertical ? shortLabel : labels[index]), track,
          node('span', 'opening-chart-value', vertical ? String(Math.round(value / 1048576)) : format(value)));
        if (vertical) keys.push(node('span', '', `${shortLabel} ${labels[index]}`));
        rows.push(row);
      });
      plot.replaceChildren(...rows);
      legend.replaceChildren(...keys);
      pending.hidden = rows.length > 0;
    },
  };
}

/** One shared launch comparison. A missing observation never becomes a zero bar. */
export function createOpeningComparison({ plotHeight = 48 } = {}) {
  const element = node('div', 'opening-comparison');
  element.style.setProperty('--opening-plot-height', `${plotHeight}px`);
  const charts = [
    createChart('Opening · seconds', 'startup_seconds', false, value => `${value.toFixed(2)} s`),
    createChart('Start RAM · MiB', 'startup_memory_working_set_bytes', true, value => `${(value / 1048576).toFixed(1)} MiB`),
  ];
  const note = node('p', 'opening-comparison-note', 'Launch → add-in ready · Excel working set at readiness');
  element.append(...charts.map(chart => chart.element), note);
  return { element, update(comparison) { charts.forEach(chart => chart.update(comparison)); } };
}
