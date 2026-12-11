<script
    setup
    lang="ts"
>
import { Folder, PenSquare, Plus, RefreshCcw, SquareArrowOutUpRight, Trash, TriangleAlert } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import { computed, nextTick, ref, Teleport, useTemplateRef, watch } from 'vue'
import { TabPanel } from '@headlessui/vue'
import { useI18n } from 'vue-i18n'

import { openPath } from '../../../utils/opener'
import { appDataDir, join } from '@tauri-apps/api/path'
import { open } from '@tauri-apps/plugin-dialog'

import { useLoggingStore } from '../../../stores/logging'
import { Language, useSettingsStore, type LocatedGame, type StagingPathError } from '../../../stores/settings'
import { useNotificationStore } from '../../../stores/notification.ts'
import { usePreferencesStore } from '../../../stores/preferences.ts'
import { UserTheme, useThemesStore } from '../../../stores/themes.ts'
import { useModsStore } from '../../../stores/mods'
import { useConfirm } from '../../../plugins/ConfirmService.ts'

import MultiButton from '../../../components/common/MultiButton.vue'
import Checkbox from '../../../components/common/Checkbox.vue'
import Section from '../Section.vue'
import PathMenuSection from '../PathMenuSection.vue'
import Select from '../../../components/common/Select.vue'
import Slider from '../../../components/common/Slider.vue'
import Button from '../../../components/common/Button.vue'
import Input from '../../../components/common/Input.vue'

import ThemeEditorModal from './modals/ThemeEditorModal.vue'

const settingsStore = useSettingsStore()
const confirm = useConfirm()

const modsStore = useModsStore()
const preferencesStore = usePreferencesStore()
const themesStore = useThemesStore()
const notificationStore = useNotificationStore()

const { t, availableLocales } = useI18n()

const { logWarning, logError, logInfo } = useLoggingStore()

const pendingTheme = ref<string | null>(null)
const autoSyncModsDelay = ref((settingsStore.settings.autoSyncModsDelay ?? 3000) / 1000)
const autoSyncModsDelayInput = ref(String(autoSyncModsDelay.value))

watch(autoSyncModsDelay, (value) => {
    autoSyncModsDelayInput.value = String(value)
})

const mappedLanguages = [
    {
        // en
        label: 'English (United States)',
        value: 'en_US',
    },
    {
        // cn, maybe add zh_HK?
        label: '中文 (中国)',
        value: 'zh_CN',
    },
    {
        // zh-TW
        label: '中文 (台湾)',
        value: 'zh_TW',
    },
    {
        // ja
        label: '日本語 (日本)',
        value: 'ja_JP',
    },
    {
        // ko
        label: '한국어 (대한민국)',
        value: 'ko_KR',
    },
    {
        // ru
        label: 'Русский (Россия)',
        value: 'ru_RU',
    },
    {
        // pt
        label: 'Português (Brasil)',
        value: 'pt_BR',
    },
    {
        // es
        label: 'Español (España)',
        value: 'es_ES',
    },
]

const availableLanguages = computed(() => {
    return availableLocales.map((locale) => {
        return mappedLanguages.find((lang) => lang.value === locale)
    })
})

const availableSyncMethods = computed(() => [
    { value: 'copy', label: t('settingsTab.general.sections.modManagement.syncMethod.options.copy') },
    // { value: 'hardlink', label: t('settingsTab.general.sections.modManagement.syncMethod.options.hardlink') },
    { value: 'symlink', label: t('settingsTab.general.sections.modManagement.syncMethod.options.symlink') },
])

const settings = computed(() => {
    return settingsStore.settings
})

function onThemeSelected(theme: string) {
    if (!theme) return

    pendingTheme.value = theme
}

async function onThemeSelectClosed() {
    if (!pendingTheme.value) return

    const theme = pendingTheme.value
    pendingTheme.value = null

    // Wait until the Select dropdown has actually disappeared.
    await nextTick()

    await onThemeChanged(theme)
}

