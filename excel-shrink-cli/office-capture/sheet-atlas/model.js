// Static report transport and retained capture coordinates.
export const atlasRoot = new URL('../', import.meta.url);
const details = new Map();
const images = new Map();
const REPORT_JSON_LIMIT_BYTES = 128 * 1024 * 1024;
const CATALOG_JSON_LIMIT_BYTES = 256 * 1024 * 1024;

export function catalogCollections(catalog) {
  const corpora = [...new Set(catalog.books.map(book => book.corpus))];
  const collections = corpora.map(corpus => ({
    value: corpus,
    label: corpus,
    books: catalog.books.filter(book => book.corpus === corpus),
    missing: [],
  }));
  for (const cohort of catalog.cohorts || []) {
    if (typeof cohort.id !== 'string' || !cohort.id.trim()
      || typeof cohort.label !== 'string' || !cohort.label.trim()
      || !Array.isArray(cohort.members)) {
      throw new Error('Atlas cohort requires an id, label and member identities.');
    }
    const value = `cohort/${cohort.id}`;
    if (collections.some(collection => collection.value === value)) {
      throw new Error('Atlas collection identifiers must be unique.');
    }
    const keys = cohort.members.map(member => {
      if (!member || typeof member.corpus !== 'string'
        || !/^[a-f0-9]{64}$/.test(member.original_identity)) {
        throw new Error('Atlas cohort members require a corpus and original SHA-256.');
      }
      return JSON.stringify([member.corpus, member.original_identity]);
    });
    if (new Set(keys).size !== keys.length) {
      throw new Error('Atlas cohort contains duplicate member identities.');
    }
    const matches = member => catalog.books.filter(book =>
      book.corpus === member.corpus && book.original_identity === member.original_identity);
    collections.push({
      value,
      label: cohort.label,
      books: cohort.members.flatMap(matches),
      missing: cohort.members.filter(member => matches(member).length === 0),
    });
  }
  return collections;
}

export function assetUrl(relative) {
  const url = new URL(relative, atlasRoot);
  if (url.origin !== atlasRoot.origin || !url.pathname.startsWith(atlasRoot.pathname)) {
    throw new Error('Atlas asset escapes the report directory.');
  }
  return url.href;
}

export function readCatalog() {
  return readGzip('atlas-data/catalog.json.gz', { maxBytes: CATALOG_JSON_LIMIT_BYTES });
}

export async function readGzip(relative, { maxBytes = REPORT_JSON_LIMIT_BYTES } = {}) {
  if (!Number.isSafeInteger(maxBytes) || maxBytes <= 0 || maxBytes > CATALOG_JSON_LIMIT_BYTES) {
    throw new Error('Invalid Atlas JSON size limit.');
  }
  const response = await fetch(assetUrl(relative), { redirect: 'error', cache: 'no-cache' });
  if (!response.ok) throw new Error(`Report request failed (${response.status}).`);
  const chunks = [];
  let length = 0;
  const reader = response.body.getReader();
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    length += value.length;
    if (length > maxBytes + 65536) {
      await reader.cancel();
      throw new Error(`Compressed report exceeds its ${maxBytes / 1024 / 1024} MiB bound.`);
    }
    chunks.push(value);
  }
  const bytes = new Uint8Array(length);
  let offset = 0;
  for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
  // A host may already have decoded Content-Encoding. Inspect the actual bytes.
  const gzip = bytes[0] === 0x1f && bytes[1] === 0x8b;
  const stream = new Blob([bytes]).stream();
  const decoded = gzip ? stream.pipeThrough(new DecompressionStream('gzip')) : stream;
  const output = decoded.getReader();
  const text = [];
  const decoder = new TextDecoder();
  let expanded = 0;
  for (;;) {
    const { value, done } = await output.read();
    if (done) break;
    expanded += value.length;
    if (expanded > maxBytes) {
      await output.cancel();
      throw new Error(`Expanded report exceeds ${maxBytes / 1024 / 1024} MiB.`);
    }
    text.push(decoder.decode(value, { stream: true }));
  }
  text.push(decoder.decode());
  return JSON.parse(text.join(''));
}

export function changed(finding) {
  // Legacy overlap-only comparisons left the exterior unproved. Keep that
  // retained evidence reviewable rather than displaying pixel equality.
  const differenceKeys = ['pixels_differ', 'geometry_differs', 'presence_differs',
    'rendering_differs', 'capture_extent_ignored'];
  const nativeDifference = differenceKeys.some(key => finding[key] === true
    || finding.native_flags?.[key] === true);
  const independent = independentObservation(finding);
  return nativeDifference || (independent !== null
    && (!independent.full_rgba_equal || !independent.geometry_equal));
}

export function recordedOutcome(finding) {
  if (changed(finding)) return 'different';
  const independent = independentObservation(finding);
  if (independent) return 'equal';
  return finding.pixels_compared === true || finding.native_flags?.pixels_compared === true
    ? 'equal' : 'unknown';
}

