// Run against a separate trusted checkout, including Endaxis's actual file-open boundary.
import assert from 'node:assert/strict';
import { convert, loadEndaxis } from './export.mjs';
import { dataRevision } from './revision.mjs';
import { better, periods, efficiency } from './efficiency.mjs';
import { observe, castTimeline } from './observations.mjs';
import { comboCalls, traceIndex } from './trace.mjs';
import { lineage } from './lineage.mjs';
import { spHistory } from './loop.mjs';
import { moveTogether } from './grid.mjs';
import { offsets, verifyEvents } from './schedule.mjs';

assert.deepEqual(periods('10..19:4', 30, 2, 1), [10,14,18]);
for (const spec of ['0..2:1','1..2:0','1..9001:1','2..1:1','1..65:1','10..x'])
  assert.throws(() => periods(spec, 30, 2, 2));
const fast = { period: 30, dps: 1 }, strong = { period: 60, dps: 2 };
assert(better(fast, strong, 'period dps'));
assert(!better(fast, strong, 'dps period'));
assert(!better(fast, fast, 'period'));
const stats = efficiency({ cycles: 2, period: 30, fps: 30, enemyHp: 100, finalEnemyHp: 90 },
  [{ id: 'a' }, { id: 'b' }], [{ name: 'A' }, { name: 'B' }],
  [{ track: 'a', action: 'battleSkill', spCost: 0 }, { track: 'a', action: 'comboSkill' }],
  { windows: [{ sourceId: 'a', skill: 'c', opened: 0, consumed: 2 }, { sourceId: 'a', skill: 'c', opened: 55 }],
    cooldowns: [{ sourceId: 'a', skill: 'c', frame: 2 }, { sourceId: 'a', skill: 'c', frame: 32, ready: true }],
    spClipped: 0, inflictions: [], consumedBuffs: [] });
assert.deepEqual(stats.scores, { period: 30, damage: 10, dps: 5, skill_rate: 30, combo_rate: 30 });
assert.equal(stats.actors[0].zeroCostSkills, 1);
assert.equal(stats.actors[0].cooldownShare, 0.5);
assert.equal(stats.actors[0].windowUse, 0.5);
assert.equal(stats.actors[1].windowUse, null);
assert.equal(stats.actors[1].cooldownShare, null);

const gain = value => ({ event: 'SpChanged', frame: 5,
  data: { recipient: 'team', gainKind: 'gain', requestedValue: 5, actualValue: value } });
const changes = [gain(3), gain(2)];
const { spRecovery } = spHistory(changes, 1, 5, 8);
assert(spRecovery.reconciled);
assert.equal(spRecovery.gains[0].received, 3);
assert.equal(spRecovery.gains[0].requested, 5);
assert(!spHistory(changes, 2, 5, 8).spRecovery.reconciled);

const burst = { cycles: 2, axis: { steps: [1,2].map(segment => ({ line: 7, frame: 0, segment })) } };
assert.throws(() => traceIndex('1:7', burst), /段数/);
assert.throws(() => traceIndex('3:7:2', burst), /未找到/);
assert.equal(traceIndex('2:7:2', burst).id, 'r2-step-2');
const win = (event, sourceId, windowSequence, nextSkillKey = 'c') => ({
  frame: 9, event: 'ComboWindow' + event, sourceId, data: { windowSequence, nextSkillKey } });
const buff = (event, targetId, castId) => ({ event, frame: 9, targetId,
  data: { buffId: 'same', instanceId: 0, castId } });
