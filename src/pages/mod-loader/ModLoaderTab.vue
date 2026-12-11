<script setup lang="ts">
import { isOverPreviewPanel } from '../../utils/previewPanel';
import { RefreshCcw, AlertTriangle, TriangleAlert } from '@lucide/vue';
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { listen } from '@tauri-apps/api/event';

import { useSettingsStore } from '../../stores/settings';
import { LogMessage, useModLoaderLogsStore } from '../../stores/modLoaderLogs';
import { useHeader } from '../../composables/useHeader';
import { useConfirm } from '../../plugins/ConfirmService';
import { useLoggingStore } from '../../stores/logging';
import { useGameStore } from '../../stores/game';
import { useSupporterStore } from '../../stores/supporter';
import GithubInstallModal from './modals/GithubInstallModal.vue';
import ComponentRow from './ComponentRow.vue';
import BepInExLogPanel from './BepInExLogPanel.vue';
import DiagnosticsPanel from './DiagnosticsPanel.vue';
import { PluginState, Status } from './types';

const { t } = useI18n()
const confirm = useConfirm()
const settingsStore = useSettingsStore()
const { logs } = useModLoaderLogsStore()
const loggingStore = useLoggingStore()
const gameStore = useGameStore()
const supporterStore = useSupporterStore()

const defaultState = (): PluginState => ({ status: Status.NotInstalled, version: null })

const bepInExState = ref<PluginState>(defaultState())
const brownDustXState = ref<PluginState>(defaultState())
const configurationManagerState = ref<PluginState>(defaultState())

const isBepInExDialogOpen = ref(false)
const isConfigManagerDialogOpen = ref(false)

const isInstalling = ref(false)

const gameDirectorySet = computed(() => !!settingsStore.settings.gameDirectory)
const isPluginActionRunning = computed(() => isInstalling.value || gameStore.isInstallingBrowndustx)
const pluginActionsDisabled = computed(() => !gameDirectorySet.value || isPluginActionRunning.value)
const bepInExInstalled = computed(() => bepInExState.value.status === Status.Installed)

function pushLog(level: LogMessage['level'], scope: LogMessage['scope'], message: string) {
    logs.push({ level, scope, message, timestamp: new Date().toISOString() })
}

function mapInstallError(error: unknown): string {
    if (typeof error === 'string') {
        if (error === 'GamePathNotSet') return t('modLoaderTab.errors.gamePathNotSet')
        if (error === 'GameRunning') return t('modLoaderTab.errors.gameRunning')
        if (error === 'BepInExNotInstalled') return t('modLoaderTab.errors.bepinexNotInstalled')
        if (error === 'BepInExAlreadyInstalled') return t('modLoaderTab.errors.alreadyInstalled')
    }

    if (typeof error === 'object' && error !== null) {
        const obj = error as Record<string, string>
        const msg = Object.values(obj)[0]
        if ('InvalidBepInExArchive' in obj || 'InvalidPluginArchive' in obj) return t('modLoaderTab.errors.invalidArchive')
        if ('ArchiveNotFound' in obj) return t('modLoaderTab.errors.archiveNotFound', { error: msg })
        if ('ExtractionFailed' in obj) return t('modLoaderTab.errors.extractionFailed', { error: msg })
        if ('DownloadFailed' in obj) return t('modLoaderTab.errors.downloadFailed', { error: msg })
        if ('Unknown' in obj) return t('modLoaderTab.errors.unknown', { error: msg })
    }

    return t('modLoaderTab.errors.unknown', { error: String(error) })
}

async function getComponentState(
    command: string,
    scope: LogMessage['scope'],
    installedStatuses: Status[],
    log: boolean
): Promise<PluginState> {
    try {
        const result = await invoke<PluginState>(command)
        if (log) {
            const installed = installedStatuses.includes(result.status)
            pushLog('info', scope,
                installed
                    ? t('modLoaderTab.logs.versionInstalled', { scope, version: result.version })
                    : t('modLoaderTab.logs.notInstalled', { scope })
            )
        }
        return result
    } catch (error) {
        loggingStore.logError(`Error fetching ${scope} status:`, error)
        pushLog('error', scope, t('modLoaderTab.logs.fetchError', { scope, error }))
        return defaultState()
    }
}

