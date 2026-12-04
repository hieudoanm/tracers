import { describe, expect, it } from 'vitest';
import { diagnosticsFor } from '../diagnostics';

describe('diagnosticsFor', () => {
  it('maps parser issues to vscode diagnostics', () => {
    const diags = diagnosticsFor('A=1\nA=2\nBROKEN\n');
    expect(diags).toHaveLength(2);
    expect(diags[0]!.severity).toBe(1); // Warning — duplicate
    expect(diags[0]!.source).toBe('tracers-dotenv');
    expect(diags[1]!.severity).toBe(0); // Error — missing =
    expect(diags[1]!.range.start.line).toBe(2);
  });

  it('returns empty for clean input', () => {
    expect(diagnosticsFor('A=1\n# ok\n')).toHaveLength(0);
  });
});
