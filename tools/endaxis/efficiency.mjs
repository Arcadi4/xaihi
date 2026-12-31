// Compare only accepted trials. Rates use the entire simulated interval, including downtime.
import { MAX_PROBES } from './loop.mjs';

export function periods(spec, initial, cycles, width) {
  if (spec === undefined) return [initial];
  const m = /^(\d+)\.\.(\d+):(\d+)$/.exec(spec);
  if (!m) throw Error('--periods 需要 起帧..末帧:步长，例如 720..900:30');
  const [lo, hi, step] = m.slice(1).map(Number);
  if (![lo, hi, step, cycles].every(x => Number.isSafeInteger(x) && x > 0) ||
      hi < lo || hi * cycles > 18000) throw Error('周期范围无效或总时长超过 18000 帧');
  const count = Math.floor((hi - lo) / step) + 1;
  if (count * width > MAX_PROBES) throw Error('周期与偏移组合超过 ' + MAX_PROBES);
  return Array.from({ length: count }, (_, i) => lo + i * step);
}

export function better(a, b, objective) {
  for (const key of objective.split(/\s+/)) {
    if (a[key] !== b[key]) return key === 'period' ? a[key] < b[key] : a[key] > b[key];
  }
  return false;
}

// Union of observed combo cooldown intervals. No inference from catalog durations.
function occupancy(events, windows, end) {
  const skills = new Set(windows.flatMap(w => [w.skill, w.consumedSkill]).filter(Boolean));
  const active = new Set();
  let start, frames = 0;
  for (const e of events) {
    if (!skills.has(e.skill)) continue;
    if (!e.ready) {
      if (!active.size) start = e.frame;
      active.add(e.skill);
    } else if (active.delete(e.skill) && !active.size) frames += e.frame - start;
  }
  if (active.size) frames += end - start;
  return start == null ? null : frames / end;
}

export function efficiency(report, tracks, members, verified, observations) {
  const seconds = report.cycles * report.period / report.fps;
  const rate = n => n * 60 / seconds;
  const actors = tracks.map(({ id }, i) => {
    const casts = verified.filter(c => c.track === id);
    const windows = observations.windows.filter(w => w.sourceId === id && w.opened != null);
    const used = windows.filter(w => w.consumed != null);
    const expired = windows.filter(w => w.expired != null).length;
    const cleared = windows.filter(w => w.cleared != null).length;
    const skills = casts.filter(c => c.action === 'battleSkill');
    const combos = casts.filter(c => c.action === 'comboSkill').length;
    return { actor: members[i].name, skills: skills.length, combos,
      ultimates: casts.filter(c => c.action === 'ultimate').length,
      zeroCostSkills: skills.filter(c => c.spCost === 0).length,
      skillRate: rate(skills.length), comboRate: rate(combos),
      cooldownShare: occupancy(observations.cooldowns.filter(e => e.sourceId === id), windows, report.cycles * report.period),
      opened: windows.length, consumed: used.length, expired, cleared,
      unresolved: windows.length - used.length - expired - cleared,
      windowUse: windows.length ? used.length / windows.length : null,
      meanWaitFrames: used.length ? used.reduce((s, w) => s + w.consumed - w.opened, 0) / used.length : null };
  });
  const skills = actors.reduce((n, a) => n + a.skills, 0);
  const combos = actors.reduce((n, a) => n + a.combos, 0);
  const damage = report.enemyHp - report.finalEnemyHp;
  return { seconds, actors, skills, combos, spClipped: observations.spClipped,
    inflictions: observations.inflictions.length, buffConsumptions: observations.consumedBuffs.length,
    scores: { period: report.period, damage, dps: damage / seconds, skill_rate: rate(skills), combo_rate: rate(combos) } };
}
