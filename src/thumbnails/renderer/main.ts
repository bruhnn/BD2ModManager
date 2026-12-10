import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'

import { CANCEL_EVENT, PING_EVENT, READY_EVENT, RENDER_EVENT, RESULT_EVENT } from '../types'
import type { RenderJob, RenderResult, SpineSource } from '../types'

// What Mod Preview's renderThumbnail takes, see src/thumbnail/render.ts in Mod Preview
type SpineFiles = {
    name: string
    version: '4.1' | '4.2'
    format: 'json' | 'binary'
    skeleton: string
    atlas: string
    textures: Record<string, string>
}

type ThumbnailRequest = {
    type: 'character' | 'dating' | 'cutscene'
    slot: number
    backgrounds?: boolean
    spine: SpineFiles
    parts: SpineFiles[]
    signal: AbortSignal
}

type PreviewModule = {
    renderThumbnail: (request: ThumbnailRequest) => Promise<string | undefined>
}

window.requestAnimationFrame = callback => {
    return window.setTimeout(() => callback(performance.now()), 16)
}

window.cancelAnimationFrame = id => {
    window.clearTimeout(id)
}

const self = getCurrentWebviewWindow()
const jobs = new Map<string, AbortController>()

let previous: Promise<unknown> = Promise.resolve()

// the ?v= makes the webview read the file again after the mod changes
function fileUrl(path: string, revision: string) {
    return `${convertFileSrc(path)}?v=${revision}`
}

function spineFiles(name: string, source: SpineSource): SpineFiles {
    const textures: Record<string, string> = {}

    for (const [page, path] of Object.entries(source.pages)) {
        textures[page] = fileUrl(path, source.revision)
    }

    return {
        name,
        version: source.version,
        format: /\.json$/i.test(source.skeleton) ? 'json' : 'binary',
        skeleton: fileUrl(source.skeleton, source.revision),
        atlas: fileUrl(source.atlas, source.revision),
        textures,
    }
}

function previewRequest(job: RenderJob, signal: AbortSignal): ThumbnailRequest {
    const { plan, slot } = job

    if (plan.source.kind !== 'spine') throw new Error('Only Spine mods are rendered')

    let type: ThumbnailRequest['type'] = 'character'
    if (plan.cutscene) {
        type = 'cutscene'
    } else if (plan.dating) {
        type = 'dating'
    }

    const parts: SpineFiles[] = []

    for (const [asset, source] of Object.entries(plan.cutscene?.parts ?? {})) {
        parts.push(spineFiles(asset, source))
    }

    return {
        type,
        slot,
        backgrounds: plan.cutscene?.backgrounds,
        spine: spineFiles(plan.asset ?? '', plan.source),
        parts,
        signal,
    }
}

// Mod Preview renders the thumbnail; this window only loads it and saves the PNG
async function renderThumbnail(job: RenderJob, signal: AbortSignal) {
    const previewUrl = new URL(job.plan.preview, document.baseURI)
    const moduleUrl = new URL('manager-thumbnail.js', previewUrl).href
    const preview: PreviewModule = await import(/* @vite-ignore */ moduleUrl)

    return preview.renderThumbnail(previewRequest(job, signal))
}

async function renderAndSave(job: RenderJob, signal: AbortSignal): Promise<string | undefined> {
    for (let attempt = 1; ; attempt++) {
        try {
            const png = await renderThumbnail(job, signal)
            if (!png) return

            signal.throwIfAborted()

            return await invoke<string>('find_or_save_thumbnail', {
                key: job.key,
                png,
            })
        } catch (error) {
            // the graphics card dropped the WebGL context, which a second try usually survives
            const contextLost = error instanceof Error && error.name === 'ContextLostError'
            const canRetry = contextLost && attempt < 2 && !signal.aborted
            if (canRetry) continue

            throw error
        }
    }
}

async function runJob(job: RenderJob, controller: AbortController) {
    const result: RenderResult = { id: job.id, key: job.key }

    try {
        controller.signal.throwIfAborted()
        result.path = await renderAndSave(job, controller.signal)
    } catch (error) {
        result.error = error instanceof Error ? error.message : String(error)
    } finally {
        jobs.delete(job.id)
    }

    await self.emitTo('main', RESULT_EVENT, result)
}

async function listenForJobs() {
    await self.listen<RenderJob>(RENDER_EVENT, ({ payload: job }) => {
        const controller = new AbortController()
        jobs.set(job.id, controller)

        previous = previous
            .then(() => runJob(job, controller))
            .catch(error => {
                console.error('Could not report a thumbnail', error)
            })
    })

    await self.listen<{ id: string }>(CANCEL_EVENT, ({ payload }) => {
        jobs.get(payload.id)?.abort()
    })

    await self.listen(PING_EVENT, () => {
        void self.emitTo('main', READY_EVENT)
    })

    await self.emitTo('main', READY_EVENT)
}

void listenForJobs()
