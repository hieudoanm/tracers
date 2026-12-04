import * as vscode from 'vscode';
import { registerCompletion } from './completion';
import { registerDiagnostics } from './diagnostics';

export const activate = (context: vscode.ExtensionContext): void => {
  context.subscriptions.push(registerDiagnostics(context));
  context.subscriptions.push(registerCompletion(context));
};

export const deactivate = (): void => {
  // All registrations are disposed through the extension context.
};
