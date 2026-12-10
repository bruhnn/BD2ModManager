import { convertFileSrc, invoke } from '@tauri-apps/api/core'

import { usePreferencesStore } from '../stores/preferences'
import { requestRender, findSavedThumbnail } from './queue'
import type { ThumbnailRequest } from './queue'
import type { Plan, ThumbnailSlot } from './types'

export type Thumbnail = {
    url: string
    cutscene: boolean
    hasAlternate: boolean
}

function getPlan(name: string) {
    return invoke<Plan | null>('get_mod_thumbnail', { modName: name })
}

function buildThumbnailRequest(name: string, plan: Plan, slot: ThumbnailSlot): ThumbnailRequest | undefined {
    if (plan.source.kind === 'image') return

    const preferences = usePreferencesStore()

    let backgrounds = null
    let regeneratedAt = null

    if (plan.cutscene) {
        if (!preferences.cutsceneThumbnailBackgrounds) {
            plan.cutscene.backgrounds = false
        }

        backgrounds = preferences.cutsceneThumbnailBackgrounds
        regeneratedAt = preferences.cutsceneThumbnailsRegeneratedAt
    }

    const hasAlternate = (plan.cutscene?.frames ?? 0) >= 2
    if (slot === 2 && !hasAlternate) return

    const key = JSON.stringify([plan.key, slot, backgrounds, regeneratedAt])

    return {
        name,
        key,
        plan,
        slot,
        hasAlternate,
    }
}

export async function getModThumbnail(name: string, signal: AbortSignal, slot: ThumbnailSlot = 1, visible = true): Promise<Thumbnail | undefined> {
    const plan = await getPlan(name)
    signal.throwIfAborted()

    if (!plan) return

    if (plan.source.kind === 'image') {
        if (slot === 2) return

        return {
            url: `${convertFileSrc(plan.source.path)}?v=${plan.source.revision}`,
            cutscene: false,
            hasAlternate: false,
        }
    }

    const request = buildThumbnailRequest(name, plan, slot)
    if (!request) return

    let path = await findSavedThumbnail(request)
    signal.throwIfAborted()

    if (!path) {
        path = (await requestRender(request, visible, signal)) ?? null
    }

    if (!path) return

    return {
        url: convertFileSrc(path),
        cutscene: !!request.plan.cutscene,
        hasAlternate: request.hasAlternate,
    }
}

export async function generateMissingThumbnails(names: string[], signal: AbortSignal, allMods: boolean) {
    const missing: ThumbnailRequest[] = []
    const keys: string[] = []
    let checkedAll = allMods

    for (const name of names) {
        if (signal.aborted) return

        try {
            const plan = await getPlan(name)
            if (!plan) continue

            const primary = buildThumbnailRequest(name, plan, 1)
            if (!primary) continue

            const requests = [primary]

            if (primary.hasAlternate) {
                const alternate = buildThumbnailRequest(name, plan, 2)

                if (alternate) {
                    requests.push(alternate)
                }
            }

            for (const request of requests) {
                keys.push(request.key)

                if (!(await findSavedThumbnail(request))) {
                    missing.push(request)
                }
            }
        } catch (error) {
            checkedAll = false
            console.debug('Thumbnail unavailable', name, error)
        }
    }

    if (signal.aborted) return

    const results = await Promise.allSettled(missing.map(request => requestRender(request, false, signal)))

    results.forEach((result, index) => {
        if (result.status === 'rejected' && !signal.aborted) {
            console.debug('Thumbnail unavailable', missing[index]!.name, result.reason)
        }
    })

    if (!checkedAll || signal.aborted) return

    await invoke('delete_unused_thumbnails', { keys }).catch(error => console.debug('Could not delete unused thumbnails', error))
}
