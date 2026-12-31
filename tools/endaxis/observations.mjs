// Project receipt evidence onto source lines. No reconstruction of game rules.
export function sourceFor(id, plan) {
  const match = /^r([1-9]\d*)-step-([1-9]\d*)$/.exec(id);
  const step = match && plan.steps[Number(match[2]) - 1];
  if (!step || step.frame === null) return null;
  return { round: Number(match[1]), line: step.line, actor: step.actor, segment: step.segment,
    action: step.action, inputFrame: step.frame };
}

function equipmentOrigin(action) {
  return /^(equipment:|upgrade-initialization:(weapon-trait|gear-set):)/.test(action ?? '');
}

// Endaxis combo.rs selects the newest window and clears all pending windows
// for that owner on consumption. Expiry, in contrast, removes just one ID.
function windowEvent({ event, frame, sequence, sourceId, data }, opened, windows) {
  const { nextSkillKey: skill, windowSequence: id } = data;
  const pending = opened.get(sourceId) ?? new Map();
  if (event === 'ComboWindowOpened') {
    const entry = { sourceId, skill, id, opened: frame, sequence, remainingFrames: data.remainingFrames };
    windows.push(entry);
    if (Number.isInteger(id)) pending.set(id, entry);
    opened.set(sourceId, pending);
    return;
  }
  const match = pending.get(id);
  if (!match) return;
  pending.delete(id);
  match.endSequence = sequence;
  if (event === 'ComboWindowExpired') {
    match.expired = frame;
    return;
  }
  match.consumed = frame;
  if (skill !== match.skill) match.consumedSkill = skill;
  for (const prior of pending.values())
    Object.assign(prior, { cleared: frame, clearedBy: id, endSequence: sequence });
  pending.clear();
}

export function observe(events, plan) {
  const windows = [], buffs = [], damage = [], inflictions = [], consumedBuffs = [];
  const cooldowns = [];
  let spClipped = 0;
  const opened = new Map(), applications = new Map();
  for (const e of events) {
    const { event, frame, sequence, sourceId, targetId, data } = e;
    if (event === 'ComboWindowOpened' || event === 'ComboWindowConsumed' || event === 'ComboWindowExpired')
      windowEvent(e, opened, windows);
    if (event === 'SkillCooldownReserved' || event === 'SkillCooldownReady' || event === 'SkillCooldownRefunded' ||
        (event === 'SkillCooldownAdjusted' && typeof data.ready === 'boolean'))
      cooldowns.push({ frame, sequence, sourceId, skill: data.skillId, remainingFrames: data.remainingFrames,
        ready: event === 'SkillCooldownAdjusted' ? data.ready : event !== 'SkillCooldownReserved' });
    if (event === 'SpChanged' && data.recipient === 'team' && data.requestedValue > data.actualValue && data.actualValue >= 0)
      spClipped += data.requestedValue - data.actualValue;
    if (event === 'ElementalInflictionApplied')
      inflictions.push({ frame, sequence, sourceId, targetId, ...data });
    // Instance IDs are local to a target. BuffFinished can precede BuffConsumed.
    if (event === 'BuffApplied' || event === 'BuffConsumed') {
      const { buffId, instanceId, layers, displayCount, castId } = data;
      const key = targetId && buffId && Number.isInteger(instanceId)
        ? JSON.stringify([targetId, instanceId, buffId]) : null;
      const history = applications.get(key) ?? [];
      if (event === 'BuffConsumed') {
        consumedBuffs.push({ frame, sequence, sourceId, targetId, ...data,
          source: sourceFor(castId, plan), applications: history });
        applications.delete(key);
      } else if (key) {
        history.push({ frame, sequence, sourceId, layers, displayCount, castId, source: sourceFor(castId, plan) });
        applications.set(key, history);
      }
    }
    if (event === 'BuffApplied' && equipmentOrigin(data.sourceActionId)) {
      buffs.push({ frame, sequence, sourceId, targetId, buffId: data.buffId,
        enabled: data.enabled, origin: data.sourceActionId });
    }
    if (event !== 'DamageApplied') continue;
    // Only explicit attribution by the backend counts. A visible buff is insufficient.
    const modifiers = (e.appliedDamageModifiers ?? []).filter(m =>
      m.panelSource?.kind === 'equipment' || equipmentOrigin(m.sourceActionId));
    if (modifiers.length || equipmentOrigin(e.producedBy?.actionId)) {
      damage.push({ frame, sequence, sourceId, targetId, source: sourceFor(data.castId, plan),
        origin: e.producedBy?.actionId, modifiers });
    }
  }
  return { windows, buffs, damage, inflictions, consumedBuffs, cooldowns, spClipped };
}

export function locate(report, plan, tracks, observations) {
  const inputs = new Map(tracks.flatMap(track => track.skillCasts.map(c =>
    [c.id, { track: track.id, skill: c.source.skillKey }])));
  for (const problem of report.problems) {
    const source = sourceFor(problem.id, plan);
    if (!source) continue;
    problem.source = source;
    if (problem.lastSpend) problem.lastSpend.source = sourceFor(problem.lastSpend.id, plan);
    if (problem.currentCastId) problem.blocker = sourceFor(problem.currentCastId, plan);
    if (problem.event !== 'ComboWindowUnavailableAtStart') continue;
    const expected = tracks.findIndex(t => t.id === problem.expectedOperator);
    if (expected >= 0) problem.expectedActor = plan.sheet.members[expected].name;
    const input = inputs.get(problem.id.replace(/^r\d+-/, ''));
    if (!input) continue;
    const next = observations.windows.find(w => w.sourceId === input.track && w.skill === input.skill &&
      w.opened > problem.frame && w.opened < source.round * report.period);
    if (next) problem.nextObservedOpen = next.opened;
  }
}

