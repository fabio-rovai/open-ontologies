import { describe, it, expect, vi, beforeEach } from 'vitest'

// The order `connect` works in is what a view sees. TreeView snapshots the
// store the moment the status reads 'connected', and that first snapshot is
// the one the last Undo restores. If the status flips before the project file
// is loaded, the first snapshot is of an empty store, and an Undo back to it
// is then saved over the project file.
//
// The engine is replaced: the load is a promise the test resolves by hand, so
// the test can look at the status while the load is still in flight.
let finishLoad: (loaded: boolean) => void
const events: string[] = []

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))
vi.mock('../../lib/graph-refresh', () => ({ notifyGraphChanged: vi.fn() }))
vi.mock('../../lib/mcp-client', () => ({
  getStats: vi.fn(async () => ({ triples: 3, classes: 1, properties: 1, individuals: 1 })),
  initialize: vi.fn(async () => {}),
  loadGraphFromFile: vi.fn(
    () =>
      new Promise<boolean>(resolve => {
        events.push('load started')
        finishLoad = loaded => {
          events.push('load finished')
          resolve(loaded)
        }
      }),
  ),
}))

let useEngine: typeof import('../useEngine').useEngine
beforeEach(async () => {
  vi.resetModules()
  events.length = 0
  useEngine = (await import('../useEngine')).useEngine
})

async function untilTheLoadStarts(): Promise<void> {
  await vi.waitFor(() => expect(events).toContain('load started'))
}

describe('connect', () => {
  it('does not report connected while the project file is still loading', async () => {
    const connecting = useEngine.getState().connect()
    await untilTheLoadStarts()

    expect(useEngine.getState().status).toBe('connecting')

    finishLoad(true)
    await connecting
    expect(useEngine.getState().status).toBe('connected')
  })

  it('reports connected only after the load, as a subscriber sees it', async () => {
    const stop = useEngine.subscribe(state => {
      if (state.status === 'connected' && !events.includes('connected')) events.push('connected')
    })
    const connecting = useEngine.getState().connect()
    await untilTheLoadStarts()
    finishLoad(true)
    await connecting
    stop()

    expect(events).toEqual(['load started', 'load finished', 'connected'])
  })

  it('still connects when there is no project file to load', async () => {
    const connecting = useEngine.getState().connect()
    await untilTheLoadStarts()
    finishLoad(false)
    await connecting

    expect(useEngine.getState().status).toBe('connected')
    expect(useEngine.getState().stats).toEqual({ triples: 3, classes: 1, properties: 1, individuals: 1 })
  })
})
