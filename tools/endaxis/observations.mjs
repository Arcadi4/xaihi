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

export function observe(events, plan) {
  const windows = [], buffs = [], damage = [];
  const opened = new Map();
  for (const e of events) {
    const { event, frame, sequence, sourceId, targetId, data } = e;
    if (event === 'ComboWindowOpened' || event === 'ComboWindowConsumed') {
      const { nextSkillKey: skill, windowSequence: id } = data;
      const key = JSON.stringify([sourceId, skill, id]);
      if (event === 'ComboWindowOpened') {
        const entry = { sourceId, skill, id, opened: frame, remainingFrames: data.remainingFrames };
        windows.push(entry);
        if (Number.isInteger(id)) opened.set(key, entry);
      } else {
        const prior = opened.get(key);
        if (prior) {
          prior.consumed = frame;
          opened.delete(key);
        } else windows.push({ sourceId, skill, id, consumed: frame });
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
  return { windows, buffs, damage };
}

export function locate(report, plan, tracks, observations) {
  const inputs = new Map(tracks.flatMap(track => track.skillCasts.map(c =>
    [c.id, { track: track.id, skill: c.source.skillKey }])));
  for (const problem of report.problems) {
    const source = sourceFor(problem.id, plan);
    if (!source) continue;
    problem.source = source;
    if (problem.event !== 'ComboWindowUnavailableAtStart') continue;
    const input = inputs.get(problem.id.replace(/^r\d+-/, ''));
    if (!input) continue;
    const next = observations.windows.find(w => w.sourceId === input.track && w.skill === input.skill &&
      w.opened > problem.frame && w.opened < source.round * report.period);
    if (next) problem.nextObservedOpen = next.opened;
  }
}
