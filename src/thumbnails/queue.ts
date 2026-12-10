import { invoke } from '@tauri-apps/api/core'

import { useThumbnailsStore } from '../stores/thumbnails'
import { cancelInRenderer, RendererError, sendToRenderer, startRenderer, stopRenderer } from './rendererWindow'
import type { Plan, RenderJob, ThumbnailSlot } from './types'

const IDLE_CLOSE_MS = 15_000

export type ThumbnailRequest = {
    name: string
    key: string
    plan: Plan
    slot: ThumbnailSlot
    hasAlternate: boolean
}

type Job = {
    id: string
    request: ThumbnailRequest
    visible: boolean
    waiters: number
    started: boolean
    retried: boolean
    cancelled: boolean
    done: Promise<string | undefined>
    resolve: (path: string | undefined) => void
    reject: (error: unknown) => void
}

const session = crypto.randomUUID()
const jobs = new Map<string, Job>()

let nextJobId = 1
let running = false
let idleTimer: ReturnType<typeof setTimeout> | undefined

export function findSavedThumbnail(request: ThumbnailRequest) {
    return invoke<string | null>('find_or_save_thumbnail', { key: request.key })
}

function errorMessage(error: unknown) {
    if (error instanceof Error) return error.message
    return String(error)
}

function noLongerNeeded() {
    return new DOMException('Thumbnail no longer needed', 'AbortError')
}

function createJob(request: ThumbnailRequest): Job {
    let resolve!: Job['resolve']
    let reject!: Job['reject']

    const done = new Promise<string | undefined>((onDone, onError) => {
        resolve = onDone
        reject = onError
    })

    const job: Job = {
        id: `${session}-${nextJobId++}`,
        request,
        visible: false,
        waiters: 0,
        started: false,
        retried: false,
        cancelled: false,
        done,
        resolve,
        reject,
    }

    const store = useThumbnailsStore()
    store.queued(request.key, request.name)

    done.then(
        () => {
            store.succeeded(request.key, request.name)
        },
        error => {
            if (job.cancelled) {
                store.cancelled(request.key)
            } else {
                store.failed(request.key, request.name, errorMessage(error))
            }
        },
    )

    return job
}

function cancelJob(job: Job) {
    job.cancelled = true

    if (jobs.get(job.request.key) === job) {
        jobs.delete(job.request.key)
    }

    if (job.started) {
        cancelInRenderer(job.id)
    } else {
        job.reject(noLongerNeeded())
    }
}

export function requestRender(request: ThumbnailRequest, visible: boolean, signal: AbortSignal): Promise<string | undefined> {
    let job = jobs.get(request.key)

    if (!job) {
        job = createJob(request)
        jobs.set(request.key, job)
    }

    const shared = job
    shared.waiters++

    if (visible) {
        shared.visible = true
    }

    void runQueue()

    return new Promise((resolve, reject) => {
        function giveUp() {
            shared.waiters--

            if (shared.waiters === 0) {
                cancelJob(shared)
            }

            reject(signal.reason)
        }

        if (signal.aborted) {
            giveUp()
            return
        }

        signal.addEventListener('abort', giveUp, { once: true })

        shared.done.then(resolve, reject).finally(() => {
            signal.removeEventListener('abort', giveUp)
        })
    })
}

function nextJob() {
    const waiting = [...jobs.values()].filter(job => !job.started)
    const visible = waiting.find(job => job.visible)

    return visible ?? waiting[0]
}

async function renderJob(job: Job): Promise<string | undefined> {
    await startRenderer()

    if (job.waiters === 0) throw noLongerNeeded()

    const saved = await findSavedThumbnail(job.request)
    if (saved) return saved

    if (job.waiters === 0) throw noLongerNeeded()

    const message: RenderJob = {
        id: job.id,
        key: job.request.key,
        plan: job.request.plan,
        slot: job.request.slot,
    }

    const result = await sendToRenderer(message)
    if (result.error) throw new Error(result.error)

    return result.path
}

async function runQueue() {
    if (running) return

    clearTimeout(idleTimer)

    const job = nextJob()
    if (!job) {
        idleTimer = setTimeout(stopRenderer, IDLE_CLOSE_MS)
        return
    }

    running = true
    job.started = true
    useThumbnailsStore().started(job.request.key)

    let retry = false

    try {
        job.resolve(await renderJob(job))
    } catch (error) {
        if (error instanceof RendererError) {
            stopRenderer()
            retry = !job.retried && job.waiters > 0
        }

        if (retry) {
            job.retried = true
            job.started = false
        } else {
            job.reject(error)
        }
    } finally {
        if (!retry && jobs.get(job.request.key) === job) {
            jobs.delete(job.request.key)
        }

        running = false
        void runQueue()
    }
}
