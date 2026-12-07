/**
 * The chat panel's slash commands. Picking one fills the input with its prompt.
 */
export const SLASH_COMMANDS = [
  { cmd: '/build', description: 'Deep build (IES-level)', prompt: 'Build an ontology about ' },
  { cmd: '/sketch', description: 'Quick sketch (prototype)', prompt: 'Sketch an ontology about ' },
  { cmd: '/expand', description: 'Expand current ontology', prompt: 'Expand the current ontology with more detail about ' },
  { cmd: '/validate', description: 'Run full validation', prompt: 'Run onto_validate and onto_lint on the current ontology and report all issues' },
  { cmd: '/reason', description: 'Run OWL reasoning', prompt: 'Run onto_reason with profile owl-rl on the current ontology' },
  { cmd: '/enforce', description: 'Check design patterns', prompt: 'Run onto_enforce with the generic rule pack' },
  { cmd: '/query', description: 'Run SPARQL query', prompt: 'Run this SPARQL query: ' },
  { cmd: '/stats', description: 'Show statistics', prompt: 'Run onto_stats and summarize the current ontology' },
  { cmd: '/save', description: 'Export ontology', prompt: 'Save the current ontology to a Turtle file' },
];

/**
 * A command typed and sent as is ("/validate", "/query SELECT ...") becomes
 * the prompt that picking it fills in, followed by whatever was typed after
 * it, so the agent receives the same text either way. Anything else is
 * returned unchanged.
 */
export function expandSlashCommand(text: string): string {
  const typed = text.match(/^(\/\w+)(?:\s+([\s\S]*))?$/)
  const command = typed && SLASH_COMMANDS.find(c => c.cmd === typed[1])
  if (!command) return text
  const prompt = command.prompt.trimEnd()
  const rest = typed[2]?.trim()
  return rest ? `${prompt} ${rest}` : prompt
}
