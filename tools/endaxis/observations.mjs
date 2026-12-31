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
