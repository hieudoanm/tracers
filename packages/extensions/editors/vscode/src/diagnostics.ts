import * as vscode from 'vscode';
import { parseEnv, type EnvIssue } from './dotenv';

const COLLECTION = 'tracers-dotenv';
const SOURCE = 'tracers-dotenv';

const toDiagnostic = (issue: EnvIssue): vscode.Diagnostic => {
  const range = new vscode.Range(
    new vscode.Position(issue.span.line, issue.span.start),
    new vscode.Position(issue.span.line, issue.span.end),
  );
  const severity =
    issue.severity === 'error'
      ? vscode.DiagnosticSeverity.Error
      : vscode.DiagnosticSeverity.Warning;
  const diagnostic = new vscode.Diagnostic(range, issue.message, severity);
  diagnostic.source = SOURCE;
  return diagnostic;
};

/** Diagnostics for one dotenv document's text (exported for tests). */
export const diagnosticsFor = (text: string): vscode.Diagnostic[] =>
  parseEnv(text).issues.map(toDiagnostic);

const enabled = (): boolean =>
  vscode.workspace.getConfiguration('tracers.dotenv').get<boolean>('validation.enabled', true);

/**
 * Register dotenv diagnostics: validate on open/change/close and revalidate
 * every open dotenv document when the setting toggles.
 */
export const registerDiagnostics = (context: vscode.ExtensionContext): vscode.Disposable => {
  const collection = vscode.languages.createDiagnosticCollection(COLLECTION);

  const run = (document: vscode.TextDocument): void => {
    if (document.languageId !== 'dotenv') return;
    collection.set(document.uri, enabled() ? diagnosticsFor(document.getText()) : []);
  };

  const revalidateAll = (): void => {
    for (const document of vscode.workspace.textDocuments) run(document);
  };

  context.subscriptions.push(
    collection,
    vscode.workspace.onDidOpenTextDocument(run),
    vscode.workspace.onDidChangeTextDocument((e) => run(e.document)),
    vscode.workspace.onDidCloseTextDocument((d) => collection.delete(d.uri)),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration('tracers.dotenv')) revalidateAll();
    }),
  );
  return collection;
};
