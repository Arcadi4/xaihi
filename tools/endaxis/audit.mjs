// Offline compatibility check. Exercise the real CLI and Endaxis project reader.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmdirSync, unlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Database } from 'bun:sqlite';
import { convert, loadEndaxis } from './export.mjs';
import { dataRevision, fingerprint } from './revision.mjs';

const [, , root, bundle, cli, flag, baseline, extra] = process.argv;
assert(root && bundle && cli && (!flag || (flag === '--baseline' && baseline && !extra)),
  'bun tools/endaxis/audit.mjs ENDAXIS_DIR BUNDLE.xaip XAIHI [--baseline audit.json]');
const api = await loadEndaxis(root);
const source = new Database(bundle, { readonly: true });
const table = kind => source.query('SELECT id,payload FROM catalog WHERE kind=? ORDER BY id')
  .all(kind).map(({ id, payload }) => [id, JSON.parse(payload)]);
const { version, rank, sharedRevision } = source.query(
  'SELECT version,rank,shared_revision AS sharedRevision FROM manifest').get();
const operators = table('operators');
const roster = new Map(table('roster'));
const names = [...new Set(operators.map(([, op]) => op.name))];
assert(names.length >= 4 && roster.size === operators.length);

const types = { 1: 'sword', 2: 'funnel', 3: 'claym', 5: 'lance', 6: 'pistol' };
const parts = ['armor', 'gloves', 'accessory'];
const weapons = table('weapons').filter(([, x]) => x.name && !x.data.isStoryWeapon);
const gear = table('equipment');
assert(weapons.length && gear.length);
for (const [id, { data }] of weapons)
  assert.equal(api.db.getWeapon(id).weaponType, types[data.weaponType], id);
for (const [id, { data }] of gear) {
  const item = api.db.getGear(id);
  assert.equal(item.slotType, parts[data.partType], id);
  assert.equal(item.levelRequirement, data.minWearLv, id);
}

// Alternative profiles may share a name. Only direct ID matches count for skill coverage.
const aliases = [], missing = [], skills = new Set();
for (const [id, op] of operators) {
  const matches = api.db.getOperators().filter(o => o.skills.some(s => s.key.startsWith(id + '_')));
  if (!matches.length) {
    aliases.push(id);
    continue;
  }
  assert.equal(matches.length, 1, id);
  const [other] = matches;
  assert.equal(other.rarity, op.rarity, id);
  assert.equal(other.weaponType, types[op.weaponType], id);
  for (const key of Object.values(op.skillGroups).flat()) {
    if (!skills.has(key) && !other.skills.some(s => s.key === key)) missing.push(key);
    skills.add(key);
  }
}

const actions = ['普攻', '战技', '终结', '连携'];
const dir = mkdtempSync(join(tmpdir(), 'xaihi-audit-'));
const path = join(dir, 'team.json');
const seen = new Set();
try {
  for (let start = 0; start < names.length; start += 4) {
    // Pad the last team when a new release no longer has a multiple of four operators.
    const team = Array.from({ length: 4 }, (_, i) => names[(start + i) % names.length]);
    const steps = team.flatMap(name => actions.map(action => name + '/' + action));
    const run = Bun.spawnSync([cli, '--bundle', bundle, 'data', 'roster', '--include', team.join(','),
      ...steps.flatMap((step, i) => ['--step', step + '@' + i]), '--export', path]);
    assert.equal(run.exitCode, 0, run.stderr.toString());
    const sheet = JSON.parse(readFileSync(path, 'utf8'));
    unlinkSync(path);
    assert.equal(sheet.data_version, version);
    const { text, skipped } = convert(sheet, api);
    assert.deepEqual(skipped, []);
    const tracks = JSON.parse(text).scenarios[0].tracks;
    for (const [i, track] of tracks.entries()) {
      const member = sheet.members[i];
      assert.equal(member.name, team[i]);
      seen.add(track.operator.operatorSlug);
      assert.equal(track.skillCasts.length, actions.length);
      for (const [kind, cast] of track.skillCasts.entries()) {
        const index = i * actions.length + kind;
        const ids = member.source_ids.flatMap(id => roster.get(id).skills.find(s => s.type === kind).ids);
        assert.equal(cast.placement.startFrame, index * 30);
        assert.equal(sheet.steps[index].action, actions[kind]);
        assert.deepEqual(sheet.steps[index].source_skill_ids, [...new Set(ids)].sort());
        assert(ids.includes(cast.source.skillKey), steps[index]);
      }
    }
  }
} finally {
  rmdirSync(dir);
}
assert.equal(seen.size, names.length);
const catalog = Object.fromEntries(source.query('SELECT DISTINCT kind FROM catalog ORDER BY kind')
  .all().map(({ kind }) => [kind, fingerprint(table(kind))]));
const versions = { version, rank, sharedRevision, endaxisData: dataRevision(api.db) };
const result = { schema: 'xaihi.audit.v1', ...versions, catalog,
  profiles: operators.length, operators: seen.size, aliases,
  defaultActions: seen.size * actions.length, skillIds: skills.size, missing,
  weapons: weapons.length, gear: gear.length };
if (baseline) {
  const old = JSON.parse(readFileSync(baseline, 'utf8'));
  assert(old.schema === result.schema && old.catalog, '需要 xaihi.audit.v1 基线');
  const kinds = new Set([...Object.keys(old.catalog), ...Object.keys(catalog)]);
  result.changed = [
    ...Object.keys(versions).filter(k => old[k] !== versions[k]),
    ...[...kinds].filter(k => old.catalog[k] !== catalog[k]).map(k => 'catalog.' + k),
  ];
  if (result.changed.length) process.exitCode = 2;
}
console.log(JSON.stringify(result, null, 2));