const facts = observe([
  win('Opened','a',0),win('Opened','b',1),win('Opened','a',2),win('Opened','a',3),
  win('Expired','a',2),win('Consumed','a',3,'changed'),
  buff('BuffApplied','enemy','r1-step-1'),buff('BuffApplied','ally','r1-step-2'),
  buff('BuffFinished','enemy'),buff('BuffConsumed','enemy','r1-step-2'),
].map((e,sequence) => ({ ...e, sequence })),burst.axis);
const [older, other, expired, used] = facts.windows;
assert.equal(older.clearedBy,3);
assert.equal(other.cleared,undefined);
assert.equal(expired.expired,9);
assert.equal(used.consumedSkill,'changed');
assert.equal(facts.consumedBuffs[0].applications.length,1);
assert.equal(facts.consumedBuffs[0].applications[0].source.segment,1);
const owners = new Map([['a',{ name: 'A', conditions: [{ key: 'k', event: 'hit', skillKey: 'c' }] }]]);
const call = { frame: 9, producer: { ownerId: 'a', actionId: 'native-combo-condition:k' },
  response: { name: 'hit' }, observations: [], callOutcome: { purpose: 'comboCandidate', result: true },
  callId: 0, receiptEnd: 1 };
assert.equal(comboCalls([call], owners, facts.windows)[0].window,null); // same frame, wrong owner
assert.equal(comboCalls([{ ...call, receiptEnd: 0 }], owners, facts.windows)[0].window.id,0);

const waitRange = (line, maxDelay) => ({ wait: { line, delay: 1, maxDelay } });
assert.deepEqual(offsets([waitRange(3, 2), waitRange(5, 2)]),
  [{ 3: 1, 5: 1 }, { 3: 1, 5: 2 }, { 3: 2, 5: 1 }, { 3: 2, 5: 2 }]);
assert.throws(() => offsets([waitRange(3, 16), waitRange(5, 9)]), /128/);
const hit = { event: 'hit', track: 'a', target: 'enemy', step: 2, fromStep: 1, frame: 10, delay: 0 };
const receipts = [1, 2, 3].flatMap(round => [
  { event: 'DamageApplied', sourceId: 'a', targetId: 'other', frame: round * 20 - 12,
    sequence: 0, data: { castId: 'r' + round + '-step-1' } },
  { event: 'DamageApplied', sourceId: 'a', targetId: 'enemy', frame: round * 20 - (round === 2 ? 11 : 10),
    sequence: round === 3 ? 3 : 1, data: { castId: 'r' + round + '-step-1' } },
  { event: 'SkillStarted', frame: round * 20 - 10, sequence: 2, data: { castId: 'r' + round + '-step-2' } },
]);
// Same-frame evidence must precede the input. A later round can drift even with a valid cast.
assert.deepEqual(verifyEvents(receipts, [hit], 20, 3).map(c => c.matched), [true, false, false]);
const ready = { ...hit, event: 'ready', skill: 'combo', fromFrame: 0, delay: 4 };
const window = { sourceId: 'a', data: { nextSkillKey: 'combo', windowSequence: 42 } };
const opened = { ...window, event: 'ComboWindowOpened', frame: 6, sequence: 1 };
const consumed = { ...window, event: 'ComboWindowConsumed', frame: 10, sequence: 3 };
const checkWindow = () => verifyEvents([opened, receipts[2], consumed], [ready], 20, 1)[0].matched;
assert(checkWindow());
consumed.data = { ...window.data, windowSequence: 43 };
assert(!checkWindow());

const api = await loadEndaxis(process.argv[2]);

// Reused instance number on a different target, same-frame future stack,
// and an unaddressed consumption must not be joined to the selected input.
const historyEvent = (sequence, event, targetId, castId, extra = {}) => ({
  sequence, frame: 5, event, targetId, data: { castId, buffId: 'state', instanceId: 1, ...extra },
});
const sampleId = 'r2-step-1';
const chain = await lineage({ load: api.load, id: sampleId, owners: new Map(),
  axis: { steps: [{ line: 7, frame: 5 }] }, buffReads: [],
  inspect: () => ({ copies: [], replacements: [] }),
  receipts: [
    historyEvent(0, 'BuffApplied', 'enemy', 'r1-step-1', { layers: 1 }),
    historyEvent(1, 'BuffApplied', 'other', 'r1-step-1', { layers: 3 }),
    historyEvent(2, 'BuffConsumed', 'enemy', sampleId),
    historyEvent(3, 'BuffStackChanged', 'enemy', 'r1-step-1', { delta: 1 }),
    historyEvent(4, 'BuffConsumed', 'enemy', sampleId, { instanceId: null }),
  ] });
