// @vitest-environment jsdom
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, cleanup, act, waitFor } from '@testing-library/react'
import * as mcp from '../../lib/mcp-client'
import { notifyGraphChanged, onGraphChanged } from '../../lib/graph-refresh'
import { useEngine } from '../../hooks/useEngine'
import { TreeView } from '../TreeView'

// The engine is replaced. Every call the tree view and `connect` make is
// written to `engine.log` in the order it happens. The test can hold the
// project-file load, or the snapshot with a given label, open until it says
// so, and can make the snapshot with a given label fail.
const engine = vi.hoisted(() => ({
  log: [] as string[],
  holdLoad: false,
  finishLoad: (_loaded: boolean) => {},
  holdSnapshots: new Set<string>(),
  heldSnapshots: new Map<string, () => void>(),
  failSnapshots: new Set<string>(),
}))

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))
vi.mock('../../lib/mcp-client', () => ({
  getStats: vi.fn(async () => ({ triples: 3, classes: 1, properties: 0, individuals: 0 })),
  initialize: vi.fn(async () => true),
  loadGraphFromFile: vi.fn(() => {
    engine.log.push('load started')
    return new Promise<boolean>(resolve => {
      const finish = (loaded: boolean) => {
        engine.log.push('load finished')
        resolve(loaded)
      }
      if (engine.holdLoad) engine.finishLoad = finish
      else finish(true)
    })
  }),
  sparqlQuery: vi.fn(async () => JSON.stringify({ results: [] })),
  saveVersion: vi.fn((label: string) => {
    engine.log.push(`snapshot ${label}`)
    return new Promise<void>((resolve, reject) => {
      if (engine.failSnapshots.has(label)) reject(new Error(`onto_version failed: ${label}`))
      else if (engine.holdSnapshots.has(label)) engine.heldSnapshots.set(label, resolve)
      else resolve()
    })
  }),
  rollbackToVersion: vi.fn(async () => {}),
  saveGraphToFile: vi.fn(async () => true),
}))

/** Runs `work` and then lets every promise the mocks have resolved run to the end. */
const settle = (work: () => unknown = () => {}) =>
  act(async () => {
    await work()
    await new Promise<void>(resolve => setTimeout(resolve, 0))
  })

/** Resolves at the next graph-changed notification, such as the one `connect` sends. */
function nextGraphChange(): Promise<void> {
  return new Promise(resolve => {
    const off = onGraphChanged(() => {
      off()
      resolve()
    })
  })
}

const undo = () => screen.getByRole<HTMLButtonElement>('button', { name: /^Undo/ })
const snapshots = () => engine.log.filter(e => e.startsWith('snapshot '))

beforeEach(() => {
  engine.log.length = 0
  engine.holdLoad = false
  engine.holdSnapshots.clear()
  engine.heldSnapshots.clear()
  engine.failSnapshots.clear()
  useEngine.setState({ status: 'disconnected', stats: null, error: null })
  // jsdom has no ResizeObserver, and the tree measures its viewport with one.
  vi.stubGlobal('ResizeObserver', class {
    observe() {}
    unobserve() {}
    disconnect() {}
  })
})

afterEach(() => {
  cleanup()
  vi.clearAllMocks()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('TreeView', () => {
  // #520: a reload shows an edit before its snapshot is saved. Until then the
  // top of the stack is the state before that edit, so an Undo went one version
  // too far back and removed two edits.
  it('keeps Undo disabled until the snapshot of the newest edit is saved', async () => {
    useEngine.setState({ status: 'connected' })
    render(<TreeView onNodeSelect={() => {}} />)
    await waitFor(() => expect(snapshots()).toEqual(['snapshot studio_auto_v0']))

    // A first edit, whose snapshot is saved at once.
    await settle(() => notifyGraphChanged())
    expect(snapshots()).toEqual(['snapshot studio_auto_v0', 'snapshot studio_auto_v1'])
    expect(undo().disabled).toBe(false)

    // A second edit, whose snapshot is slow.
    engine.holdSnapshots.add('studio_auto_v2')
    await settle(() => notifyGraphChanged())
    expect(engine.heldSnapshots.has('studio_auto_v2')).toBe(true)
    expect(undo().disabled).toBe(true)
    fireEvent.click(undo())
    await settle()
    expect(mcp.rollbackToVersion).not.toHaveBeenCalled()

    // Once it is saved, Undo removes the second edit only.
    await settle(() => engine.heldSnapshots.get('studio_auto_v2')!())
    expect(undo().disabled).toBe(false)
    expect(undo().title).toBe('Undo to studio_auto_v1')
    await settle(() => fireEvent.click(undo()))
    expect(vi.mocked(mcp.rollbackToVersion).mock.calls).toEqual([['studio_auto_v1']])
  })

  // #520: the first snapshot is the one the last Undo restores. Taken before the
  // project file had loaded, it was of an empty store, and an Undo back to it
  // was saved over the file.
  it('asks for its first snapshot only after the project file has loaded', async () => {
    engine.holdLoad = true
    render(<TreeView onNodeSelect={() => {}} />)
    const notified = nextGraphChange()
    let connecting: Promise<void> = Promise.resolve()
    await settle(() => {
      connecting = useEngine.getState().connect()
    })
    expect(engine.log).toEqual(['load started'])

    await settle(() => engine.finishLoad(true))
    await settle(() => connecting)
    expect(engine.log[0]).toBe('load started')
    expect(engine.log[1]).toBe('load finished')
    expect(engine.log[2]).toBe('snapshot studio_auto_v0')

    // Let the notification `connect` sends land while this view is mounted.
    await settle(() => notified)
  })

  // #537: the tree reloads when the engine connects and again at the
  // notification `connect` sends, and each reload saved a snapshot. With
  // nothing edited, Undo offered to go back to an identical copy.
  it('starts with one snapshot and Undo disabled when nothing was edited', async () => {
    render(<TreeView onNodeSelect={() => {}} />)
    const notified = nextGraphChange()
    await settle(() => useEngine.getState().connect())
    await settle(() => notified)

    expect(snapshots()).toEqual(['snapshot studio_auto_v0'])
    expect(undo().disabled).toBe(true)
    expect(undo().title).toBe('No versions to undo')
  })

  // The other half of #537: when the first snapshot fails, the reload at the
  // notification takes it instead, so the first edit can still be undone.
  it('takes the first snapshot at the start-up notification when the first try failed', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    engine.failSnapshots.add('studio_auto_v0')
    render(<TreeView onNodeSelect={() => {}} />)
    const notified = nextGraphChange()
    await settle(() => useEngine.getState().connect())
    await settle(() => notified)
    expect(snapshots()).toEqual(['snapshot studio_auto_v0', 'snapshot studio_auto_v1'])

    await settle(() => notifyGraphChanged())
    expect(undo().disabled).toBe(false)
    expect(undo().title).toBe('Undo to studio_auto_v1')
  })
})