// Recovered captures can have an independent audit without a native verdict.
// Keep that evidence separate; never manufacture the missing comparator flags.
export function independentObservation(finding) {
  const observation = finding.independent_observation;
  if (!observation || typeof observation.full_rgba_equal !== 'boolean'
    || typeof observation.geometry_equal !== 'boolean'
    || typeof finding.source_audit !== 'string' || !finding.source_audit
    || !/^[a-f0-9]{64}$/.test(finding.source_audit_sha256 || '')) return null;
  return observation;
}

export function reportComparisons(report) {
  if (report.comparisons === undefined && report.version === 1
    && Array.isArray(report.regions) && report.status === 'completed'
    && ['original_sha256', 'default_sha256', 'original_rebuilt_sha256', 'default_rebuilt_sha256']
      .every(key => /^[a-f0-9]{64}$/.test(report[key] || ''))) {
    return [{ left: 'OR', right: 'SDR', label: 'Explicit native reference regions',
      findings: report.regions.map(region => ({
        ...region, cell: region.range,
        left_geometry: region.original_geometry, right_geometry: region.default_geometry,
        left_png: region.images?.[0]?.file, right_png: region.images?.[1]?.file,
      })) }];
  }
  const comparisons = report.comparisons || [];
  if (report.schema !== 'deltasieve-retained-independent-comparison/1') return comparisons;
  // This retained schema records the rebuilt original/CP scenes without the
  // ordinary lane keys. Only this explicitly identified format gets an alias.
  return comparisons.map(pair => pair.transformer === 'Check Performance'
    && pair.left === undefined && pair.right === undefined
    ? { ...pair, left: 'OR', right: 'SDR' } : pair);
}

export function verifiedCaptureWindow(check) {
  const proof = check?.proof;
  return check?.outcome === 'capture_window_difference_proven'
    && proof?.same_measured_origin === true
    && proof.expanded_common_contains_originals === true
    && Array.isArray(proof.original_images_exact_prefixes)
    && proof.original_images_exact_prefixes.length === 2
    && proof.original_images_exact_prefixes.every(value => value === true)
    && proof.expanded_common_pixels_equal === true
    && Array.isArray(proof.exterior_nonblank_pixels)
    && proof.exterior_nonblank_pixels.length === 2
    && proof.exterior_nonblank_pixels.every(value => value === 0);
}

export function expandedCaptureContexts(finding, imageBase) {
  const checks = Array.isArray(finding.capture_context_checks) ? finding.capture_context_checks : [];
  return checks.filter(check => check && typeof check.expanded_range === 'string'
    && typeof check.left_png === 'string' && check.left_png.length > 0
    && typeof check.right_png === 'string' && check.right_png.length > 0
  ).map(check => ({
    range: check.expanded_range,
    proven: verifiedCaptureWindow(check),
    pixelDifferenceRecorded: check.proof?.expanded_common_pixels_equal === false
      || (Array.isArray(check.proof?.exterior_nonblank_pixels)
        && check.proof.exterior_nonblank_pixels.some(value => Number.isSafeInteger(value) && value > 0)),
    original: assetUrl(imageBase + check.left_png),
    candidate: assetUrl(imageBase + check.right_png),
  }));
}

export function groupOutcome(variants, outcomes) {
  const values = variants.map(id => outcomes[id] || 'unknown');
  if (values.includes('different')) return 'different';
  return values.every(value => value === 'equal') ? 'equal' : 'unknown';
}

export function candidatePair(pair) {
  return ['O', 'OR'].includes(pair.left) && ['SD', 'SDR'].includes(pair.right);
}

export function comparisonWorkflowNotice(book) {
  const coverage = book?.tool_comparison_coverage?.check_performance;
  if (!coverage || coverage.original_sha256 !== book.original_identity
    || coverage.raw_workflow_closed !== false) return null;
  if (coverage.conditioned_comparison_complete === true
    && coverage.comparison_scope_still_open === false) {
    return { title: 'Check Performance: conditioned comparison',
      message: 'The comparison uses explicitly adapted inputs. The raw opening/scope limitation remains recorded. Findings still require their own assessment.' };
  }
  if (coverage.comparison_scope_still_open === true
    && coverage.conditioned_comparison_complete === false) {
    return { title: 'Check Performance: comparison scope open',
      message: 'This workbook has no qualified complete Check Performance comparison. Retained partial evidence does not establish visual equality.' };
  }
  return null;
}

export function sheetSummary(observation, name) {
  const summary = observation.sheets && Object.hasOwn(observation.sheets, name)
    ? observation.sheets[name] : undefined;
  if (!summary) return undefined;
  const observationComplete = ['completed', 'completed_with_limitations'].includes(observation.status)
    && Array.isArray(observation.errors) && observation.errors.length === 0
    && !observation.error && typeof observation.detail === 'string';
  return { ...summary, observationComplete };
}

export function recordedFindingGroups(books, variantIds) {
  const selected = new Set(variantIds);
  const groups = [];
  for (const book of books) {
    for (const sheet of book.sheets || []) {
      let count = 0;
      for (const observation of book.observations || []) {
        if (!selected.has(observation.variant)) continue;
        const differences = sheetSummary(observation, sheet.name)?.differences;
        if (Number.isFinite(differences) && differences > 0) count += differences;
      }
      if (count > 0) groups.push({ book, sheet, count });
    }
  }
  return groups;
}

