// Project a verified run back to the source language and a compact Agent trace.
const action = step => step.actor + '/' + step.action;
const sourceLabel = s => s ? '第' + s.round + '轮 L' + s.line + ' ' + action(s) +
  (s.segment ? ' 第' + s.segment + '段' : '') : '来源未记录';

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
  if (sheet.combo_priority) lines.push('combo-priority ' + sheet.combo_priority.join(' '));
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
  if (r.firstProblem) lines.push('首错 ' + problem(r.firstProblem));
  if (r.violations.length) lines.push('验收 ' + (s.failedExpectationLine ? 'L' + s.failedExpectationLine + ' ' : '') +
    r.violations.map(v => v.reason).join('、'));
  if (s.trace) lines.push(...traceLines(s.trace));
  if (s.comboPriority) lines.push('同帧连携优先级 ' + s.comboPriority.join(' → '));
  if (!s.trace) {
    for (const row of s.equipment) lines.push(row.actor + ' 5/5  ' + row.slots.join(' / '));
  }
  for (const e of s.events) {
    if (s.trace && !e.firstFailure && e.actionLine !== s.trace.source.line && e.sourceLine !== s.trace.source.line) continue;
    lines.push('L' + e.line + ' ' + e.rule + ' ' + e.source + '  ' + e.observed + 'f +' + e.delay +
      'f → ' + e.frame + 'f ' + e.action + '  ' + e.matched + '/' + e.total);
    if (e.firstFailure) lines.push('  第 ' + e.firstFailure.round + ' 轮事件核对失败');
  }
  for (const a of s.adjustments)
    lines.push('L' + a.line + ' 普攻第 ' + a.segment + ' 段 ' + a.from + 'f → ' + a.frame + 'f');
  if (s.search?.candidates > 1) {
    const q = s.search;
    lines.push('配装 ' + q.loadouts + ' 套 · 尝试 ' + q.tried + '/' + q.candidates + ' 组 · 通过 ' + q.passed +
      (q.selected ? ' · 选中 #' + q.selected + ' ' + q.file + (q.objective ? ' · 优先级 ' + q.objective : '') : ' · 本次候选均未通过'));
    for (const a of q.preview) {
      const delays = Object.entries(a.choice).map(([l, v]) => 'L' + l + ' +' + v + 'f').join(' ');
      lines.push('  #' + a.loadout + ' ' + a.file + ' ' + a.period + 'f ' + delays + ' ' + (a.ok ? 'PASS ' + Math.round(a.scores.dps) + ' DPS'
        : 'FAIL ' + (problem(a.firstProblem) || a.error || a.violations.map(v => v.reason).join('、'))));
    }
    if (q.tried > q.preview.length) lines.push('  其余尝试见 --report 的 axis.search.attempts');
  }
  const { scores } = s.efficiency;
  lines.push((s.ok ? '每分钟' : '未通过，仅供诊断 · 每分钟') + ' 战技 ' + scores.skill_rate.toFixed(2) +
    ' · 连携 ' + scores.combo_rate.toFixed(2) + ' · DPS ' + Math.round(scores.dps));
  if (!s.trace) lines.push(...s.efficiency.actors.map(actorLine));
  lines.push('未到账技力 ' + s.efficiency.spClipped.toFixed(2) + ' · 最低技力 ' + s.minSp.toFixed(2));
  if (s.skippedLines.length) lines.push('择机跳过 ' + s.skippedLines.map(n => 'L' + n).join(' '));
  for (const w of s.warnings) lines.push('L' + w.line + ' ' + w.code + ' ' + w.message);
  lines.push('木桩掉血 ' + Math.round(s.hpLoss) + ' · 技力净变化 ' + r.spDelta.toFixed(2) +
    ' · 连携 ' + r.combos + ' · 切人 ' + r.switches + ' · 起手 ' + r.started + '/' + r.planned);
  return lines.join('\n');
}

function actorLine(a) {
  return '  ' + a.actor + ' 战技 ' + a.skillRate.toFixed(2) +
    ' · 连携 ' + a.comboRate.toFixed(2) + ' · 窗口已用/开启 ' + a.consumed + '/' + a.opened +
    (a.cleared ? ' · 随新窗清除 ' + a.cleared : '') + (a.expired ? ' · 到期 ' + a.expired : '') +
    (a.unresolved ? ' · 未见结局 ' + a.unresolved : '') +
    (a.cooldownShare == null ? '' : ' · 冷却占时 ' + (100 * a.cooldownShare).toFixed(1) + '%') +
    (a.meanWaitFrames == null ? '' : ' · 平均等待 ' + a.meanWaitFrames.toFixed(1) + 'f');
}

// Display named operands as recorded, without evaluating or attributing the formula.
function operands(calc, parentKey) {
  if (!calc) return [];
  if (calc.operation === 'assign')
    return calc.sourceKey ? [calc.sourceKey + '=' + Number(calc.result.toPrecision(6))] : [];
  return ['left', 'right'].flatMap(side => {
    const child = calc[side + 'Calculation'], key = calc[side + 'Key'];
    if (!key) return operands(child);
    // A calculation may overwrite a named value. Show its value at the
    // point of use, never the earlier value inside the nested calculation.
    const row = key === parentKey ? [] : [key + '=' + Number(calc[side].toPrecision(6))];
    return child && child.operation !== 'assign' ? row.concat(operands(child, key)) : row;
  });
}

