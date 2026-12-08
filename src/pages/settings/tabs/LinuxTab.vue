<script setup lang="ts">
import { TabPanel } from '@headlessui/vue'
import { Folder, Plus, RefreshCcw, SquareArrowOutUpRight, Trash } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import Section from '../Section.vue'
import Select from '../../../components/common/Select.vue'
import Input from '../../../components/common/Input.vue'
import Button from '../../../components/common/Button.vue'
import Checkbox from '../../../components/common/Checkbox.vue'
import { openPath } from '../../../utils/opener'
import { getErrorMessage } from '../../../utils/errors.ts'
import { useLoggingStore } from '../../../stores/logging'
import {
    useSettingsStore,
    type LaunchMode,
    type LinuxLaunchConfig,
    type RunnerKind,
    type RunnerList,
} from '../../../stores/settings'

const { t } = useI18n()
const settingsStore = useSettingsStore()
const loggingStore = useLoggingStore()

const DEFAULT_CONFIG: LinuxLaunchConfig = {
    mode: 'auto',
    runner: 'wine',
    runnerPath: null,
    prefix: null,
    useUmu: true,
    wrapper: null,
    env: [],
}

// edited locally, saved on change (selects, checkboxes) or on blur/enter (text fields)
// a plain copy: structuredClone throws on the store's reactive proxies
function copyConfig(value?: Readonly<LinuxLaunchConfig> | null): LinuxLaunchConfig {
    const config = { ...DEFAULT_CONFIG, ...(value ?? {}) }
    return { ...config, env: (config.env ?? []).map((v) => ({ key: v.key, value: v.value })) }
}

// filled once: the settings are reloaded after every save, and copying them again
// would wipe what was typed in another field meanwhile (this tab is the only one that changes them)
const draft = ref<LinuxLaunchConfig>(copyConfig(settingsStore.settings.linuxLaunch as LinuxLaunchConfig | undefined))

const runnerList = ref<RunnerList>({ runners: [], umu: null })
const isSearchingRunners = ref(false)

async function searchRunners() {
    isSearchingRunners.value = true
    try {
        runnerList.value = await invoke<RunnerList>('list_runners')
    } catch (err) {
        loggingStore.logError('Failed to list Wine/Proton runners', err)
    } finally {
        isSearchingRunners.value = false
    }
}

const preview = ref<string | null>(null)
const previewError = ref<string | null>(null)

async function refreshPreview() {
    if (draft.value.mode !== 'manual') {
        preview.value = null
        previewError.value = null
        return
    }
    try {
        preview.value = await invoke<string>('preview_launch_command', { launch: cleaned() })
        previewError.value = null
    } catch (err) {
        preview.value = null
        previewError.value = getErrorMessage(t, err)
    }
}

function emptyToNull(value: string | null): string | null {
    const trimmed = value?.trim() ?? ''
    return trimmed === '' ? null : trimmed
}

function cleaned(): LinuxLaunchConfig {
    return {
        ...draft.value,
        runnerPath: emptyToNull(draft.value.runnerPath),
        prefix: emptyToNull(draft.value.prefix),
        wrapper: emptyToNull(draft.value.wrapper),
        env: draft.value.env.filter((v) => v.key.trim() !== ''),
    }
}

async function save() {
    try {
        await settingsStore.saveSettings({ linuxLaunch: cleaned() })
    } catch (err) {
        loggingStore.logError('Failed to save Wine/Proton settings', err)
    }
    await refreshPreview()
}

function setMode(mode: LaunchMode) {
    draft.value.mode = mode
    save()
}

function setRunnerKind(kind: RunnerKind) {
    if (draft.value.runner === kind) return
    draft.value.runner = kind
    // a Wine path is not a Proton folder and the other way around
    draft.value.runnerPath = null
    save()
}

function setUseUmu(value: boolean) {
    draft.value.useUmu = value
    save()
}

const runnerOptions = computed(() =>
    runnerList.value.runners
        .filter((runner) => runner.kind === draft.value.runner)
        .map((runner) => ({ label: `${runner.name} · ${runner.source}`, value: runner.path }))
)

