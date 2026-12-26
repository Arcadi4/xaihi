// Resolve a fixed period using actual prefix receipts. Check the resulting schedule
// against the full, uninterrupted battle, including later rounds and same-frame order.
import { convert, castSource } from './export.mjs';
import { MAX_PROBES, rehearse } from './loop.mjs';

export class Unschedulable extends Error {}

// Cartesian product in source order. Each declared integer frame is a candidate.
export function offsets(steps) {
  let choices = [{}];
  for (const { wait } of steps) {
    if (!wait) continue;
    if (!Number.isSafeInteger(wait.delay) || !Number.isSafeInteger(wait.maxDelay) ||
        wait.delay < 0 || wait.maxDelay < wait.delay)
      throw Error(`第 ${wait.line} 行偏移范围无效`);
    if (wait.maxDelay === wait.delay) continue;
    const width = wait.maxDelay - wait.delay + 1;
    if (width * choices.length > MAX_PROBES)
      throw Error(`第 ${wait.line} 行偏移组合超过 ${MAX_PROBES}，请缩小范围`);
    choices = choices.flatMap(c => Array.from({ length: width },
      (_, i) => ({ ...c, [wait.line]: wait.delay + i })));
  }
  return choices;
}

function fail(file, rule, message) {
  throw new Unschedulable(`${file}:${rule.line}: E_EVENT ${message}`);
}

function firstEvidence(events, binding, period, round) {
  const start = (round - 1) * period;
  const id = 'r' + round + '-step-' + binding.fromStep;
  return events.find(e => e.frame >= start && e.frame < start + period &&
    e.sourceId === binding.track &&
    (binding.event === 'ready'
      ? e.event === 'ComboWindowOpened' && e.data.nextSkillKey === binding.skill &&
        e.frame >= start + binding.fromFrame
      : e.event === 'DamageApplied' && e.data.castId === id && e.targetId === binding.target));
}

function probe(plan, count, api, hp) {
  const prefix = { ...plan.sheet, steps: plan.sheet.steps.slice(0, count) };
  const { text } = convert(prefix, api);
  let events;
  const { report } = rehearse(text, api, { period: plan.period, cycles: 1, hp,
    onEvents: log => { events = log; } });
  return { text, events, report };
}

// Move only the automatic continuation and its explicit dependents. Never
// cross another input or silently alter an absolute time or a resolved event.
function shift(plan, index, delta) {
  const moved = new Set([index]);
  const occupied = new Set();
  let previous = 0;
  for (const [i, step] of plan.steps.entries()) {
    if (step.frame === null) continue;
    if (moved.has(step.relativeToStep - 1)) moved.add(i);
    const frame = step.frame + (moved.has(i) ? delta : 0);
    const key = JSON.stringify([step.actor, frame]);
    if (frame < previous || frame >= plan.period || occupied.has(key)) return false;
    previous = frame;
    occupied.add(key);
  }
  for (const i of moved) {
    const step = plan.steps[i];
    step.frame += delta;
    plan.sheet.steps[i].at_seconds = step.frame / plan.fps;
  }
  return true;
}

// The catalog uses skill-local frames. Hit pauses can delay an operable
// boundary in battle. Only probe a shorter prefix on an actual blocked input.
function prepare(plan, start, count, api, hp, adjustments) {
  let result = probe(plan, count, api, hp);
  for (let i = start; i < count; i++) {
    const step = plan.steps[i];
    if (!(step.segment > 1)) continue;
    const previous = 'r1-step-' + step.relativeToStep;
    const blocked = result.events.some(e => e.event === 'SkillInputCannotInterruptCurrentSkill' &&
      e.data.castId === 'r1-step-' + (i + 1) && e.data.currentCastId === previous);
    if (!blocked) continue;
    const { events } = probe(plan, i, api, hp);
    const boundary = events.find(e => e.event === 'SkillOperableBoundaryReached' &&
      e.data.castId === previous)?.frame;
    const from = step.frame;
    if (boundary === undefined || boundary < from || !shift(plan, i, boundary + 1 - from)) break;
    adjustments.push({ line: step.line, segment: step.segment, from, boundary, frame: step.frame });
    result = probe(plan, count, api, hp);
  }
  return result;
}

