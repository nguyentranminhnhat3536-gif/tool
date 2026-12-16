import { mkdirSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import Database from 'better-sqlite3';

export const defaultDatabasePath = fileURLToPath(new URL('../data/task-runner.sqlite', import.meta.url));

const migrations = [
  new URL('./migrations/001-initial.sql', import.meta.url),
  new URL('./migrations/002-profile-manager.sql', import.meta.url),
  new URL('./migrations/003-task-runner.sql', import.meta.url),
  new URL('./migrations/004-sales-workspace.sql', import.meta.url),
];

export function migrateDatabase(db) {
  const migrate = db.transaction(() => {
    const version = db.pragma('user_version', { simple: true });
    if (version > migrations.length) {
      throw new Error(`SQLite schema ${version} is newer than this application supports.`);
    }

    for (const [index, migration] of migrations.entries()) {
      if (index < version) continue;
      db.exec(readFileSync(migration, 'utf8'));
      db.pragma(`user_version = ${index + 1}`);
    }
  });
  migrate.immediate();
}

export function openDatabase(filename = defaultDatabasePath) {
  const location = filename === ':memory:' ? filename : resolve(filename);
  if (location !== ':memory:') mkdirSync(dirname(location), { recursive: true });

  const db = new Database(location);
  try {
    db.pragma('foreign_keys = ON');
    db.pragma('journal_mode = WAL');
    migrateDatabase(db);
    return db;
  } catch (error) {
    db.close();
    throw error;
  }
}
