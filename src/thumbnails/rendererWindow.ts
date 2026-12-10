import { invoke } from '@tauri-apps/api/core'
import { emitTo } from '@tauri-apps/api/event'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'

import { CANCEL_EVENT, PING_EVENT, READY_EVENT, RENDER_EVENT, RENDERER_LABEL, RESULT_EVENT } from './types'
import type { RenderJob, RenderResult } from './types'

const START_TIMEOUT_MS = 20_000
const RENDER_TIMEOUT_MS = 60_000

export class RendererError extends Error {}

const self = getCurrentWebviewWindow()
const waitingForResult = new Map<string, (result: RenderResult) => void>()

let markReady: (() => void) | undefined
let listening: Promise<unknown> | undefined
let rendererReady: Promise<void> | undefined
let stopping: Promise<void> = closeRendererWindow()

function closeRendererWindow() {
    return invoke<void>('stop_thumbnail_renderer').catch(error => {
        console.debug('Could not close the thumbnail renderer', error)
    })
}

function listenToRenderer() {
    if (listening) return listening

    listening = Promise.all([
        self.listen<RenderResult>(RESULT_EVENT, ({ payload }) => {
            waitingForResult.get(payload.id)?.(payload)
        }),
        self.listen(READY_EVENT, () => {
            markReady?.()
        }),
    ])

    listening.catch(() => {
        listening = undefined
    })

    return listening
}

async function openRenderer() {
    await stopping
    await listenToRenderer()

    let timer: ReturnType<typeof setTimeout> | undefined

    const ready = new Promise<void>((resolve, reject) => {
        markReady = resolve
        timer = setTimeout(() => {
            reject(new RendererError('Thumbnail renderer did not start'))
        }, START_TIMEOUT_MS)
    })

    const opened = invoke<boolean>('start_thumbnail_renderer').then(created => {
        if (!created) {
            return emitTo(RENDERER_LABEL, PING_EVENT)
        }
    })

    try {
        await Promise.all([opened, ready])
    } catch (error) {
        if (error instanceof RendererError) throw error
        throw new RendererError(String(error))
    } finally {
        clearTimeout(timer)
        markReady = undefined
    }
}

export function startRenderer(): Promise<void> {
    if (rendererReady) return rendererReady

    rendererReady = openRenderer()

    rendererReady.catch(() => {
        rendererReady = undefined
    })

    return rendererReady
}

export function stopRenderer() {
    rendererReady = undefined
    stopping = stopping.then(closeRendererWindow)
}

export function sendToRenderer(job: RenderJob): Promise<RenderResult> {
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            waitingForResult.delete(job.id)
            reject(new RendererError('Thumbnail renderer stopped responding'))
        }, RENDER_TIMEOUT_MS)

        waitingForResult.set(job.id, result => {
            if (result.key !== job.key) return

            clearTimeout(timer)
            waitingForResult.delete(job.id)
            resolve(result)
        })

        emitTo(RENDERER_LABEL, RENDER_EVENT, job).catch(error => {
            clearTimeout(timer)
            waitingForResult.delete(job.id)
            reject(new RendererError(String(error)))
        })
    })
}

export function cancelInRenderer(jobId: string) {
    emitTo(RENDERER_LABEL, CANCEL_EVENT, { id: jobId }).catch(() => {})
}
