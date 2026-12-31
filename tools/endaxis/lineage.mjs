// Project Endaxis's historical object graph, never the state at the end of the fight.
import { sourceFor } from './observations.mjs';

const input = e => ['BuffConsumed', 'BuffAbsorbed', 'ElementalAttachmentConverted'].includes(e.event);
const change = e => ['BuffApplied', 'BuffStackChanged'].includes(e.event);

function fact(e, axis) {
  const { sequence, frame, event, sourceId, targetId, data = {} } = e;
  const { castId, skillId, abilityEntityId, projectileId, buffId, instanceId, previousLayers, delta, layers,
    displayCount, consumedInstanceId, outputInstanceId } = data;
  return { sequence, frame, event, sourceId, targetId, castId, skillId, abilityEntityId, projectileId, buffId,
    instanceId, previousLayers, delta, layers, displayCount, consumedInstanceId, outputInstanceId,
    source: sourceFor(castId, axis) ?? undefined };
}

export async function lineage({ load, receipts, id, axis, inspect, owners, buffReads }) {
  const { CombatObjectOrigins } = await load('core/projection/combatObjectOrigins');
  const { projectCombatOriginGraph } = await load('core/projection/combatOriginGraph');
  const origins = new CombatObjectOrigins(receipts);
  const nodes = [], graphs = [], hits = [], gaps = [], providers = new Set();
  const indices = new Map(), projected = new Set(), history = new Map(), replaced = new Map();
  const inputs = new Map(), finishes = new Set(), copies = new Set();
  const key = e => JSON.stringify([e.frame, e.targetId, e.data.buffId]);
  for (const e of receipts) {
    if (e.event === 'BuffFinished') finishes.add(key(e));
    if (!input(e) || !e.data?.castId) continue;
    if (!inputs.has(e.data.castId)) inputs.set(e.data.castId, []);
    inputs.get(e.data.castId).push(e);
  }

  // Keep edges local to each root. A later hit must not change an earlier
  // hit's provider or point it at a subsequent stack of the same instance.
  function index(object) {
    if (indices.has(object)) return indices.get(object);
    const { ref, fact: e } = object;
    const row = { ref };
    if (ref.kind === 'operator') row.actor = owners.get(ref.operatorId)?.name;
    if (e && ref.kind !== 'modifier') Object.assign(row, fact(e, axis));
    if (origins.isSkillCast(object)) row.source = sourceFor(ref.actionId, axis);
    if (!e && ['buff', 'globalBuff', 'abilityEntity'].includes(ref.kind))
      gaps.push({ reason: 'missingBirth', ref });
    indices.set(object, nodes.length);
    return nodes.push(row) - 1;
  }

  const pending = new Set(inputs.get(id));
  function project(e, follow) {
    if (projected.has(e.sequence)) return;
    projected.add(e.sequence);
    const g = projectCombatOriginGraph(origins, e.sequence, 'all', undefined, Infinity);
    const ids = g.nodes.map(n => index(n.object));
    const modifiers = g.nodes.flatMap((n, i) => n.modifiers.map(m => {
      const provider = origins.providerOperator(m.provider, e.sequence);
      if (provider && provider !== e.sourceId && owners.has(provider)) providers.add(owners.get(provider).name);
      return { index: m.node.ref.index, node: ids[i], provider };
    }));
    graphs.push({ sequence: e.sequence, root: ids[0], modifiers, external: g.external,
      edges: g.edges.map(({ from, to, relation }) => ({ from: ids[from], to: ids[to], relation })) });
    if (g.limited || (e.event === 'DamageApplied' && !e.producedBy))
      gaps.push({ sequence: e.sequence, reason: g.limited ? 'limited' : 'missingProducer' });
    if (input(e) && !g.edges.some(edge => edge.from === 0 &&
        (edge.relation === 'absorbedBuff' || edge.relation === 'consumedBuff')))
      gaps.push({ sequence: e.sequence, reason: 'missingInstance' });
    if (e.event === 'DamageApplied') {
      // A hit can be triggered now but executed on an entity from an earlier
      // cast. Never follow modifier providers to identify that entity.
      const host = origins.findAncestor(g.nodes[0].object, n => n.ref.kind === 'abilityEntity',
        { relations: ['producedBy', 'ownedBy'], throughSequence: e.sequence });
      const { frame, sequence, sourceId, targetId, producedBy, damageTags, data,
        skillMultiplierCalculation, appliedDamageModifiers } = e;
      hits.push({ frame, sequence, sourceId, targetId, producedBy, damageTags, buffId: data.buffId,
        entity: host.status === 'found' ? nodes[index(host.node)] : undefined,
        actualDamage: data.actualDamage, skillMultiplierPercent: data.skillMultiplierPercent,
        skillMultiplierCalculation, appliedDamageModifiers });
    }
    if (!follow) return;
    for (const { object: { fact: state, ref } } of g.nodes) {
      if (ref.kind !== 'receipt' || !state || !(change(state) || input(state))) continue;
      history.set(state.sequence, fact(state, axis));
      const cast = state.data?.castId;
      if (!cast || cast === id || !sourceFor(cast, axis)) continue;
      // Other costs of this producing cast are context, not a guessed edge
      // from the consumed buff to a particular numeric operand.
      for (const prior of inputs.get(cast) ?? [])
        if (prior.sequence < e.sequence) pending.add(prior);
      // Same-frame ends only select a diagnostic. Require a direct apply node.
      if (state.event === 'BuffApplied' &&
          (finishes.has(key(state)) || (buffReads.length && e.data.castId === id))) {
        const upstream = inspect(cast);
        for (const copy of upstream.copies) {
          const ref = copy.subject;
          if (g.nodes.some(n => n.object === origins.get(ref)) ||
              (ref.ownerId === state.targetId && ref.instanceId === state.data.instanceId))
            copies.add(copy);
        }
        for (const pair of upstream.replacements) {
          if (pair.after.sequence !== state.sequence) continue;
          replaced.set(pair.sequence, pair);
          pending.add(origins.receipt(pair.before.sequence));
        }
      }
    }
  }

  for (const pair of inspect(id).replacements) pending.add(origins.receipt(pair.before.sequence));
  for (const e of pending) project(e, true);
  for (const e of receipts)
    if (e.data?.castId === id && (e.event === 'DamageApplied' || change(e))) project(e, false);

  const bySequence = (a, b) => a.sequence - b.sequence;
  const casts = nodes.flatMap(({ ref, source }, node) => ref.kind === 'action' && source
    ? [{ node, id: ref.actionId, source, inputs: (inputs.get(ref.actionId) ?? [])
      .filter(e => history.has(e.sequence)).map(e => e.sequence) }] : []);
  return { hits, history: [...history.values()].sort(bySequence), replacements: [...replaced.values()].sort(bySequence),
    copies: [...copies, ...inspect(id).copies].sort(bySequence),
    gaps, casts, providers: [...providers], nodes, graphs };
}
