import type { ReactNode } from 'react'
import { cardSubtitle, cardTitle } from '../../lib/ui'

type CardProps = {
  title: string
  subtitle?: ReactNode
  /** Sits at the right of the heading: the one thing you can do to this card. */
  action?: ReactNode
  children: ReactNode
}

export function Card({ title, subtitle, action, children }: CardProps) {
  return (
    <section className="flex flex-col gap-2.5">
      <div className="flex items-end justify-between gap-3 px-1">
        <div className="flex min-w-0 flex-col">
          <h2 className={cardTitle}>{title}</h2>
          {subtitle && <p className={cardSubtitle}>{subtitle}</p>}
        </div>
        {action}
      </div>
      {children}
    </section>
  )
}
