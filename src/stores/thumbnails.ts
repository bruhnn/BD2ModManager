import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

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