async function onThemeChanged(theme: string) {
    if (!theme) return

    const isValidTheme = themesStore.availableThemes.some((availableTheme) => availableTheme.value === theme)

    if (!isValidTheme) {
        logWarning(`Theme ${theme} is not in the list of available themes.`)
        return
    }

    if (!document.startViewTransition) {
        await settingsStore.saveSettings({ theme })

        logInfo(`Theme changed to ${theme}`)
        return
    }

    const transition = document.startViewTransition(async () => {
        await settingsStore.saveSettings({ theme })
        await nextTick()
    })

    await transition.ready

    document.documentElement.animate(
        {
            clipPath: ['inset(49.9% round 7px)', 'inset(0% round 7px)'],
        },
        {
            duration: 300,
            easing: 'cubic-bezier(0.2, 0.7, 0.3, 1)',
            fill: 'both',
            pseudoElement: '::view-transition-new(root)',
        },
    )

    logInfo(`Theme changed to ${theme}`)
}

async function onLanguageChanged(language: Language) {
    if (!language) return

    if (!settingsStore || settingsStore == undefined) {
        return logError('Settings store is not available. Cannot change language.')
    }

    await settingsStore.saveSettings({ language })

    logInfo(`Language changed to ${language}`)
}

async function onSearchModsRecursivelyChanged(value: boolean) {
    if (!settingsStore) {
        logError('Settings store is not available. Cannot change searchModsRecursively setting.')
        return
    }

    await settingsStore.saveSettings({
        searchModsRecursively: value,
    })

    logInfo(`Search mods recursively changed to ${value}`)
}

async function onAutoSyncModsChanged(value: boolean) {
    if (!settingsStore) {
        logError('Settings store is not available. Cannot change autoSyncMods setting.')
        return
    }

    await settingsStore.saveSettings({ autoSyncMods: value })
    logInfo(`Auto sync mods changed to ${value}`)
}

async function onAutoSyncModsDelayChanged(value: number) {
    const seconds = Number.isFinite(value) ? Math.min(10, Math.max(1, value)) : autoSyncModsDelay.value
    autoSyncModsDelay.value = seconds
    autoSyncModsDelayInput.value = String(seconds)
    const milliseconds = Math.round(seconds * 1000)
    if (milliseconds === settingsStore.settings.autoSyncModsDelay) return

    await settingsStore.saveSettings({ autoSyncModsDelay: milliseconds })
    logInfo(`Auto sync delay changed to ${seconds} seconds`)
}

async function onSyncMethodChanged(value: string) {
    if (!settingsStore) {
        logError('Settings store is not available. Cannot change syncMethod setting.')
        return
    }

    await settingsStore.saveSettings({
        syncMethod: value,
    })

    //await modsStore.checkIsSyncNeeded()

    logInfo(`Sync method changed to ${value}`)
}

async function onUseGameFolderAsStagingChanged(value: boolean) {
    if (!settingsStore) {
        logError('Settings store is not available. Cannot change useGameFolderAsStaging setting.')
        return
    }

    // synced copies in BrownDustX/mods/BD2MM would be loaded by the game next to the mods that now live in BrownDustX/mods
    if (value && await invoke<boolean>('has_synced_mods')) {
        const result = await confirm.confirm({
            title: t('settingsTab.general.sections.directories.useGameFolderAsStaging.confirm.title'),
            message: t('settingsTab.general.sections.directories.useGameFolderAsStaging.confirm.message'),
            icon: TriangleAlert,
            acceptButton: {
                label: t('settingsTab.general.sections.directories.useGameFolderAsStaging.confirm.accept'),
                position: 'right'
            },
            rejectButton: {
                label: t('common.actions.cancel'),
                position: 'right'
            }
        })

        if (!result.confirmed) return

        // undefined means the unsync didn't run (cancelled or already in progress)
        const unsynced = await modsStore.unsyncMods()
        if (!unsynced) return
    }

    await settingsStore.saveSettings({
        useGameFolderAsStaging: value,
    })

    // the mods folder changes (mods/ + mods_disabled/ instead of the staging folder)
    await modsStore.discoverMods()
    await modsStore.checkIsSyncNeeded()

    logInfo(`Use game folder as staging changed to ${value}`)
}

