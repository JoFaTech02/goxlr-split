import { CircleAlert } from 'lucide-react'
import { Component } from 'react'
import type { ReactNode } from 'react'
import { api } from '../../lib/api'
import { LOAD_FAILED, LOAD_FAILED_HINT, QUIT, RETRY } from '../../lib/text'
import { btnPrimary, btnSecondary } from '../../lib/ui'
import { NoticeCard } from '../ui/NoticeCard'

export function LoadFailed({ onRetry }: { onRetry: () => void }) {
  return (
    <div role="alert" className="grid min-h-0 flex-1 place-items-center">
      <NoticeCard icon={CircleAlert} iconLook="text-danger" title={LOAD_FAILED} text={LOAD_FAILED_HINT}>
        <button type="button" className={btnSecondary} onClick={() => void api.quit()}>
          {QUIT}
        </button>
        <button type="button" className={btnPrimary} onClick={onRetry}>
          {RETRY}
        </button>
      </NoticeCard>
    </div>
  )
}

/** Catches a crash while drawing, which would leave an empty window. React only offers this to a class. */
export class CrashGuard extends Component<{ children: ReactNode }, { crashed: boolean }> {
  state = { crashed: false }

  static getDerivedStateFromError() {
    return { crashed: true }
  }

  render() {
    if (!this.state.crashed) return this.props.children
    return (
      <div className="flex h-full flex-col bg-canvas text-ink select-none">
        <div data-tauri-drag-region className="h-11 shrink-0 border-b border-edge bg-bar" />
        <main className="flex min-h-0 flex-1 flex-col p-4">
          <LoadFailed onRetry={() => window.location.reload()} />
        </main>
      </div>
    )
  }
}
