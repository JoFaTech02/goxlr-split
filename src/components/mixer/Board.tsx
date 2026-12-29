import { ChevronDown, ChevronRight, Mic, TriangleAlert, VolumeX } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { errorMessage } from '../../lib/api'
import { MIC, drive } from '../../lib/meters'
import {
  BOARD_FIRST_USE,
  BOARD_HINT,
  HIDDEN_CHANNELS_HINT,
  DROP_HERE,
  EVERYTHING_ELSE,
  MIC_CHANNEL,
  FRIENDS_HEAR,
  FRIEND_SOURCES,
  MIC_HEARD,
  shortDevice,
  MIC_NONE,
  MIC_WRONG_HINT,
  MUTED,
  NO_FADER,
  QUIET_TITLE,
  STILL_MUTED,
  SYSTEM,
  faderLabel,
  quietApps,
  statusRouted,
  UNDO,
  volumeText,
} from '../../lib/text'
import type { AppRow, MixerChannel } from '../../lib/types'
import { chipName, dimmed, dropHint, faderFill, hint, levelFill, meterTrack, muteBadge, strip, stripAction, stripName, stripStillMuted, stripSub, stripTarget, subLine } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useBoardNotice, useDeviceStore, useUtilityOn } from '../../stores/deviceStore'
import { Switch } from '../ui/Switch'
import { AddAppDialog } from './AddAppDialog'
import { AppChip, DRAG_TYPE, GhostChip } from './AppChip'
import { BoardNotice } from './BoardNotice'

/** A muted channel steps back: its name and its apps fade, the mute badge does not. */
const MUTED_LOOK = 'opacity-45'
const MIC_SOURCE = [MIC]
/** The mic strip holds a name and a switch side by side, so it stops shrinking before the others do. */
const MIC_COLUMN = 'minmax(154px, 1fr)'
const COLUMN = 'minmax(0, 1fr)'
/** How long the muted faders say so after Wake. */
const STILL_MUTED_MS = 5000

/** True for a moment after the sleep card has gone. */
function useJustWoke(notice: ReturnType<typeof useBoardNotice>) {
  const [last, setLast] = useState(notice)
  const [justWoke, setJustWoke] = useState(false)
  if (notice !== last) {
    setLast(notice)
    setJustWoke(notice === null && last === 'asleep')
  }
  useEffect(() => {
    if (!justWoke) return
    const timer = window.setTimeout(() => setJustWoke(false), STILL_MUTED_MS)
    return () => window.clearTimeout(timer)
  }, [justWoke])
  return justWoke
}