async function handleOpenFolder(path: string | undefined | null) {
    if (!path || path.trim() === '') {
        logWarning('Cannot open folder: path is empty')
        return
    }

    try {
        await openPath(path)
    } catch (error) {
        logError('Failed to open folder:', error)
    }
}

async function handleStagingModsBrowse() {
    const folder = await open({
        multiple: false,
        directory: true,
    })

    if (folder) await setStagingDirectory(folder)
}

async function setStagingDirectory(folder: string) {
    if (settingsStore) {
        const error = await settingsStore.validateStagingPath(folder)

        if (error) {
            logWarning(`Selected staging mods directory ${folder} is not valid: ${error.kind}`)

            const messages: Record<StagingPathError['kind'], string> = {
                notFound: t('settingsTab.general.notifications.invalidStagingDirectory.notFound', { path: folder }),
                overlapsGameMods: t('settingsTab.general.notifications.invalidStagingDirectory.message', { path: folder }),
            }

            return notificationStore.add({
                type: 'warn',
                persist: false,
                title: t('settingsTab.general.notifications.invalidStagingDirectory.title'),
                message: messages[error.kind],
            })
        }

        await settingsStore.saveSettings({
            stagingDirectory: folder,
        })
        await modsStore.discoverMods()

        logInfo(`Staging mods directory changed to ${folder}`)

        notificationStore.add({
            type: 'success',
            title: t('settingsTab.general.notifications.stagingDirectoryUpdated.title'),
            message: t('settingsTab.general.notifications.stagingDirectoryUpdated.message', { path: folder }),
            duration: 3000,
        })
    }
}

async function handleGameDirectoryBrowse() {
    const folder = await open({
        multiple: false,
        directory: true,
    })

    if (folder) await setGameDirectory(folder)
}

const foundGamePaths = ref<LocatedGame[] | null>(null)
const invalidFoundGamePaths = ref<string[]>([])
const isLocatingGame = ref(false)

const foundGamePathList = computed(() => foundGamePaths.value?.map((game) => game.path) ?? [])

const recentGamePaths = computed(() =>
    (settings.value.recentGameDirectories ?? []).filter((path) => !foundGamePathList.value.includes(path))
)

const recentStagingPaths = computed(() =>
    settings.value.recentStagingDirectories ?? []
)

async function findGamePaths() {
    isLocatingGame.value = true
    try {
        const found = (await settingsStore.locateGamePath()) ?? []
        const validity = await Promise.all(found.map((game) => settingsStore.validateGamePath(game.path)))

        invalidFoundGamePaths.value = found.filter((_, i) => !validity[i]).map((game) => game.path)
        foundGamePaths.value = found
    } finally {
        isLocatingGame.value = false
    }
}

async function setGameDirectory(folder: string) {
    if (settingsStore) {
        const isValid = await settingsStore.validateGamePath(folder)

        if (!isValid) {
            logWarning(`Selected game directory ${folder} is not valid.`)

            notificationStore.add({
                type: 'warn',
                persist: false,
                title: t('settingsTab.general.notifications.invalidGameDirectory.title'),
                message: t('settingsTab.general.notifications.invalidGameDirectory.message', { path: folder }),
                duration: 5000,
            })

            return
        }

        await settingsStore.saveSettings({
            gameDirectory: folder,
        })
        await modsStore.discoverMods()

        logInfo(`Game directory changed to ${folder}`)

        notificationStore.add({
            type: 'success',
            title: t('settingsTab.general.notifications.gameDirectoryUpdated.title'),
            message: t('settingsTab.general.notifications.gameDirectoryUpdated.message', { path: folder }),
            duration: 3000,
        })
    }
}

const themeEditorModalRef = useTemplateRef("themeEditorModal")

