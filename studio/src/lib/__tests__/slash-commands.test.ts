import { describe, it, expect } from 'vitest'
import { SLASH_COMMANDS, expandSlashCommand } from '../slash-commands'
// The agent sidecar decides where a chat message goes. CI runs this suite and
// not the sidecar's, so the contract between the chat panel's commands and the
// sidecar's routing is pinned here.
import { routeMessage } from '../../../src-tauri/sidecars/agent/routing'

// What a user types after the prompt of a command that takes an argument.
// "buildings" is there because the topic used to send /expand to the sketch
// workflow, which clears the graph first.
const ARGUMENT: Record<string, string> = {
  '/build': 'cheese making',
  '/sketch': 'river systems',
  '/expand': 'buildings',
  '/query': 'SELECT ?s WHERE { ?s ?p ?o } LIMIT 5',
}

const WORKFLOW_COMMANDS = new Set(['/build', '/sketch'])

const commands = SLASH_COMMANDS.map(c => [c.cmd, c] as const)

// #470: every command but /build and /sketch was answered from the graph with
// no tools, so /validate never ran onto_validate.
describe('slash commands', () => {
  it.each(commands)('%s runs its tools instead of being answered from the graph', (cmd, c) => {
    const sent = c.prompt + (ARGUMENT[cmd] ?? '')
    expect(routeMessage(sent)).toBe(WORKFLOW_COMMANDS.has(cmd) ? 'workflow' : 'agent')
  })

  it.each(commands)('%s typed and sent as is becomes its prompt', (cmd, c) => {
    expect(expandSlashCommand(cmd)).toBe(c.prompt.trimEnd())
  })

  it('keeps what follows a typed command', () => {
    expect(expandSlashCommand('/query SELECT ?s WHERE { ?s ?p ?o }')).toBe(
      'Run this SPARQL query: SELECT ?s WHERE { ?s ?p ?o }',
    )
    expect(expandSlashCommand('/build cheese making')).toBe('Build an ontology about cheese making')
  })

  it('leaves other text alone', () => {
    expect(expandSlashCommand('What does /validate do?')).toBe('What does /validate do?')
    expect(expandSlashCommand('/validated')).toBe('/validated')
    expect(expandSlashCommand('/unknown thing')).toBe('/unknown thing')
  })
})