const selectedDetectedRunner = computed(() =>
    runnerOptions.value.some((o) => o.value === draft.value.runnerPath) ? draft.value.runnerPath : null
)

function selectDetectedRunner(path: string) {
    draft.value.runnerPath = path
    save()
}

async function browseRunner() {
    const selected = await open({ directory: true, multiple: false, title: t('settingsTab.linux.sections.runner.path') })
    if (typeof selected === 'string') {
        draft.value.runnerPath = selected
        save()
    }
}

async function browsePrefix() {
    const selected = await open({ directory: true, multiple: false, title: t('settingsTab.linux.sections.prefix.label') })
    if (typeof selected === 'string') {
        draft.value.prefix = selected
        save()
    }
}

function addEnvVar() {
    draft.value.env.push({ key: '', value: '' })
}

function removeEnvVar(index: number) {
    draft.value.env.splice(index, 1)
    save()
}

const runnerHint = computed(() => {
    if (draft.value.runner === 'wine') return t('settingsTab.linux.sections.runner.wineHint')
    return draft.value.useUmu
        ? t('settingsTab.linux.sections.runner.umuProtonHint')
        : t('settingsTab.linux.sections.runner.protonHint')
})

const prefixPlaceholder = computed(() =>
    draft.value.runner === 'wine'
        ? t('settingsTab.linux.sections.prefix.wineHint')
        : t('settingsTab.linux.sections.prefix.protonHint')
)

const modeOptions = computed(() => [
    { label: t('settingsTab.linux.sections.mode.auto.label'), value: 'auto' },
    { label: t('settingsTab.linux.sections.mode.manual.label'), value: 'manual' },
])

const kindOptions = [
    { label: 'Wine', value: 'wine' },
    { label: 'Proton', value: 'proton' },
]

const isManual = computed(() => draft.value.mode === 'manual')

onMounted(async () => {
    await searchRunners()
    await refreshPreview()
})
</script>