// Input identity belongs to one producer variant and the current input/output pair.
export function verifiedInputIdentity(book, variantIds = []) {
  const proof = book?.cohort_entry?.input_identity;
  if (!proof || proof.status !== 'identical' || variantIds.length !== 1
    || proof.variant_id !== variantIds[0]) return null;
  const original = book.original_identity;
  const candidate = book.reduction?.candidate_sha256;
  if (typeof original !== 'string' || !/^[a-f0-9]{64}$/.test(original)
    || proof.original_sha256 !== original || proof.candidate_sha256 !== candidate
    || original !== candidate) return null;
  return proof;
}

export function boundValidationException(book) {
  const entry = book?.cohort_entry;
  const exception = entry?.validation_exception;
  if (!exception || entry.original_sha256 !== book.original_identity) return null;
  const candidate = book.reduction?.candidate_sha256;
  if (candidate && exception.candidate_sha256 !== candidate) return null;
  if (!candidate && exception.candidate_sha256 != null) return null;
  const completedNormal = [
    'native_current_workflow_completed_no_differences',
    'native_current_workflow_completed_with_findings',
  ].includes(entry.coverage_status);
  const previousNativeFailure = [
    'native_opening_requires_investigation',
    'native_attempt_requires_investigation',
  ].includes(exception.code);
  const retainedCompletion = (book.observations || []).some(observation =>
    ['completed', 'completed_with_limitations'].includes(observation.status)
    && /^[a-f0-9]{64}$/.test(observation.report_sha256 || ''));
  if (candidate && completedNormal && previousNativeFailure && retainedCompletion) {
    return {
      ...exception,
      status: 'historical',
      title: 'Earlier comparison attempt',
      message: 'This earlier native attempt failed. A later normal comparison is recorded for the current candidate. Remaining scope limitations and findings still require separate assessment.',
    };
  }
  const messages = {
    awaiting_evidence_or_native_comparison: 'No completed native comparison has been verified for this workbook.',
    retained_evidence_requires_scope_qualification: 'An earlier report is retained, but its coverage has not been qualified for the current method.',
    native_opening_requires_investigation: 'Excel could not open a required input. The opening problem remains under investigation.',
    native_attempt_requires_investigation: 'A native comparison attempt did not finish successfully. Its retained failure remains under investigation.',
    input_identity_verified_native_opening_requires_investigation: 'The input packages are byte-identical, but Excel could not open the original.',
    input_identity_verified_native_attempt_requires_investigation: 'Input bytes match; the native original control did not finish successfully.',
    input_byte_identity_verified_native_status_separate: 'Input bytes match. Native original opening and rebuilding have not yet been verified.',
    native_comparison_done_sheet_declarations_unresolved: 'The comparison finished, but some declared sheets could not be resolved.',
    native_identity_done_sheet_declarations_unresolved: 'Input bytes match and the original control finished, but some declared sheets remain unresolved.',
    native_capture_extent_requires_review: 'An older comparison omitted an unproved image edge. Its full extent requires visual review.',
    no_supported_producer_output: 'SheetShrink did not produce a supported output for this input.',
  };
  let message = exception.reason;
  if (Object.hasOwn(messages, exception.code)) message = messages[exception.code];
  else if (exception.code) message = 'This workbook does not yet have a completed validation result.';
  return { ...exception, message };
}

// Supplemental obligations remain open even after the primary grid succeeds.
export function boundScopeLimitations(book, sheetName = null) {
  const entry = book?.cohort_entry;
  const candidate = book?.reduction?.candidate_sha256;
  if (!entry || entry.original_sha256 !== book.original_identity
      || !/^[a-f0-9]{64}$/.test(candidate || '')
      || entry.current_candidate_sha256 !== candidate) return [];
  const reports = new Set((book.observations || []).map(observation => observation.report_sha256)
    .filter(identity => /^[a-f0-9]{64}$/.test(identity || '')));
  const obligations = entry.unresolved_embedded_activation_obligations;
  const embedded = (Array.isArray(obligations) ? obligations : []).filter(obligation => obligation?.status === 'open'
    && obligation.category === 'embedded_document_activation_unverified'
    && typeof obligation.worksheet === 'string'
    && (!sheetName || obligation.worksheet === sheetName)
    && obligation.bindings && !Array.isArray(obligation.bindings)
    && Object.entries(obligation.bindings).some(([path, identity]) =>
      /(?:^|[\\/])report\.json$/.test(path) && reports.has(identity)))
    .map(obligation => ({
      title: 'Embedded document activation unverified',
      message: `${obligation.worksheet}: retained grid captures do not verify opening or interacting with the embedded document. This scope remains open.`,
    }));
  const pending = entry.current_normal_supplemental_contexts_pending;
  if (!Array.isArray(pending)) return embedded;
  const declared = Array.isArray(entry.sheets) ? entry.sheets : [];
  const contexts = pending.filter(context => context && typeof context.name === 'string'
    && Number.isInteger(context.order) && context.order >= 0
    && ['worksheet', 'dialogsheet', 'unresolved'].includes(context.kind)
    && ['visible', 'hidden', 'veryHidden'].includes(context.state)
    && !(context.kind === 'worksheet' && context.state === 'visible')
    && (!sheetName || context.name === sheetName)
    && declared.some(sheet => sheet.name === context.name && sheet.kind === context.kind
      && sheet.state === context.state && sheet.order === context.order));
  if (!contexts.length) return embedded;
  return [...embedded, {
    title: 'Supplemental validation pending',
    message: `${contexts.map(context => context.name).join(', ')}: these contexts remain open. The ordinary worksheet comparison does not validate them; no retained capture is implied.`,
  }];
}

