import { create } from 'zustand'
import type { PickedApp } from '../lib/types'

export type StatusLine = { kind: 'ok' | 'error'; text: string }
export type View = 'mixer' | 'setup'

type AppState = {
  view: View
  /** Bundle ID of the app being dragged across the board, so strips can offer themselves. */
  dragging: string | null
  status: StatusLine | null
  /** Apps added by hand that have no channel yet. They live here until one is picked. */
  pendingApps: PickedApp[]
  /** The Add app dialog: closed, open with no app chosen yet, or open with one. */
  adding: { app: PickedApp | null } | null
  setView: (view: View) => void
  setAdding: (adding: { app: PickedApp | null } | null) => void
  setDragging: (bundleId: string | null) => void
  setStatus: (status: StatusLine | null) => void
  addPendingApp: (app: PickedApp) => void
  removePendingApp: (bundleId: string) => void
}

export const useAppStore = create<AppState>()(set => ({
  view: 'mixer',
  dragging: null,
  setView: view => set({ view }),
  setDragging: dragging => set({ dragging }),
  status: null,
  pendingApps: [],
  adding: null,
  setAdding: adding => set({ adding }),
  setStatus: status => set({ status }),
  addPendingApp: app =>
    set(s => (s.pendingApps.some(p => p.bundleId === app.bundleId) ? s : { pendingApps: [...s.pendingApps, app] })),
  removePendingApp: bundleId => set(s => ({ pendingApps: s.pendingApps.filter(p => p.bundleId !== bundleId) })),
}))