<template>
    <TabPanel class="w-full">
        <div class="flex flex-col gap-8 pb-8">
            <Section :title="t('settingsTab.linux.sections.mode.title')"
                :description="t('settingsTab.linux.sections.mode.description')">
                <div class="grid grid-cols-3 items-center gap-4">
                    <Select :model-value="draft.mode" :options="modeOptions" class="col-span-1"
                        @update:model-value="setMode" />
                    <span class="col-span-2 text-sm text-text-secondary">
                        {{ isManual
                            ? t('settingsTab.linux.sections.mode.manual.description')
                            : t('settingsTab.linux.sections.mode.auto.description') }}
                    </span>
                </div>
            </Section>

            <template v-if="isManual">
                <Section :title="t('settingsTab.linux.sections.runner.title')">
                    <div class="flex flex-col gap-4">
                        <div class="grid grid-cols-3 items-center gap-4">
                            <label class="text-sm font-medium">{{ t('settingsTab.linux.sections.runner.type') }}</label>
                            <Select :model-value="draft.runner" :options="kindOptions" class="col-span-2"
                                @update:model-value="setRunnerKind" />
                        </div>

                        <div class="grid grid-cols-3 items-center gap-4">
                            <label class="text-sm font-medium">{{ t('settingsTab.linux.sections.runner.detected') }}</label>
                            <div class="flex col-span-2 gap-2 items-center">
                                <Select :model-value="selectedDetectedRunner" :options="runnerOptions"
                                    :disabled="runnerOptions.length === 0" class="min-w-0 flex-1"
                                    :placeholder="runnerOptions.length
                                        ? t('settingsTab.linux.sections.runner.detectedPlaceholder')
                                        : t('settingsTab.linux.sections.runner.noneDetected')"
                                    @update:model-value="selectDetectedRunner" />
                                <Button :icon="RefreshCcw" :tooltip="t('settingsTab.linux.sections.runner.refresh')"
                                    :icon-class="{ 'animate-spin': isSearchingRunners }"
                                    :disabled="isSearchingRunners" @click="searchRunners" />
                            </div>
                        </div>

                        <div class="grid grid-cols-3 items-start gap-4">
                            <label class="text-sm font-medium pt-1.5">{{ t('settingsTab.linux.sections.runner.path') }}</label>
                            <div class="flex flex-col col-span-2 gap-1.5">
                                <div class="flex gap-2 items-center">
                                    <Input class="w-full min-w-32" v-model="draft.runnerPath as string"
                                        :placeholder="draft.runner === 'wine' ? 'wine' : ''"
                                        @blur="save" @enter="save" />
                                    <Button :icon="Folder" :label="t('common.actions.browse')" class="shrink-0"
                                        @click="browseRunner" />
                                </div>
                                <span class="text-xs text-text-secondary">{{ runnerHint }}</span>
                            </div>
                        </div>

                        <template v-if="draft.runner === 'proton'">
                            <Checkbox :model-value="draft.useUmu"
                                :label="t('settingsTab.linux.sections.runner.useUmu.label')"
                                :description="t('settingsTab.linux.sections.runner.useUmu.description')"
                                @update:model-value="setUseUmu" />
                            <span v-if="draft.useUmu && !runnerList.umu" class="text-xs text-error">
                                {{ t('settingsTab.linux.sections.runner.umuMissing') }}
                            </span>
                        </template>
                    </div>
                </Section>

                <Section :title="t('settingsTab.linux.sections.prefix.title')">
                    <div class="grid grid-cols-3 items-center gap-4">
                        <label class="text-sm font-medium">{{ t('settingsTab.linux.sections.prefix.label') }}</label>
                        <div class="flex col-span-2 gap-2 items-center">
                            <Input class="w-full min-w-32" v-model="draft.prefix as string"
                                :placeholder="prefixPlaceholder" @blur="save" @enter="save" />
                            <Button :icon="Folder" :label="t('common.actions.browse')" class="shrink-0"
                                @click="browsePrefix" />
                            <Button :icon="SquareArrowOutUpRight" :tooltip="t('common.actions.openFolder')"
                                :disabled="!draft.prefix" @click="openPath(draft.prefix!)" />
                        </div>
                    </div>
                </Section>

                <Section :title="t('settingsTab.linux.sections.advanced.title')">
                    <div class="flex flex-col gap-4">
                        <div class="grid grid-cols-3 items-center gap-4">
                            <label class="text-sm font-medium">{{ t('settingsTab.linux.sections.advanced.wrapper.label') }}</label>
                            <Input class="col-span-2" v-model="draft.wrapper as string"
                                :placeholder="t('settingsTab.linux.sections.advanced.wrapper.placeholder')"
                                @blur="save" @enter="save" />
                        </div>

                        <div class="grid grid-cols-3 items-start gap-4">
                            <label class="text-sm font-medium pt-1.5">{{ t('settingsTab.linux.sections.advanced.env.label') }}</label>
                            <div class="flex flex-col col-span-2 gap-2">
                                <div v-for="(envVar, index) in draft.env" :key="index" class="flex gap-2 items-center">
                                    <Input class="w-2/5 font-mono" v-model="envVar.key"
                                        :placeholder="t('settingsTab.linux.sections.advanced.env.key')"
                                        @blur="save" @enter="save" />
                                    <Input class="flex-1 font-mono" v-model="envVar.value"
                                        :placeholder="t('settingsTab.linux.sections.advanced.env.value')"
                                        @blur="save" @enter="save" />
                                    <Button :icon="Trash" variant="text" @click="removeEnvVar(index)" />
                                </div>
                                <Button class="self-start" :icon="Plus"
                                    :label="t('settingsTab.linux.sections.advanced.env.add')" @click="addEnvVar" />
                            </div>
                        </div>
                    </div>
                </Section>

                <Section :title="t('settingsTab.linux.sections.preview.title')"
                    :description="t('settingsTab.linux.sections.preview.description')">
                    <code v-if="preview"
                        class="block whitespace-pre-wrap break-all rounded-sm border border-border-default bg-surface-input p-3 text-xs select-text">{{ preview }}</code>
                    <span v-else-if="previewError" class="text-sm text-error">{{ previewError }}</span>
                </Section>
            </template>
        </div>
    </TabPanel>
</template>
