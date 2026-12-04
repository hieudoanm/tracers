import { describe, expect, it } from 'vitest';
import { collectKeys, extractKeys, isKeyPosition } from '../envKeys';

describe('extractKeys', () => {
  it('returns unique keys in file order', () => {
    expect(extractKeys('B=2\nA=1\nB=3\n# C=9\n')).toEqual(['B', 'A']);
  });
});

describe('isKeyPosition', () => {
  it('accepts empty and partial key prefixes', () => {
    expect(isKeyPosition('')).toBe(true);
    expect(isKeyPosition('  ')).toBe(true);
    expect(isKeyPosition('FOO')).toBe(true);
    expect(isKeyPosition('export ')).toBe(true);
    expect(isKeyPosition('export MY_')).toBe(true);
    expect(isKeyPosition('my.key-name_9')).toBe(true);
  });

  it('rejects positions inside or after values', () => {
    expect(isKeyPosition('FOO=bar')).toBe(false);
    expect(isKeyPosition('FOO=')).toBe(false);
    expect(isKeyPosition('FOO bar')).toBe(false);
    expect(isKeyPosition('export FOO=1')).toBe(false);
    expect(isKeyPosition('# comment')).toBe(false);
  });
});

describe('collectKeys', () => {
  it('maps keys to their first source and honours exclude', () => {
    const merged = collectKeys(
      [
        { name: '.env', keys: ['A', 'B'] },
        { name: '.env.prod', keys: ['B', 'C'] },
      ],
      new Set(['C']),
    );
    expect([...merged.entries()]).toEqual([
      ['A', '.env'],
      ['B', '.env'],
    ]);
  });
});
