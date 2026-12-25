// Keep the team and action sequence fixed. Only the battle kernel decides legality.
import { readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { backend, rehearse } from './loop.mjs';

export const MAX_PROBES = 128;
const movable = new Set(['SkillCostUnavailableAtStart', 'ComboWindowUnavailableAtStart']);
const frame = cast => cast.placement.startFrame;

function casts(plan) {
  return plan.scenarios[0].tracks.flatMap(t => t.skillCasts);
}

// Offsets never split a simultaneous input or cross another step.
function shift(text, id, offset, period) {
  const plan = JSON.parse(text);
  const list = casts(plan);
  const cast = list.find(c => c.id === id);
  const from = frame(cast), to = from + offset;
  if (to < 0 || to >= period || list.some(c => c !== cast &&
      frame(c) >= Math.min(from, to) && frame(c) <= Math.max(from, to))) return null;
  cast.placement.startFrame = to;
  return JSON.stringify(plan);
}

function samples(text, vary) {
  if (vary === undefined) return [];
  const [ids, offsets, extra] = vary.split('=');
  const known = new Set(casts(JSON.parse(text)).map(c => c.id));
  if (extra !== undefined || !ids.split(',').every(id => known.has(id)) ||
      !offsets?.split(',').every(n => Number.isSafeInteger(+n) && +n > 0))
    throw Error('--vary 需要项目中的动作 ID 和正整数帧数，如 step-3,step-4=15,30');
  const steps = [...new Set(ids.split(','))], sizes = [...new Set(offsets.split(',').map(Number))];
  if (steps.length * sizes.length * 2 >= MAX_PROBES) throw Error('偏移采样超出复跑次数上限');
  return steps.flatMap(id => sizes.flatMap(n => [{ id, offset: -n }, { id, offset: n }]));
}

// Repair the earliest blocked input before trusting anything downstream of it.
// Yield alternatives lazily: a legal opening may break a much later round.
function* openings(text, scan, edits = []) {
  const { min, delay, stride } = scan;
  if (!delay) {
    yield { text, edits };
    return;
  }
  const issue = scan.probe(text, min, 1).report.problems[0];
  if (!issue) {
    yield { text, edits };
    return;
  }
  if (edits.length && issue.frame <= edits.at(-1).to) return;
  if (!scan.block || edits.length > scan.block.edits.length) scan.block = { issue, edits };
  if (!movable.has(issue.event)) return;
  const cast = casts(JSON.parse(text)).find(c => 'r1-' + c.id === issue.id);
  if (!cast || frame(cast) !== issue.frame) return;
  for (let offset = stride; offset <= delay && scan.remaining; offset += stride) {
    const next = shift(text, cast.id, offset, min);
    if (!next) break;
    const edit = { id: cast.id, from: issue.frame, to: issue.frame + offset, event: issue.event };
    yield* openings(next, scan, [...edits, edit]);
  }
}

export function verdict({ minSp, spDelta, rounds, problems }) {
  const lastDelta = rounds.at(-1).closingSp - rounds.at(-2).closingSp;
  const failure = problems[0] ?? (spDelta < -1e-6 || lastDelta < -1e-6 ? {event: 'SpDecline'} : null);
  return { minSp, spDelta, lastDelta, failure };
}

function checkOffsets(text, scan, attempt) {
  for (const { id, offset } of scan.tests) {
    if (!scan.remaining) return {event: 'ProbeLimit'};
    const input = shift(text, id, offset, attempt.period);
    const check = input ? verdict(scan.probe(input, attempt.period).report) : {failure: {event: 'OrderChanged'}};
    attempt.checks.push({ id, offset, ...check });
    if (check.failure) return {event: 'OffsetFailed', id, offset};
  }
  return null;
}

export function search(text, api, { min, max, cycles, hp, stride = 1, delay = 0, vary }) {
  if (![min, max, cycles, stride, delay].every(Number.isSafeInteger) ||
      min < 1 || max < min || cycles < 2 || max * cycles > 18000 || stride < 1 || delay < 0)
    throw Error('周期范围和步长须为正整数，至少两轮，总长不超过 600 秒，延后帧数不能为负');
  const scan = {
    min, stride, delay, tests: samples(text, vary), remaining: MAX_PROBES,
    probe(input, period, count = cycles) {
      this.remaining--;
      return rehearse(input, api, { period, cycles: count, hp });
    },
  };
  const attempts = [];
  const summary = () => ({ min, max, stride, delay, vary, cycles, hp, probes: MAX_PROBES - scan.remaining, attempts });
  for (const candidate of openings(text, scan)) {
    // Period feasibility isn't monotonic: stagger can change basic attack routes.
    for (let period = min; period <= max && scan.remaining; period += stride) {
      const { report, output } = scan.probe(candidate.text, period);
      const attempt = { period, edits: candidate.edits, ...verdict(report), checks: [] };
      attempts.push(attempt);
      attempt.failure ??= checkOffsets(candidate.text, scan, attempt);
      if (!attempt.failure) return {
        report: { ok: true, ...summary(), edits: candidate.edits, winner: report },
        output, single: candidate.text,
      };
    }
  }
  const reason = !scan.remaining ? 'ProbeLimit' : attempts.length ? 'NoMatch' : 'OpeningBlocked';
  return { report: { ok: false, ...summary(), reason, block: attempts.length ? undefined : scan.block } };
}

if (import.meta.main) {
  try {
    const options = Object.fromEntries(['source','period','cycles','hp','stride','delay','vary','out']
      .map(key => [key, {type:'string'}]));
    const { values: v, positionals } = parseArgs({allowPositionals:true, options: {
      ...options, single: {type:'boolean'},
    }});
    if (positionals.length !== 1 || !v.source || !/^\d+\.\.\d+$/.test(v.period) || !v.cycles || (v.single && !v.out))
      throw Error('bun tools/endaxis/search.mjs plan.json --source ENDAXIS_DIR --period MIN..MAX --cycles N [--stride N] [--delay N] [--vary step-3,step-4=15,30] [--hp HP] [--out project.json [--single]]');
    const [min, max] = v.period.split('..').map(Number);
    const {report, output, single} = search(readFileSync(positionals[0], 'utf8'), await backend(v.source), {
      min, max, cycles: Number(v.cycles), stride: Number(v.stride ?? 1), delay: Number(v.delay ?? 0),
      vary: v.vary, hp: v.hp === undefined ? undefined : Number(v.hp),
    });
    console.log(JSON.stringify(report, null, 2));
    if (!report.ok) process.exitCode = 2;
    else if (v.out) writeFileSync(v.out, v.single ? single : output, {flag:'wx'});
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