async function initialize(log = true) {
    const [bdx, bepinex, configManager] = await Promise.all([
        getComponentState('get_browndustx_version', 'BrownDustX', [Status.Installed, Status.InstalledButOutdated], log),
        getComponentState('get_bepinex_version', 'BepInEx', [Status.Installed], log),
        getComponentState('get_configmanager_version', 'Configuration Manager', [Status.Installed], log),
    ])
    brownDustXState.value = bdx
    bepInExState.value = bepinex
    configurationManagerState.value = configManager

    await gameStore.refresh()
}

async function installBrowndustxUpdate() {
    await gameStore.installBrowndustxUpdate()
    await initialize(false)
}

async function installFromArchive(command: string, scope: LogMessage['scope'], path: string) {
    try {
        pushLog('info', scope, t('modLoaderTab.logs.installingFromArchive', { scope, path }))
        await invoke(command, { path })
        pushLog('success', scope, t('modLoaderTab.logs.installedSuccess', { scope }))
        await initialize()
    } catch (error) {
        loggingStore.logError(`Error installing ${scope} from archive:`, JSON.stringify(error))
        pushLog('error', scope, t('modLoaderTab.logs.installError', { scope, error: mapInstallError(error) }))
    }
}

async function installFromUrl(command: string, scope: LogMessage['scope'], url: string) {
    isInstalling.value = true
    try {
        pushLog('info', scope, t('modLoaderTab.logs.installingFromUrl', { scope, url }))
        await invoke(command, {url})
        pushLog('success', scope, t('modLoaderTab.logs.installedSuccess', { scope }))
        await initialize()
    } catch (error) {
        loggingStore.logError(`Error installing ${scope} from URL:`, JSON.stringify(error))
        pushLog('error', scope, t('modLoaderTab.logs.installError', { scope, error: mapInstallError(error) }))
    } finally {
        isInstalling.value = false
    }
}

async function promptForArchive(title: string, command: string, scope: LogMessage['scope']) {
    const selected = await open({
        title,
        multiple: false,
        filters: [{ name: t('modLoaderTab.fileDialog.archiveFilter'), extensions: ['zip'] }]
    })
    if (selected && typeof selected === 'string') {
        isInstalling.value = true
        await installFromArchive(command, scope, selected)
        isInstalling.value = false
    }
}

async function uninstallComponent(command: string, confirmKey: string, scope: LogMessage['scope']) {
    const result = await confirm.confirm({
        title: t(`modLoaderTab.confirmations.${confirmKey}.title`),
        message: t(`modLoaderTab.confirmations.${confirmKey}.message`),
        acceptButton: { label: t(`modLoaderTab.confirmations.${confirmKey}.actions.confirm`) },
        rejectButton: { label: t('common.actions.cancel') },
    })
    if (result.confirmed) {
        isInstalling.value = true
        try {
            pushLog('info', scope, t('modLoaderTab.logs.uninstalling', { scope }))
            await invoke(command)
            pushLog('success', scope, t('modLoaderTab.logs.uninstalledSuccess', { scope }))
            await initialize()
        } catch (error) {
            loggingStore.logError(`Error uninstalling ${scope}:`, JSON.stringify(error))
            pushLog('error', scope, t('modLoaderTab.logs.uninstallError', { scope, error: mapInstallError(error) }))
        } finally {
            isInstalling.value = false
        }
    }
}

const unlistenDragDrop = ref<(() => void) | null>(null)

