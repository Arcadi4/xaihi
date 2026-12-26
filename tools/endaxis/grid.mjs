// A grid point moves all inputs together. Testing sequential shifts can reject a
// legal translation just because one input temporarily crosses another.
export function moveTogether(text, ids, deltas, period) {
  const plan = JSON.parse(text);
  const list = plan.scenarios[0].tracks.flatMap(t => t.skillCasts)
    .sort((a, b) => a.placement.startFrame - b.placement.startFrame);
  const offsets = new Map(ids.map((id, i) => [id, deltas[i]]));
  let prev = -1, moved = -1;
  for (const c of list) {
    const frame = c.placement.startFrame;
    const to = frame + (offsets.get(c.id) ?? 0);
    if (to < 0 || to >= period || (frame === prev ? to !== moved : to <= moved)) return null;
    offsets.delete(c.id);
    c.placement.startFrame = to;
    prev = frame;
    moved = to;
  }
  if (offsets.size) throw Error('需要原轴中存在的动作 ID');
  return JSON.stringify(plan);
}

export function grid(text, steps, sizes, period, limit, run) {
  const positive = sizes.split(',').map(Number);
  if (steps.length < 2 || positive.some((n, i) =>
    !Number.isSafeInteger(n) || n <= (positive[i - 1] ?? 0) || n >= period))
    throw Error('--grid 需要至少两个动作，偏移须为递增的正整数且小于周期');
  const offsets = [...positive.map(n => -n).reverse(), 0, ...positive];
  const count = offsets.length ** steps.length;
  if (count > limit) throw Error('联合偏移含原轴最多 ' + limit + ' 个位置');
  const ids = steps.map(s => s.id);
  const base = run(text);
  const runs = [];
  const points = ids.reduce(points => points.flatMap(p => offsets.map(n => [...p, n])), [[]]);
  for (const deltas of points) {
    if (deltas.every(n => n === 0)) continue;
    const moved = moveTogether(text, ids, deltas, period);
    runs.push({ deltas, report: moved ? run(moved) : null });
  }
  return { schema: 'xaihi.grid.v1', offsets, steps, base, runs };
}
