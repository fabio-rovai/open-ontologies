/**
 * Where a chat message goes, and which tool calls change the graph.
 *
 * Kept out of index.ts, which starts the sidecar when it is imported, so the
 * rules can be tested on their own.
 */

import { isBuildRequest, isSketchRequest } from './workflows.js';

/** Tool calls after which the tree and the status bar must reload. */
export const MUTATION_TOOLS = new Set([
  'onto_load', 'onto_clear', 'onto_apply', 'onto_reason',
  'onto_rollback', 'onto_ingest', 'onto_extend', 'onto_import',
  'onto_pull', 'onto_enrich', 'onto_marketplace',
]);

/**
 * Verbs that name an engine action. Every slash command in the chat panel
 * fills in a prompt that starts with one of these (or with build or sketch),
 * and slash-commands.test.ts in studio/src/lib/__tests__ holds them to that.
 */
const ACTION_VERBS = new Set([
  'run', 'validate', 'lint', 'reason', 'enforce', 'query', 'expand',
  'save', 'export', 'load', 'import', 'ingest', 'clear', 'install', 'search',
]);

/** An engine tool by name, or the marketplace. */
const NAMES_A_TOOL = /\bonto_[a-z_]+|\bmarketplace\b/i;

/**
 * - `workflow`: build or sketch an ontology, step by step.
 * - `agent`: the agent loop, with tools.
 * - `answer`: question answering over the loaded graph.
 */
export type Route = 'workflow' | 'agent' | 'answer';

/**
 * A message that starts with an action verb ("install prov-o", "Run onto_reason
 * ...") goes to the agent loop, and is checked first so that "Expand the
 * current ontology with more detail about buildings" is not taken for a build
 * request. Then build and sketch requests go to their workflows, and a message
 * that names a tool or the marketplace goes to the agent loop. Everything else
 * is a question about the graph.
 */
export function routeMessage(message: string): Route {
  const firstWord = message.trim().toLowerCase().match(/^(?:please\s+)?([a-z]+)/)?.[1];
  if (firstWord && ACTION_VERBS.has(firstWord)) return 'agent';
  if (isBuildRequest(message) || isSketchRequest(message)) return 'workflow';
  if (NAMES_A_TOOL.test(message)) return 'agent';
  return 'answer';
}
