import { describe, expect, it } from 'vitest';
import { parseEnv } from '../dotenv';

describe('parseEnv', () => {
  it('parses plain KEY=VALUE entries', () => {
    const { entries, issues } = parseEnv('FOO=bar\nBAZ = qux \n');
    expect(entries.map((e) => e.key)).toEqual(['FOO', 'BAZ']);
    expect(issues).toHaveLength(0);
  });

  it('skips blank lines and comments', () => {
    const { entries, issues } = parseEnv('# comment\n   # indented\n\nA=1\n');
    expect(entries.map((e) => e.key)).toEqual(['A']);
    expect(issues).toHaveLength(0);
  });

  it('handles export prefix', () => {
    const { entries } = parseEnv('export FOO=bar\n  export   BAZ=qux\n');
    expect(entries.map((e) => e.key)).toEqual(['FOO', 'BAZ']);
  });

  it('reports lines without =', () => {
    const { issues } = parseEnv('FOO=bar\nJUST_A_WORD\n');
    expect(issues).toHaveLength(1);
    expect(issues[0]!.severity).toBe('error');
    expect(issues[0]!.span.line).toBe(1);
  });

  it('reports empty keys', () => {
    const { issues } = parseEnv('=orphan\n');
    expect(issues.some((i) => i.message.includes('missing variable name'))).toBe(true);
  });

  it('warns on keys containing whitespace', () => {
    const { issues } = parseEnv('MY KEY=value\n');
    expect(issues.some((i) => i.severity === 'warning' && i.message.includes('whitespace'))).toBe(
      true,
    );
  });

  it('warns on duplicate keys and keeps both entries', () => {
    const { entries, issues } = parseEnv('A=1\nB=2\nA=3\n');
    expect(entries.map((e) => e.key)).toEqual(['A', 'B', 'A']);
    expect(issues).toHaveLength(1);
    expect(issues[0]!.severity).toBe('warning');
    expect(issues[0]!.message).toContain('line 1');
  });

  it('accepts quoted values, including inline comments after them', () => {
    const { issues } = parseEnv('A="hello world" # note\nB=\'literal # not comment\'\n');
    expect(issues).toHaveLength(0);
  });

  it('reports unterminated quotes', () => {
    const { issues } = parseEnv('A="never closed\nB=ok\n');
    expect(issues.some((i) => i.message === 'unterminated quoted value')).toBe(true);
  });

  it('treats quote followed by trailing text as unterminated', () => {
    const { issues } = parseEnv('A="x" trailing\n');
    expect(issues.some((i) => i.message === 'unterminated quoted value')).toBe(true);
  });

  it('strips BOM and CRLF', () => {
    const { entries, issues } = parseEnv('\uFEFFA=1\r\nB=2\r\n');
    expect(entries.map((e) => e.key)).toEqual(['A', 'B']);
    expect(issues).toHaveLength(0);
  });

  it('keySpan covers only the key text', () => {
    const { entries } = parseEnv('  export MY_KEY =v\n');
    const span = entries[0]!.keySpan;
    expect(span).toEqual({ line: 0, start: 9, end: 15 });
  });
});
