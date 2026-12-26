// Trusted local adapter. The axis contains data only. It never chooses a binary or module.
import { parseArgs } from 'node:util';
import { existsSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { convert } from './export.mjs';
import { backend, rehearse } from './loop.mjs';
import { resolve as schedule, verifyEvents, offsets, Unschedulable } from './schedule.mjs';
import { observe, locate } from './observations.mjs';
import { equipment, loadouts, validateGear } from './loadouts.mjs';
import { eventSummary, human, lockAxis } from './output.mjs';
import { fingerprint } from './revision.mjs';

function invoke(binary, args, input) {
  const result = Bun.spawnSync([binary, ...args], {
    stdin: input === undefined ? 'ignore' : Buffer.from(JSON.stringify(input)),
    stdout: 'pipe', stderr: 'pipe',
  });
  if (!result.success) throw Error(result.stderr.toString().trim() || 'xaihi 运行失败');
  return JSON.parse(result.stdout.toString());
}

export async function run(file, opts) {
  const outputs = [opts.report, opts.project, opts.sheet, opts.lock].filter(p => p !== undefined).map(p => resolve(p));
  if (new Set(outputs).size !== outputs.length || outputs.some(p => existsSync(p)))
    throw Error('报告、配队单、项目和固定轴须指定不同的新文件');
  const cli = opts.cli ?? 'xaihi';
  const args = ['compile', '--emit', '-'];
  if (opts.bundle) args.push('--bundle', opts.bundle);
  if (opts.cache) args.push('--cache', opts.cache);
  if (opts.owned) args.push('--owned');
  const plan = invoke(cli, [...args, '--', file]);
  if (plan.schema !== 'xaihi.compile.v1' || !plan.ok || plan.simulated !== false)
    throw Error('需要成功的 xaihi.compile.v1 编译结果');
  validateGear(plan, file);
  const choices = offsets(plan.steps);
  const api = await backend(opts.source);
  const hp = opts.hp === undefined ? undefined : Number(opts.hp);
  const cycles = Number(opts.cycles ?? 1);
  const teams = loadouts(plan, api, choices.length, opts.candidates);
  delete plan.gearPool;
  delete plan.sheet.pendingEquipment;
  const attempts = [];
  let selected, winner;
  search: for (const [k, team] of teams.entries()) {
    for (const choice of choices) {
      const candidate = structuredClone(plan);
      candidate.sheet.members.forEach((m, i) => { m.loadout = team[i]; });
      const id = { loadout: k + 1, choice };
      let result;
      try {
        result = trial(candidate, api, hp, file, choice, cycles, cli);
      } catch (error) {
        if (!(error instanceof Unschedulable)) throw error;
        attempts.push({ ...id, ok: false, error: error.message });
        continue;
      }
      const { ok, firstProblem, violations } = result.review;
      const hpLoss = result.summary.hpLoss;
      const attempt = { ...id, ok, hpLoss, firstProblem, violations };
      attempts.push(attempt);
      if (!selected) selected = result;
      if (ok && (!winner || hpLoss > selected.summary.hpLoss)) {
        selected = result;
        winner = attempt;
        if (!plan.optimize) break search;
      }
    }
  }
  if (!selected) throw Error(attempts.length + ' 组均无法排入单轮。首错 ' + attempts[0].error);
  const { report, text, sheet, summary } = selected;
  if (choices.length > 1 || plan.optimize) {
    const search = { candidates: choices.length * teams.length, tried: attempts.length,
      passed: attempts.filter(a => a.ok).length, loadouts: teams.length,
      objective: plan.optimize, selected: winner?.loadout ?? null, winner: winner?.choice ?? null };
    report.axis.search = { ...search, attempts, teams: teams.map(team => team.map(kit => kit.map(x => x.id))) };
    const preview = attempts.slice(0, 5);
    if (winner && !preview.includes(winner)) preview[preview.length - 1] = winner;
    summary.search = { ...search, preview };
  }
  if (opts.lock && summary.ok) writeFileSync(opts.lock, lockAxis(report, sheet), { flag: 'wx' });
  if (opts.report) writeFileSync(opts.report, JSON.stringify(report, null, 2), { flag: 'wx' });
  if (opts.sheet) writeFileSync(opts.sheet, JSON.stringify(sheet, null, 2), { flag: 'wx' });
  if (opts.project) writeFileSync(opts.project, text, { flag: 'wx' });
  return summary;
}

function trial(plan, api, hp, file, choice, cycles, cli) {
  const { bindings, adjustments } = schedule(plan, api, hp, file, choice);
  const { text, skipped } = convert(plan.sheet, api);
  const tracks = JSON.parse(text).scenarios[0].tracks;
  const builds = equipment(plan.sheet, tracks);
  for (const track of tracks) for (const cast of track.skillCasts) {
    const step = plan.sheet.steps[Number(cast.id.slice(5)) - 1];
    if (step.segment && !step.skill_id) step.skill_id = cast.source.skillKey;
  }
  let observations, checks;
  const { report, hpLoss } = rehearse(text, api, {
    period: plan.period, cycles, hp,
    onEvents: events => {
      observations = observe(events, plan);
      checks = verifyEvents(events, bindings, plan.period, cycles);
    },
  });
  for (const check of checks) {
    if (!check.matched) report.problems.push({ event: 'EventTimingMismatch', ...check });
  }
  report.ok = !report.problems.length;
  const skippedLines = skipped.map(n => plan.steps[n - 1].line);
  locate(report, plan, tracks, observations);
  report.axis = { observations, bindings, adjustments, checks, version: plan.version, fingerprint: fingerprint([plan.sheet, plan.expect, ...bindings]),
    skippedLines, expect: plan.expect, steps: plan.steps, builds: tracks.map(
      ({ operator, weapon, gears, initialState }) => ({ operator, weapon, gears, initialState })) };
  // The Rust checker consumes battle results and the actual builds. Keep the
  // much larger event observations in the selected full report only.
  const review = invoke(cli, ['review', 'endaxis', '--report', '-', ...plan.expect],
    { ...report, axis: { builds: report.axis.builds } });
  if (review.schema !== 'xaihi.review.v1') throw Error('未知验收格式');
  const summary = { schema: 'xaihi.run.v1', ok: review.ok, simulated: true,
    axis: report.axis.fingerprint, warnings: plan.warnings, version: plan.version, skippedLines, minSp: report.minSp, hpLoss,
    equipment: builds, events: eventSummary(plan.steps, bindings, checks),
    bindings, adjustments, eventChecks: checks.length, gearDamageEvents: observations.damage.length,
    firstRoundWindows: observations.windows.filter(w => w.consumed < plan.period),
    failedExpectationLine: review.violations.length
      ? plan.expectLines?.[review.violations[0].check] ?? plan.expectLine : null, review };
  return { summary, review, text, report, sheet: plan.sheet };
}

if (import.meta.main) {
  try {
    const { positionals, values } = parseArgs({ allowPositionals: true, options: {
      ...Object.fromEntries(['source','cli','cycles','hp','cache','bundle','report','project','sheet','lock','candidates']
        .map(key => [key, { type: 'string' }])),
      owned: { type: 'boolean' }, human: { type: 'boolean' },
    } });
    if (positionals.length !== 1 || positionals[0] === '-' || !values.source)
      throw Error('bun --no-install tools/endaxis/run.mjs FILE.axis --source ENDAXIS_DIR [--cli FILE] [--cycles N] [--hp HP] [--bundle XAIP | --cache DIR] [--owned] [--report FILE] [--project FILE] [--sheet FILE] [--lock FILE] [--candidates N] [--human]');
    const result = await run(positionals[0], values);
    console.log(values.human ? human(result) : JSON.stringify(result));
    if (!result.ok) process.exitCode = 2;
  } catch (e) {
    console.error(e.message);
    process.exitCode = 1;
  }
}
