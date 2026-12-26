import type { ComponentType, ReactNode } from 'react'
import { panel } from '../../lib/ui'

/** Any of Lucide's, or one drawn here. */
export type NoticeIcon = ComponentType<{ className?: string; strokeWidth?: number }>

type NoticeCardProps = {
  icon: NoticeIcon
  /** Colour of the icon, and its spin while something is on its way. */
  iconLook: string
  title: string
  text: string
  /** Buttons, when there is something to do about it. */
  children?: ReactNode
}

/** The one look for "this is not working right now", wherever it is said. */
export function NoticeCard({ icon: Icon, iconLook, title, text, children }: NoticeCardProps) {
  return (
    <div className={`${panel} flex w-96 max-w-full flex-col items-center gap-2 px-6 py-5 text-center`}>
      <Icon className={`size-7 ${iconLook}`} strokeWidth={1.5} />
      <p className="text-title font-semibold text-ink">{title}</p>
      <p className="-mt-1 text-body text-balance text-ink-muted">{text}</p>
      {children && <div className="mt-2 flex gap-2">{children}</div>}
    </div>
  )
}