export function sheetEvidence(summaries, book, variantIds = []) {
  const differences = summaries.reduce((sum, value) => sum + (value.differences || 0), 0);
  const captures = summaries.reduce((sum, value) => sum + (value.captures || 0), 0);
  const planned = summaries.some(value => value.planning?.selected_capture_regions > 0);
  const rules = summaries.flatMap(value => value.conditional_formatting || []);
  const indirect = rules.some(rule => ['partial', 'capture'].includes(rule.outcome)
    && (rule.referenced_input_changes > 0 || rule.formula_input_observations > 0));
  const conservative = rules.some(rule => rule.outcome === 'capture'
    && rule.reason === 'unsupported-rule-semantics');
  const drawingFallback = summaries.some(value =>
    value.native_drawing_bounds?.some(decision => decision.qualified === false));
  const inputIdentityVerified = Boolean(verifiedInputIdentity(book, variantIds));
  const excludedByEnvelope = !differences && !captures && !drawingFallback
    && summaries.length > 0 && summaries.every(value => {
      const plan = value.planning;
      return value.observationComplete === true
        && plan?.reason === 'outside-content-envelope'
        && Number.isInteger(plan.requested_candidates) && plan.requested_candidates > 0
        && plan.skipped_outside_content === plan.requested_candidates
        && plan.selected_capture_regions === 0 && plan.selected_grid_tiles === 0;
    });
  const deterministicallyExcluded = excludedByEnvelope
    || (!differences && !captures && !drawingFallback && inputIdentityVerified);
  const emptyExtentVariation = !differences && summaries.length > 0
    && summaries.every(value => value.observationComplete === true)
    && summaries.some(value => value.empty_extent_observations > 0);
  const backgroundHints = summaries.reduce((sum, value) =>
    sum + (value.uniform_background_extent_observations || 0), 0);
  const uniformBackgroundExtentSuspected = differences > 0 && backgroundHints === differences
    && summaries.length > 0 && summaries.every(value => value.observationComplete === true
      && Number.isSafeInteger(value.uniform_background_extent_observations || 0)
      && (value.uniform_background_extent_observations || 0) >= 0
      && (value.uniform_background_extent_observations || 0) <= (value.differences || 0));
  const repeatedBottomHints = summaries.reduce((sum, value) =>
    sum + (value.repeated_bottom_extent_observations || 0), 0);
  const repeatedBottomExtentObserved = differences > 0 && repeatedBottomHints === differences
    && summaries.length > 0 && summaries.every(value => value.observationComplete === true
      && Number.isSafeInteger(value.repeated_bottom_extent_observations || 0)
      && (value.repeated_bottom_extent_observations || 0) >= 0
      && (value.repeated_bottom_extent_observations || 0) <= (value.differences || 0));
  const formulaHints = summaries.reduce((sum, value) =>
    sum + (value.formula_dependency_observations ?? 0), 0);
  const formulaDependencySuspected = differences > 0 && formulaHints === differences
    && summaries.length > 0 && summaries.every(value => value.observationComplete === true
      && Number.isSafeInteger(value.formula_dependency_observations ?? 0)
      && (value.formula_dependency_observations ?? 0) >= 0
      && (value.formula_dependency_observations ?? 0) <= (value.differences || 0));
  const outcome = differences ? 'difference'
    : emptyExtentVariation ? 'empty-extent'
    : captures ? 'checked'
    : deterministicallyExcluded ? 'excluded' : 'unknown';
  const labels = {
    difference: 'Δ Recorded difference · cause unclassified',
    checked: '= No difference in compared captures',
    'empty-extent': 'Empty extent variation · exact blank or zero-area proof',
    excluded: inputIdentityVerified ? 'Input packages byte-identical · no paired pixels'
      : 'Deterministically excluded · outside recorded content envelope',
    unknown: '? No pixel comparison retained',
  };
  return { outcome, label: labels[outcome], planned, indirect, conservative, drawingFallback, captures, differences, deterministicallyExcluded, inputIdentityVerified, emptyExtentVariation, uniformBackgroundExtentSuspected, repeatedBottomExtentObserved, formulaDependencySuspected, selectedVariantIds: [...variantIds] };
}

export function loadDetail(observation) {
  if (!observation.detail) return Promise.resolve(null);
  if (!details.has(observation.detail)) {
    const pending = readGzip(observation.detail).catch(error => { details.delete(observation.detail); throw error; });
    details.set(observation.detail, pending);
    if (details.size > 12) details.delete(details.keys().next().value);
  }
  return details.get(observation.detail);
}

