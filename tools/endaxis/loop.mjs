// Rehearse a fixed rotation continuously. Endaxis can start a forced cast even
// when resources, cooldowns, native routes or combo windows disagree.
import { readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { loadEndaxis, setDummyHp } from './export.mjs';
import { grid, moveTogether } from './grid.mjs';
import { dataRevision } from './revision.mjs';

export async function backend(root) {
  const api = await loadEndaxis(root);
  const { createNodeBattle, createNodeSimulation } = await api.load('application/simulation/nodeSimulation');
  return { ...api, createNodeBattle, createNodeSimulation };
}

function expand(project, period, cycles, hp) {
  if (![period, cycles].every(n => Number.isSafeInteger(n) && n > 0) || period * cycles > 18000)
    throw Error('周期和轮数须为正整数，总时长不能超过 600 秒');
  const scene = project.scenarios[0];
  if (project.createdWith !== 'xaihi' || project.fps !== 30 || project.scenarios.length !== 1 ||
      scene.markers.length || scene.connections.length || scene.level.kind !== 'singleEnemy' ||
      scene.level.enemy.enemy.source.kind !== 'custom' || scene.inputRecording)
    throw Error('仅支持 xaihi 导出的单场景、单木桩、无额外标记或连线的原始计划');
  setDummyHp(scene, hp);
  scene.battle.durationFrames = period * cycles;
  scene.name += ' · ' + period + '帧 × ' + cycles;
  const turns = Array.from({length: cycles}, (_, i) => i * period);
  scene.markers = turns.slice(1).map(frame => ({ kind: 'cycleBoundary', id: 'cycle-' + frame, frame }));
  for (const track of scene.tracks) {
    if (!track?.operator) throw Error('需要四条干员轨道');
    const base = track.skillCasts;
    for (const c of base) {
      const f = c.placement.startFrame;
      if (!Number.isInteger(f) || f < 0 || f >= period || c.source.kind !== 'operatorSkill' ||
          c.presentation?.disabled || c.customDefinition)
        throw Error('仅支持周期内、启用且按绝对帧放置的原生技能 ' + c.id);
    }
    track.skillCasts = turns.flatMap((offset, i) => base.map(c => ({
      ...c, id: 'r' + (i+1) + '-' + c.id, placement: { startFrame: offset + c.placement.startFrame },
    })));
  }
  if (!scene.tracks.some(t => t.skillCasts.length)) throw Error('没有可循环的技能');
}

// Stop at the failure receipt, before a forced payment or a later same-frame gain.
export function spHistory(events, end, initial, current) {
  const gains = new Map();
  let lastSpend, total = 0;
  for (let i = end - 1; i >= 0; i--) {
    const { event, frame, sourceId, data } = events[i];
    if (event !== 'SpChanged' || data.recipient !== 'team') continue;
    if (data.actualValue < 0) {
      lastSpend = { frame, id: data.castId, sourceId, amount: -data.actualValue, balance: data.currentValue };
      break;
    }
    const source = data.spGainSource ?? data.source, kind = data.gainKind;
    const key = JSON.stringify([sourceId, source, kind]);
    const row = gains.get(key) ?? { sourceId, source, kind, requested: 0, received: 0 };
    row.requested += data.requestedValue;
    row.received += data.actualValue;
    total += data.actualValue;
    gains.set(key, row);
  }
  const opening = lastSpend?.balance ?? initial;
  return { lastSpend, spRecovery: { opening, total, gains: [...gains.values()],
    reconciled: Math.abs(opening + total - current) < 1e-6 } };
}

function audit(scene, result, period, cycles, db, onEvents) {
  const events = result.receiptHistory.toArray();
  onEvents?.(events);
  const problems = [];
  const inputs = new Set(), started = new Map(), windows = new Set(), hits = new Map();
  const switches = [], verified = [], costs = new Map();
  const target = scene.level.enemy.id;
  let depleted, death;
  const windowKey = (frame, owner, skill) => JSON.stringify([frame, owner, skill]);
  for (const [index, { frame, event, sourceId, targetId, data }] of events.entries()) {
    const id = data?.castId;
    if (event === 'SkillInputProcessed' && data.accepted) inputs.add(id);
    if (event === 'SkillCostApplied' && id) costs.set(id, data.nonReturnedSpCost);
    if (event === 'SkillStarted' && id) started.set(id, { frame, sourceId, skill: data.skillId });
    if (event === 'ComboWindowConsumed') windows.add(windowKey(frame, sourceId, data.nextSkillKey));
    if (targetId === target) {
      if (event === 'DamageApplied' && id) hits.set(id, (hits.get(id) ?? 0) + 1);
      // A training dummy can stay present at zero HP. Its HP loss is then capped.
      if ((event === 'DamageApplied' && data.remainingHealth <= 0) ||
          (event === 'MaxHealthChanged' && data.currentHealth <= 0) ||
          event === 'EnemyHealthCleared') depleted ??= frame;
      if (event === 'EnemyLifecycleChanged' && data.current === 'dead') death ??= frame;
    }
    if (event === 'AutomaticControlSwitched') switches.push({ frame, sourceId });
    if (event === 'SkillInputResolvedToDifferentSkill') {
      const slug = scene.tracks.find(t => t.id === sourceId)?.operator.operatorSlug;
      const groups = slug && db.getOperator(slug).skillGroups;
      const operation = key => groups?.find(g => g.skillIds.includes(key))?.operationType;
      problems.push({ frame, event, id, reason: data.actualSkillId, plannedSkill: data.skillId,
        plannedOperation: operation(data.skillId), actualOperation: operation(data.actualSkillId) });
    } else if (event === 'ComboWindowUnavailableAtStart') {
      problems.push({ frame, event, id, reason: data.reason, plannedSkill: data.skillId,
        expectedOperator: data.expectedOperatorId, expectedSkill: data.expectedSkillId,
        triggerNotModeled: data.triggerNotModeled });
    } else if (event === 'SkillInputCannotInterruptCurrentSkill') {
      problems.push({ frame, event, id, currentCastId: data.currentCastId, currentSkillId: data.currentSkillId,
        currentSkillTimelineFrame: data.currentSkillTimelineFrame });
    } else if (/^SkillCost(Rejected|UnavailableAtStart|UnavailableAtPayment)$/.test(event)) {
      const { spNeed, spCurrent, ultimateEnergyNeed, ultimateEnergyCurrent } = data;
      problems.push({ frame, event, id, spNeed, spCurrent, ultimateEnergyNeed, ultimateEnergyCurrent,
        ...(spNeed == null ? {} : spHistory(events, index, result.initialResources.sp, spCurrent)) });
    } else if ((event === 'SkillInputProcessed' && !data.accepted) ||
        /^(Skill|ComboWindow|Control).*(Unavailable|Rejected|Cannot|Blocked|Unknown|DifferentSkill|InputInterrupted)/.test(event))
      problems.push({ frame, event, id, reason: data?.reason ?? data?.actualSkillId, remainingFrames: data?.remainingFrames });
  }
  if (death !== undefined) problems.push({frame: death, event: 'EnemyLifecycleChanged', reason: 'death'});
  if (depleted !== undefined && (death === undefined || depleted < death))
    problems.push({frame: depleted, event: 'TargetHpDepleted'});
  if (result.finalEnemyHealth <= 0 && depleted === undefined && death === undefined)
    problems.push({event: 'TargetHpDepleted'});
  const rounds = Array.from({length: cycles}, (_, i) => ({
    round: i+1, planned: 0, started: 0, combos: 0, damageCasts: 0, switches: 0,
  }));
  for (const { frame } of switches) {
    const row = rounds[Math.floor(frame / period)];
    if (row) row.switches++;
  }
  for (const track of scene.tracks) for (const c of track.skillCasts) {
    const frame = c.placement.startFrame;
    const row = rounds[Math.floor(frame / period)];
    row.planned++;
    const actual = started.get(c.id);
    if (!inputs.has(c.id) || !actual || actual.sourceId !== track.id || actual.skill !== c.source.skillKey) {
      problems.push({ frame, event: 'InputOrStartMissing', id: c.id });
      continue;
    }
    row.started++;
    if (actual.frame !== frame) problems.push({ frame, event: 'StartFrameShift', id: c.id, actual: actual.frame });
    if (hits.has(c.id)) row.damageCasts++;
    if (c.source.action === 'comboSkill' || c.source.skillGroupKey === 'comboSkill') {
      if (windows.has(windowKey(actual.frame, track.id, actual.skill))) row.combos++;
      else {
        problems.push({ frame, event: 'ComboNotConsumed', id: c.id });
        continue;
      }
    }
    verified.push({ track: track.id, id: c.id, frame: actual.frame, action: c.source.action, spCost: costs.get(c.id) });
  }
  let sp = result.initialResources.sp, minSp = sp, cursor = 0;
  const points = result.resourceCurves.sp.points;
  for (const row of rounds) {
    row.openingSp = sp;
    while (cursor < points.length && points[cursor].frame < row.round * period) {
      sp = points[cursor++].value;
      minSp = Math.min(minSp, sp);
    }
    row.closingSp = sp;
  }
  const spDelta = result.finalResources.sp - result.initialResources.sp;
  if (minSp < -1e-6) problems.push({event:'SpOverdraft', minSp});
  // Cast-level checks run in track order. Report the first failure in battle order.
  problems.sort((a, b) => (a.frame ?? Infinity) - (b.frame ?? Infinity));
  const report = { schema: 'xaihi.endaxis.loop.v1', backend: 'endaxis', fps: 30,
    endaxisData: dataRevision(db),
    ok: problems.length === 0, period, cycles, initialSp: result.initialResources.sp, minSp, spDelta, finalSp: result.finalResources.sp,
    targetCheck: scene.battle.enemyAutomaticDeath ? 'lifecycle' : 'dummy-hp',
    enemyHp: scene.level.enemy.enemy.editable.hp, finalEnemyHp: result.finalEnemyHealth, rounds, problems };
  return { report, hits, switches, verified, hpLoss: report.enemyHp - result.finalEnemyHealth };
}

export function rehearse(text, api, { period, cycles, hp, onEvents }) {
  const open = input => {
    const parsed = api.openProject(input, {gameDataRepository: api.db});
    if (!parsed.ok) throw Error(JSON.stringify(parsed.issues ?? parsed.cause));
    return parsed.project;
  };
  const project = open(text);
  expand(project, period, cycles, hp);
  const output = api.serializeProjectDocument(project, true);
  const scene = open(output).scenarios[0];
  const battle = api.createNodeBattle(api.db, scene);
  battle.advance();
  return { output, ...audit(scene, battle.collectResult(), period, cycles, api.db, onEvents) };
}

export const MAX_PROBES = 128;
export function casts(plan) {
  return plan.scenarios[0].tracks.flatMap(t => t.skillCasts);
}

// Offsets never split a simultaneous input or cross another step.
export function shift(text, id, offset, period) {
  return moveTogether(text, [id], [offset], period);
}

// Record complete counterfactual runs, leaving all player constraints and
// interpretation of the resulting intervals to the independent Rust tool.
export function probe(text, api, options, steps, radius, sizes) {
  const ids = steps.split(',');
  if ((sizes === undefined) === (radius === undefined)) throw Error('请选择 --radius 或 --grid 之一');
  const plan = JSON.parse(text);
  const list = casts(plan);
  if (new Set(ids).size !== ids.length || ids.some(id => !id || list.filter(c => c.id === id).length !== 1))
    throw Error('需要原轴中存在且不重复的动作 ID');
  const selected = ids.map(id => {
    const cast = list.find(c => c.id === id);
    const track = plan.scenarios[0].tracks.find(t => t.skillCasts.includes(cast));
    const frame = cast.placement.startFrame;
    const input = { operator: track.operator.operatorSlug, action: cast.source.action, skillKey: cast.source.skillKey };
    return { id, frame, input };
  });
  const run = input => rehearse(input, api, options).report;
  if (sizes !== undefined) return grid(text, selected, sizes, options.period, MAX_PROBES, run);
  if (!Number.isSafeInteger(radius) || radius < 1 || ids.length * radius * 2 >= MAX_PROBES)
    throw Error('半径须为正整数，含原轴最多 128 次复跑');
  const base = run(text);
  const samples = [];
  for (const step of selected) {
    const runs = [];
    for (let delta = -radius; delta <= radius; delta++) {
      if (!delta) continue;
      const moved = shift(text, step.id, delta, options.period);
      const report = moved ? run(moved) : null;
      runs.push({ delta, report });
    }
    samples.push({ ...step, runs });
  }
  return { schema: 'xaihi.offsets.v1', radius, base, samples };
}

if (import.meta.main) {
  try {
    const {values: v, positionals} = parseArgs({allowPositionals:true, options:
      Object.fromEntries(['source','period','cycles','hp','out','steps','radius','grid'].map(key=>[key,{type:'string'}]))});
    const modes = [v.radius, v.grid].filter(value => value !== undefined).length;
    if (positionals.length !== 1 || !v.source || !v.period || !v.cycles ||
        modes !== Number(v.steps !== undefined) || (modes && v.out !== undefined))
      throw Error('bun tools/endaxis/loop.mjs plan.json --source ENDAXIS_DIR --period FRAMES --cycles N [--hp HP] [--out project.json | --steps ID,ID (--radius FRAMES | --grid 15,30)]');
    const text = readFileSync(positionals[0], 'utf8');
    const api = await backend(v.source);
    const options = {
      period: Number(v.period), cycles: Number(v.cycles), hp: v.hp === undefined ? undefined : Number(v.hp),
    };
    if (v.steps !== undefined) {
      console.log(JSON.stringify(probe(text, api, options, v.steps,
        v.radius === undefined ? undefined : Number(v.radius), v.grid)));
    } else {
      const {output, report} = rehearse(text, api, options);
      console.log(JSON.stringify(report, null, 2));
      if (!report.ok) process.exitCode = 2;
      else if (v.out) writeFileSync(v.out, output, {flag:'wx'});
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
