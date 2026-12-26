// Project a verified run back to the source language and a compact Agent trace.
const action = step => step.actor + '/' + step.action;

export function eventSummary(steps, bindings, checks) {
  return bindings.map(b => {
    const rows = checks.filter(c => c.line === b.line);
    const first = rows.find(r => !r.matched);
    const source = steps[(b.fromStep ?? b.step) - 1];
    const target = steps[b.step - 1];
    return { line: b.line, rule: b.event === 'ready' ? 'when' : 'after',
      source: action(source) + '.' + b.event, sourceLine: source.line,
      action: action(target), actionLine: target.line, observed: b.observed, delay: b.delay, frame: b.frame,
      matched: rows.filter(r => r.matched).length, total: rows.length,
      firstFailure: first ?? null };
  });
}

// Recompile the frozen program without searching. Preserve assertions and
// event dependencies. Every auto-generated attack is now an explicit input.
export function lockAxis(report, sheet) {
  const { bindings, expect, steps } = report.axis;
  const lines = ['team ' + sheet.members.map(m => m.name).join(' '), ''];
  for (const m of sheet.members) {
    lines.push('gear ' + m.name + '/' + m.loadout.map(x => x.id).join('/') +
      '  # ' + m.loadout.map(x => x.name).join(' / '));
  }
  if (expect.length) lines.push('', 'expect ' + expect.map(s => s.slice(2)).join(' '));
  lines.push('', 'rotation ' + report.period + 'f');
  const named = new Set(bindings.map(b => b.fromStep).filter(Boolean));
  for (const [i, step] of steps.entries()) {
    const input = sheet.steps[i];
    const label = named.has(i + 1) ? 's' + (i + 1) + ': ' : '';
    const b = bindings.find(b => b.step === i + 1);
    const branch = input.skill_id ? ':' + input.skill_id : '';
    const body = action(step) + branch + (input.instruction ? ' ' + input.instruction : '');
    if (b) {
      const rule = b.event === 'ready' ? 'when ' + action(step) + '.ready' : 'after s' + b.fromStep + '.hit';
      lines.push('  ' + label + rule + ' +' + b.delay + 'f', '    ' + body);
    } else {
      lines.push('  ' + label + (input.situational ? '?' : step.frame + 'f') + ' ' + body);
    }
  }
  if (sheet.tip) lines.push('', 'tip ' + sheet.tip);
  return lines.join('\n') + '\n';
}

export function human(s) {
  const r = s.review;
  const lines = [(s.ok ? '[PASS]' : '[FAIL]') + ' ' + r.cycles + ' 轮 · ' + r.period + 'f · ' + r.fps + ' FPS'];
  for (const row of s.equipment) lines.push(row.actor + ' 5/5  ' + row.slots.join(' / '));
  for (const e of s.events) {
    lines.push('L' + e.line + ' ' + e.rule + ' ' + e.source + '  ' + e.observed + 'f +' + e.delay +
      'f → ' + e.frame + 'f ' + e.action + '  ' + e.matched + '/' + e.total);
    if (e.firstFailure) lines.push('  第 ' + e.firstFailure.round + ' 轮事件核对失败');
  }
  for (const a of s.adjustments)
    lines.push('L' + a.line + ' 普攻第 ' + a.segment + ' 段 ' + a.from + 'f → ' + a.frame + 'f');
  if (s.search) {
    const q = s.search;
    lines.push('配装 ' + q.loadouts + ' 套 · 尝试 ' + q.tried + '/' + q.candidates + ' 组 · 通过 ' + q.passed +
      (q.selected ? ' · 选中 #' + q.selected + (q.objective ? '（通过者中木桩掉血最高）' : '') : ' · 本次候选均未通过'));
    for (const a of q.preview) {
      const delays = Object.entries(a.choice).map(([l, v]) => 'L' + l + ' +' + v + 'f').join(' ');
      lines.push('  #' + a.loadout + ' ' + delays + ' ' + (a.ok ? 'PASS ' + Math.round(a.hpLoss)
        : 'FAIL ' + (problem(a.firstProblem) || a.error || a.violations.map(v => v.reason).join('、'))));
    }
    if (q.tried > q.preview.length) lines.push('  其余尝试见 --report 的 axis.search.attempts');
  }
  if (r.firstProblem) lines.push('首错 ' + problem(r.firstProblem));
  if (r.violations.length) lines.push('验收 ' + (s.failedExpectationLine ? 'L' + s.failedExpectationLine + ' ' : '') +
    r.violations.map(v => v.reason).join('、'));
  if (s.skippedLines.length) lines.push('择机跳过 ' + s.skippedLines.map(n => 'L' + n).join(' '));
  for (const w of s.warnings) lines.push('L' + w.line + ' ' + w.code + ' ' + w.message);
  lines.push('木桩掉血 ' + Math.round(s.hpLoss) + ' · 技力净变化 ' + r.spDelta.toFixed(2) +
    ' · 连携 ' + r.combos + ' · 切人 ' + r.switches + ' · 起手 ' + r.started + '/' + r.planned);
  return lines.join('\n');
}

function problem(p) {
  if (!p) return '';
  const src = p.source;
  const where = src ? '第 ' + src.round + ' 轮 L' + src.line + ' ' + action(src) +
    (src.segment ? ' 第' + src.segment + '段' : '') + ' ' : '';
  return where + (p.frame == null ? '' : p.frame + 'f ') + p.event +
    (p.actualOperation ? ' → ' + p.actualOperation : '');
}