export function loadImage(url) {
  if (!images.has(url)) {
    const pending = new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => image.naturalWidth * image.naturalHeight <= 32_000_000
        ? resolve(image) : reject(new Error('Capture exceeds the 32 megapixel inspection limit.'));
      image.onerror = () => reject(new Error('Retained capture could not be loaded.'));
      image.src = url;
    }).catch(error => { images.delete(url); throw error; });
    images.set(url, pending);
    if (images.size > 24) images.delete(images.keys().next().value);
  }
  return images.get(url);
}

function geometry(finding, side) {
  const g = finding[`${side}_geometry`] || {};
  const scale = 4 / 3;
  return { x: Number(g.left || 0) * scale, y: Number(g.top || 0) * scale,
    w: Math.max(1, Number(g.width || 1) * scale), h: Math.max(1, Number(g.height || 1) * scale) };
}

function recognizedObservationView(view) {
  return view && typeof view === 'object' && !Array.isArray(view)
    && view.version === 1 && view.policy === 'explicit-hidden-worksheet-view-v1'
    && typeof view.worksheet === 'string' && view.worksheet.length > 0
    && ['hidden', 'veryHidden'].includes(view.stored_visibility)
    && /^[a-f0-9]{64}$/.test(view.original?.source_sha256 || '')
    && /^[a-f0-9]{64}$/.test(view.original?.prepared_sha256 || '');
}

export function observationContextLabel(view) {
  if (view == null) return null;
  if (recognizedGroupedObservationView(view)) {
    const names = view.worksheets.slice(0, 3).map(target => target.name).join(', ');
    const remainder = view.worksheets.length > 3 ? `, +${view.worksheets.length - 3} more` : '';
    return `Explicit grouped worksheet view: ${names}${remainder} · ${view.worksheets.length} targets shown together · target captures only`;
  }
  if (!recognizedObservationView(view)) return 'Unrecognized observation context · inspect detailed report';
  return `Explicit worksheet view: ${view.worksheet} · stored ${view.stored_visibility}`;
}

export function observationContextAppliesToSheet(view, sheetName) {
  if (recognizedGroupedObservationView(view)) {
    return view.worksheets.some(target => target.name === sheetName);
  }
  if (recognizedObservationView(view)) return view.worksheet === sheetName;
  // Unknown metadata must remain visible for assessment, not disappear.
  return true;
}

function observationContextKey(capture) {
  const view = capture.observationContext;
  if (view == null) return null;
  if (recognizedGroupedObservationView(view)) {
    return [view.policy, view.request_sha256,
      view.worksheets.map(target => [target.name, target.stored_visibility, target.index]),
      view.original.source_sha256, view.original.prepared_sha256];
  }
  if (!recognizedObservationView(view)) {
    return ['unrecognized-view', capture.id, capture.variant];
  }
  return [view.policy, view.worksheet, view.stored_visibility,
    view.original.source_sha256, view.original.prepared_sha256];
}

function recognizedGroupedObservationView(view) {
  if (!view || typeof view !== 'object' || Array.isArray(view)
      || view.version !== 2 || view.policy !== 'explicit-hidden-worksheet-group-view-v2'
      || view.displayed_visibility !== 'visible' || view.capture_scope !== 'requested_worksheets'
      || !Array.isArray(view.worksheets) || !view.worksheets.length || view.worksheets.length > 512) {
    return false;
  }
  if (![view.request_sha256, view.original?.source_sha256, view.original?.prepared_sha256,
    view.default?.source_sha256, view.default?.prepared_sha256]
    .every(value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value))) {
    return false;
  }
  const names = new Set();
  for (const target of view.worksheets) {
    if (!target || typeof target.name !== 'string' || !target.name || names.has(target.name)
        || !['hidden', 'veryHidden'].includes(target.stored_visibility)
        || !Number.isInteger(target.index) || target.index < 1) {
      return false;
    }
    names.add(target.name);
  }
  return true;
}

export async function loadSheet(book, sheet, selected) {
  const result = { ...sheet, id: `${book.id}:${sheet.id}`, workbookId: book.id,
    width: 1, height: 1, changes: [], captures: [], observationContexts: [], kind: 'normal' };
  const observations = book.observations.filter(o => selected.has(o.variant));
  for (const observation of observations) {
    const payload = await loadDetail(observation);
    if (!payload) continue;
    const observationContext = payload.report.observation_view ?? null;
    if (observationContext !== null && observationContextAppliesToSheet(observationContext, sheet.name)) {
      result.observationContexts.push({ observationId: observation.id, view: observationContext });
    }
    for (const pair of reportComparisons(payload.report)) {
      if (!candidatePair(pair)) continue;
      for (const [kind, findings] of [['findings', pair.findings], ['charts', pair.charts]]) {
        for (const [index, finding] of (findings || []).entries()) {
          if (finding.sheet !== sheet.name) continue;
          const bounds = geometry(finding, 'left');
          const left = finding.left_png || finding.left_image;
          const right = finding.right_png || finding.right_image;
          const capture = { ...bounds, id: `${observation.id}:${pair.left}:${pair.right}:${kind}:${index}`,
            variant: observation.variant, sourceReportSha256: observation.report_sha256,
            range: finding.cell || finding.range || finding.chart || 'Chart',
            state: `${pair.left} → ${pair.right}`, finding, observationContext,
            scopeNote: typeof payload.scope_note === 'string' ? payload.scope_note : null,
            original: left ? assetUrl(payload.image_base + left) : null,
            candidate: right ? assetUrl(payload.image_base + right) : null,
            page: assetUrl(observation.page), signature: payload.validation_signature };
          capture.expandedContexts = expandedCaptureContexts(finding, payload.image_base);
          result.captures.push(capture);
          result.width = Math.max(result.width, bounds.x + bounds.w);
          result.height = Math.max(result.height, bounds.y + bounds.h);
          if (changed(finding)) result.changes.push({ ...capture, label: `${capture.range} · ${capture.state}` });
        }
      }
    }
  }
  const ratio = result.width / result.height;
  result.kind = ratio > 4 ? 'wide' : ratio < .5 ? 'tall' : result.width > 3500 && result.height > 3500 ? 'square' : 'normal';
  const first = result.captures.find(capture => capture.original);
  result.previewRegion = first ? { x: first.x, y: first.y, w: first.w, h: first.h } : { x: 0, y: 0, w: 1, h: 1 };
  if (first) result.previewImage = await loadImage(first.original);
  return result;
}

