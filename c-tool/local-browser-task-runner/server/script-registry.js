import { readdir } from 'node:fs/promises';
import { ProfileApiError } from './profiles.js';

export const defaultScriptId = 'browseAndScroll';
const legacyScriptId = 'qa-browser';
const permittedId = /^[a-z][a-zA-Z0-9-]{0,63}$/u;

async function discoverScripts(directory) {
  const registry = new Map();
  const entries = await readdir(directory, { withFileTypes: true });
  const filenames = entries.filter((entry) => entry.isFile() && !entry.isSymbolicLink() && entry.name.endsWith('.js'))
    .map(({ name }) => name).filter((name) => permittedId.test(name.slice(0, -3))).sort();

  for (const filename of filenames) {
    const { descriptor, run } = await import(new URL(filename, directory).href);
    const { id, name, description = '' } = descriptor ?? {};
    if (typeof id !== 'string' || !permittedId.test(id) || typeof name !== 'string' || !name.trim()
        || typeof description !== 'string' || typeof run !== 'function' || run.constructor.name !== 'AsyncFunction') {
      throw new Error(`Invalid QA script descriptor or async run export in ${filename}.`);
    }
    if (id === legacyScriptId || registry.has(id)) throw new Error(`Duplicate or reserved QA script ID ${id} in ${filename}.`);
    registry.set(id, Object.freeze({ id, name: name.trim(), description: description.trim(), run }));
  }
  if (!registry.has(defaultScriptId)) throw new Error(`Missing default QA script ${defaultScriptId}.`);
  return registry;
}

const scripts = await discoverScripts(new URL('../scripts/', import.meta.url));

export const scriptCatalog = Object.freeze([...scripts.values()].map(({ id, name, description }) =>
  Object.freeze({ id, name, description })));

export function getScript(id) {
  const script = scripts.get(id === legacyScriptId ? defaultScriptId : id);
  if (!script) throw new ProfileApiError(400, 'INVALID_QA_SCRIPT', 'Chọn một kịch bản QA có sẵn.');
  return script;
}
