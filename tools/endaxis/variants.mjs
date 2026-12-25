// Compare independent one-cast additions. Choosing a rotation stays with the caller.
import { readFileSync, writeFileSync } from 'node:fs';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { castSource } from './export.mjs';
import { backend, rehearse } from './loop.mjs';
import { MAX_PROBES, verdict } from './search.mjs';

function requests(scene, api, { insert, stride, period }) {
  if (!Array.isArray(insert) || !insert.length || !Number.isSafeInteger(stride) || stride < 1)
    throw Error('需要 --insert 和正整数步长');
  const points = [];
  for (const spec of insert) {
    const match = /^([1-4])\/([^/@]+)(?:\/([^/@]+))?@(\d+)(?:\.\.(\d+))?$/.exec(spec);
    if (!match) throw Error('--insert 格式为 槽位/动作[/技能ID]@帧或起帧..末帧');
    const [, slot, action, key, start, end = start] = match;
    const track = scene.tracks[slot - 1];
    if (track?.id !== 'track-' + slot) throw Error('槽位与原始轨道不符');
    const operator = track.operator.operatorSlug;
    const source = castSource(api.db.getOperator(operator), action, key, api);
    if (+start > +end || +end >= period) throw Error('插入范围必须落在单轮内');
    for (let frame = +start; frame <= +end; frame += stride) {
      if (points.length >= MAX_PROBES - 1) throw Error('含原轴最多复跑 ' + MAX_PROBES + ' 次，请增大步长或缩小范围');
      points.push({ slot: +slot, operator, source, frame });
    }
  }
  return points;
}

function compare(base, trial, id, source, allowSwitch) {
  const metrics = verdict(trial.report);
  const changed = !isDeepStrictEqual(base.switches, trial.switches);
  const lost = [...base.hits].find(([cast, n]) => (trial.hits.get(cast) ?? 0) < n);
  const hitRounds = trial.report.rounds.filter(r => trial.hits.has('r' + r.round + '-' + id)).length;
  if (changed && !allowSwitch) metrics.failure ??= { event: 'ControlChanged' };
  if (lost) metrics.failure ??= { event: 'OriginalHitsReduced', id: lost[0],
    before: lost[1], after: trial.hits.get(lost[0]) ?? 0 };
  if (source.action === 'basicAttack' && hitRounds < trial.report.cycles)
    metrics.failure ??= { event: 'AttackWithoutHit' };
  return { ...metrics, rawHitRounds: hitRounds, switches: trial.switches.length, controlChanged: changed,
    hpLossDelta: metrics.failure ? null : trial.hpLoss - base.hpLoss };
}

function exact(insert) {
  return insert.length === 1 && !insert[0].includes('..');
}

export function variants(text, api, { period, cycles, hp, insert, stride = 1, allowSwitch = false }) {
  if (!Number.isSafeInteger(cycles) || cycles < 2 || !Number.isSafeInteger(period) || period <= 0 || period * cycles > 18000)
    throw Error('需要正整数周期，至少连续两轮，合计不超过 600 秒');
  if (typeof allowSwitch !== 'boolean') throw Error('allowSwitch 必须为布尔值');
  const plan = JSON.parse(text);
  const scene = plan.scenarios[0];
  const points = requests(scene, api, { insert, stride, period });
  const options = { period, cycles, hp };
  const base = rehearse(text, api, options);
  const baseline = { ...verdict(base.report), switches: base.switches.length };
  baseline.hpLoss = baseline.failure ? null : base.hpLoss;
  const report = { ok: false, period, cycles, hp: base.report.enemyHp, insert, stride, allowSwitch,
    probes: 1, baseline, samples: [] };
  if (baseline.failure) return { report };
  const originals = scene.tracks.flatMap(t => t.skillCasts);
  const occupied = new Set(originals.map(c => c.placement.startFrame));
  const ids = new Set(originals.map(c => c.id));
  let index = 1;
  while (ids.has('insert-' + index)) index++;
  const id = 'insert-' + index;
  report.insertId = id;
  for (const { slot, operator, source, frame } of points) {
    const sample = { slot, operator, skill: source.skillKey, frame };
    report.samples.push(sample);
    if (occupied.has(frame)) {
      sample.failure = { event: 'OccupiedFrame' };
      continue;
    }
    const candidate = structuredClone(plan);
    const casts = candidate.scenarios[0].tracks[slot - 1].skillCasts;
    casts.push({ id, source, placement: { startFrame: frame } });
    casts.sort((a, b) => a.placement.startFrame - b.placement.startFrame);
    const single = api.serializeProjectDocument(candidate, true);
    const trial = rehearse(single, api, options);
    report.probes++;
    Object.assign(sample, compare(base, trial, id, source, allowSwitch));
    if (sample.failure) continue;
    report.ok = true;
    if (exact(insert)) return { report, single, output: trial.output };
  }
  return { report };
}

if (import.meta.main) {
  try {
    const options = Object.fromEntries(['source','period','cycles','hp','stride','out'].map(k => [k, {type:'string'}]));
    const {values: v, positionals} = parseArgs({ allowPositionals: true, options: {
      ...options, insert: {type:'string', multiple:true}, 'allow-switch': {type:'boolean'}, single: {type:'boolean'},
    }});
    if (positionals.length !== 1 || !v.source || !v.insert || !v.period || !v.cycles || (v.single && !v.out))
      throw Error('bun tools/endaxis/variants.mjs plan.json --source ENDAXIS_DIR --period FRAMES --cycles N --insert 1/普攻@150..210 [--stride N] [--hp HP] [--allow-switch] [--out project.json [--single]]');
    if (v.out && !exact(v.insert))
      throw Error('导出时请明确指定一个动作和一个帧数，例如 --insert 1/普攻@180');
    const result = variants(readFileSync(positionals[0], 'utf8'), await backend(v.source), {
      period: Number(v.period), cycles: Number(v.cycles), hp: v.hp === undefined ? undefined : Number(v.hp),
      insert: v.insert, stride: Number(v.stride ?? 1), allowSwitch: v['allow-switch'],
    });
    console.log(JSON.stringify(result.report, null, 2));
    if (!result.report.ok) process.exitCode = 2;
    else if (v.out) writeFileSync(v.out, v.single ? result.single : result.output, {flag:'wx'});
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
