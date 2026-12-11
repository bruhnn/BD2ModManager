import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { i18n } from '../i18n'
import { useNotificationStore } from './notification'

export type ThumbnailProgress = 'waiting' | 'rendering'

type Job = {
    mod: string
    progress: ThumbnailProgress
}

export const useThumbnailsStore = defineStore('thumbnails', () => {
    const jobs = ref<Record<string, Job>>({})
    const errors = ref<Record<string, string>>({})
    const finished = ref(0)

    const active = computed(() => Object.keys(jobs.value).length)
    const total = computed(() => finished.value + active.value)

    const notificationStore = useNotificationStore()
    let progressId: number | null = null

    function updateProgressRow() {
        if (active.value === 0) {
            if (progressId !== null) {
                notificationStore.removeProgress(progressId)
                progressId = null
            }
            return
        }

        const progress = {
            title: i18n.global.t('titlebar.activeDownloads.modThumbnails'),
            details: `${finished.value} / ${total.value}`,
            progress: finished.value / total.value * 100,
        }

        if (progressId === null) {
            progressId = notificationStore.addProgress(progress)
        } else {
            notificationStore.updateProgress(progressId, progress)
        }
    }

    function progressOf(mod: string): ThumbnailProgress | undefined {
        let progress: ThumbnailProgress | undefined

        for (const job of Object.values(jobs.value)) {
            if (job.mod !== mod) continue
            if (job.progress === 'rendering') return 'rendering'

            progress = 'waiting'
        }

        return progress
    }

    function queued(key: string, mod: string) {
        jobs.value[key] = { mod, progress: 'waiting' }
        updateProgressRow()
    }

    function started(key: string) {
        const job = jobs.value[key]

        if (job) {
            job.progress = 'rendering'
        }
    }

    function remove(key: string) {
        delete jobs.value[key]

        if (active.value === 0) {
            finished.value = 0
        }

        updateProgressRow()
    }

    function succeeded(key: string, mod: string) {
        delete errors.value[mod]
        finished.value++
        remove(key)
    }

    function failed(key: string, mod: string, error: string) {
        errors.value[mod] = error
        finished.value++
        remove(key)
    }

    function cancelled(key: string) {
        remove(key)
    }

    return {
        jobs,
        errors,
        finished,
        active,
        total,
        progressOf,
        queued,
        started,
        succeeded,
        failed,
        cancelled,
    }
})