// Only an identical retained original image, range, native state and geometry
// authorize showing another processor in the same comparison context.
export function contextKey(capture) {
  return JSON.stringify([capture.range, capture.state, capture.original?.split('/').pop(),
    capture.finding.left_geometry, capture.signature, observationContextKey(capture)]);
}

// Retained equality captures can be inspected without inventing a finding.
export function inspectionCapture(detail, id) {
  const captures = detail?.captures || [];
  const changes = detail?.changes || [];
  const selected = id === undefined
    ? changes[0] || captures.find(capture => capture.original && capture.candidate)
    : changes.find(capture => capture.id === id) || captures.find(capture => capture.id === id);
  return selected ? { ...selected, label: selected.label || `${selected.range} · ${selected.state}` } : null;
}

export async function comparisonContext(sheet, change, names, contextIndex = 0) {
  const contextLabel = observationContextLabel(change.observationContext);
  const expanded = change.expandedContexts || [];
  const contextOptions = ['Recorded capture', ...expanded.map(item =>
    `${item.range} · ${item.proven ? 'observed edge explained' : 'not explained'}`)];
  if (!Number.isSafeInteger(contextIndex) || contextIndex < 0 || contextIndex >= contextOptions.length) {
    throw new Error('Unknown retained capture context.');
  }
  if (contextIndex > 0) {
    const selected = expanded[contextIndex - 1];
    const [original, candidate] = await Promise.all([loadImage(selected.original), loadImage(selected.candidate)]);
    const width = Math.max(original.naturalWidth, candidate.naturalWidth);
    const height = Math.max(original.naturalHeight, candidate.naturalHeight);
    if (width * height * 2 > 32_000_000) throw new Error('Expanded inspection exceeds the canvas pixel budget.');
    return {
      sheet: { ...sheet, width, height, nativeCaptures: { original, [change.variant]: candidate } },
      change: { ...change, range: selected.range, x: 0, y: 0, w: width, h: height, native: true },
      variants: ['original', change.variant], names,
      notes: {
        original: [`Expanded native reference · ${selected.range}`, contextLabel].filter(Boolean).join(' · '),
        [change.variant]: [selected.proven
          ? 'Observed edge explained by native context · original finding retained · no researcher review'
          : 'Expanded observation does not explain the earlier finding · review remains required',
        contextLabel].filter(Boolean).join(' · '),
      },
      outcomes: { original: 'equal', [change.variant]: selected.proven ? 'equal'
        : selected.pixelDifferenceRecorded ? 'different' : 'unknown' },
      preserveRecordedFocus: selected.proven,
      contextOptions, contextIndex, changes: [], motion: true,
    };
  }
  const matching = sheet.captures.filter(capture => contextKey(capture) === contextKey(change));
  const captures = {};
  const notes = { original: ['Native reference capture', contextLabel, change.scopeNote].filter(Boolean).join(' · ') };
  const outcomes = { original: 'equal' };
  if (change.original) captures.original = await loadImage(change.original);
  for (const capture of matching) {
    if (capture.candidate) captures[capture.variant] = await loadImage(capture.candidate);
    const finding = capture.finding;
    outcomes[capture.variant] = recordedOutcome(finding);
    notes[capture.variant] = [
      finding.pixels_differ && 'Pixel difference recorded',
      finding.geometry_differs && 'Sheet geometry differs',
      finding.presence_differs && 'Presence differs',
      finding.rendering_differs && 'Rendering differs',
      independentObservation(finding)?.full_rgba_equal === false
        && 'Independent full-RGBA difference recorded',
      independentObservation(finding)?.geometry_equal === false
        && 'Independent native geometry difference recorded',
      finding.native_verdict_available === false
        && 'Native comparator verdict unavailable; independent observation only',
      capture.expandedContexts?.some(context => context.proven)
        && 'Observed edge explained by expanded native context; raw difference retained',
      finding.capture_extent_ignored && 'Additional capture extent requires visual review'
    ].filter(Boolean).join(' · ') || 'No difference recorded for this context';
    if (contextLabel) notes[capture.variant] += ` · ${contextLabel}`;
    if (capture.scopeNote) notes[capture.variant] += ` · ${capture.scopeNote}`;
  }
  const widths = Object.values(captures).map(image => image.naturalWidth);
  const heights = Object.values(captures).map(image => image.naturalHeight);
  const width = Math.max(1, ...widths), height = Math.max(1, ...heights);
  if (width * height * Object.keys(captures).length > 32_000_000) {
    throw new Error('Native comparison canvases exceed the 32 megapixel inspection limit. Open the detailed source report.');
  }
  return { sheet: { ...sheet, width, height, nativeCaptures: captures },
    change: { ...change, x: 0, y: 0, w: width, h: height, native: true },
    sourceReportSha256s: [...new Set(matching.map(capture => capture.sourceReportSha256))],
    variants: Object.keys(captures), names, notes, outcomes, contextOptions, contextIndex,
    changes: [], motion: true };
}

