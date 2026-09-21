import type { MixerChannel } from './types'

// The GoXLR Utility pushes every change down a websocket the moment it happens,
// each step of a moving fader included. Following it costs nothing while the desk
// is still, and the read-outs keep up with a hand. Polling did neither.

const SOCKET_URL = 'ws://localhost:14564/api/websocket'
const RETRY_MS = 3000
const FULL_VOLUME = 255
const UNMUTED = 'Unmuted'
/** The mic, then the outputs in the order the split devices use. */
const CHANNELS = ['Mic', 'System', 'Game', 'Chat', 'Music', 'Sample']

type Json = null | boolean | number | string | Json[] | { [key: string]: Json }
type PatchOp = { op: 'add' | 'replace' | 'remove'; path: string; value?: Json }

const isObject = (v: Json | undefined): v is { [key: string]: Json } =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

/** Applies one JSON Patch operation in place. The Utility only sends add, replace and remove. */
function applyOp(root: Json, { op, path, value }: PatchOp): void {
  const keys = path
    .split('/')
    .slice(1)
    .map(k => k.replaceAll('~1', '/').replaceAll('~0', '~'))
  const last = keys.pop()
  if (last === undefined) return
  let node: Json | undefined = root
  for (const key of keys) {
    node = Array.isArray(node) ? node[Number(key)] : isObject(node) ? node[key] : undefined
    if (node === undefined) return
  }
  if (Array.isArray(node)) {
    const index = last === '-' ? node.length : Number(last)
    if (op === 'remove') node.splice(index, 1)
    else if (op === 'add') node.splice(index, 0, value ?? null)
    else node[index] = value ?? null
  } else if (isObject(node)) {
    if (op === 'remove') delete node[last]
    else node[last] = value ?? null
  }
}

/** The same reading of the mixer that the backend makes in utility.rs. */
function readMixer(status: Json): MixerChannel[] | null {
  if (!isObject(status) || !isObject(status.mixers)) return null
  const mixer = Object.values(status.mixers)[0]
  if (!isObject(mixer) || !isObject(mixer.fader_status) || !isObject(mixer.levels)) return null
  const faders = Object.entries(mixer.fader_status)
  const volumes = isObject(mixer.levels.volumes) ? mixer.levels.volumes : {}

  return CHANNELS.map(channel => {
    const found = faders.find(([, f]) => isObject(f) && f.channel === channel)
    const fader = found && isObject(found[1]) ? found[1] : null
    const scribble = fader && isObject(fader.scribble) ? fader.scribble : null
    const name = scribble && typeof scribble.bottom_text === 'string' ? scribble.bottom_text : ''
    const volume = volumes[channel]
    return {
      channel,
      fader: found ? found[0] : null,
      faderName: name === '' ? null : name,
      muted: fader !== null && fader.mute_state !== UNMUTED,
      volume: typeof volume === 'number' ? Math.round((volume / FULL_VOLUME) * 100) : 0,
    }
  })
}

/** Follows the mixer for as long as the returned function has not been called. */
export function followMixer(onChange: (mixer: MixerChannel[]) => void): () => void {
  let socket: WebSocket | null = null
  let status: Json = null
  let retry: number | undefined
  let frame: number | undefined
  let stopped = false

  // A moving fader sends dozens of patches a second. One repaint per frame is all the eye gets anyway.
  const publish = () => {
    if (frame !== undefined) return
    frame = requestAnimationFrame(() => {
      frame = undefined
      const mixer = readMixer(status)
      if (mixer) onChange(mixer)
    })
  }

  const connect = () => {
    if (stopped) return
    socket = new WebSocket(SOCKET_URL)
    socket.onopen = () => socket?.send(JSON.stringify({ id: 1, data: 'GetStatus' }))
    socket.onmessage = event => {
      let message: Json
      try {
        message = JSON.parse(String(event.data)) as Json
      } catch {
        return
      }
      if (!isObject(message) || !isObject(message.data)) return
      if (message.data.Status !== undefined) status = message.data.Status
      else if (Array.isArray(message.data.Patch) && status !== null) {
        for (const op of message.data.Patch) if (isObject(op)) applyOp(status, op as unknown as PatchOp)
      } else return
      publish()
    }
    // The Utility may not be running, or may be restarted. Keep knocking, quietly.
    socket.onclose = () => {
      if (!stopped) retry = window.setTimeout(connect, RETRY_MS)
    }
  }
  connect()

  return () => {
    stopped = true
    window.clearTimeout(retry)
    if (frame !== undefined) cancelAnimationFrame(frame)
    socket?.close()
  }
}

const MIC_LEVEL_EVERY_MS = 40

/** How loud the microphone is, 0 to 1. The Utility answers in decibels and only when asked. */
export function followMicLevel(onLevel: (level: number) => void): () => void {
  let socket: WebSocket | null = null
  let serial: string | null = null
  let ask: number | undefined
  let retry: number | undefined
  let id = 1
  let stopped = false

  const connect = () => {
    if (stopped) return
    socket = new WebSocket(SOCKET_URL)
    socket.onopen = () => socket?.send(JSON.stringify({ id: id++, data: 'GetStatus' }))
    socket.onmessage = event => {
      let message: Json
      try {
        message = JSON.parse(String(event.data)) as Json
      } catch {
        return
      }
      if (!isObject(message) || !isObject(message.data)) return
      const { Status, MicLevel } = message.data
      if (isObject(Status) && isObject(Status.mixers) && serial === null) {
        serial = Object.keys(Status.mixers)[0] ?? null
        if (serial === null) return
        ask = window.setInterval(() => {
          if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: id++, data: { GetMicLevel: serial } }))
        }, MIC_LEVEL_EVERY_MS)
      } else if (typeof MicLevel === 'number') {
        // Exactly 0 is "nothing measured yet", not full scale.
        onLevel(MicLevel === 0 ? 0 : Math.min(1, 10 ** (MicLevel / 20)))
      }
    }
    socket.onclose = () => {
      window.clearInterval(ask)
      serial = null
      if (!stopped) retry = window.setTimeout(connect, RETRY_MS)
    }
  }
  connect()

  return () => {
    stopped = true
    window.clearInterval(ask)
    window.clearTimeout(retry)
    socket?.close()
  }
}
