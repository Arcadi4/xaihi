// Follow one input. Only diagnose a prior producer when its receipts need disambiguation.
import { isDeepStrictEqual } from 'node:util';
import { sourceFor } from './observations.mjs';
import { lineage } from './lineage.mjs';

export function traceIndex(spec, { cycles, axis }) {
  if (!/^[1-9]\d*:[1-9]\d*(?::[1-9]\d*)?$/.test(spec))
    throw Error('--trace 需要 轮次:动作行号[:普攻段数]，均从 1 开始');
  const [round, line, segment] = spec.split(':').map(Number);
  const indices = axis.steps.flatMap((s, i) => s.frame != null && s.line === line &&
    (segment == null || segment === s.segment) ? [i] : []);
  if (round > cycles || !indices.length) throw Error('--trace 未找到该轮次的固定动作 ' + spec);
  if (indices.length !== 1) throw Error('--trace 该行有多段普攻，请补充段数');
  return { index: indices[0], id: 'r' + round + '-step-' + (indices[0] + 1) };
}

// Kernel combo_event emits the window immediately after a successful whole call.
// Match by receipt boundary AND owner, definition, signal, skill and frame. Different
// operators can use the same condition key. A single failed test needn't fail the call.
export function comboCalls(records, owners, windows) {
  const groups = new Map();
  for (const node of records) {
    if (node.callId == null) continue;
    if (!groups.has(node.callId)) groups.set(node.callId, []);
    groups.get(node.callId).push(node);
  }
  const opened = new Map(windows.map(w => [w.sequence, w]));
  const calls = [];
  for (const nodes of groups.values()) {
    const entry = nodes.find(n => n.callOutcome?.purpose === 'comboCandidate');
    if (!entry) continue;
    const { frame, producer, response, callId, callOutcome } = entry;
    const owner = owners.get(producer?.ownerId);
    const definition = owner?.conditions?.find(c => 'native-combo-condition:' + c.key === producer.actionId &&
      c.event === response?.name);
    const checks = nodes.filter(n => n.executionHostId === entry.executionHostId && n.response?.id === response?.id)
      .flatMap(n => n.observations.filter(o => o.kind === 'condition')
        .map(o => ({ node: n.nodeId, condition: o.input, passed: o.result })));
    const end = nodes.reduce((max, n) => Math.max(max, n.receiptEnd), 0);
    const w = opened.get(end);
    const matched = callOutcome.result && definition && w && w.opened === frame &&
      w.sourceId === producer.ownerId && w.skill === definition.skillKey;
    calls.push({ frame, callId, actor: owner?.name, producer, response, skill: definition?.skillKey,
      passed: callOutcome.result, checks, window: matched ? w : null });
  }
  return calls;
}

// Both value copies and replacements need the apply node's own receipts.
// Its interval may also contain events from nested listeners.
function applications(records, receipts, id, direct, axis) {
  const replacements = [], copies = [];
  for (const n of records) {
    if (n.castId !== id || n.receiptEnd <= n.receiptStart) continue;
    const action = n.program.nodes.get(n.nodeId)?.action;
    if (action?.kind !== 'applyBuff') continue;
    const events = direct(n, records, receipts);
    for (const e of events) {
      if (e.event !== 'BuffCreated' || e.subject?.kind !== 'buff' || e.data.castId !== id) continue;
      const grants = action.parameters.buffs.filter(b => b.buffId === e.data.buffId);
      if (grants.length !== 1) continue;
      for (const [to, from] of Object.entries(grants[0].copiedBlackboardAssignments ?? {})) {
        const reads = n.observations.filter(o => o.kind === 'blackboard' && o.input === from && o.result != null);
        if (reads.length === 1) copies.push({ sequence: e.sequence, frame: e.frame, castId: id,
          source: sourceFor(id, axis), producer: n.producer, subject: e.subject, buffId: e.data.buffId,
          from, to, value: reads[0].result });
      }
    }
    for (const end of events.filter(e => e.event === 'BuffFinished')) {
      const same = e => e.event === 'BuffApplied' && e.targetId === end.targetId &&
        e.data.buffId === end.data.buffId && Number.isInteger(e.data.instanceId);
      const next = events.filter(e => same(e) && e.sequence > end.sequence &&
        e.data.instanceId !== end.data.instanceId && e.data.castId === id);
      if (next.length !== 1) continue;
      const prior = receipts.findLast(e => same(e) && e.sequence < end.sequence &&
        e.data.instanceId === end.data.instanceId);
      if (!prior) continue;
      const point = e => ({ frame: e.frame, sequence: e.sequence, instanceId: e.data.instanceId,
        layers: e.data.layers, displayCount: e.data.displayCount, source: sourceFor(e.data.castId, axis) });
      replacements.push({ frame: end.frame, sequence: end.sequence, node: n.nodeId, targetId: end.targetId,
        buffId: end.data.buffId, reason: end.data.reason, before: point(prior), after: point(next[0]) });
    }
  }
  return { replacements, copies };
}

