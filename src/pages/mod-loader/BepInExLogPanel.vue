<script setup lang="ts">
import { ExternalLink, RefreshCcw } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import { computed, nextTick, onMounted, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'

import Button from '../../components/common/Button.vue'
import { openPath } from '../../utils/opener'
import { getErrorMessage } from '../../utils/errors.ts'

// game/diagnostics.rs
interface BepInExLog {
    path: string,
    content: string,
    modified: number | null,
    truncated: boolean,
}

type Filter = 'all' | 'browndustx' | 'problems'
type Level = 'fatal' | 'error' | 'warning' | 'message' | 'info' | 'debug' | null

const { t } = useI18n()

const log = ref<BepInExLog | null>(null)
const loaded = ref(false)
const loadError = ref<string | null>(null)
const isLoading = ref(false)
const filter = ref<Filter>('all')

async function refresh() {
    isLoading.value = true
    try {
        log.value = await invoke<BepInExLog | null>('read_bepinex_log')
        loadError.value = null
    } catch (err) {
        loadError.value = getErrorMessage(t, err)
    } finally {
        isLoading.value = false
        loaded.value = true
    }
    await nextTick()
    if (container.value) container.value.scrollTop = container.value.scrollHeight
}

// [Info   :   BepInEx] Loading [BrownDustX 2.0.1]
function levelOf(line: string): Level {
    const match = /^\[(\w+)\s*:/.exec(line)
    return (match?.[1].toLowerCase() as Level) ?? null
}

const lines = computed(() => {
    const all = (log.value?.content ?? '').split(/\r?\n/).filter((line) => line !== '')
    return all
        .map((text) => ({ text, level: levelOf(text) }))
        .filter(({ text, level }) => {
            if (filter.value === 'browndustx') return /browndustx/i.test(text)
            if (filter.value === 'problems') return level === 'warning' || level === 'error' || level === 'fatal'
            return true
        })
})

const lastWritten = computed(() =>
    log.value?.modified ? new Date(log.value.modified * 1000).toLocaleString() : null
)

const filters = computed<{ value: Filter, label: string }[]>(() => [
    { value: 'all', label: t('modLoaderTab.bepinexLog.filters.all') },
    { value: 'browndustx', label: t('modLoaderTab.bepinexLog.filters.browndustx') },
    { value: 'problems', label: t('modLoaderTab.bepinexLog.filters.problems') },
])

const container = useTemplateRef<HTMLElement | null>('container')

onMounted(refresh)

defineExpose({ refresh })
</script>

<template>
    <div class="flex-1 flex flex-col min-h-0 gap-2">
        <div class="flex items-center gap-2 flex-wrap">
            <div class="flex gap-1">
                <button v-for="option in filters" :key="option.value" type="button"
                    class="px-2 py-0.5 rounded-sm text-xs cursor-pointer transition-colors hover:bg-state-hover"
                    :class="filter === option.value ? 'bg-accent-muted text-text-primary font-medium' : 'text-text-secondary'"
                    @click="filter = option.value">
                    {{ option.label }}
                </button>
            </div>
            <span v-if="lastWritten" class="text-xs text-text-secondary">
                {{ t('modLoaderTab.bepinexLog.lastWritten', { date: lastWritten }) }}
            </span>
            <span v-if="log?.truncated" class="text-xs text-text-secondary">
                · {{ t('modLoaderTab.bepinexLog.truncated') }}
            </span>
            <div class="ml-auto flex gap-1">
                <Button :icon="RefreshCcw" :tooltip="t('common.actions.refresh')" :disabled="isLoading"
                    :icon-class="{ 'animate-spin': isLoading }" @click="refresh" />
                <Button :icon="ExternalLink" :tooltip="t('modLoaderTab.bepinexLog.open')" :disabled="!log"
                    @click="log && openPath(log.path)" />
            </div>
        </div>

        <div ref="container"
            class="flex-1 flex flex-col overflow-auto bg-bg-surface p-2 border border-border-default rounded min-h-0 select-text"
            :class="{ 'items-center justify-center': !log || lines.length === 0 }">
            <div v-if="loadError" class="text-xs text-error">{{ loadError }}</div>
            <div v-else-if="loaded && !log" class="text-xs font-mono text-text-secondary italic text-center py-2">
                {{ t('modLoaderTab.bepinexLog.notFound') }}
            </div>
            <div v-else-if="log && lines.length === 0"
                class="text-xs font-mono text-text-secondary italic text-center py-2">
                {{ t('modLoaderTab.bepinexLog.empty') }}
            </div>
            <template v-else>
                <div v-for="(line, index) in lines" :key="index" class="text-xs font-mono whitespace-pre-wrap break-all"
                    :class="{
                        'text-error': line.level === 'error' || line.level === 'fatal',
                        'text-warning': line.level === 'warning',
                        'text-text-primary': line.level === 'message',
                        'text-text-secondary': line.level !== 'error' && line.level !== 'fatal' && line.level !== 'warning' && line.level !== 'message',
                    }">{{ line.text }}</div>
            </template>
        </div>
    </div>
</template>
