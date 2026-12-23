// @vitest-environment jsdom
import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, screen, fireEvent, cleanup, act, waitFor } from '@testing-library/react'
import * as mcp from '../../lib/mcp-client'
import { notifyGraphChanged } from '../../lib/graph-refresh'
import { PropertyInspector } from '../PropertyInspector'

// The engine is replaced by a list of rows the test can change. Every query the
// inspector makes reads the list as it is at that moment, which is how another
// view's edit reaches it.
const store = vi.hoisted(() => ({ rows: [] as { p: string; o: string }[] }))

vi.mock('../../lib/mcp-client', () => ({
  sparqlQuery: vi.fn(async () => JSON.stringify({ results: store.rows })),
  sparqlUpdate: vi.fn(async () => {}),
  saveGraphToFile: vi.fn(async () => true),
  callTool: vi.fn(async () => '[]'),
}))

const RDFS = 'http://www.w3.org/2000/01/rdf-schema#'
const SKOS = 'http://www.w3.org/2004/02/skos/core#'
const node = { id: 'Cat', label: 'Cat', uri: 'http://example.org/Cat' }

/** Lets every promise the mocks have resolved run to the end. */
const settle = () => act(() => new Promise<void>(resolve => setTimeout(resolve, 0)))

afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

// #520: the open edit is a row index. A reload that put a row above it left the
// input pointing at that new row, and Enter wrote the typed text to it.
describe('PropertyInspector', () => {
  it('does not write an open edit to a row another view inserted above it', async () => {
    store.rows = [
      { p: `<${RDFS}comment>`, o: '"A small feline"' },
      { p: `<${RDFS}label>`, o: '"Old name"' },
    ]
    render(<PropertyInspector node={node} onGraphChanged={notifyGraphChanged} />)

    // Open the second row and type into it.
    fireEvent.click(await screen.findByText('Old name'))
    fireEvent.change(screen.getByDisplayValue('Old name'), { target: { value: 'New name' } })

    // Another view adds a definition, which sorts in above the open row.
    store.rows = [
      { p: `<${RDFS}comment>`, o: '"A small feline"' },
      { p: `<${SKOS}definition>`, o: '"A domesticated carnivore"' },
      { p: `<${RDFS}label>`, o: '"Old name"' },
    ]
    act(() => notifyGraphChanged())
    // Three rows, each with its delete button, whether or not an edit is open.
    await waitFor(() => expect(screen.getAllByTitle('Delete')).toHaveLength(3))

    // Enter, wherever the focus now is.
    fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Enter' })
    await settle()

    const updates = vi.mocked(mcp.sparqlUpdate).mock.calls.map(([query]) => query)
    expect(updates.filter(query => query.includes(`${SKOS}definition`))).toEqual([])
  })
})
