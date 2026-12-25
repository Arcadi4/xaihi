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
sheet.members[0].loadout[0].id = 'wpn_sword_0005';
assert.throws(() => convert(sheet, api), /weapon/i);
console.log('Endaxis project interoperability checks passed');
