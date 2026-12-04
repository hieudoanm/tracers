import * as vscode from 'vscode';
import { collectKeys, extractKeys, isKeyPosition } from './envKeys';

const MAX_FILES = 100;
const MAX_FILE_BYTES = 256 * 1024;

const ENV_GLOBS = ['**/.env*', '**/*.env'];
const ENV_EXCLUDES = [
  '**/node_modules/**',
  '**/.git/**',
  '**/dist/**',
  '**/out/**',
  '**/build/**',
  '**/coverage/**',
  '**/.next/**',
  '**/target/**',
];

const isEnabled = (): boolean =>
  vscode.workspace.getConfiguration('tracers.dotenv').get<boolean>('completion.enabled', true);

/** basename for display: `.env.production` → `.env.production`. */
const displayName = (uri: vscode.Uri): string => uri.path.split('/').pop() ?? uri.path;

/**
 * Suggest env var names collected from `.env*` files in the workspace.
 * Keys already defined in the current document are excluded; unsaved
 * buffers of open env documents win over their on-disk contents.
 */
export class EnvKeyCompletionProvider implements vscode.CompletionItemProvider {
  private readonly cache = new Map<string, string[]>();

  async provideCompletionItems(
    document: vscode.TextDocument,
    position: vscode.Position,
  ): Promise<vscode.CompletionItem[] | undefined> {
    if (!isEnabled()) return undefined;
    const before = document.lineAt(position.line).text.slice(0, position.character);
    if (!isKeyPosition(before)) return undefined;

    const ownKeys = new Set(extractKeys(document.getText()));
    const files = await this.envFiles();
    const keyLists = await Promise.all(files.map((f) => this.readKeys(f)));
    const sources = files.map((uri, i) => ({
      uri,
      name: displayName(uri),
      keys: keyLists[i] ?? [],
    }));

    // Open unsaved env buffers override their cached on-disk keys.
    for (const doc of vscode.workspace.textDocuments) {
      if (doc.languageId !== 'dotenv' || doc.uri.scheme !== 'file') continue;
      const idx = sources.findIndex((s) => s.uri.toString() === doc.uri.toString());
      const keys = extractKeys(doc.getText());
      const target = idx >= 0 ? sources[idx] : undefined;
      if (target) target.keys = keys;
      else sources.push({ uri: doc.uri, name: displayName(doc.uri), keys });
    }

    const merged = collectKeys(sources, ownKeys);

    return [...merged.entries()].map(([key, source]) => {
      const item = new vscode.CompletionItem(key, vscode.CompletionItemKind.Variable);
      item.detail = `from ${source}`;
      item.commitCharacters = ['='];
      return item;
    });
  }

  private async envFiles(): Promise<vscode.Uri[]> {
    const found = await Promise.all(
      ENV_GLOBS.map((pattern) =>
        vscode.workspace.findFiles(pattern, `{${ENV_EXCLUDES.join(',')}}`),
      ),
    );
    const seen = new Set<string>();
    return found
      .flat()
      .filter((uri) => {
        const id = uri.toString();
        if (seen.has(id)) return false;
        seen.add(id);
        return true;
      })
      .slice(0, MAX_FILES);
  }

  /** Cached per-uri key list; invalidated on save/create/delete/rename. */
  private async readKeys(uri: vscode.Uri): Promise<string[]> {
    const id = uri.toString();
    const hit = this.cache.get(id);
    if (hit) return hit;
    let keys: string[] = [];
    try {
      const data = await vscode.workspace.fs.readFile(uri);
      if (data.byteLength <= MAX_FILE_BYTES) {
        keys = extractKeys(new TextDecoder().decode(data));
      }
    } catch {
      keys = [];
    }
    this.cache.set(id, keys);
    return keys;
  }

  invalidate(): void {
    this.cache.clear();
  }
}

/** Register completion + workspace file watchers that keep the key cache fresh. */
export const registerCompletion = (context: vscode.ExtensionContext): vscode.Disposable => {
  const provider = new EnvKeyCompletionProvider();
  const subscriptions: vscode.Disposable[] = [
    vscode.languages.registerCompletionItemProvider(
      { language: 'dotenv', scheme: 'file' },
      provider,
    ),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (doc.languageId === 'dotenv') provider.invalidate();
    }),
    vscode.workspace.onDidCreateFiles(() => provider.invalidate()),
    vscode.workspace.onDidDeleteFiles(() => provider.invalidate()),
    vscode.workspace.onDidRenameFiles(() => provider.invalidate()),
  ];
  for (const sub of subscriptions) context.subscriptions.push(sub);
  return { dispose: () => subscriptions.forEach((s) => s.dispose()) };
};