async function setupDragAndDrop() {
    unlistenDragDrop.value = await listen<{ paths: string[]; position: { x: number; y: number } }>("tauri://drag-drop", async (event) => {
        if (isOverPreviewPanel(event.payload?.position)) return
        if (pluginActionsDisabled.value || gameStore.isGameRunning) return

        isInstalling.value = true
        for (const path of event.payload?.paths as string[]) {
            if (!path.toLowerCase().endsWith('.zip')) {
                pushLog('warn', 'All', t('modLoaderTab.logs.unsupportedFile', { path }))
                continue
            }

            let archiveType: 'BEPINEX' | 'BROWNDUSTX' | 'CONFIGMANAGER' | null = null
            try {
                archiveType = await invoke<typeof archiveType>('determine_archive_type', { path })
            } catch (error) {
                loggingStore.logError(`Error reading archive ${path}:`, error)
            }

            if (archiveType === 'BEPINEX') await installFromArchive('install_bepinex', 'BepInEx', path)
            else if (archiveType === 'BROWNDUSTX') await installFromArchive('install_browndustx', 'BrownDustX', path)
            else if (archiveType === 'CONFIGMANAGER') await installFromArchive('install_configmanager', 'Configuration Manager', path)
            else pushLog('warn', 'All', t('modLoaderTab.logs.unknownArchiveType', { path }))
        }
        isInstalling.value = false
    })
}

onMounted(async () => {
    if (settingsStore.settings.gameDirectory) await initialize(false)
    if (!unlistenDragDrop.value) await setupDragAndDrop()
})

onBeforeUnmount(() => {
    unlistenDragDrop.value?.()
    unlistenDragDrop.value = null
})

watch(() => settingsStore.settings.gameDirectory, async (newPath) => {
    if (newPath) {
        pushLog('info', 'All', t('modLoaderTab.logs.gameDirectorySet', { path: newPath }))
        await initialize()
    } else {
        pushLog('warn', 'All', t('modLoaderTab.logs.gameDirectoryUnset'))
        bepInExState.value = defaultState()
        brownDustXState.value = defaultState()
        configurationManagerState.value = defaultState()
    }
})

useHeader({
    title: computed(() => t('modLoaderTab.title')),
    subtitle: computed(() => t('modLoaderTab.subtitle')),
    buttons: [{
        label: computed(() => t('common.actions.refresh')),
        icon: RefreshCcw,
        class: "flex justify-center items-center gap-1 mt-1 px-4 py-1 rounded-sm transition-colors duration-200 border border-border-default cursor-pointer",
        action: () => initialize(true)
    }]
})

type LogView = 'manager' | 'bepinexLog' | 'diagnostics'
const logView = ref<LogView>('manager')
const logViews: LogView[] = ['manager', 'bepinexLog', 'diagnostics']

const logsContainer = useTemplateRef<HTMLElement | null>('logsContainer')
watch(logs, async () => {
    await nextTick()
    if (logsContainer.value) logsContainer.value.scrollTop = logsContainer.value.scrollHeight
}, { deep: true, flush: 'post' })

const BEPINEX_RELEASES_URL = 'https://api.github.com/repos/BepInEx/BepInEx/releases'
const BEPINEX_RECOMMENDED_VERSION = 'v5.4.22'
const BEPINEX_ASSETS_FILTER_REGEX = /win[_-]x64|BepInEx_x64_|(?:Mono|IL2CPP)_x64_/i

const CONFIGMANAGER_RELEASES_URL = 'https://api.github.com/repos/bepinex/BepInEx.ConfigurationManager/releases'
const CONFIGMANAGER_RECOMMENDED_VERSION = 'v18.2'
const CONFIGMANAGER_ASSETS_FILTER_REGEX = /BepInEx/i
</script>

