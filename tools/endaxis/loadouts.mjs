// Deterministic candidate generation only. The battle and its checks select a winner.
import { operatorFor } from './export.mjs';
import { MAX_PROBES } from './loop.mjs';

export function validateGear(plan, file) {
  if (!plan.equipment || !Array.isArray(plan.unassigned)) throw Error('请更新 xaihi 编译器后重试');
  const missing = plan.gear.filter(g => !g.auto && g.empty.length);
  for (const actor of plan.unassigned)
    missing.push({ actor, line: plan.teamLine, empty: ['全部五个槽位'] });
  if (missing.length) throw Error(missing.map(g => file + ':' + g.line + ': E_GEAR ' + g.actor +
    ' 缺少' + g.empty.join('、') + '，请指定装备或在 gear 中写 auto').join('\n'));
}

const rank = (a, b) => b.level - a.level || b.main - a.main || b.secondary - a.secondary ||
  b.attack - a.attack || a.item.id.localeCompare(b.item.id, 'en');

function kits(member, gear, pool, api, limit) {
  if (!gear.empty.length) return [member.loadout];
  const op = operatorFor(member, api.db);
  const level = api.build.createDefaultOperatorInstance(op).level;
  const slots = [[], [], [], []];
  for (const item of pool) {
    const weapon = item.weapon != null;
    if (weapon && item.weapon !== gear.weaponType) continue;
    const def = weapon ? api.weapons.get(item.id) : api.parts.get(item.id);
    if (!def || (weapon ? def.weaponType !== op.weaponType :
        def.levelRequirement > level || def.slotType !== ['armor','gloves','accessory'][item.part])) continue;
    const mods = def.traits.flatMap(t => t.modifiers ?? []);
    const stat = name => mods.find(m => m.attribute === name)?.value?.at?.(weapon ? -1 : 0) ?? 0;
    slots[weapon ? 0 : item.part + 1].push({ item, suit: def.gearSetSlug,
      aligned: mods.some(m => m.kind === 'damageScale' && m.target === op.element),
      level: weapon ? def.rarity : def.levelRequirement, main: stat(op.mainAttribute),
      secondary: stat(op.secondaryAttribute), attack: def.baseAttackAtLevelNodes?.at(-1) ?? 0 });
  }
  for (const list of slots) list.sort(rank);
  const lists = [slots[0], slots[1], slots[2], slots[3], slots[3]];
  const locked = member.loadout;
  if (lists.some((list, i) => !locked[i] && !list.length))
    throw Error('第 ' + gear.line + ' 行 E_GEAR ' + member.name + ' 缺少后端可用的适配装备');
  const options = new Map();
  function add(kit) {
    if (options.size < limit) options.set(JSON.stringify(kit.map(x => x.id)), kit);
  }
  // Try coherent sets as well as independent top attributes. Keep explicit items in their slots.
  function fill(suit) {
    const kit = [...locked];
    for (const [i, list] of lists.entries()) {
      if (kit[i]) continue;
      const distinct = x => i !== 4 || x.item.id !== kit[3].id;
      const pick = (suit && list.find(x => x.suit === suit && distinct(x))) ||
        list.find(distinct) || list[0];
      kit[i] = pick.item;
    }
    return kit;
  }
  const base = fill();
  add(base);
  // Diversify across set effects before swapping individual pieces. Prioritize
  // sets already worn, then coverage of the operator's element across slots.
  const suits = new Map();
  for (const [part, list] of slots.entries()) for (const x of list) {
    if (!x.suit) continue;
    const s = suits.get(x.suit) ?? { id: x.suit, worn: 0, aligned: new Set(), level: 0 };
    s.worn += locked.filter(v => v?.id === x.item.id).length;
    if (x.aligned) s.aligned.add(part);
    s.level = Math.max(s.level, x.level);
    suits.set(x.suit, s);
  }
  const sets = [...suits.values()].sort((a, b) => b.worn - a.worn ||
    b.level - a.level || b.aligned.size - a.aligned.size);
  for (let n = 0; options.size < limit && n < Math.max(sets.length, ...lists.map(l => l.length)); n++) {
    if (sets[n]) add(fill(sets[n].id));
    if (!locked[0] && slots[0][n + 1]) add([slots[0][n + 1].item, ...base.slice(1)]);
    for (let i = 1; i < lists.length; i++) {
      if (locked[i] || !lists[i][n]) continue;
      const next = [...base];
      next[i] = lists[i][n].item;
      if (next[3].id !== next[4].id) add(next);
    }
  }
  return [...options.values()];
}

export function loadouts(plan, api, width, requested) {
  const limit = Number(requested ?? Math.min(8, Math.floor(MAX_PROBES / width)));
  if (!Number.isSafeInteger(limit) || limit < 1 || limit > MAX_PROBES)
    throw Error('--candidates 应为 1 至 ' + MAX_PROBES);
  const members = plan.sheet.members;
  if (!plan.equipment.pending) return [members.map(m => m.loadout)];
  const db = { ...api, weapons: new Map(api.db.getWeapons().map(w => [w.slug, w])),
    parts: new Map(api.db.getGears().map(g => [g.slug, g])) };
  const options = members.map((m,i) => kits(m, plan.gear[i], plan.gearPool, db, limit));
  const teams = new Map();
  const add = team => {
    if (teams.size < limit) teams.set(JSON.stringify(team.flat().map(x => x.id)), team);
  };
  const base = options.map(list => list[0]);
  add(base);
  // Also vary weapons independently of set changes, even with a small budget.
  const otherWeapons = options.map((list, i) =>
    list.find(kit => kit[0].id !== base[i][0].id)?.[0] ?? base[i][0]);
  for (let n = 1; n < limit && teams.size < limit; n++) {
    const main = [options[0][n] ?? base[0], ...base.slice(1)];
    add(main);
    add(main.map((kit, i) => [otherWeapons[i], ...kit.slice(1)]));
    add(options.map(list => list[n] ?? list[0]));
    for (const [i, list] of options.entries()) {
      if (list[n]) add(base.map((kit, j) => i === j ? list[n] : kit));
    }
  }
  if (teams.size * width > MAX_PROBES)
    throw Error('配装与事件偏移组合超过 ' + MAX_PROBES + '，请缩小 --candidates 或偏移范围');
  return [...teams.values()];
}

export function equipment(sheet, tracks) {
  return sheet.members.map((m,i) => {
    const { weapon, gears } = tracks[i];
    const ids = [weapon?.weaponSlug, ...['armor','gloves','accessory1','accessory2'].map(k => gears[k]?.gearSlug)];
    if (ids.some((id,j) => !id || id !== m.loadout[j]?.id))
      throw Error('E_GEAR ' + m.name + ' 实际装备不完整或与计划不符');
    return { actor: m.name, ids, slots: m.loadout.map(x => x.name) };
  });
}