// Percentages refer to the recorded producer input and output, before Excel capture.
const reductionViews = new WeakMap();

// Catalog collections are immutable snapshots. Keep one filter result per
// collection so sidebar summaries do not scan every worksheet again.
export function booksMatchingReduction(books, filter) {
  if (!filter) return books;
  const previous = reductionViews.get(books);
  const keys = Object.keys(filter);
  if (previous && keys.length === Object.keys(previous.filter).length
    && keys.every(key => Object.hasOwn(previous.filter, key)
      && Object.is(filter[key], previous.filter[key]))) {
    return previous.books;
  }
  const matches = books.filter(book => reductionMatches(book, filter));
  reductionViews.set(books, { filter: { ...filter }, books: matches });
  return matches;
}

export function reductionMatches(book, filter) {
  if (!filter || filter.scope === 'all') return true;
  const reduction = book.reduction;
  if (!reduction) return false;
  const worksheets = Object.values(reduction.worksheet_percent_by_name || {});
  const workbook = Object.hasOwn(reduction, 'union_workbook_percent')
    ? reduction.union_workbook_percent : reduction.workbook_percent;
  const values = filter.scope === 'workbook' ? [workbook]
    : filter.scope === 'either' ? [workbook, ...worksheets] : worksheets;
  return values.some(value => Number.isFinite(value)
    && (filter.exclusiveMin ? value > filter.min : value >= filter.min)
    && (filter.exclusiveMax ? value < filter.max : value <= filter.max));
}

function annotationMatchesSelectedSources(annotation, book, sheet, evidence) {
  const source = annotation?.source_report_sha256;
  if (typeof source !== 'string' || !/^[a-f0-9]{64}$/.test(source)) return false;
  const sources = annotation.source_report_sha256s ?? [source];
  if (!Array.isArray(sources) || !sources.length || sources.length > 512
    || !sources.includes(source) || new Set(sources).size !== sources.length
    || !sources.every(value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value))) return false;
  const selected = new Set(evidence.selectedVariantIds || []);
  const relevant = [];
  for (const observation of book.observations || []) {
    if (selected.size && !selected.has(observation.variant)) continue;
    const view = observation.observation_view;
    let includesSheet;
    if (view == null) {
      includesSheet = Object.hasOwn(observation.sheets || {}, sheet.name);
    } else if (recognizedGroupedObservationView(view)) {
      includesSheet = view.worksheets.some(target => target.name === sheet.name);
    } else if (recognizedObservationView(view)) {
      includesSheet = view.worksheet === sheet.name;
    } else {
      return false;
    }
    if (includesSheet) relevant.push(observation);
  }
  if (!relevant.length) return false;
  if (relevant.every(observation => sources.includes(observation.report_sha256))) return true;
  if (!(evidence.differences > 0)) return false;
  // An identified report with zero recorded differences adds no finding to
  // review. Unknown identities/counts or additional differing sources do.
  const identifiedCounts = relevant.every(observation => {
    const count = observation.sheets?.[sheet.name]?.differences;
    return typeof observation.report_sha256 === 'string'
      && /^[a-f0-9]{64}$/.test(observation.report_sha256)
      && Number.isSafeInteger(count) && count >= 0;
  });
  if (!identifiedCounts) return false;
  const differing = relevant.filter(observation => observation.sheets[sheet.name].differences > 0);
  return differing.length > 0 && differing.every(observation => sources.includes(observation.report_sha256));
}

