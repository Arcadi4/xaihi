import { createHash } from 'node:crypto';

export function fingerprint(data) {
  return createHash('sha256').update(JSON.stringify(data)).digest('hex');
}

// Endaxis may use a constant revision ("builtin"). Record the data actually
// loaded by this read-only repository, once per run. This does not identify Wasm.
const cache = new WeakMap();
export function dataRevision(db) {
  if (!cache.has(db)) {
    cache.set(db, fingerprint([db.revision, db.getOperators(), db.getWeapons(), db.getGears(),
      db.getGearSets(), db.getCommonDefinitionSources(), db.getEnemies(), db.getConsumables(),
      db.getGlobalEffects()]));
  }
  return cache.get(db);
}
