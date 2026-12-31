// Optional offline adapter. Only the command line selects the trusted Endaxis checkout.
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { dataRevision } from './revision.mjs';

const actions = new Map([['普攻', 'basicAttack'], ['战技', 'battleSkill'],
  ['连携', 'comboSkill'], ['终结', 'ultimate']]);
const slots = ['armor', 'gloves', 'accessory1', 'accessory2'];

function requireThat(ok, message) {
  if (!ok) throw new Error(message);
}

export async function loadEndaxis(root) {
  const load = file => import(pathToFileURL(resolve(root, 'src', file + '.ts')).href);
  const { gameDataRepository: db } = await load('data/gameDataRepository');
  const { createEmptyProject } = await load('core/project/createProject');
  const build = await load('application/editor/loadoutBuildFactory');
  const { serializeProjectDocument } = await load('core/project/serialization');
  const { openProject } = await load('application/openProject');
  const { resolveUniquePlayerActionForSkill: route } = await load('core/game-data/resolvePlayerActionRoute');
  return { load, db, build, createEmptyProject, serializeProjectDocument, openProject, route };
}

export function operatorFor(member, db) {
  const matches = db.getOperators().filter(op => op.skills.some(s =>
    member.source_ids.some(id => s.key.startsWith(id + '_'))));
  requireThat(matches.length === 1, 'Endaxis 干员匹配失败 ' + member.name);
  return matches[0];
}

function makeTrack(member, operator, { db, build }) {
  const kit = member.loadout ?? Array(5).fill(null);
  requireThat(Array.isArray(kit) && kit.length === 5, '配装应有五个槽位');
  const [weapon, ...pieces] = kit;
  function lookup(item, get) {
    const def = get(item.id);
    requireThat(def, 'Endaxis 未收录装备 ' + item.id);
    return def;
  }
  const instance = build.createDefaultOperatorInstance(operator);
  if (member.potential !== undefined) {
    requireThat(Number.isInteger(member.potential) && member.potential >= 0 && member.potential <= 5,
      member.name + ' 潜能应为 0 至 5');
    instance.potential = member.potential;
  }
  return {
    id: 'track-' + member.slot,
    operator: instance,
    weapon: weapon ? build.createDefaultWeaponInstance(lookup(weapon, id => db.getWeapon(id))) : null,
    gears: Object.fromEntries(slots.map((key, i) => [key, pieces[i]
      ? build.createDefaultGearInstance(lookup(pieces[i], id => db.getGear(id)), 0) : null])),
    initialState: { ultimateEnergy: 0 },
    skillCasts: [],
  };
}

export function castSource(operator, label, override, api) {
  const action = actions.get(label);
  const route = operator.playerActionRoutes?.[action];
  requireThat(action && route, operator.slug + ' 无法映射 ' + label);
  const base = route.kind === 'basicAttack' ? route.defaultSkillKey :
    operator.skillSlots.find(s => s.key === route.skillSlotKey)?.baseSkillKey;
  const skillKey = override ?? base;
  const groups = operator.skillGroups.filter(g => g.skillIds.includes(skillKey) ||
    g.variants?.some(v => v.skillIds.includes(skillKey)));
  requireThat(groups.length === 1 && api.route(operator, skillKey) === action,
    operator.slug + ' 无法唯一匹配 ' + skillKey);
  return { kind: 'operatorSkill', action, skillKey, skillGroupKey: groups[0].key };
}

export function setDummyHp(scene, hp) {
  if (hp === undefined) return;
  requireThat(Number.isSafeInteger(hp) && hp > 0, '木桩生命值须为正整数');
  scene.level.enemy.enemy.editable.hp = hp;
}

