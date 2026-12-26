// Run against a separate trusted checkout, including Endaxis's actual file-open boundary.
import assert from 'node:assert/strict';
import { convert, loadEndaxis } from './export.mjs';

const api = await loadEndaxis(process.argv[2]);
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
const tracks = JSON.parse(text).scenarios[0].tracks;
assert.deepEqual(skipped, [5]);
assert.equal(tracks[0].weapon.weaponSlug, 'wpn_pistol_0013');
assert.deepEqual(tracks.map(t => t.skillCasts.map(c => c.placement.startFrame)), [[0, 105], [24], [166], []]);
assert.equal(tracks[0].skillCasts[0].source.skillKey, 'chr_0039_mimino_normal_skill');

const variant = { ...sheet, steps: ['战技','战技','普攻','普攻'].map(action => ({ slot: 1, action })) };
const key = 'chr_0039_mimino_normal_skillcombo';
const { text: alternate } = convert(variant, api, { frames: '0,45,90,120', skill: ['2=' + key, '4=chr_0039_mimino_attack2'] });
const casts = JSON.parse(alternate).scenarios[0].tracks[0].skillCasts;
assert.equal(casts[1].source.skillKey, key);
assert.equal(casts[3].source.skillKey, 'chr_0039_mimino_attack2');
assert.throws(() => convert(variant, api), /缺少时间/);
assert.throws(() => convert(variant, api, { frames: '0,0,12,15' }), /同帧冲突/);
assert.throws(() => convert(sheet, api, { frames: '0,24,105,166,188' }), /择机/);
assert.throws(() => convert(sheet, api, { skill: ['2=' + key] }), /无法唯一匹配/);
const wrongWeapon = structuredClone(sheet);
wrongWeapon.members[0].loadout[0].id = 'wpn_sword_0005';
assert.throws(() => convert(wrongWeapon, api), /weapon/i);
if (process.argv.includes('--battle')) {
  const { backend, rehearse, probe } = await import('./loop.mjs');
  const engine = await backend(process.argv[2]);
  const options = { period: 1080, cycles: 3, hp: 10000000 };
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
  assert.deepEqual(combo.runs.map(r => r.delta), [-1, 1]);
  for (const {delta, report} of combo.runs) {
    const moved = convert(restart, api, { frames: '0,100,265,' + (340 + delta) + ',414' }).text;
    assert.deepEqual(report, rehearse(moved, engine, options).report);
  }
  assert.throws(() => probe(plan, engine, options, 'step-3,step-4', 32), /128/);
  assert.throws(() => probe(plan, engine, options, 'step-4,step-4', 1), /ID/);
  assert.throws(() => probe(plan, engine, options, 'step-99', 1), /ID/);
  console.log('Endaxis frame offset checks passed');

  const { search } = await import('./search.mjs');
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
