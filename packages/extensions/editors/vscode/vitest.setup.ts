import { vi } from 'vitest';

vi.mock('vscode', () => {
  class Position {
    constructor(
      public line: number,
      public character: number,
    ) {}
  }
  class Range {
    constructor(
      public start: Position,
      public end: Position,
    ) {}
  }
  class Diagnostic {
    source?: string;
    code?: unknown;
    constructor(
      public range: Range,
      public message: string,
      public severity?: number,
    ) {}
  }
  const disposable = (extra: Record<string, unknown> = {}) => ({
    dispose: vi.fn(),
    ...extra,
  });
  return {
    Position,
    Range,
    Diagnostic,
    DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2, Hint: 3 },
    CompletionItem: class {
      label: string;
      kind?: number;
      detail?: string;
      commitCharacters?: string[];
      constructor(label: string, kind?: number) {
        this.label = label;
        this.kind = kind;
      }
    },
    CompletionItemKind: { Variable: 4, Field: 5, Property: 10, Keyword: 13 },
    languages: {
      createDiagnosticCollection: vi.fn(() => ({
        set: vi.fn(),
        get: vi.fn(),
        delete: vi.fn(),
        clear: vi.fn(),
        dispose: vi.fn(),
      })),
      registerCompletionItemProvider: vi.fn(() => disposable()),
      getDiagnostics: vi.fn(() => []),
    },
    workspace: {
      textDocuments: [] as unknown[],
      workspaceFolders: [] as unknown[],
      getConfiguration: vi.fn(() => ({
        get: vi.fn((_key: string, fallback: unknown) => fallback),
      })),
      findFiles: vi.fn(async () => []),
      fs: { readFile: vi.fn(async () => new Uint8Array()) },
      onDidOpenTextDocument: vi.fn(() => disposable()),
      onDidChangeTextDocument: vi.fn(() => disposable()),
      onDidCloseTextDocument: vi.fn(() => disposable()),
      onDidChangeConfiguration: vi.fn(() => disposable()),
      onDidSaveTextDocument: vi.fn(() => disposable()),
      onDidCreateFiles: vi.fn(() => disposable()),
      onDidDeleteFiles: vi.fn(() => disposable()),
      onDidRenameFiles: vi.fn(() => disposable()),
    },
  };
});