assert.deepEqual(chain.history.map(row => row.sequence), [0, 2, 4]);
assert.equal(chain.history[0].source.round, 1);
assert(chain.gaps.some(g => g.sequence === 4 && g.reason === 'missingInstance'));
const sheet = {
  schema: 'xaihi.team.v1', main_slot: 1,
  members: ['chr_0039_mimino', 'chr_0015_lifeng', 'chr_0003_endminf', 'chr_0009_azrila']
    .map((id, i) => ({ slot: i + 1, source_ids: [id], name: id })),
  steps: [
    { slot: 1, action: '战技', at_seconds: 0 },
    { slot: 2, action: '战技', at_seconds: 0.81 },
    { slot: 1, action: '连携', at_seconds: 3.5 },
    { slot: 3, action: '连携', at_seconds: 5.53 },
    { slot: 4, action: '连携', situational: true },
  ],
};
sheet.members[0].loadout = [{ id: 'wpn_pistol_0013' }, null, null, null, null];
const { text, skipped } = convert(sheet, api);
const configured = structuredClone(sheet);
configured.members[0].potential = 0;
assert.equal(JSON.parse(convert(configured, api).text).scenarios[0].tracks[0].operator.potential, 0);
configured.members[0].potential = 6;
assert.throws(() => convert(configured, api), /潜能/);
const { casts: recorded } = castTimeline([
  { event: 'SkillInputProcessed', frame: 3, data: { castId: 'r1-step-1', accepted: false } },
  { event: 'SkillStarted', frame: 4, data: { castId: 'r1-step-2' } },
  { event: 'DamageApplied', frame: 10, data: { castId: 'r1-step-2' } },
  { event: 'DamageApplied', frame: 11, data: { castId: 'r1-step-2' } },
], { sheet, steps: [{ frame: 2 }, { frame: 3 }] }, []);
assert.equal(recorded[0].input, 3);
assert.equal(recorded[0].accepted, false);
assert.equal(recorded[0].start, undefined);
assert.equal(recorded[1].input, undefined);
assert.deepEqual(recorded[1].hits, [10, 11]);
const basicHit = (frame, damageTags, skillType = 'basicAttack') => ({
  event: 'DamageApplied', frame, damageTags, data: { castId: 'r1-step-1', skillType },
});
const basic = (events) => castTimeline(events,
  { steps: [{ frame: 0, segment: 5, action: '普攻' }] }, []).casts[0];
assert.equal(basic([basicHit(1, ['normalAttack']), basicHit(2, ['powerAttack'], 'finisher')]).heavyHits, undefined);
const mixed = basic([basicHit(3, ['normalAttack']), basicHit(4, ['normalAttack', 'normalAttackLastCombo'])]);
assert.deepEqual(mixed.hits, [3, 4]);
assert.deepEqual(mixed.heavyHits, [4]);
const stage = skillId => castTimeline([
  { event: 'SkillStarted', sourceId: 'a', frame: 4, data: { castId: 'r1-step-1', skillId } },
], { sheet, steps: [{ frame: 4, action: '普攻' }] }, [{ id: 'a', operator: {} }],
{ getOperator: () => ({ skills: [], playerActionRoutes: { basicAttack: { normalAttackSkillKeys: ['a1','a2'] } },
  playerActionModes: [{ normalAttackSkillKeys: ['a2', 'b2'] }] }) }).casts[0].basicStage;
assert.equal(stage('a1'), 1);
assert.equal(stage('b2'), 2);
assert.equal(stage('a2'), undefined);
assert.equal(stage('unknown'), undefined);
// A close with the same local offset is usable only for the matching cast,
// track and skill. Do not invent an end from the static sequence length.
const local = { key: 's', skillType: 'battleSkill',
  actionGraph: { main: { nodes: { route: { action: { kind: 'reachSkillOperableBoundary',
    parameters: { skillIds: ['attack'] } } } } } },
  scheduledSequences: [3, 5, 5, 8].map(startFrame => ({ startFrame, sequence: { $sequence: 'route' } })) };