<template>
    <div class="h-full min-h-0 flex flex-col overflow-x-auto">
        <GithubInstallModal v-model:show="isBepInExDialogOpen"
            :title="$t('modLoaderTab.modals.installFromGithub.bepinexTitle')" @close="isBepInExDialogOpen = false"
            @on-version-select="(downloadUrl) => installFromUrl('install_bepinex', 'BepInEx', downloadUrl)" :releases-url="BEPINEX_RELEASES_URL"
            :recommended-version="BEPINEX_RECOMMENDED_VERSION" :assets-filter-regex="BEPINEX_ASSETS_FILTER_REGEX" />

        <GithubInstallModal v-model:show="isConfigManagerDialogOpen"
            :title="$t('modLoaderTab.modals.installFromGithub.configManagerTitle')"
            @close="isConfigManagerDialogOpen = false" @on-version-select="(downloadUrl) => installFromUrl('install_configmanager', 'Configuration Manager', downloadUrl)"
            :releases-url="CONFIGMANAGER_RELEASES_URL" :recommended-version="CONFIGMANAGER_RECOMMENDED_VERSION"
            :assets-filter-regex="CONFIGMANAGER_ASSETS_FILTER_REGEX" />

        <div class="flex flex-col flex-1 p-4 min-h-0 gap-2">

            <div class="flex gap-2.5 p-3 rounded bg-error-bg text-sm">
                <TriangleAlert class="w-4 h-4 shrink-0 mt-0.5 text-error" />
                <div class="flex flex-col gap-0.5">
                    <p class="font-medium text-error">{{ $t('modLoaderTab.alerts.danger') }}</p>
                    <p class="text-text-secondary">{{ $t('modLoaderTab.alerts.dangerMessage') }}</p>
                </div>
            </div>

            <div class="@container">
                <h3 class="text-text-secondary uppercase text-xs font-semibold tracking-wider mb-1">
                    {{ $t('modLoaderTab.labels.frameworkAndPlugins') }}
                </h3>

                <section class="mb-2">
                    <p v-if="!gameDirectorySet" class="text-error text-sm">
                        {{ $t("modLoaderTab.messages.gameDirectoryNotSet") }}
                    </p>
                    <p v-else class="text-text-secondary font-mono text-xs flex items-center gap-1.5">
                        <span>{{ $t("modLoaderTab.labels.gameDirectory") }}</span>
                        <span class="text-text-primary font-mono">{{ settingsStore.settings.gameDirectory }}</span>
                    </p>
                    <p v-if="gameStore.isGameRunning" class="text-warning text-xs mt-1" role="status">
                        {{ $t('modLoaderTab.errors.gameRunning') }}
                    </p>
                </section>

                <div class="grid grid-cols-[minmax(0,1fr)_auto] gap-x-2 @[44rem]:grid-cols-[minmax(0,1fr)_auto_minmax(5rem,7.5rem)_auto] @[44rem]:gap-x-4">
                    <ComponentRow label="BepInEx" :description="$t('modLoaderTab.descriptions.bepinex')"
                        :state="bepInExState" :disabled="pluginActionsDisabled" :game-running="gameStore.isGameRunning" :show-github="true"
                        @install-from-github="isBepInExDialogOpen = true"
                        @install="promptForArchive($t('modLoaderTab.fileDialog.bepinexTitle'), 'install_bepinex', 'BepInEx')"
                        @remove="uninstallComponent('uninstall_bepinex', 'removeBepInEx', 'BepInEx')" />
                    <ComponentRow label="BrownDustX" :description="$t('modLoaderTab.descriptions.browndustx')"
                        :state="brownDustXState" :disabled="pluginActionsDisabled" :game-running="gameStore.isGameRunning" :requires-bep-in-ex="true"
                        :bep-in-ex-installed="bepInExInstalled"
                        :update-version="gameStore.browndustxUpdateVersion"
                        :installing-update="gameStore.isInstallingBrowndustx"
                        :can-check-update="supporterStore.isSupporter"
                        :checking-update="gameStore.isCheckingBrowndustx"
                        can-update-from-file
                        @check-update="gameStore.checkBrowndustxUpdate()"
                        @install-update="installBrowndustxUpdate"
                        @install="promptForArchive($t('modLoaderTab.fileDialog.browndustxTitle'), 'install_browndustx', 'BrownDustX')"
                        @remove="uninstallComponent('uninstall_browndustx', 'removeBrownDustX', 'BrownDustX')" />
                    <ComponentRow label="Configuration Manager"
                        :description="$t('modLoaderTab.descriptions.configurationManager')"
                        :state="configurationManagerState" :disabled="pluginActionsDisabled" :game-running="gameStore.isGameRunning" :show-github="true"
                        :requires-bep-in-ex="true" :bep-in-ex-installed="bepInExInstalled"
                        can-update-from-file
                        @install-from-github="isConfigManagerDialogOpen = true"
                        @install="promptForArchive($t('modLoaderTab.fileDialog.configManagerTitle'), 'install_configmanager', 'Configuration Manager')"
                        @remove="uninstallComponent('uninstall_configmanager', 'removeConfigManager', 'Configuration Manager')" />
                </div>
            </div>

            <div class="flex flex-col gap-1">
                <p v-if="bepInExState.status === Status.Installed && brownDustXState.status === Status.NotInstalled"
                    class="text-warning flex gap-1.5 items-center text-xs">
                    <AlertTriangle class="inline w-4 h-4 shrink-0" />
                    {{ $t("modLoaderTab.messages.brownDustXMissing") }}
                </p>
                <p v-if="configurationManagerState.status === Status.NotInstalled && brownDustXState.status === Status.Installed"
                    class="text-warning flex gap-1.5 items-center text-xs">
                    <AlertTriangle class="inline w-4 h-4 shrink-0" />
                    {{ $t("modLoaderTab.messages.configurationManagerMissing") }}
                </p>
                <p v-if="brownDustXState.status === Status.BepInExMissing"
                    class="text-warning flex gap-1.5 items-center text-xs">
                    <AlertTriangle class="inline w-4 h-4 shrink-0" />
                    {{ $t("modLoaderTab.messages.bepinexMissing") }}
                </p>
            </div>

            <div v-if="gameDirectorySet && !gameStore.isGameRunning"
                class="p-4 rounded border-2 border-dashed border-border-default text-center text-sm text-text-secondary">
                {{ $t("modLoaderTab.messages.dragAndDrop") }}
            </div>

            <div class="flex-1 flex flex-col min-h-0">
                <div class="flex gap-1 mb-2">
                    <button v-for="view in logViews" :key="view" type="button"
                        class="px-2 py-0.5 rounded-sm uppercase text-xs tracking-wider cursor-pointer transition-colors hover:bg-state-hover"
                        :class="logView === view ? 'bg-accent-muted text-text-primary font-semibold' : 'text-text-secondary'"
                        @click="logView = view">
                        {{ $t(`modLoaderTab.views.${view}`) }}
                    </button>
                </div>
                <BepInExLogPanel v-if="logView === 'bepinexLog'" />
                <DiagnosticsPanel v-else-if="logView === 'diagnostics'" />
                <div v-else ref="logsContainer"
                    class="flex-1 flex flex-col text-text-secondary overflow-y-auto bg-bg-surface p-2 border border-border-default rounded min-h-0"
                    :class="{ 'items-center justify-center': logs.length === 0 }">
                    <template v-if="logs.length === 0">
                        <div class="text-xs font-mono text-text-secondary italic text-center py-2">
                            {{ $t('modLoaderTab.messages.noLogsYet') }}
                        </div>
                    </template>
                    <template v-else>
                        <div v-for="(log, index) in logs" :key="index" class="text-xs font-mono flex gap-1.5">
                            <span class="text-text-secondary/60 shrink-0">{{ new Date(log.timestamp).toLocaleTimeString()
                            }}</span>
                            <span class="shrink-0" :class="{
                                'text-success': log.level === 'success',
                                'text-info': log.level === 'info',
                                'text-warning': log.level === 'warn',
                                'text-error': log.level === 'error',
                            }">{{ log.level.toUpperCase() }}</span>
                            <span class="text-text-secondary/80 shrink-0">[{{ log.scope }}]</span>
                            <span>{{ log.message }}</span>
                        </div>
                    </template>
                </div>
            </div>

        </div>
    </div>
</template>