const themeMenuActions = computed(() => {
    const name = themesStore.currentTheme ?? ''
    const isUserTheme = themesStore.isCurrentThemeUserTheme
    return [
        { label: t('settingsTab.general.sections.application.theme.actions.edit', { name }), icon: PenSquare, clicked: () => themeEditorModalRef.value?.openModal('editor'), disabled: !isUserTheme },
        { label: t('settingsTab.general.sections.application.theme.actions.openFolder'), icon: Folder, clicked: openThemesFolder },
        { label: t('settingsTab.general.sections.application.theme.actions.delete', { name }), icon: Trash, danger: true, clicked: () => onThemeDelete(name), disabled: !isUserTheme },
    ]
})

async function openThemesFolder() {
    await handleOpenFolder(await join(await appDataDir(), 'themes'))
}

// only close the editor after a successful save, so a failed save keeps the edits to show the errors
async function onThemeSave(theme: UserTheme, originalName: string) {
    const saved = themeEditorModalRef.value?.modalType === 'creator'
        ? await themesStore.createUserTheme(theme)
        : await themesStore.updateUserTheme(originalName, theme)

    if (saved) themeEditorModalRef.value?.closeModal()
}

async function onThemeDelete(themeName: string) {
    const result = await confirm.confirm({
        title: t('settingsTab.general.sections.application.theme.deleteConfirmation.title'),
        message: t('settingsTab.general.sections.application.theme.deleteConfirmation.message', { themeName }),
        acceptButton: {
            label: t('common.actions.delete'),
            variant: "danger"
        },
        rejectButton: {
            label: t('common.actions.cancel'),
        }
    })

    if (result.confirmed) themesStore.deleteUserTheme(themeName)
}

</script>