export function Board() {
  const mixer = useDeviceStore(s => s.overview?.mixer)
  const apps = useDeviceStore(s => s.overview?.apps)
  const busy = useDeviceStore(s => s.busy)
  const setAppChannel = useDeviceStore(s => s.setAppChannel)
  const dismissSuggestion = useDeviceStore(s => s.dismissSuggestion)
  const pending = useAppStore(s => s.pendingApps)
  const removePendingApp = useAppStore(s => s.removePendingApp)
  const setStatus = useAppStore(s => s.setStatus)
  const notice = useBoardNotice()
  const clear = notice === null
  const justWoke = useJustWoke(notice)

  // Left to right as on the desk: faders by letter, then the channels without one.
  const ordered = useMemo(
    () => [...(mixer ?? [])].sort((a, b) => (a.fader ?? 'Z').localeCompare(b.fader ?? 'Z')),
    [mixer],
  )
  const utilityOn = useUtilityOn()

  // Apps added by hand sit on System until they are moved, like any other app.
  const rows = useMemo(() => {
    const known = apps ?? []
    const added: AppRow[] = pending
      .filter(p => !known.some(a => a.bundleId === p.bundleId))
      .map(p => ({ ...p, channel: SYSTEM, running: false, playing: false, active: false, error: null, suggestion: null, suggestionReason: null }))
    return [...known, ...added]
  }, [apps, pending])

  const move = useCallback(
    async (app: AppRow, channel: string) => {
      try {
        await setAppChannel(app.bundleId, app.name, channel)
        // From here on the saved route carries it.
        removePendingApp(app.bundleId)
        const back = app.channel
        setStatus({
          kind: 'ok',
          text: statusRouted(app.name, channel),
          action: {
            label: UNDO,
            run: () => void setAppChannel(app.bundleId, app.name, back).catch(e => setStatus({ kind: 'error', text: errorMessage(e) })),
          },
        })
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [setAppChannel, removePendingApp, setStatus],
  )

  const decline = useCallback(
    async (app: AppRow) => {
      try {
        await dismissSuggestion(app.bundleId)
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [dismissSuggestion, setStatus],
  )

  // The GoXLR has four faders and more channels than that; the rest are swapped in from the
  // Utility. A channel with no fader is only shown while an app is still routed to it, so
  // nothing is ever hidden with sound going to it. A closed Utility leaves the layout it last
  // gave. Before there is one, nothing is known: show all.
  const strips = useMemo(() => {
    const layoutKnown = ordered.some(c => c.fader !== null)
    const routedTo = (c: MixerChannel) => rows.some(r => r.channel === c.channel)
    return ordered.filter(c => !layoutKnown || c.fader !== null || c.channel === SYSTEM || routedTo(c))
  }, [ordered, rows])
  const outputs = useMemo(() => strips.filter(s => s.channel !== MIC_CHANNEL), [strips])
  const hiddenSome = strips.length < ordered.length

  const anyRouted = rows.some(r => r.channel !== SYSTEM)
  const locked = !clear || busy

  return (
    <div className="relative flex h-full min-h-0 flex-col gap-3">
      <ul
        aria-hidden={!clear}
        inert={!clear}
        // Comes back slower than it goes, so reconnecting reads as the desk opening up again.
        className={`grid min-h-0 flex-1 gap-2 transition-[opacity,filter] ease-out ${clear ? 'duration-500' : `${dimmed} pointer-events-none blur-sm duration-300`}`}
        style={{ gridTemplateColumns: strips.map(s => (s.channel === MIC_CHANNEL ? MIC_COLUMN : COLUMN)).join(' ') }}
      >
        {strips.map(channel =>
          channel.channel === MIC_CHANNEL ? (
            <MicStrip key={channel.channel} channel={channel} utilityOn={utilityOn} justWoke={justWoke} />
          ) : (
            <OutputStrip
              key={channel.channel}
              channel={channel}
              utilityOn={utilityOn}
              justWoke={justWoke}
              rows={rows}
              outputs={outputs}
              locked={locked}
              onMove={move}
              onDecline={decline}
            />
          ),
        )}
      </ul>
      <p aria-hidden={!clear} className={`${hint} px-1 transition-opacity duration-300 ${clear ? '' : 'opacity-0'}`}>
        {anyRouted ? BOARD_HINT : BOARD_FIRST_USE}
        {hiddenSome ? ` ${HIDDEN_CHANNELS_HINT}` : ''}
      </p>
      <BoardNotice kind={notice} />
      <AddAppDialog outputs={outputs} />
    </div>
  )
}

type StripHeadProps = { channel: MixerChannel; utilityOn: boolean; justWoke: boolean; sources?: string[] }

/** The top of a strip: the fader's own display, and a read-out of where the mixer has it. */
/** `sources` are what feed this channel's meter: the routed apps, or the mic. None means it is never measured. */
function StripHead({ channel, utilityOn, justWoke, sources }: StripHeadProps) {
  const liveLevels = useDeviceStore(s => s.overview?.liveLevels ?? true)
  const name = channel.faderName ?? channel.channel
  const muted = utilityOn && channel.muted
  const stillMuted = muted && justWoke
  const look = muted ? MUTED_LOOK : ''
  const level = useRef<HTMLDivElement>(null)
  const key = sources?.join('|') ?? ''

  // The meter loop owns this element's width. React only says which sources feed it and how far it may go.
  useEffect(() => {
    if (!level.current || !liveLevels || muted || key === '') return
    return drive(level.current, key.split('|'), channel.volume)
  }, [key, liveLevels, muted, channel.volume])

  return (
    <div className="flex flex-col gap-2">
      <div className="flex min-w-0 items-start gap-2 px-0.5">
        <div className="flex min-w-0 flex-1 flex-col gap-px">
          <span className={`${stripName} ${look}`}>{name}</span>
          {/* Always both halves. A display that says "Mic" on the Mic fader is still a name. */}
          <span className="grid grid-cols-1">
            <span aria-hidden={stillMuted} className={`${stripSub} ${subLine} ${stillMuted ? 'opacity-0' : look}`}>
              {channel.fader ? faderLabel(channel.fader) : NO_FADER} · {channel.channel}
            </span>
            <span aria-hidden={!stillMuted} className={`${stripStillMuted} ${subLine} ${stillMuted ? '' : 'opacity-0'}`}>
              {STILL_MUTED}
            </span>
          </span>
        </div>
        {/* Muted is said by the badge, where the eye already is. No bar, and no word but right after Wake. */}
        {muted && (
          <span className={muteBadge} title={MUTED} aria-label={MUTED}>
            <VolumeX className="size-4" strokeWidth={2} />
          </span>
        )}
      </div>
      {utilityOn && !muted && (
        <div className="flex h-4 items-center gap-2 px-0.5">
          {/* Two things in one track. Grey: where the fader is. Blue: the sound going through right now,
              drawn inside the grey because a fader at 40% cannot pass more than 40%. */}
          <div className={`${meterTrack} relative`}>
            <div className={`${faderFill} bg-switch-off`} style={{ width: `${channel.volume}%` }} />
            <div ref={level} className={`${levelFill} absolute inset-y-0 left-0`} style={{ width: '0%' }} />
          </div>
          <span className="w-10 shrink-0 text-right text-caption text-ink-muted tabular-nums">
            {volumeText(channel.volume)}
          </span>
        </div>
      )}
    </div>
  )
}

type OutputStripProps = {
  channel: MixerChannel
  utilityOn: boolean
  justWoke: boolean
  rows: AppRow[]
  outputs: MixerChannel[]
  locked: boolean
  onMove: (app: AppRow, channel: string) => void
  onDecline: (app: AppRow) => void
}

function OutputStrip({ channel, utilityOn, justWoke, rows, outputs, locked, onMove, onDecline }: OutputStripProps) {
  const dragging = useAppStore(s => s.dragging)
  const setDragging = useAppStore(s => s.setDragging)
  const showQuiet = useDeviceStore(s => s.overview?.showQuietApps ?? false)
  const [over, setOver] = useState(false)
  const [quietOpen, setQuietOpen] = useState(false)
  const isSystem = channel.channel === SYSTEM

  const here = rows
    .filter(a => a.channel === channel.channel && (a.running || a.channel !== SYSTEM || !a.suggestion))
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }))
  // On System, apps that are open but silent fold into one line, so a busy Mac does not bury the rest.
  // An app added by hand is not running yet, and stays in sight until it is placed.
  const quiet = isSystem && !showQuiet ? here.filter(a => a.running && !a.playing) : []
  const loud = here.filter(a => !quiet.includes(a))
  const suggested = rows.filter(a => a.channel === SYSTEM && a.suggestion === channel.channel)
  // System is not caught, so only the other strips have anything to measure.
  const sources = isSystem ? undefined : here.map(a => a.bundleId)

  const draggedApp = dragging ? rows.find(a => a.bundleId === dragging) : undefined
  const accepts = !locked && draggedApp !== undefined && draggedApp.channel !== channel.channel

  return (
    <li
      className={`${strip} ${accepts && over ? stripTarget : ''}`}
      onDragOver={e => {
        if (!accepts) return
        e.preventDefault()
        e.dataTransfer.dropEffect = 'move'
        setOver(true)
      }}
      onDragLeave={() => setOver(false)}
      onDrop={e => {
        e.preventDefault()
        setOver(false)
        setDragging(null)
        const app = rows.find(a => a.bundleId === e.dataTransfer.getData(DRAG_TYPE))
        if (app && accepts) onMove(app, channel.channel)
      }}
    >
      <StripHead channel={channel} utilityOn={utilityOn} justWoke={justWoke} sources={sources} />
      <div
        className={`-mx-1 flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto px-1 pb-1 transition-opacity ${utilityOn && channel.muted ? MUTED_LOOK : ''}`}
      >
        {loud.map(app => (
          <AppChip key={app.bundleId} app={app} outputs={outputs} disabled={locked} onMove={onMove} />
        ))}
        {quiet.length > 0 && (
          <>
            <button
              type="button"
              className={stripAction}
              title={QUIET_TITLE}
              aria-expanded={quietOpen}
              onClick={() => setQuietOpen(o => !o)}
            >
              {quietOpen ? (
                <ChevronDown className="size-4 shrink-0" strokeWidth={1.75} />
              ) : (
                <ChevronRight className="size-4 shrink-0" strokeWidth={1.75} />
              )}
              <span className={chipName}>{quietApps(quiet.length)}</span>
            </button>
            {quietOpen &&
              quiet.map(app => (
                <AppChip key={app.bundleId} app={app} outputs={outputs} disabled={locked} onMove={onMove} />
              ))}
          </>
        )}
        {suggested.map(app => (
          <GhostChip key={app.bundleId} app={app} channel={channel.channel} disabled={locked} onAccept={onMove} onDecline={onDecline} />
        ))}
        {here.length === 0 && suggested.length === 0 && (
          <div className={dropHint}>{isSystem ? EVERYTHING_ELSE : DROP_HERE}</div>
        )}
      </div>
    </li>
  )
}

/** Apps cannot be given a mic one by one, so the mic strip speaks for all of them:
    what they hear, and what friends on a call hear on top of the voice. */
function MicStrip({ channel, utilityOn, justWoke }: { channel: MixerChannel; utilityOn: boolean; justWoke: boolean }) {
  const input = useDeviceStore(s => s.overview?.status.defaultInput ?? null)
  const ours = useDeviceStore(s => s.overview?.status.defaultsAreOurs ?? false)
  const extras = useDeviceStore(s => s.overview?.chatMicExtras)
  const busy = useDeviceStore(s => s.busy)
  // A change here saves the profile, which would save the sleeping desk's zeros into it.
  const asleep = useDeviceStore(s => s.overview?.asleep ?? false)
  const setFriendsHear = useDeviceStore(s => s.setFriendsHear)
  const setStatus = useAppStore(s => s.setStatus)
  const isChatMic = ours || (input?.startsWith('Chat Mic') ?? false)
  // Only another GoXLR input carries your music. A headset or the Mac's own mic is just a mic.
  const wrong = !isChatMic && (input?.includes('GoXLR') ?? false)

  const toggle = useCallback(
    async (source: string, on: boolean) => {
      try {
        await setFriendsHear(source, on)
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [setFriendsHear, setStatus],
  )

  return (
    <li className={strip}>
      <StripHead channel={channel} utilityOn={utilityOn} justWoke={justWoke} sources={MIC_SOURCE} />
      <div className={`flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto transition-opacity ${utilityOn && channel.muted ? MUTED_LOOK : ''}`}>
        <div className="flex flex-col gap-1.5 px-0.5">
          <span className="text-caption font-medium text-ink-muted">{MIC_HEARD}</span>
          <div
            className="flex min-h-9 items-center gap-2 rounded-[8px] border border-line bg-raised-soft px-2.5 py-1"
            title={input ?? undefined}
          >
            {wrong ? (
              <TriangleAlert className="size-4 shrink-0 text-warning" strokeWidth={1.75} />
            ) : (
              <Mic className="size-4 shrink-0 text-ink-muted" strokeWidth={1.75} />
            )}
            {/* One line, whatever the device is called: a long name must not push the switches away. */}
            <span className={`min-w-0 truncate text-body leading-[18px] font-medium ${wrong ? 'text-warning' : 'text-ink'}`}>
              {input ? shortDevice(input) : MIC_NONE}
            </span>
          </div>
        </div>
        {wrong && <p className={`${hint} px-0.5`}>{MIC_WRONG_HINT}</p>}

        {/* The Chat Mic column of the GoXLR's routing table: what friends on a call hear. */}
        {utilityOn && extras && (
          <div className="mt-1 flex flex-col gap-2.5 px-0.5">
            <span className="text-caption font-medium text-ink-muted">{FRIENDS_HEAR}</span>
            {/* The same switches as in Setup: one row each, the name on the left. */}
            <div className="flex flex-col divide-y divide-line rounded-[8px] border border-line bg-raised-soft">
              {FRIEND_SOURCES.map(source => (
                <div key={source} className="flex h-11 items-center justify-between gap-3 px-3">
                  <span id={`friends-${source}-label`} className="text-body leading-[18px] font-medium">
                    {source}
                  </span>
                  <Switch
                    id={`friends-${source}`}
                    checked={extras.includes(source)}
                    disabled={busy || asleep}
                    onChange={on => void toggle(source, on)}
                  />
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </li>
  )
}