export function reviewAppearance(book, sheet, evidence) {
  const currentCandidate = book.reduction?.candidate_sha256;
  const candidateAnnotation = currentCandidate && book.review?.candidate_sha256 === currentCandidate
    ? book.review.sheets?.[sheet.name] : null;
  const sourceMatches = annotationMatchesSelectedSources(
    candidateAnnotation, book, sheet, evidence);
  // Legacy metadata-only callers have no observation inventory. Real catalogues
  // must bind categories and review labels to their selected source reports.
  const annotation = book.observations == null || sourceMatches
    ? candidateAnnotation : null;
  const reviewed = annotation?.review_status === 'researcher_reviewed';
  const revalidated = annotation?.review_status === 'controlled_revalidation'
    && annotation.category === 'not_reproduced'
    && annotation.control_equality_verified === true
    && /^[a-f0-9]{64}$/.test(annotation.control_report_sha256 || '');
  let category = evidence.differences ? 'review_required' : evidence.captures ? 'unchanged' : 'unavailable';
  if (reviewed && ['regression', 'rendering', 'volatile', 'empty_clip', 'no_regression'].includes(annotation.category)) {
    category = annotation.category;
  } else if (revalidated && evidence.differences) {
    category = 'not_reproduced';
  } else if (evidence.differences
    && ['rendering_suspected', 'formula_suspected', 'empty_clip_suspected'].includes(annotation?.category)) {
    category = annotation.category;
  } else if (evidence.formulaDependencySuspected) {
    category = 'formula_suspected';
  } else if (evidence.uniformBackgroundExtentSuspected) {
    category = 'empty_clip_suspected';
  } else if (evidence.repeatedBottomExtentObserved) {
    category = 'edge_repeat_observed';
  } else if (!evidence.differences && (evidence.deterministicallyExcluded
    || annotation?.category === 'deterministic_exclusion')) {
    category = 'deterministic_exclusion';
  } else if (evidence.emptyExtentVariation) {
    category = 'empty_clip';
  }
  const appearances = {
    regression: { fill: '#b74913', edge: '#6d2606', text: '#ffffff', pattern: 'cross', label: 'Verified visual regression' },
    no_regression: { fill: '#e3f1eb', edge: '#4c8a73', text: '#17644d', pattern: 'none', label: 'No visual regression · cause unclassified' },
    not_reproduced: { fill: '#e1edf2', edge: '#648794', text: '#345765', pattern: 'none', label: 'Not reproduced in controlled revalidation' },
    rendering: { fill: '#fff0ce', edge: '#956118', text: '#744b10', pattern: 'horizontal', label: 'Rendering variation' },
    rendering_suspected: { fill: '#fff0ce', edge: '#956118', text: '#744b10', pattern: 'horizontal', label: 'Suspected rendering variation' },
    volatile: { fill: '#e9e4f7', edge: '#756294', text: '#493464', pattern: 'dots', label: 'Explained formula variation' },
    formula_suspected: { fill: '#e9e4f7', edge: '#756294', text: '#493464', pattern: 'dots', label: 'Suspected formula or environment variation' },
    empty_clip: { fill: '#eceeef', edge: '#7c858b', text: '#465058', pattern: 'edge', label: 'Empty extent variation' },
    empty_clip_suspected: { fill: '#eceeef', edge: '#7c858b', text: '#465058', pattern: 'edge', label: 'Suspected empty extent or line continuation' },
    edge_repeat_observed: { fill: '#eceeef', edge: '#7c858b', text: '#465058', pattern: 'edge', label: 'Repeated lower edge · cause unclassified' },
    unchanged: { fill: '#e3f1eb', edge: '#4c8a73', text: '#17644d', pattern: 'none', label: '= Compared captures unchanged' },
    deterministic_exclusion: { fill: '#e1eaf0', edge: '#7a94a6', text: '#334f62', pattern: 'none', marker: 'shield', label: 'Deterministically excluded' },
    review_required: { fill: '#f2e9dd', edge: '#8d7556', text: '#594832', pattern: 'none', label: 'Visual review required' },
    unavailable: { fill: '#edf2f5', edge: '#819aa8', text: '#506773', pattern: 'none', label: 'No capture available' },
  };
  const label = category === 'deterministic_exclusion' && evidence.inputIdentityVerified
    ? 'Byte-identical inputs · no paired pixels' : appearances[category].label;
  const explanation = evidence.differences > 0 && sourceMatches ? annotation : null;
  const suspectedCategories = ['rendering_suspected', 'formula_suspected', 'empty_clip_suspected'];
  const secondaryCategories = Array.isArray(explanation?.secondary_categories)
    ? [...new Set(explanation.secondary_categories)] : [];
  const secondaryIndicators = secondaryCategories
    .filter(value => value !== category && suspectedCategories.includes(value))
    .map(value => ({ ...appearances[value], category: value }));
  return {
    ...appearances[category], label, category,
    reviewLabel: reviewed ? 'Researcher reviewed' : revalidated ? 'Controlled revalidation'
      : evidence.differences ? 'Visual review required' : '',
    note: typeof explanation?.note === 'string' ? explanation.note : '',
    secondaryIndicators,
  };
}


// A clicked finding has a narrower source scope than the worksheet overview.
export function reviewForComparison(book, sheet, context) {
  const variants = context.variants.filter(variant => variant !== 'original');
  const sources = new Set(context.sourceReportSha256s || []);
  const observations = (book.observations || []).filter(observation =>
    variants.includes(observation.variant) && sources.has(observation.report_sha256));
  const comparisonBook = { ...book, observations };
  const summaries = observations.map(observation => observation.sheets?.[sheet.name]).filter(Boolean);
  const evidence = sheetEvidence(summaries, comparisonBook, variants);
  // openFinding only opens recorded changes. Missing summary metadata must not
  // turn that difference into an unavailable/unchanged or inherited review.
  const findingEvidence = evidence.differences > 0 ? evidence
    : { ...evidence, differences: 1, captures: 1 };
  return reviewAppearance(comparisonBook, sheet, findingEvidence);
}