export function resolve(plan, api, hp, file, choice) {
  const bindings = [], adjustments = [];
  let start = 0;
  for (const [i, step] of plan.steps.entries()) {
    if (!step.wait) continue;
    const rule = { ...step.wait, delay: choice[step.wait.line] ?? step.wait.delay };
    if (!i) fail(file, rule, '此前没有固定输入，无法取得事件证据');
    const { text, events, report } = prepare(plan, start, i, api, hp, adjustments);
    start = i + 1;
    const scene = JSON.parse(text).scenarios[0];
    const input = plan.sheet.steps[i];
    const previous = plan.steps[i - 1].frame;
    const binding = { ...rule, step: i + 1, actionLine: step.line };
    if (rule.event === 'ready') {
      const track = scene.tracks[input.slot - 1];
      const actor = api.db.getOperator(track.operator.operatorSlug);
      binding.track = track.id;
      binding.skill = castSource(actor, input.action, input.skill_id, api).skillKey;
      binding.fromFrame = previous;
    } else if (rule.event === 'hit') {
      const idx = plan.sheet.steps.findIndex(s => s.source_line === rule.fromLine);
      if (idx < 0 || idx >= i) fail(file, rule, '未找到命中来源');
      binding.fromStep = idx + 1;
      binding.track = scene.tracks[plan.sheet.steps[idx].slot - 1].id;
      binding.target = scene.level.enemy.id;
    } else fail(file, rule, '未知事件');
    const evidence = firstEvidence(events, binding, plan.period, 1);
    const invalid = report.problems.find(p => p.id === 'r1-step-' + binding.fromStep);
    if (invalid) fail(file, rule, `第 ${rule.fromLine} 行来源动作失败 ${invalid.event}`);
    if (!evidence) fail(file, rule, rule.event === 'ready'
      ? `此前输入未使 ${step.actor} 在 ${previous}f 起新开连携窗口`
      : `未观测到第 ${rule.fromLine} 行对目标造成伤害`);
    const frame = evidence.frame + rule.delay;
    const next = plan.steps.slice(i + 1).find(s => s.frame !== null);
    if (frame < previous || frame >= plan.period || (next && next.frame < frame))
      fail(file, rule, `求得 ${frame}f，超出相邻输入或单轮范围`);
    const other = plan.steps.find(s => s.actor === step.actor && s.frame === frame);
    if (other) fail(file, rule, `与第 ${other.line} 行同一干员同帧 ${frame}f`);
    step.frame = frame;
    input.at_seconds = frame / plan.fps;
    delete input.wait;
    bindings.push({ ...binding, observed: evidence.frame, frame });
  }
  if (plan.steps.slice(start).some(s => s.segment > 1))
    prepare(plan, start, plan.steps.length, api, hp, adjustments);
  return { bindings, adjustments };
}

export function verifyEvents(events, bindings, period, cycles) {
  const checks = [];
  for (let round = 1; round <= cycles; round++) {
    for (const binding of bindings) {
      const e = firstEvidence(events, binding, period, round);
      const frame = (round - 1) * period + binding.frame;
      const id = 'r' + round + '-step-' + binding.step;
      const start = events.find(ev => ev.event === 'SkillStarted' && ev.data.castId === id);
      const windowId = e?.data.windowSequence;
      const consumed = binding.event !== 'ready' || (Number.isInteger(windowId) &&
        events.some(w => w.frame === frame && w.event === 'ComboWindowConsumed' &&
          w.sourceId === binding.track && w.data.nextSkillKey === binding.skill &&
          w.data.windowSequence === windowId && w.sequence > e.sequence));
      const matched = consumed && !!e && e.frame + binding.delay === frame &&
        !!start && start.frame === frame && e.sequence < start.sequence;
      checks.push({ round, id, line: binding.line, frame, observed: e?.frame ?? null,
        delay: binding.delay, windowId, matched });
    }
  }
  return checks;
}