export function convert(sheet, api, { frames, skill = [], audit, hp } = {}) {
  requireThat(sheet.schema === 'xaihi.team.v1' && sheet.members?.length === 4 &&
    sheet.main_slot === 1 && Array.isArray(sheet.steps) && sheet.steps.length, '需要主控在首位的 xaihi.team.v1 四人配队单');
  requireThat(!sheet.pendingEquipment, 'auto 尚未选定装备，请先运行 xaihi run');
  if (audit !== undefined) {
    requireThat(audit?.schema === 'xaihi.audit.v1' && sheet.data_version && sheet.data_version === audit.version,
      '配队单数据版本与审计记录不一致');
    requireThat(audit.endaxisData === dataRevision(api.db), 'Endaxis 定义已变更，请重新核对图鉴和战斗回执');
  }
  const project = api.createEmptyProject({ createdWith: 'xaihi', scenarioName: sheet.members[0].name + ' · 计划轴' });
  requireThat(project.schemaVersion === 4 && project.fps === 30, '仅验证过 Endaxis v4 / 30 FPS');
  const scenario = project.scenarios[0];
  setDummyHp(scenario, hp);
  if (sheet.period_frames !== undefined) {
    requireThat(Number.isSafeInteger(sheet.period_frames) && sheet.period_frames > 0 &&
      sheet.period_frames <= 18000, '单轮周期应为 1 至 18000 帧');
    scenario.battle.durationFrames = sheet.period_frames;
  }
  const team = sheet.members.map((m, i) => {
    requireThat(m.slot === i + 1 && Array.isArray(m.source_ids), '队员槽位或来源 ID 不完整');
    return operatorFor(m, api.db);
  });
  requireThat(new Set(team).size === 4, '干员不能重复');
  scenario.tracks = team.map((op, i) => makeTrack(sheet.members[i], op, api));
  if (sheet.combo_priority !== undefined) {
    const order = sheet.combo_priority;
    const ids = new Map(sheet.members.map((m, i) => [m.name, scenario.tracks[i].id]));
    requireThat(Array.isArray(order) && order.length === team.length &&
      new Set(order).size === team.length && order.every(name => typeof name === 'string' && ids.has(name)),
      '连携优先级须包含全队四人，每人一次');
    scenario.battle.comboSkillPriority = { enabled: true, operatorOrder: order.map(name => ids.get(name)) };
  }

  const times = frames?.split(',');
  requireThat(!times || times.length === sheet.steps.length, '--frames 按每步给出帧数，择机步骤用 -');
  const keys = new Map();
  for (const spec of skill) {
    const match = /^([1-9]\d*)=(.+)$/.exec(spec);
    requireThat(match && !keys.has(+match[1]), '--skill 需要唯一的 步骤号=技能ID');
    keys.set(+match[1], match[2]);
  }
  const skipped = [];
  let previous = -1;
  sheet.steps.forEach((step, i) => {
    const n = i + 1;
    requireThat(!step.wait, '事件时点尚未求解，请先运行 run.mjs，第 ' + n + ' 步');
    const slot = step.slot - 1;
    requireThat(Number.isInteger(step.slot) && team[slot], '无效轨道 ' + step.slot);
    requireThat(step.situational === undefined || typeof step.situational === 'boolean',
      '择机标记必须为布尔值，第 ' + n + ' 步');
    if (step.situational) {
      requireThat(step.at_seconds === undefined && (!times || times[i] === '-'), '择机步骤不能指定固定帧');
      skipped.push(n);
      return;
    }
    requireThat(times ? /^\d+$/.test(times[i]) : Number.isFinite(step.at_seconds) && step.at_seconds >= 0,
      '第 ' + n + ' 步缺少时间，请提供 --frames 或使用带秒数的配队单');
    const startFrame = times ? Number(times[i]) : Math.round(step.at_seconds * project.fps);
    const track = scenario.tracks[slot];
    requireThat(Number.isSafeInteger(startFrame) && startFrame >= previous &&
      startFrame < scenario.battle.durationFrames, '帧数倒序或超出场景，第 ' + n + ' 步');
    requireThat(track.skillCasts.at(-1)?.placement.startFrame !== startFrame, '同一轨道同帧冲突，第 ' + n + ' 步');
    previous = startFrame;
    const selected = step.skill_id;
    requireThat(selected === undefined || (typeof selected === 'string' && selected &&
      (!keys.has(n) || keys.get(n) === selected)), '技能分支冲突，第 ' + n + ' 步');
    const segmentKey = step.segment === undefined ? undefined
      : team[slot].playerActionRoutes.basicAttack?.normalAttackSkillKeys?.[step.segment - 1];
    const source = castSource(team[slot], step.action, selected ?? keys.get(n) ?? segmentKey, api);
    if (step.segment !== undefined) {
      requireThat(step.action === '普攻' && Number.isInteger(step.segment) && step.segment > 0 &&
        segmentKey === source.skillKey,
        '普攻段与后端不一致，第 ' + (step.source_line ?? n) + ' 行第 ' + step.segment + ' 段');
    }
    const ids = step.source_skill_ids;
    requireThat(ids === undefined || (Array.isArray(ids) && ids.includes(source.skillKey)),
      '第 ' + n + ' 步与图鉴技能 ID 不一致 ' + source.skillKey);
    keys.delete(n);
    track.skillCasts.push({ id: 'step-' + n, source, placement: { startFrame } });
  });
  requireThat(previous >= 0 && !keys.size, '没有固定动作或指定了不存在的技能步骤');
  const text = api.serializeProjectDocument(project, true);
  const check = api.openProject(text, { gameDataRepository: api.db });
  requireThat(check.ok, JSON.stringify(check.issues ?? check.cause));
  return { text, skipped };
}

if (import.meta.main) {
  try {
    const { values, positionals: [input, output, extra] } = parseArgs({ allowPositionals: true,
      options: { source: { type: 'string' }, audit: { type: 'string' },
        frames: { type: 'string' }, skill: { type: 'string', multiple: true } } });
    requireThat(input && output?.endsWith('.json') && !extra && values.source,
      'bun tools/endaxis/export.mjs team.json output.json --source ENDAXIS_DIR [--audit audit.json] [--frames 0,45,105,138,-] [--skill 1=ID]');
    const sheet = JSON.parse(readFileSync(input, 'utf8'));
    if (values.audit !== undefined) values.audit = JSON.parse(readFileSync(values.audit, 'utf8'));
    const { text, skipped } = convert(sheet, await loadEndaxis(values.source), values);
    writeFileSync(output, text, { flag: 'wx' });
    console.log(output, '· Endaxis v4 打开校验通过 · 默认养成与假人 · 未验证实战时序');
    if (skipped.length) console.log('择机步骤未写入固定轴', skipped.join(', '));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