function traceLines(t) {
  const lines = ['追踪 ' + sourceLabel(t.source) + ' · 图鉴等级 ' + t.catalogRank +
    (t.started ? ' · 回放等级 ' + (t.started.level ?? '未知') : ' · 未见起手') +
    ' · ' + t.receiptCount + ' 条回执一致'];
  const outcomes = new Map();
  for (const c of t.combos) {
    const w = c.window;
    const status = !c.passed ? '条件未通过' : !w ? '条件通过，未关联窗口' :
      w.opened + 'f 开窗 #' + w.id + (w.consumed != null ? '，' + w.consumed + 'f 使用' :
        w.cleared != null ? '，' + w.cleared + 'f 随 #' + w.clearedBy + ' 清除' :
        w.expired != null ? '，' + w.expired + 'f 到期' : '，未见结局');
    const tests = c.checks.filter(x => x.passed === c.passed).map(({ condition: q }) =>
      (q?.tags ?? q?.buffTags)?.join('、') ?? q?.kind).filter(Boolean);
    const row = '  ' + (c.actor ?? '未知干员') + ' ' + (c.response?.name ?? '') + ' ' + status +
      (tests.length ? '（' + (c.passed ? '判真 ' : '判假 ') + tests.join('、') + '）' : '');
    outcomes.set(row, (outcomes.get(row) ?? 0) + 1);
  }
  for (const [row, n] of outcomes) lines.push(row + (n > 1 ? ' ×' + n : ''));
  if (!t.combos.length) lines.push('  未记录此动作触发的连携条件调用，原因未知');
  const verbs = { BuffApplied: '施加', BuffStackChanged: '层数变化', BuffConsumed: '消耗', BuffAbsorbed: '吸收' };
  const swaps = new Map(t.lineage.replacements.map(r => [r.after.sequence, r.before.instanceId]));
  const writes = t.lineage.copies.filter(c => t.buffReads.some(r => r.desiredKey === c.to));
  for (const b of t.lineage.history) lines.push('  ' + b.frame + 'f ' + sourceLabel(b.source) + ' ' +
    (verbs[b.event] ?? b.event) + ' ' + b.targetId + ' ' + (b.buffId ?? '') +
    (b.instanceId == null ? '' : ' #' + b.instanceId) +
    (swaps.has(b.sequence) ? ' 替换 #' + swaps.get(b.sequence) : '') +
    (b.layers == null ? '' : ' ' + (b.previousLayers == null ? '' : b.previousLayers + '→') + b.layers + ' 层') +
    (b.displayCount == null ? '' : ' · 显示值 ' + b.displayCount) +
    writes.filter(c => b.event === 'BuffApplied' && c.subject.ownerId === b.targetId &&
      c.subject.instanceId === b.instanceId).map(c => ' · 写入 ' + c.to + '=' + c.value).join(''));
  for (const r of t.replacements) lines.push('  ' + r.frame + 'f ' + r.buffId + ' 同一次施加中结束 #' +
    r.before.instanceId + '（' + sourceLabel(r.before.source) + '），施加 #' + r.after.instanceId);
  for (const r of t.buffReads) lines.push('  ' + r.frame + 'f 读取 ' + r.desiredKey + ' → ' +
    r.outputKey + '=' + (r.value ?? '未知'));
  if (t.lineage.providers.length) lines.push('  队友提供的命中修正来自 ' + t.lineage.providers.join('、'));
  if (t.lineage.gaps.length) lines.push('  来源缺失 ' + t.lineage.gaps.length + ' 处，详见 lineage.gaps');
  let previous;
  for (const h of t.hits) {
    const values = operands(h.skillMultiplierCalculation).join(' · ');
    lines.push('  ' + h.frame + 'f → ' + h.targetId +
      (h.entity ? ' · 实体 #' + h.entity.ref.instanceId +
        (h.entity.castId === t.id ? ' 本次生成' : ' ← ' + sourceLabel(h.entity.source)) : '') +
      (h.skillMultiplierPercent == null ? '' : ' · 技能倍率 ' + Number(h.skillMultiplierPercent.toFixed(4)) + '%') +
      (h.actualDamage == null ? '' : ' · 实际伤害 ' + h.actualDamage.toFixed(2)) +
      (values ? ' · ' + (values === previous ? '参数同上' : values) : ''));
    previous = values;
  }
  return lines;
}

function shortage(name, need, current) {
  return need == null || current == null ? '' :
    ' · ' + name + ' ' + current.toFixed(2) + '/' + need + '，缺 ' + (need - current).toFixed(2);
}

function problem(p) {
  if (!p) return '';
  const where = p.source ? sourceLabel(p.source) + ' ' : '';
  return where + (p.frame == null ? '' : p.frame + 'f ') + p.event + (p.reason ? ' ' + p.reason : '') +
    shortage('技力', p.spNeed, p.spCurrent) + shortage('终结能量', p.ultimateEnergyNeed, p.ultimateEnergyCurrent) +
    (p.lastSpend?.source ? ' · 上次扣技力 L' + p.lastSpend.source.line + ' ' + action(p.lastSpend.source) : '') +
    (p.spRecovery ? p.spRecovery.reconciled ?
      ' · 余额 ' + p.spRecovery.opening.toFixed(2) + '，随后恢复 ' + p.spRecovery.total.toFixed(2) :
      ' · 技力流水与余额不符' : '') +
    (p.blocker ? ' · 无法打断 L' + p.blocker.line + ' ' + action(p.blocker) : '') +
    (p.expectedActor ? ' · 后端预期 ' + p.expectedActor : '') +
    (p.triggerNotModeled ? ' · 场景未模拟所需触发' : '') +
    (p.remainingFrames != null ? ' · 剩余 ' + p.remainingFrames + 'f' : '') +
    (p.actualOperation ? ' → ' + p.actualOperation : '');
}
