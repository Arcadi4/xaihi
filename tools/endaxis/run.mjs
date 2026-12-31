// Trusted local adapter. The axis contains data only. It never chooses a binary or module.
import { parseArgs } from 'node:util';
import { existsSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { convert } from './export.mjs';
import { better, periods, efficiency } from './efficiency.mjs';
import { backend, rehearse, MAX_PROBES } from './loop.mjs';
import { resolve as schedule, verifyEvents, offsets, Unschedulable } from './schedule.mjs';
import { observe, locate, castTimeline } from './observations.mjs';
import { equipment, loadouts, validateGear } from './loadouts.mjs';
import { eventSummary, human, lockAxis } from './output.mjs';
import { diagnose } from './trace.mjs';
import { fingerprint } from './revision.mjs';

function invoke(binary, args, input) {
  const result = Bun.spawnSync([binary, ...args], {
    stdin: input === undefined ? 'ignore' : Buffer.from(JSON.stringify(input)),
    stdout: 'pipe', stderr: 'pipe',
  });
  if (!result.success) throw Error(result.stderr.toString().trim() || 'xaihi 运行失败');
  return JSON.parse(result.stdout.toString());
}

function compileVariants(file, opts, cli) {
  const args = ['compile', '--emit', '-'];
  if (opts.bundle) args.push('--bundle', opts.bundle);
  if (opts.cache) args.push('--cache', opts.cache);
  if (opts.owned) args.push('--owned');
  const cycles = Number(opts.cycles ?? 1);
  const files = [file, ...(opts.compare ?? [])];
  if (files.length > MAX_PROBES) throw Error('轴数量超过 ' + MAX_PROBES);
  const variants = [];
  let contract, pool;
  for (const path of files) {
    const plan = invoke(cli, [...args, '--', path]);
    if (plan.schema !== 'xaihi.compile.v1' || !plan.ok || plan.simulated !== false)
      throw Error('需要成功的 xaihi.compile.v1 编译结果');
    validateGear(plan, path);
    const key = JSON.stringify([plan.team, plan.sheet.members.map(m => m.loadout), plan.expect, plan.optimize, plan.defaultOptimize]);
    if (contract && contract !== key) throw Error('--compare 需要相同队伍、配装约束、验收条件和优化目标');
    contract = key;
    const choices = offsets(plan.steps);
    for (const period of periods(opts.periods, plan.period, cycles, choices.length))
      for (const choice of choices) variants.push({ plan, path, period, choice });
    if (variants.length > MAX_PROBES) throw Error('轴、周期和偏移组合超过 ' + MAX_PROBES);
    delete plan.sheet.pendingEquipment;
    pool ??= plan.gearPool;
    delete plan.gearPool;
  }
  const plan = variants[0].plan;
  const objective = plan.defaultOptimize && (opts.periods || files.length > 1) ? 'period dps' : plan.optimize;
  return { variants, objective, pool, cycles };
}

export async function run(file, opts) {
  const outputs = [opts.report, opts.project, opts.sheet, opts.lock].filter(p => p !== undefined).map(p => resolve(p));
  if (new Set(outputs).size !== outputs.length || outputs.some(p => existsSync(p)))
    throw Error('报告、配队单、项目和固定轴须指定不同的新文件');
  const cli = opts.cli ?? 'xaihi';
  const { variants, objective, pool, cycles } = compileVariants(file, opts, cli);
  const api = await backend(opts.source);
  const hp = opts.hp === undefined ? undefined : Number(opts.hp);
  const teams = loadouts({ ...variants[0].plan, gearPool: pool }, api, variants.length, opts.candidates);
  const attempts = [];
  let selected, winner;
  search: for (const [k, team] of teams.entries()) {
    for (const { plan, path, period, choice } of variants) {
      const candidate = structuredClone(plan);
      candidate.period = candidate.sheet.period_frames = period;
      candidate.sheet.members.forEach((m, i) => { m.loadout = team[i]; });
      const id = { loadout: k + 1, choice, period, file: path, comboPriority: plan.sheet.combo_priority };
      const outside = plan.steps.find(s => s.frame >= period);
      if (outside) {
        attempts.push({ ...id, ok: false, error: 'L' + outside.line + ' 超出周期' });
        continue;
      }
      let result;
      try {
        result = trial(candidate, api, hp, path, choice, cycles, cli, opts.trace !== undefined, !!opts.report);
      } catch (error) {
        if (!(error instanceof Unschedulable)) throw error;
        attempts.push({ ...id, ok: false, error: error.message });
        continue;
      }
      const { ok, firstProblem, violations } = result.review;
      const hpLoss = result.summary.hpLoss;
      const { scores } = result.summary.efficiency;
      const attempt = { ...id, ok, hpLoss, scores, spDelta: result.review.spDelta, firstProblem, violations };
      attempts.push(attempt);
      if (!selected) selected = result;
      if (ok && (!winner || better(scores, winner.scores, objective))) {
        selected = result;
        winner = attempt;
        if (!objective) break search;
      }
    }
  }
  if (!selected) throw Error(attempts.length + ' 组均无法排入单轮。首错 ' + attempts[0].error);
  const { report, text, sheet, summary } = selected;
  if (variants.length > 1 || objective) {
    const search = { candidates: variants.length * teams.length, tried: attempts.length,
      passed: attempts.filter(a => a.ok).length, loadouts: teams.length,
      objective, file: winner?.file ?? null, period: winner?.period ?? null, selected: winner?.loadout ?? null, winner: winner?.choice ?? null };
    report.axis.search = { ...search, attempts, teams: teams.map(team => team.map(kit => kit.map(x => x.id))) };
    const preview = attempts.slice(0, 5);
    if (winner && !preview.includes(winner)) preview[preview.length - 1] = winner;
    summary.search = { ...search, preview };
  }
  if (opts.trace !== undefined) {
    report.axis.trace = await diagnose(api, opts.trace, selected);
    const { conditions, hits, lineage, ...trace } = report.axis.trace;
    const { nodes, graphs, copies, ...context } = lineage;
    summary.trace = { ...trace, conditionCount: conditions.length,
      lineage: { ...context, copies: copies.filter(c => c.castId !== trace.id),
        nodeCount: nodes.length, graphCount: graphs.length },
      hits: hits.map(({ appliedDamageModifiers, ...hit }) => hit) };
  }
  if (opts.lock && summary.ok) writeFileSync(opts.lock, lockAxis(report, sheet), { flag: 'wx' });
  if (opts.report) {
    // Keep the exact document opened for the selected continuous simulation.
    // --project remains the single-cycle input used by loop.mjs.
    report.axis.endaxisProject = selected.output;
    writeFileSync(opts.report, JSON.stringify(report, null, 2), { flag: 'wx' });
  }
  if (opts.sheet) {
    // Retain the actual defaults used by this run separately from requested potentials.
    const members = sheet.members.map((m, i) => {
      const { operator, weapon } = report.axis.builds[i];
      return { ...m, simulated_potential: operator.potential, weapon_potential: weapon?.potential };
    });
    writeFileSync(opts.sheet, JSON.stringify({ ...sheet, members }, null, 2), { flag: 'wx' });
  }
  if (opts.project) writeFileSync(opts.project, text, { flag: 'wx' });
  return summary;
}

function trial(plan, api, hp, file, choice, cycles, cli, trace, keepTimeline) {
  const { bindings, adjustments } = schedule(plan, api, hp, file, choice);
  const { text, skipped } = convert(plan.sheet, api, { hp });
  const tracks = JSON.parse(text).scenarios[0].tracks;
  const builds = equipment(plan.sheet, tracks);
  for (const track of tracks) for (const cast of track.skillCasts) {
    const step = plan.sheet.steps[Number(cast.id.slice(5)) - 1];
    if (step.segment && !step.skill_id) step.skill_id = cast.source.skillKey;
  }
  let observations, checks, receipts, timeline;
  const { report, hpLoss, verified, output } = rehearse(text, api, {
    period: plan.period, cycles,
    onEvents: events => {
      if (trace) receipts = events;
      if (keepTimeline) timeline = castTimeline(events, plan, tracks, api.db);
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
  const stats = efficiency(report, tracks, plan.sheet.members, verified, observations);
  report.axis = { timeline, rank: plan.rank, comboPriority: plan.sheet.combo_priority,
    efficiency: stats, verified, observations, bindings, adjustments, checks, version: plan.version, fingerprint: fingerprint([plan.sheet, plan.expect, ...bindings]),
    skippedLines, expect: plan.expect, steps: plan.steps, builds: tracks.map(
      ({ operator, weapon, gears, initialState }) => ({ operator, weapon, gears, initialState })) };
  // The Rust checker consumes battle results and the actual builds. Keep the
  // much larger event observations in the selected full report only.
  const review = invoke(cli, ['review', 'endaxis', '--report', '-', ...plan.expect],
    { ...report, axis: { builds: report.axis.builds } });
  if (review.schema !== 'xaihi.review.v1') throw Error('未知验收格式');
  const summary = { schema: 'xaihi.run.v1', ok: review.ok, simulated: true,
    axis: report.axis.fingerprint, efficiency: stats, warnings: plan.warnings, version: plan.version, skippedLines, minSp: report.minSp, hpLoss,
    comboPriority: report.axis.comboPriority, equipment: builds, events: eventSummary(plan.steps, bindings, checks),
    bindings, adjustments, eventChecks: checks.length, gearDamageEvents: observations.damage.length,
    firstRoundWindows: observations.windows.filter(w => w.consumed < plan.period),
    failedExpectationLine: review.violations.length
      ? plan.expectLines?.[review.violations[0].check] ?? plan.expectLine : null, review };
  return { summary, review, text, report, sheet: plan.sheet, output, receipts };
}

if (import.meta.main) {
  try {
    const { positionals, values } = parseArgs({ allowPositionals: true, options: {
      ...Object.fromEntries(['source','cli','cycles','hp','cache','bundle','report','project','sheet','lock','candidates','periods','trace']
        .map(key => [key, { type: 'string' }])),
      compare: { type: 'string', multiple: true }, owned: { type: 'boolean' }, human: { type: 'boolean' },
    } });
    if (positionals.length !== 1 || positionals[0] === '-' || !values.source)
      throw Error('bun --no-install tools/endaxis/run.mjs FILE.axis --source ENDAXIS_DIR [--cli FILE] [--cycles N] [--hp HP] [--bundle XAIP | --cache DIR] [--owned] [--report FILE] [--project FILE] [--sheet FILE] [--lock FILE] [--candidates N] [--compare FILE] [--periods MIN..MAX:STEP] [--trace ROUND:LINE[:SEGMENT]] [--human]');
    const result = await run(positionals[0], values);
    console.log(values.human ? human(result) : JSON.stringify(result));
    if (!result.ok) process.exitCode = 2;
  } catch (e) {
    console.error(e.message);
    process.exitCode = 1;
  }
}
