<script setup lang="ts">
import { CircleAlert, CircleCheck, CircleMinus, CircleX, RefreshCcw, Wrench } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import Button from '../../components/common/Button.vue'
import { getErrorMessage } from '../../utils/errors.ts'
import { useModsStore } from '../../stores/mods'
import { useSettingsStore } from '../../stores/settings'
import { useNotificationStore } from '../../stores/notification.ts'

// game/diagnostics.rs
type CheckStatus = 'ok' | 'warn' | 'error' | 'skip'

interface Check {
    id: string,
    status: CheckStatus,
    detail: string | null,
    fix: string | null,
}

const { t } = useI18n()
const modsStore = useModsStore()
const settingsStore = useSettingsStore()
const notificationStore = useNotificationStore()

const checks = ref<Check[]>([])
const isRunning = ref(false)
const runError = ref<string | null>(null)

async function run() {
    isRunning.value = true
    try {
        checks.value = await invoke<Check[]>('run_diagnostics')
        runError.value = null
    } catch (err) {
        runError.value = getErrorMessage(t, err)
    } finally {
        isRunning.value = false
    }
}

// the backend only knows the BD2MM folder exists; whether it's up to date is the mods store's
const shownChecks = computed<Check[]>(() =>
    checks.value.map((check) => {
        if (check.id === 'modsSynced' && check.status === 'ok'
            && modsStore.isSyncNeeded && !settingsStore.settings.useGameFolderAsStaging) {
            return { ...check, id: 'modsOutdated', status: 'warn' }
        }
        return check
    })
)

async function applyFix(check: Check) {
    if (check.fix !== 'winhttpOverride') return
    try {
        await invoke('fix_winhttp_override')
        notificationStore.add({ type: 'success', title: t('modLoaderTab.diagnostics.fixed'), duration: 3000 })
    } catch (err) {
        notificationStore.add({ type: 'error', title: t('modLoaderTab.diagnostics.fix'), message: getErrorMessage(t, err) })
    }
    await run()
}

const ICONS = {
    ok: { icon: CircleCheck, class: 'text-success' },
    warn: { icon: CircleAlert, class: 'text-warning' },
    error: { icon: CircleX, class: 'text-error' },
    skip: { icon: CircleMinus, class: 'text-text-secondary' },
}

onMounted(run)

defineExpose({ run })
</script>

<template>
    <div class="flex-1 flex flex-col min-h-0 gap-2">
        <div class="flex items-center gap-2">
            <p class="text-xs text-text-secondary">{{ t('modLoaderTab.diagnostics.intro') }}</p>
            <Button class="ml-auto shrink-0" :icon="RefreshCcw" :label="t('modLoaderTab.diagnostics.run')"
                :disabled="isRunning" :icon-class="{ 'animate-spin': isRunning }" @click="run" />
        </div>

        <div class="flex-1 flex flex-col overflow-y-auto bg-bg-surface p-2 border border-border-default rounded min-h-0">
            <div v-if="runError" class="text-xs text-error">{{ runError }}</div>
            <div v-for="check in shownChecks" :key="check.id"
                class="flex items-start gap-2 py-1.5 border-b border-border-subtle last:border-b-0">
                <component :is="ICONS[check.status].icon" class="size-4 shrink-0 mt-0.5"
                    :class="ICONS[check.status].class" />
                <div class="flex flex-col min-w-0 flex-1">
                    <span class="text-sm font-medium">
                        {{ t(`modLoaderTab.diagnostics.checks.${check.id}.label`) }}
                    </span>
                    <span class="text-xs text-text-secondary break-all">
                        {{ t(`modLoaderTab.diagnostics.checks.${check.id}.${check.status}`, { detail: check.detail ?? '' }) }}
                    </span>
                </div>
                <Button v-if="check.fix" class="shrink-0" :icon="Wrench" :label="t('modLoaderTab.diagnostics.fix')"
                    @click="applyFix(check)" />
            </div>
        </div>
    </div>
</template>