const entry = (event, frame, startFrame, sourceId = 'a') => ({ event, frame, sourceId,
  data: { castId: 'r1-step-1', skillId: 's', startFrame } });
const windows = castTimeline([
  entry('SkillStarted', 0),
  entry('TimelineActionStarted', 6, 3), entry('SkillOperableBoundaryReached', 6),
  entry('TimelineActionEnded', 8, 3, 'other'), entry('TimelineActionEnded', 12, 3),
  entry('TimelineActionStarted', 13, 5), entry('TimelineActionEnded', 16, 5),
  entry('TimelineActionStarted', 19, 8),
  entry('SkillEnded', 20, 0, 'other'),
  entry('SkillInterrupted', 21), entry('SkillEnded', 22),
], { sheet, steps: [{ frame: 0 }] }, [{ id: 'a', operator: {} }],
{ getOperator: () => ({ skills: [local, { key: 'attack', skillType: 'basicAttack' }] }) });
assert.equal(windows.casts[0].end, 21);
assert.equal(windows.casts[0].interrupted, true);
assert.equal(windows.casts[0].boundary, 6);
assert.deepEqual(windows.casts[0].followups, [{ first: 7, last: 12, actions: ['普攻'] }]);
assert.throws(() => convert({ ...sheet, combo_priority: ['x', 'x', 'y', 'z'] }, api), /连携优先级/);
const longAxis = structuredClone(sheet);
longAxis.period_frames = 4500;
longAxis.steps[3].at_seconds = 135;
assert.equal(JSON.parse(convert(longAxis, api).text).scenarios[0].battle.durationFrames, 4500);
assert.throws(() => convert({ ...longAxis, period_frames: 4050 }, api), /超出场景/);
assert.throws(() => convert({ ...longAxis, period_frames: 18001 }, api), /周期/);
const versioned = { ...sheet, data_version: 'test' };
const audit = { schema: 'xaihi.audit.v1', version: 'test', endaxisData: dataRevision(api.db) };
assert.doesNotThrow(() => convert(versioned, api, { audit }));
assert.throws(() => convert(sheet, api, { audit }), /版本/);
assert.throws(() => convert(versioned, api, { audit: { ...audit, endaxisData: 'old' } }), /定义/);
const pair = ['step-1', 'step-2'];
assert(moveTogether(text, pair, [30, 30], 300)); // both move past the original second frame
assert.equal(moveTogether(text, pair, [24, 0], 300), null);
assert.equal(moveTogether(text, pair, [25, 0], 300), null);
const tracks = JSON.parse(text).scenarios[0].tracks;
assert.deepEqual(skipped, [5]);
assert.equal(tracks[0].weapon.weaponSlug, 'wpn_pistol_0013');
assert.deepEqual(tracks.map(t => t.skillCasts.map(c => c.placement.startFrame)), [[0, 105], [24], [166], []]);
assert.equal(tracks[0].skillCasts[0].source.skillKey, 'chr_0039_mimino_normal_skill');

const variant = { ...sheet, steps: ['战技','战技','普攻','普攻'].map(action => ({ slot: 1, action })) };
const key = 'chr_0039_mimino_normal_skillcombo';
const { text: alternate } = convert(variant, api, { frames: '0,45,90,120', skill: ['2=' + key, '4=chr_0039_mimino_attack2'] });
const specified = structuredClone(variant);
specified.steps[1].skill_id = key;
assert.equal(JSON.parse(convert(specified, api, { frames: '0,45,90,120' }).text)
  .scenarios[0].tracks[0].skillCasts[1].source.skillKey, key);
