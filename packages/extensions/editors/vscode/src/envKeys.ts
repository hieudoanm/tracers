/**
 * Pure helpers for env-key completion — no vscode imports.
 */

import { parseEnv } from './dotenv';

/** Keys defined in `text`, in file order, deduplicated. */
export const extractKeys = (text: string): string[] => {
  const keys: string[] = [];
  const seen = new Set<string>();
  for (const entry of parseEnv(text).entries) {
    if (!seen.has(entry.key)) {
      seen.add(entry.key);
      keys.push(entry.key);
    }
  }
  return keys;
};

/**
 * True when the cursor sits where a variable name is expected: only key
 * characters (plus an optional `export ` prefix) before it on the line,
 * and no `=` yet. `FOO=…`, `FOO bar`, and positions inside values return
 * false.
 */
export const isKeyPosition = (lineBeforeCursor: string): boolean =>
  /^\s*(?:export\s+)?[A-Za-z0-9_.-]*$/.test(lineBeforeCursor);

/**
 * Merge per-file key lists into `key → source file name` (first wins).
 * `exclude` drops keys already defined in the document being edited.
 */
export const collectKeys = (
  files: Iterable<{ name: string; keys: readonly string[] }>,
  exclude?: ReadonlySet<string>,
): Map<string, string> => {
  const out = new Map<string, string>();
  for (const file of files) {
    for (const key of file.keys) {
      if (exclude?.has(key) === true || out.has(key)) continue;
      out.set(key, file.name);
    }
  }
  return out;
};