function buffReads(records, id) {
  return records.flatMap(n => {
    if (n.castId !== id || n.phase !== 'execute') return [];
    const action = n.program.nodes.get(n.nodeId)?.action;
    if (action?.kind !== 'readBuffBlackboard') return [];
    const { target, query, desiredKey, outputKey } = action.parameters;
    return n.observations.filter(o => o.kind === 'blackboard' && o.input === desiredKey)
      .map(o => ({ frame: n.frame, node: n.nodeId, target, query, desiredKey, outputKey, value: o.result }));
  });
}

export async function diagnose(api, spec, { report, sheet, output, receipts }) {
  const { index, id } = traceIndex(spec, report);
  const { axis } = report;
  const scene = api.openProject(output, { gameDataRepository: api.db }).project.scenarios[0];
  const { load } = api;
  const { ActionExecutionTrace } = await load('core/combat/actions/actionExecutionTrace');
  const { directTraceReceipts } = await load('application/simulation/executionTraceNavigation');
  const simulation = api.createNodeSimulation(api.db);
  const checked = new Map();
  function inspect(cast) {
    if (!checked.has(cast)) {
      const trace = new ActionExecutionTrace(cast);
      const result = simulation.diagnoseExecution(scene, trace);
      if (trace.truncated) throw Error('诊断记录被截断，无法可靠归因');
      if (!isDeepStrictEqual(receipts, result.receiptHistory.toArray()))
        throw Error('诊断与正常回放的事件流不一致，无法可靠归因');
      checked.set(cast, {
        records: cast === id ? trace.records : undefined,
        ...applications(trace.records, receipts, cast, directTraceReceipts, axis),
      });
    }
    return checked.get(cast);
  }
  const trace = inspect(id);
  const owners = new Map(scene.tracks.map((t, i) => {
    const op = api.db.getOperator(t.operator.operatorSlug);
    return [t.id, { name: sheet.members[i].name, conditions: op.comboSkillConditions }];
  }));
  const buffValues = buffReads(trace.records, id);
  const { hits, ...upstream } = await lineage({ load, receipts, id, axis, inspect, owners, buffReads: buffValues });
  const input = sheet.steps[index];
  const track = scene.tracks[input.slot - 1];
  const start = receipts.find(e => e.event === 'SkillStarted' && e.sourceId === track.id && e.data.castId === id);
  const skill = api.db.getOperator(track.operator.operatorSlug).skills.find(s => s.key === start?.data.skillId);
  const { windows, consumedBuffs } = axis.observations;
  return {
    id, source: sourceFor(id, axis), receiptCount: receipts.length, receiptsMatched: true,
    catalogRank: axis.rank, catalogSkillIds: input.source_skill_ids,
    started: start ? { frame: start.frame, skill: start.data.skillId, level: track.operator.skillLevels[skill?.levelSource] } : null,
    combos: comboCalls(trace.records, owners, windows),
    lineage: upstream, diagnosedCasts: [...checked.keys()],
    replacements: trace.replacements, buffReads: buffValues,
    consumedBuffs: consumedBuffs.filter(b => b.castId === id),
    hits,
    conditions: trace.records.filter(n => n.castId === id && n.callId == null)
      .flatMap(n => n.observations.filter(o => o.kind === 'condition')
        .map(o => ({ frame: n.frame, node: n.nodeId, condition: o.input, passed: o.result }))),
  };
}