assert.throws(() => convert(specified, api, { frames: '0,45,90,120', skill: ['2=bad'] }), /分支冲突/);
const casts = JSON.parse(alternate).scenarios[0].tracks[0].skillCasts;
assert.equal(casts[1].source.skillKey, key);
assert.equal(casts[3].source.skillKey, 'chr_0039_mimino_attack2');
assert.throws(() => convert(variant, api), /缺少时间/);
assert.throws(() => convert(variant, api, { frames: '0,0,12,15' }), /同帧冲突/);
assert.throws(() => convert(sheet, api, { frames: '0,24,105,166,188' }), /择机/);
assert.throws(() => convert(sheet, api, { skill: ['2=' + key] }), /无法唯一匹配/);
const corrupt = structuredClone(sheet);
corrupt.steps[0].situational = 'false';
assert.throws(() => convert(corrupt, api), /布尔/);
corrupt.steps[0].situational = true;
assert.throws(() => convert(corrupt, api), /择机/);
corrupt.steps[0].situational = false;
corrupt.steps[0].source_skill_ids = ['chr_0039_mimino_normal_skill', key];
assert.deepEqual(JSON.parse(convert(corrupt, api).text).scenarios[0].tracks, tracks);
corrupt.steps[0].slot = 2;
assert.throws(() => convert(corrupt, api), /图鉴技能/);
corrupt.steps[0].slot = 1;
corrupt.steps[0].action = '连携';
assert.throws(() => convert(corrupt, api), /图鉴技能/);
const wrongWeapon = structuredClone(sheet);
wrongWeapon.members[0].loadout[0].id = 'wpn_sword_0005';
assert.throws(() => convert(wrongWeapon, api), /weapon/i);
if (process.argv.includes('--battle')) {
  const { backend, rehearse, probe, shift } = await import('./loop.mjs');
  assert.throws(() => shift(text, 'absent', 1, 300), /ID/);
  assert.equal(shift(text, 'step-1', 24, 300), null);
  assert.equal(shift(text, 'step-1', 25, 300), null);
  assert.equal(shift(text, 'step-1', 23, 300), moveTogether(text, pair, [23, 0], 300));
  const engine = await backend(process.argv[2]);
  const options = { period: 1080, cycles: 3, hp: 10000000 };
  const cold = { ...sheet, steps: ['战技', '终结'].map(action => ({ slot: 1, action })) };
  const opener = convert(cold, api, { frames: '0,90' }).text;
  const failure = rehearse(opener, engine, { ...options, cycles: 1 }).report.problems[0];
  assert.equal(failure.event, 'SkillCostUnavailableAtStart');
  assert.equal(failure.id, 'r1-step-2');
  assert(failure.ultimateEnergyNeed > failure.ultimateEnergyCurrent);
  // Forced casts can start without being legal.
  const original = rehearse(text, engine, options).report;
  assert.equal(original.ok, false);
  assert.equal(original.rounds[0].started, 4);
  assert(original.problems.some(p => p.event === 'ComboWindowUnavailableAtStart' && p.frame === 105));

  const restart = { ...sheet, steps: [
    { slot: 2, action: '战技' }, { slot: 1, action: '战技' }, { slot: 4, action: '战技' },
    { slot: 1, action: '连携' }, { slot: 3, action: '连携' },
  ] };
  const plan = convert(restart, api, { frames: '0,100,265,340,414' }).text;
  const { output, report } = rehearse(plan, engine, options);
  assert.equal(report.schema, 'xaihi.endaxis.loop.v1');
  assert.equal(report.backend, 'endaxis');
  assert.equal(report.fps, 30);
  assert.equal(report.initialSp, report.rounds[0].openingSp);
  assert.deepEqual(report.rounds.map(r => r.switches), [0, 0, 0]);
  assert.deepEqual(report.problems, []);
  assert.deepEqual(report.rounds.map(r => r.combos), [2, 2, 2]);
  // Both isolated changes work. Together they leave too little time to trigger the combo.
  const lateSkill = shift(plan, 'step-3', 6, options.period);
  const earlyCombo = shift(plan, 'step-4', -30, options.period);
  for (const moved of [earlyCombo, lateSkill]) assert(rehearse(moved, engine, options).report.ok);
  const both = rehearse(shift(lateSkill, 'step-4', -30, options.period), engine, options).report;
  assert.equal(both.problems[0].event, 'ComboWindowUnavailableAtStart');
  assert.equal(both.problems[0].frame, 310);
  // A different loadout changes when the target becomes vulnerable to a finisher.
  const attacks = Array.from({ length: 10 }, () => ({ slot: 1, action: '普攻' }));
  const extended = convert({ ...restart, steps: [...restart.steps, ...attacks] }, api, {
    frames: '0,100,265,318,414,480,492,512,534,566,630,642,662,684,716',
    skill: attacks.map((_, i) => (6 + i) + '=chr_0039_mimino_attack' + (i % 5 + 1)),
  });
  const mismatch = rehearse(extended.text, engine, { ...options, cycles: 4, period: 930 }).report.problems[0];
  assert.equal(mismatch.event, 'SkillInputResolvedToDifferentSkill');
  assert.equal(mismatch.plannedOperation, 'basicAttack');
  assert.equal(mismatch.actualOperation, 'finisher');

  // All six casts can start even when the first available combo belongs to a teammate.
  const chenTeam = structuredClone(sheet);
  chenTeam.members[1] = { slot: 2, source_ids: ['chr_0003_endminf'], name: '管理员' };
  chenTeam.members[2] = { slot: 3, source_ids: ['chr_0005_chen'], name: '陈千语' };
  delete chenTeam.members[0].loadout;
  const chenPlan = (slots, frames = '0,90,155,223,310,420') => {
    chenTeam.steps = [1, 3, ...slots, 2].map((slot, i) => ({
      slot, action: i < 2 || i === 5 ? '战技' : '连携',
    }));
    return convert(chenTeam, api, { frames }).text;
  };
  const opening = (slots, frames, period = 900, cycles = 1) =>
    rehearse(chenPlan(slots, frames), engine, { ...options, period, cycles }).report;
  const wrongOrder = opening([1, 2, 3]);
  assert.equal(wrongOrder.rounds[0].started, 6);
  assert.equal(wrongOrder.problems[0].frame, 155);
  assert.equal(wrongOrder.problems[0].reason, 'releaseOrderMismatch');
  assert.equal(wrongOrder.problems[0].expectedSkill, 'chr_0005_chen_combo_skill');
  const ordered = opening([3, 1, 2]);
  assert.equal(ordered.ok, true);
  assert.equal(ordered.rounds[0].combos, 3);
  assert(ordered.spDelta < 0);
  assert.equal(opening([3, 1, 2], undefined, 900, 3).problems[0].id, 'r3-step-2');
  const daily = opening([3, 1, 2], '0,90,155,240,310,420', 1050, 17);
  assert(daily.ok && daily.spDelta > 0);
  assert(daily.rounds.every(r => r.started === 6 && r.combos === 3 && r.switches === 0));
  // Late Chen and early Mimino, one second each.
  assert.equal(opening([3, 1, 2], '0,90,185,193,310,420').problems[0].frame, 193);
  assert(opening([3, 1, 2], '0,90,185,210,310,420').ok);
  assert(report.rounds[1].openingSp > report.rounds[0].openingSp);
  assert.deepEqual(JSON.parse(output).scenarios[0].markers.map(m => m.frame), [1080, 2160]);
  const short = rehearse(plan, engine, { ...options, period: 915 }).report;
  assert(short.problems.some(p => p.event === 'SkillCostUnavailableAtStart' && p.frame > 915));
  assert.throws(() => rehearse(plan, engine, { ...options, period: 414 }), /周期内/);
  assert.equal(report.targetCheck, 'dummy-hp');
  assert(report.finalEnemyHp > 0);
  // Isolate a skill that starts successfully every round even after target death.
  const single = JSON.parse(plan);
  const scene = single.scenarios[0];
  for (const track of scene.tracks)
    track.skillCasts = track.skillCasts.filter(c => c.id === 'step-1');
  for (const automatic of [false, true]) {
    scene.battle.enemyAutomaticDeath = automatic;
    const {report: r} = rehearse(JSON.stringify(single), engine, {...options, hp: 1});
    assert.equal(r.targetCheck, automatic ? 'lifecycle' : 'dummy-hp');
    assert.equal(r.finalEnemyHp, 0);
    assert.equal(r.ok, false);
    assert.equal(r.problems[0].event, automatic ? 'EnemyLifecycleChanged' : 'TargetHpDepleted');
    assert.equal(r.problems[0].frame, 7);
    if (automatic) {
      assert.equal(r.problems[0].reason, 'death');
      assert.deepEqual(r.rounds.map(row => row.damageCasts), [1, 0, 0]);
    }
  }
  console.log('Endaxis continuous battle and target checks passed');

  const offsets = probe(plan, engine, options, 'step-1,step-4', 1);
  assert.equal(offsets.schema, 'xaihi.offsets.v1');
  assert.deepEqual(offsets.base, report);
  const [first, combo] = offsets.samples;
  assert.deepEqual(first.runs[0], { delta: -1, report: null });
  assert.equal(combo.frame, 340);
  assert.deepEqual(combo.input, { operator: 'mimino', action: 'comboSkill', skillKey: 'chr_0039_mimino_combo_skill' });
  assert.deepEqual(combo.runs.map(r => r.delta), [-1, 1]);
  for (const {delta, report} of combo.runs) {
    const moved = convert(restart, api, { frames: '0,100,265,' + (340 + delta) + ',414' }).text;
    assert.deepEqual(report, rehearse(moved, engine, options).report);
  }
  assert.throws(() => probe(plan, engine, options, 'step-3,step-4', 32), /128/);
  assert.throws(() => probe(plan, engine, options, 'step-4,step-4', 1), /ID/);
  assert.throws(() => probe(plan, engine, options, 'step-99', 1), /ID/);
  const combos = 'step-3,step-4,step-5';
  const joint = probe(chenPlan([3, 1, 2]), engine, { ...options, cycles: 1 }, 'step-3,step-4', undefined, '30');
  assert.equal(joint.runs.length, 8);
  assert.equal(joint.runs.find(r => r.deltas.join() === '30,-30').report.problems[0].frame, 193);
  assert.throws(() => probe(plan, engine, options, combos, undefined, '5,10,15'), /128/);
  assert.throws(() => probe(plan, engine, options, combos, undefined, '5,5'), /递增/);
  console.log('Endaxis frame offset checks passed');

  const { search } = await import('./search.mjs');
  const unordered = chenPlan([1, 2, 3]);
  const reorder = { min: 900, max: 1050, stride: 150, cycles: 17, hp: options.hp, reorderCombos: combos };
  const sorted = search(unordered, engine, reorder);
  assert.deepEqual(sorted.report.edits.map(e => [e.id, e.swapWith]), [['step-5','step-3'], ['step-3','step-4']]);
  assert.equal(sorted.report.attempts[0].failure.frame, 1890);
  assert.equal(sorted.report.winner.period, 1050);
  assert(sorted.report.winner.rounds.every(r => r.combos === 3));
  assert.equal(sorted.report.probes, 5);
  const scoped = search(unordered, engine, { ...reorder, reorderCombos: 'step-3,step-5' });
  assert.equal(scoped.report.reason, 'OpeningBlocked');
  assert.equal(scoped.output, undefined);
  assert.throws(() => search(unordered, engine, { ...reorder, reorderCombos: 'step-1,step-5' }), /连携动作/);
  const grid = { min: 1020, max: 1080, stride: 15, cycles: 3, hp: 10000000 };
  const fixed = search(plan, engine, grid);
  assert.equal(fixed.report.attempts[0].failure.event, 'SpDecline');
  assert.equal(fixed.report.winner.period, 1035);
  assert.equal(fixed.single, plan);
  assert.equal(fixed.report.probes, 2);

  // Delaying the third cast makes the fourth too early. The earliest legal
  // replacement for the fourth still fails the requested -15 frame check.
  const early = convert(restart, api, { frames: '0,100,180,255,414' }).text;
  const local = { ...grid, min: 1080, delay: 60, vary: 'step-4=15' };
  const repaired = search(early, engine, local);
  assert.equal(repaired.report.attempts[0].failure.event, 'OffsetFailed');
  assert.deepEqual(repaired.report.edits.map(e => [e.id, e.from, e.to]),
    [['step-3', 180, 225], ['step-4', 255, 285]]);
  assert.deepEqual(repaired.report.attempts.at(-1).checks.map(c => c.offset), [-15, 15]);
  const expected = JSON.parse(early);
  for (const t of expected.scenarios[0].tracks) for (const c of t.skillCasts) {
    if (c.id === 'step-3') c.placement.startFrame = 225;
    if (c.id === 'step-4') c.placement.startFrame = 285;
  }
  assert.deepEqual(JSON.parse(repaired.single), expected);
  assert.equal(repaired.output, rehearse(repaired.single, engine, options).output);
  assert(repaired.report.winner.rounds.every(r => r.started === 5 && r.combos === 2));

  const blocked = search(text, engine, { ...grid, delay: 90 });
  assert.equal(blocked.report.reason, 'OpeningBlocked');
  assert.equal(blocked.report.block.issue.frame, 105);
  assert.equal(blocked.output, undefined);
  const crossing = search(plan, engine, { ...grid, min: 1080, vary: 'step-4=75' });
  assert.equal(crossing.report.attempts[0].checks[0].failure.event, 'OrderChanged');
  assert.equal(crossing.output, undefined);
  assert.throws(() => search(plan, engine, { ...grid, vary: 'step-99=15' }), /--vary/);
  assert.throws(() => search(plan, engine, { ...grid, cycles: 1 }), /至少两轮/);
  assert.throws(() => search(plan, engine, { ...grid, stride: 0 }), /步长/);
  console.log('Endaxis rotation search checks passed');

  const { variants } = await import('./variants.mjs');
  const compare = (insert, extra = {}) => variants(plan, engine, { ...options, insert, ...extra });
  const batch = compare(['1/普攻@100..160', '2/普攻@160', '1/终结@785', '1/普攻@1079',
    '1/普攻/chr_0039_mimino_attack2@160'], { stride: 30 });
  assert.equal(batch.report.ok, true);
  assert.equal(batch.report.probes, 7); // baseline + six, occupied frame skipped
  assert.equal(batch.output, undefined);
  assert.deepEqual(batch.report.samples.map(s => s.failure?.event),
    ['OccupiedFrame', undefined, undefined, 'ControlChanged', 'SkillCostUnavailableAtStart',
      'AttackWithoutHit', 'SkillInputResolvedToDifferentSkill']);
  assert.equal(batch.report.samples[4].hpLossDelta, null); // forced ultimate still deals damage
  assert.equal(batch.report.samples[5].rawHitRounds, 2);
  const switched = compare(['2/普攻@160'], {allowSwitch:true});
  assert.equal(switched.report.samples[0].failure, null);
  const switchedReport = rehearse(switched.single, engine, options).report;
  assert.deepEqual(switchedReport.rounds.map(r => r.switches), [1, 0, 0]);
  assert.equal(compare(['1/普攻@130..131'], {stride:30}).single, undefined);
  assert.equal(compare(['1/终结@785']).output, undefined);

  const one = compare(['1/普攻@160']);
  assert.deepEqual(one.report.samples[0], batch.report.samples[2]);
  assert.equal(one.output, rehearse(one.single, engine, options).output);
  const inserted = JSON.parse(one.single);
  const firstTrack = inserted.scenarios[0].tracks[0].skillCasts;
  assert.equal(firstTrack[1].id, one.report.insertId);
  assert.equal(firstTrack[1].placement.startFrame, 160);
  firstTrack.splice(1, 1);
  assert.deepEqual(inserted, JSON.parse(plan));
  const invalid = variants(text, engine, { ...options, insert: ['1/普攻@160'] });
  assert(invalid.report.baseline.failure);
  assert.equal(invalid.report.probes, 1);
  assert.equal(invalid.output, undefined);
  assert.throws(() => compare(['1/普攻@1080']), /单轮内/);
  assert.throws(() => compare(['1/普攻@0..127']), /128/);
  assert.throws(() => compare(['2/普攻/chr_0039_mimino_attack1@120']), /无法唯一匹配/);
  assert.throws(() => compare(['1/普攻@160'], {allowSwitch:'false'}), /布尔值/);
  console.log('Endaxis bounded insertion checks passed');
}
console.log('Endaxis project interoperability checks passed');