// The kernel identifies an interval by cast, skill and local start frame.
// Only a unique, direct AllowNextSkill action proves what the interval permits.
// A nested branch or another sequence at the same offset is ambiguous.
function timelineDefinitions(tracks, db) {
  const labels = new Map([['basicAttack', '普攻'], ['battleSkill', '战技'], ['comboSkill', '连携'],
    ['ultimate', '终结'], ['finisher', '处决'], ['plungingAttack', '下落攻击']]);
  const definitions = new Map(), stages = new Map();
  for (const track of tracks) {
    const op = db.getOperator(track.operator.operatorSlug);
    const skills = op.skills;
    // A manually placed input may have no segment, or start a different skill.
    // Only label a stage when all routes containing that skill agree on it.
    const chain = new Map();
    for (const route of [op.playerActionRoutes?.basicAttack, ...(op.playerActionModes ?? [])]) {
      for (const [i, key] of (route?.normalAttackSkillKeys ?? []).entries())
        chain.set(key, chain.has(key) && chain.get(key) !== i + 1 ? undefined : i + 1);
    }
    stages.set(track.id, chain);
    const names = new Map(skills.map(s => [s.key, labels.get(s.skillType)]));
    for (const skill of skills) {
      const sequences = skill.scheduledSequences ?? [];
      for (const seq of sequences) {
        const action = skill.actionGraph?.main?.nodes?.[seq.sequence?.$sequence]?.action;
        if (action?.kind !== 'reachSkillOperableBoundary' ||
            sequences.some(other => other !== seq && other.startFrame === seq.startFrame)) continue;
        const actions = [...new Set(action.parameters.skillIds.map(id => names.get(id)).filter(Boolean))];
        if (actions.length) definitions.set(JSON.stringify([track.id, skill.key, seq.startFrame]), actions);
      }
    }
  }
  return { definitions, stages };
}

// Preserve receipt timestamps separately from the planned input and the equipment-only
// damage subset. A cast can have no damage or hit in a later cycle.
export function castTimeline(events, plan, tracks, db) {
  const { definitions, stages } = timelineDefinitions(tracks, db);
  const byId = new Map(), pending = new Map();
  for (const { frame, event, data, sourceId, damageTags } of events) {
    const id = data?.castId;
    if (!id) continue;
    if (event === 'TimelineActionStarted' || event === 'TimelineActionEnded') {
      const cast = byId.get(id);
      if (!cast || cast.track !== sourceId || cast.skill !== data.skillId) continue;
      const actions = definitions.get(JSON.stringify([sourceId, data.skillId, data.startFrame]));
      if (!actions) continue;
      const key = JSON.stringify([id, data.skillId, data.startFrame]);
      if (event === 'TimelineActionStarted') {
        pending.set(key, pending.has(key) ? null : frame);
      } else {
        const opened = pending.get(key);
        pending.delete(key);
        // Inputs are processed before skill updates. A window opened on frame f
        // first affects f+1, and remains active for the closing frame's input.
        if (Number.isInteger(opened) && opened < frame)
          cast.followups.push({ first: opened + 1, last: frame, actions });
      }
      continue;
    }
    if (event === 'SkillEnded' || event === 'SkillInterrupted') {
      const cast = byId.get(id);
      if (cast && sourceId && data.skillId && cast.track === sourceId &&
          cast.skill === data.skillId && frame >= cast.start && cast.end == null) {
        cast.end = frame;
        if (event === 'SkillInterrupted') cast.interrupted = true;
      }
      continue;
    }
    if (event === 'SkillOperableBoundaryReached') {
      const cast = byId.get(id);
      if (cast && cast.track === sourceId && frame >= cast.start) cast.boundary = frame;
      continue;
    }
    if (!['SkillInputProcessed', 'SkillStarted', 'DamageApplied'].includes(event)) continue;
    let cast = byId.get(id);
    if (!cast) {
      const source = sourceFor(id, plan);
      if (!source) continue;
      cast = { id, ...source, hits: [], followups: [] };
      byId.set(id, cast);
    }
    if (event === 'SkillInputProcessed') {
      cast.input = frame;
      cast.accepted = data.accepted;
    } else if (event === 'SkillStarted') {
      cast.start = frame;
      cast.skill = data.skillId;
      cast.track = sourceId;
      if (cast.action === '普攻') {
        const stage = stages.get(sourceId)?.get(data.skillId);
        if (stage) cast.basicStage = stage;
      }
    } else {
      cast.hits.push(frame);
      // The final basic hit is tagged on damage, not on the key press.
      // powerAttack can belong to a finisher. A segment index is not a hit tag.
      if (cast.action === '普攻' && data.skillType === 'basicAttack' &&
          damageTags?.includes('normalAttackLastCombo'))
        (cast.heavyHits ??= []).push(frame);
    }
  }
  return {
    actors: tracks.map((t, i) => ({ track: t.id, name: plan.sheet.members[i].name,
      potential: t.operator.potential })),
    casts: [...byId.values()],
  };
}