<template>
    <Teleport to="body">
        <ThemeEditorModal ref="themeEditorModal" @save="onThemeSave" />
    </Teleport>
    <TabPanel>
        <div class="flex flex-col gap-8">
            <Section :title="$t('settingsTab.general.sections.application.title')">
                <div class="flex flex-col gap-4">
                    <div class="grid grid-cols-3 items-center gap-4">
                        <label class="text-sm font-medium">
                            {{ $t('settingsTab.general.sections.application.theme.label') }}
                        </label>

                        <div class="flex min-w-0 items-center col-span-2 gap-1">
                            <Select :model-value="settings.theme" :options="themesStore.availableThemes"
                                :placeholder="$t('settingsTab.general.sections.application.theme.placeholder')"
                                option-label="label" option-value="value" class="min-w-0 flex-1"
                                @update:model-value="onThemeSelected" @close="onThemeSelectClosed" />

                            <MultiButton :label="t('settingsTab.general.sections.application.theme.actions.new')" :icon="Plus"
                                @click="themeEditorModalRef?.openModal('creator')" :actions="themeMenuActions" />
                        </div>
                    </div>


                    <div class="grid grid-cols-3 items-center gap-4">
                        <label class="text-sm font-medium">
                            {{ $t('settingsTab.general.sections.application.language.label') }}
                        </label>

                        <Select :model-value="settings.language" :options="availableLanguages"
                            :placeholder="$t('settingsTab.general.sections.application.language.placeholder')"
                            option-label="label" option-value="value" class="col-span-2"
                            @update:model-value="onLanguageChanged" />
                    </div>

                    <div class="flex items-start gap-3">
                        <Checkbox v-model="preferencesStore.forceEnglishNames"
                            :label="$t('settingsTab.general.sections.application.forceEnglishNames.label')"
                            :description="$t('settingsTab.general.sections.application.forceEnglishNames.description')" />
                    </div>
                </div>
            </Section>

            <Section :title="$t('settingsTab.general.sections.directories.title')">
                <div class="flex flex-col gap-4">
                    <div class="grid grid-cols-3 items-center gap-4">
                        <label class="text-sm font-medium">
                            {{ $t('settingsTab.general.sections.directories.gameDirectory.label') }}
                        </label>

                        <div class="flex w-full gap-2 items-center col-span-2">
                            <Input class="w-full min-w-32" :model-value="settings.gameDirectory ?? ''"
                                :placeholder="$t('settingsTab.general.sections.directories.gameDirectory.placeholder')"
                                readonly />

                            <MultiButton :label="$t('common.actions.browse')" :icon="Folder" class="shrink-0"
                                label-class="min-w-16" @click="handleGameDirectoryBrowse">
                                <template #menu="{ close }">
                                    <div class="flex flex-col w-96">
                                        <button type="button" role="menuitem" :disabled="isLocatingGame"
                                            class="flex w-full font-medium items-center cursor-pointer gap-2 px-3 py-1.5 text-sm text-text-primary transition-colors hover:bg-state-hover disabled:pointer-events-none disabled:opacity-50"
                                            @click="findGamePaths">
                                            <RefreshCcw class="size-[1.1em] shrink-0 text-text-secondary"
                                                :class="{ 'animate-spin': isLocatingGame }" />
                                            {{ $t('settingsTab.general.sections.directories.gameDirectory.autoDetect') }}
                                        </button>

                                        <div class="my-1 h-px bg-border-default" />

                                        <PathMenuSection :title="$t('settingsTab.general.sections.directories.found')"
                                            :paths="foundGamePathList" :invalid="invalidFoundGamePaths"
                                            :current="settings.gameDirectory"
                                            :empty-text="foundGamePaths === null
                                                ? $t('settingsTab.general.sections.directories.gameDirectory.searchHint')
                                                : $t('settingsTab.general.sections.directories.gameDirectory.notFound')"
                                            @select="(path) => { close(); setGameDirectory(path) }" />

                                        <div class="my-1 h-px bg-border-default" />

                                        <PathMenuSection :title="$t('settingsTab.general.sections.directories.recent')"
                                            :paths="recentGamePaths" :current="settings.gameDirectory"
                                            :empty-text="$t('settingsTab.general.sections.directories.noRecent')"
                                            @select="(path) => { close(); setGameDirectory(path) }" />
                                    </div>
                                </template>
                            </MultiButton>

                            <Button class="whitespace-nowrap" :icon="SquareArrowOutUpRight"
                                :tooltip="$t('common.actions.openFolder')"
                                :disabled="!settings.gameDirectory" @click="handleOpenFolder(settings.gameDirectory)" />
                        </div>
                    </div>

                    <div class="grid grid-cols-3 items-center gap-4">
                        <label class="text-sm font-medium">
                            {{ $t('settingsTab.general.sections.directories.modsDirectory.label') }}
                        </label>

                        <div class="flex col-span-2 gap-2 items-center">
                            <Input class="w-full min-w-32" :model-value="
                            settings.useGameFolderAsStaging? `${settings.gameDirectory}/BepInEx/plugins/BrownDustX/mods`: settings.stagingDirectory ?? ''
                            "
                                :placeholder="$t('settingsTab.general.sections.directories.modsDirectory.placeholder')"
                                readonly :disabled="settings.useGameFolderAsStaging" />

                            <MultiButton :label="$t('common.actions.browse')" :icon="Folder" class="shrink-0"
                                label-class="min-w-16" @click="handleStagingModsBrowse" :disabled="settings.useGameFolderAsStaging">
                                <template #menu="{ close }">
                                    <div class="flex flex-col w-96">
                                        <PathMenuSection :title="$t('settingsTab.general.sections.directories.recent')"
                                            :paths="recentStagingPaths"
                                            :current="settings.stagingDirectory"
                                            :empty-text="$t('settingsTab.general.sections.directories.noRecent')"
                                            @select="(path) => { close(); setStagingDirectory(path) }" />
                                    </div>
                                </template>
                            </MultiButton>

                            <Button :icon="SquareArrowOutUpRight" :tooltip="$t('common.actions.openFolder')" :disabled="settings.useGameFolderAsStaging ? !settings.gameDirectory : !settings.stagingDirectory" @click="settings.useGameFolderAsStaging? handleOpenFolder(`${settings.gameDirectory}/BepInEx/plugins/BrownDustX/mods`) : handleOpenFolder(settings.stagingDirectory)" />
                        </div>
                    </div>

                    <Checkbox :model-value="settings.useGameFolderAsStaging" :label="$t('settingsTab.general.sections.directories.useGameFolderAsStaging.label')"
                    :description="$t('settingsTab.general.sections.directories.useGameFolderAsStaging.description')" @update:model-value="onUseGameFolderAsStagingChanged" />
                </div>
            </Section>

            <Section :title="$t('settingsTab.general.sections.modManagement.title')">
                <div class="space-y-4">
                    <div class="flex flex-col items-start gap-3">
                        <Checkbox inputId="searchModsRecursively" :model-value="settings.searchModsRecursively"
                            :label="$t('settingsTab.general.sections.modManagement.searchRecursively.label')"
                            :description="$t('settingsTab.general.sections.modManagement.searchRecursively.description')"
                            @update:model-value="onSearchModsRecursivelyChanged" />
                        <Checkbox :model-value="settings.autoSyncMods"
                            :label="$t('settingsTab.general.sections.modManagement.autoSyncMods.label')"
                            :description="$t('settingsTab.general.sections.modManagement.autoSyncMods.description')"
                            @update:model-value="onAutoSyncModsChanged" />
                        <div class="grid w-full grid-cols-3 items-center gap-4">
                            <div class="flex flex-col">
                                <label for="autoSyncModsDelay" class="text-sm font-medium">
                                    {{ $t('settingsTab.general.sections.modManagement.autoSyncMods.delay.label') }}
                                </label>
                                <p id="autoSyncModsDelayDescription" class="text-xs text-text-secondary">
                                    {{ $t('settingsTab.general.sections.modManagement.autoSyncMods.delay.description')
                                    }}
                                </p>
                            </div>
                            <div class="col-span-2 flex min-w-0 items-center gap-2">
                                <Slider v-model="autoSyncModsDelay" suffix="s" :min="1" :max="10" :step="0.1"
                                    :disabled="!settings.autoSyncMods"
                                    :aria-label="$t('settingsTab.general.sections.modManagement.autoSyncMods.delay.label')"
                                    aria-describedby="autoSyncModsDelayDescription"
                                    @change="onAutoSyncModsDelayChanged" />
                                <div class="w-16 shrink-0">
                                    <Input id="autoSyncModsDelay" v-model="autoSyncModsDelayInput" type="text"
                                        inputmode="decimal" :disabled="!settings.autoSyncMods"
                                        aria-describedby="autoSyncModsDelayDescription"
                                        @change="onAutoSyncModsDelayChanged(Number(autoSyncModsDelayInput.replace(',', '.')))" />
                                </div>
                                <span class="text-sm text-text-secondary">s</span>
                            </div>
                        </div>
                    </div>

                    <div class="grid grid-cols-3 items-center gap-4">
                        <div class="flex flex-col">
                            <span class="text-sm font-medium">
                                {{ $t('settingsTab.general.sections.modManagement.syncMethod.label') }}
                            </span>

                            <p class="text-xs text-text-secondary">
                                {{ $t('settingsTab.general.sections.modManagement.syncMethod.description') }}
                            </p>
                        </div>

                        <Select :model-value="settings.syncMethod" :options="availableSyncMethods" class="col-span-2"
                            @update:model-value="onSyncMethodChanged" />
                    </div>

                    <div class="grid grid-cols-3 items-center gap-4">
                        <div class="flex flex-col">
                            <span class="text-sm font-medium">
                                {{ $t('settingsTab.general.sections.modManagement.convertSpine.label') }}
                            </span>
                            <p class="text-xs text-text-secondary">
                                {{ $t('settingsTab.general.sections.modManagement.convertSpine.description') }}
                            </p>
                        </div>
                        <div class="col-span-2">
                            <Button :label="$t('settingsTab.general.sections.modManagement.convertSpine.action')"
                                @click="modsStore.checkOldSpineMods({ manual: true })" />
                        </div>
                    </div>
                </div>
            </Section>
        </div>
    </TabPanel>
</template>

<style scoped></style>
