/**
 * Pure dotenv parser — no vscode imports so it runs under vitest/node.
 *
 * A "document" is a sequence of lines; each line is blank, a `#` comment,
 * an optional `export ` prefix followed by `KEY=VALUE`, or malformed.
 * Quotes follow dotenv conventions: `'...'` is literal, `"..."` allows
 * escapes and `${VAR}` interpolation. Diagnostics only flag structural
 * problems — value semantics are left to the user's dotenv library.
 */

/** Zero-based line and half-open column span within that line. */
export interface Span {
  line: number;
  start: number;
  end: number;
}

export interface EnvEntry {
  key: string;
  line: number;
  /** Span of the key text (excluding `export ` and surrounding space). */
  keySpan: Span;
}

export type IssueSeverity = 'error' | 'warning';

export interface EnvIssue {
  span: Span;
  message: string;
  severity: IssueSeverity;
}

export interface ParseResult {
  entries: EnvEntry[];
  issues: EnvIssue[];
}

const EXPORT_RE = /^\s*export[ \t]+/;
const KEY_VALUE_RE = /^\s*(?:export[ \t]+)?(.*?)\s*=\s*(.*)$/;

const isBlankOrComment = (line: string): boolean => /^\s*(#|$)/.test(line);

const unquote = (value: string): { quoted: boolean; closed: boolean } => {
  const trimmed = value.trim();
  if (trimmed.length < 2) return { quoted: false, closed: true };
  const quote = trimmed[0];
  if (quote !== '"' && quote !== "'") return { quoted: false, closed: true };
  // A quote only counts when the closing quote is the last non-space char;
  // `"a" # comment` is closed, `"a" trailing` is not.
  const rest = trimmed.slice(1);
  const close = rest.lastIndexOf(quote);
  const tail = rest.slice(close + 1).trim();
  return { quoted: true, closed: close >= 0 && (tail === '' || tail.startsWith('#')) };
};

/**
 * Parse dotenv text into entries and structural issues. Later duplicate
 * keys are reported but still listed — dotenv loaders keep the first
 * occurrence, so the warning points at the shadowed line.
 */
export const parseEnv = (text: string): ParseResult => {
  const entries: EnvEntry[] = [];
  const issues: EnvIssue[] = [];
  const seen = new Map<string, number>();

  const lines = text.replace(/^\uFEFF/, '').split('\n');
  lines.forEach((raw, line) => {
    const body = raw.replace(/\r$/, '');
    if (isBlankOrComment(body)) return;

    const lineSpan = (start: number, end: number): Span => ({
      line,
      start: Math.max(0, start),
      end: Math.min(body.length, Math.max(start, end)),
    });

    const m = KEY_VALUE_RE.exec(body);
    if (!m) {
      issues.push({
        span: lineSpan(0, body.length),
        message: 'expected `KEY=VALUE` — comments start with # and entries need `=`',
        severity: 'error',
      });
      return;
    }

    const key = (m[1] ?? '').trim();
    const eqIndex = body.indexOf('=');
    const keyStart = body.indexOf(key, EXPORT_RE.test(body) ? EXPORT_RE.exec(body)![0].length : 0);
    const value = m[2] ?? '';

    if (key === '') {
      issues.push({
        span: lineSpan(eqIndex, eqIndex + 1),
        message: 'missing variable name before `=`',
        severity: 'error',
      });
      return;
    }
    if (/\s/.test(key)) {
      issues.push({
        span: lineSpan(keyStart, keyStart + key.length),
        message: `key contains whitespace — loaders may read it differently: "${key}"`,
        severity: 'warning',
      });
    }

    const { quoted, closed } = unquote(value);
    if (quoted && !closed) {
      issues.push({
        span: lineSpan(eqIndex + 1, body.length),
        message: 'unterminated quoted value',
        severity: 'error',
      });
    }

    const firstLine = seen.get(key);
    if (firstLine !== undefined) {
      issues.push({
        span: lineSpan(keyStart, keyStart + key.length),
        message: `duplicate key "${key}" — first defined on line ${firstLine + 1}; dotenv loaders keep the first value`,
        severity: 'warning',
      });
    } else {
      seen.set(key, line);
    }

    entries.push({
      key,
      line,
      keySpan: lineSpan(keyStart, keyStart + key.length),
    });
  });

  return { entries, issues };
};
