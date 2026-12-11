import { computed, reactive, readonly, toRef } from "vue"
import { useI18n } from "vue-i18n"
import { Channel, invoke } from "@tauri-apps/api/core"
import { useNotificationStore } from "../stores/notification"
import { useLoggingStore } from "../stores/logging"
import { getErrorMessage } from "../utils/errors"
import { useCharactersStore } from "../stores/characters"
import { useModsStore } from "../stores/mods"
import { useSettingsStore } from "../stores/settings"
import { formatCharName, useLang } from "../utils/formatCharName"

export interface AppUpdateAvailable {
    versionAvailable: string,
    currentVersion?: string,
    downloadUrl?: string,
    changelog?: string[],
    isUpdateRecommended?: boolean,
}

export interface ModPreviewUpdateAvailable {
    versionAvailable: string,
    currentVersion?: string,
    channel?: string
}

export type DownloadEvent =
    | {
        event: "Started"
        data: {
            totalSize: number | null
        }
    }
    | {
        event: "Progress"
        data: {
            chunkLength: number
        }
    }
    | {
        event: "Finished"
    }

type ModPreviewDownloadEvent =
    | Exclude<DownloadEvent, { event: "Started" }>
    | { event: "Started", data: { totalSize: number | null, versionAvailable: string } }

// characters.json (for now), assets, etc.
type GameDataResources =
    | "characters" // cahracters database
    | "char_assets" // assets for these characters, if any character asset is missing bundled or in appdata

interface GameDataDownloadProgress {
    percentage: number | null
    current?: number
    total?: number
}

export type GameDataEvent =
    | {
        event: "Started"
    }
    | {
        event: "Updating"
        data: {
            resource: GameDataResources,
            percentage: number, // each resource has its own progress, characters (0-100%), assets (0-100%)
            label: string, // if assets
            download?: GameDataDownloadProgress
        }
    }
    | {
        event: "Updated",
        data: {
            resource: GameDataResources,
            label: string
        }
    }
    | {
        event: "Finished"
    }

export enum UpdateStatus {
    CheckingForUpdates = "checking for updates",
    UpdateAvailable = "new version available",
    Downloading = "downloading",
    Downloaded = "downloaded",
    Installing = "installing",
    Updating = "updating",
    Updated = "updated",
    Failed = "failed"
}

export interface DownloadProgress {
    total: number | null
    downloaded: number
}

interface GameDataProgress {
    resource: GameDataResources | null
    percentage: number
    label: string | null
    download?: GameDataDownloadProgress
}

interface GameDataResource {
    resource: GameDataResources
    progress: {
        percentage: number
        label: string | null
        download?: GameDataDownloadProgress
    }
}

export type AppUpdateState = | null
    | { status: UpdateStatus.CheckingForUpdates }
    | { status: UpdateStatus.UpdateAvailable, update: AppUpdateAvailable }
    | { status: UpdateStatus.Downloading, update: AppUpdateAvailable, progress: DownloadProgress }
    | { status: UpdateStatus.Downloaded, update: AppUpdateAvailable }
    | { status: UpdateStatus.Installing, update: AppUpdateAvailable }
    | { status: UpdateStatus.Failed, error: string }

type ModPreviewState = | null
    | { status: UpdateStatus.CheckingForUpdates }
    | { status: UpdateStatus.UpdateAvailable, update: ModPreviewUpdateAvailable }
    | { status: UpdateStatus.Downloading, update: ModPreviewUpdateAvailable, progress: DownloadProgress }
    | { status: UpdateStatus.Downloaded, update: ModPreviewUpdateAvailable }
    | { status: UpdateStatus.Updating }
    | { status: UpdateStatus.Updated, update: ModPreviewUpdateAvailable }
    | { status: UpdateStatus.Failed, error: string }

type GameDataState = | null
    | { status: UpdateStatus.CheckingForUpdates }
    // | { status: UpdateStatus.UpdateAvailable, resources: GameDataResource[] }
    | { status: UpdateStatus.Updating, resources: GameDataResource[], progress: GameDataProgress }
    | { status: UpdateStatus.Updated, resources: GameDataResource[] }
    | { status: UpdateStatus.Failed, error: string }

const state = reactive({
    app: null as AppUpdateState | null,
    modPreview: null as ModPreviewState | null,
    gameData: null as GameDataState | null
})
export const isInstallingAppUpdate = computed(() => state.app?.status === UpdateStatus.Installing)
const appUpdate = toRef(state, "app")
const modPreviewUpdate = toRef(state, "modPreview")
const gameDataUpdate = toRef(state, "gameData")

function getProgress(downloaded: number, total: number | null) {
    if (!total) return null
    return Math.min(downloaded / total * 100, 100)
}

function formatBytes(bytes: number) {
    if (bytes < 1024) return `${bytes} B`

    const units = ['KB', 'MB', 'GB']
    let value = bytes / 1024
    let unit = units[0]

    for (let index = 1; value >= 1024 && index < units.length; index++) {
        value /= 1024
        unit = units[index]
    }

    return `${value.toFixed(0)} ${unit}`
}

function formatDownloaded(downloaded: number, total: number | null) {
    if (!total) return formatBytes(downloaded)
    return `${formatBytes(downloaded)} / ${formatBytes(total)}`
}

export function useUpdater() {
    const { t } = useI18n()
    const loggingStore = useLoggingStore()
    const notificationStore = useNotificationStore()
    const charactersStore = useCharactersStore()
    const settingsStore = useSettingsStore()
    const lang = useLang()


    // installer and portable
    async function checkForAppUpdate(): Promise<AppUpdateAvailable | null> {
        loggingStore.logDebug("Checking for app updates...")

        if (
            state.app?.status === UpdateStatus.CheckingForUpdates ||
            state.app?.status === UpdateStatus.Downloading ||
            state.app?.status === UpdateStatus.Downloaded ||
            state.app?.status === UpdateStatus.Installing
        ) {
            loggingStore.logDebug("Skipping update check while an update is in progress or ready to install.")
            return null
        }

        state.app = { status: UpdateStatus.CheckingForUpdates }

        try {
            const result = await invoke<AppUpdateAvailable | null>('check_for_app_update', {
                updateChannel: settingsStore.settings.updateChannel
            })

            loggingStore.logDebug("Update check result:", result)

            if (!result) {
                state.app = null
                loggingStore.logDebug("No mod manager update available.")
                return null
            }

            state.app = {
                status: UpdateStatus.UpdateAvailable,
                update: result
            }

            // auto updater is handled when user clicks on the update button in the titlebar, so no need to show a notification here
            loggingStore.logInfo(`Update available: ${result.versionAvailable} (current: ${result.currentVersion})`)
            return result
        } catch (error) {
            const errorMessage = getErrorMessage(t, error)

            state.app = {
                status: UpdateStatus.Failed,
                error: errorMessage
            }
            loggingStore.logError(`Failed to check for app updates: ${errorMessage}`)
            notificationStore.add({
                type: "error",
                title: t("app.notifications.appUpdate.checkFailed.title"),
                message: t("app.notifications.appUpdate.checkFailed.message", { error: errorMessage }),
            })
            return null
        }
    }

    // installer only
    async function downloadAppUpdate() {
        loggingStore.logDebug("Downloading app update...")

        if (!(state.app?.status === UpdateStatus.UpdateAvailable)) {
            notificationStore.add({
                type: "info",
                title: t("app.notifications.appUpdate.noUpdateAvailable.title"),
                message: t("app.notifications.appUpdate.noUpdateAvailable.message")
            })
            return
        }

        // if (state.app?.status === UpdateStatus.Downloading) return
        const update = state.app.update
        state.app = {
            status: UpdateStatus.Downloading,
            update,
            progress: { total: null, downloaded: 0 }
        }

        const progressId = notificationStore.addProgress({
            title: `BD2ModManager v${update.versionAvailable}`,
            progress: null,
        })

        const onEvent = new Channel<DownloadEvent>()

        onEvent.onmessage = (event: DownloadEvent) => {
            switch (event.event) {
                case "Started":
                    state.app = {
                        status: UpdateStatus.Downloading,
                        update,
                        progress: {
                            total: event.data.totalSize,
                            downloaded: 0,
                        }
                    }
                    break
                case "Progress":
                    if (state.app?.status === UpdateStatus.Downloading) {
                        state.app.progress.downloaded += event.data.chunkLength

                        const { downloaded, total } = state.app.progress
                        notificationStore.updateProgress(progressId, {
                            details: formatDownloaded(downloaded, total),
                            progress: getProgress(downloaded, total),
                        })
                    }
                    break

                case "Finished":
                    break
            }
        }

        try {
            await invoke("download_app_update", { onEvent })
            state.app = {
                status: UpdateStatus.Downloaded,
                update
            }
        } catch (error) {
            // revert back if any error occurr(no connection, etc)
            state.app = {
                status: UpdateStatus.UpdateAvailable,
                update
            }
            throw error
        } finally {
            notificationStore.removeProgress(progressId)
        }
    }

    // installer only
    async function installAppUpdate() {
        if (state.app?.status !== UpdateStatus.Downloaded) return
        if (useModsStore().isSyncing) return

        let update = state.app.update

        state.app = {
            status: UpdateStatus.Installing,
            update
        }

        try {
            await invoke("install_app_update")
        } catch (error) {
            state.app = {
                status: UpdateStatus.Downloaded,
                update
            }
            throw error
        }
    }

    function isModPreviewUpdateInProgress() {
        const status = state.modPreview?.status
        return status === UpdateStatus.CheckingForUpdates
            || status === UpdateStatus.Downloading
            || status === UpdateStatus.Updating
    }

    async function checkForModPreviewUpdate(downloadAndInstall?: boolean) {
        if (downloadAndInstall) {
            return downloadAndInstallModPreview()
        }

        if (isModPreviewUpdateInProgress()) return

        loggingStore.logDebug("Checking for mod preview update...")
        state.modPreview = { status: UpdateStatus.CheckingForUpdates }

        try {
            const result = await invoke<ModPreviewUpdateAvailable | null>("check_for_mod_preview_update")

            if (!result) {
                // no update available
                state.modPreview = null
                loggingStore.logDebug("No update available for mod preview.")
                return
            }

            state.modPreview = {
                status: UpdateStatus.UpdateAvailable,
                update: result
            }
        } catch (error) {
            const errorMessage = getErrorMessage(t, error)

            state.modPreview = {
                status: UpdateStatus.Failed,
                error: errorMessage
            }

            loggingStore.logError("Failed to check for Mod Preview updates", JSON.stringify(error))
        }
    }

    async function downloadAndInstallModPreview() {
        if (isModPreviewUpdateInProgress()) return

        loggingStore.logDebug("Downloading and installing mod preview")
        state.modPreview = { status: UpdateStatus.CheckingForUpdates }

        let progressId: number | null = null

        const onEvent = new Channel((event: ModPreviewDownloadEvent) => {
            if (!isModPreviewUpdateInProgress()) return

            switch (event.event) {
                case "Started":
                    state.modPreview = {
                        status: UpdateStatus.Downloading,
                        update: { versionAvailable: event.data.versionAvailable },
                        progress: {
                            total: event.data.totalSize,
                            downloaded: 0
                        }
                    }
                    progressId = notificationStore.addProgress({
                        title: `BD2ModPreview v${event.data.versionAvailable}`,
                        progress: null,
                    })
                    break
                case "Progress":
                    if (state.modPreview?.status === UpdateStatus.Downloading && progressId !== null) {
                        state.modPreview.progress.downloaded += event.data.chunkLength

                        const { downloaded, total } = state.modPreview.progress
                        notificationStore.updateProgress(progressId, {
                            details: formatDownloaded(downloaded, total),
                            progress: getProgress(downloaded, total),
                        })
                    }
                    break
                case "Finished":
                    state.modPreview = { status: UpdateStatus.Updating }
                    break
            }
        })

        try {
            const update = await invoke<ModPreviewUpdateAvailable | null>("download_mod_preview", { onEvent })

            if (!update) {
                state.modPreview = null
                loggingStore.logDebug("No update available for mod preview")
                return
            }

            state.modPreview = {
                status: UpdateStatus.Updated,
                update
            }

            notificationStore.add({
                type: "success",
                persist: true,
                title: t("app.notifications.modPreviewUpdate.updated.title", {
                    version: update.versionAvailable
                }),
                duration: 5000,
                closable: true,
            })

            loggingStore.logInfo(`Mod Preview was updated successfully to version ${update.versionAvailable}`)
        } catch (error) {
            const errorMessage = getErrorMessage(t, error)

            state.modPreview = {
                status: UpdateStatus.Failed,
                error: errorMessage
            }

            notificationStore.add({
                type: "error",
                title: t("app.notifications.modPreviewUpdate.failed.title"),
                message: errorMessage,
                duration: 0,
                closable: true,
            })

            loggingStore.logError("Failed to download and install mod preview", JSON.stringify(error))
        } finally {
            if (progressId !== null) {
                notificationStore.removeProgress(progressId)
            }
        }
    }

    async function updateGameData() {
        if (
            state.gameData?.status === UpdateStatus.CheckingForUpdates ||
            state.gameData?.status === UpdateStatus.Updating
        ) return

        state.gameData = { status: UpdateStatus.CheckingForUpdates }

        let characterAssetsProgressId: number | null = null
        let characterListUpdated = false

        function removeCharacterAssetsProgress() {
            if (characterAssetsProgressId !== null) {
                notificationStore.removeProgress(characterAssetsProgressId)
                characterAssetsProgressId = null
            }
        }

        const onEvent = new Channel((event: GameDataEvent) => {
            switch (event.event) {
                case "Started":
                    state.gameData = {
                        status: UpdateStatus.Updating,
                        resources: [],
                        progress: {
                            resource: null,
                            percentage: 0,
                            label: null,
                        },
                    }
                    break

                case "Updating": {
                    if (event.data.resource === "characters" && event.data.label === "characters_updated") {
                        characterListUpdated = true
                    }

                    if (state.gameData?.status !== UpdateStatus.Updating) {
                        break
                    }

                    let resource = state.gameData.resources.find(
                        resource => resource.resource === event.data.resource
                    )

                    if (!resource) {
                        resource = {
                            resource: event.data.resource,
                            progress: {
                                percentage: event.data.percentage,
                                label: event.data.label,
                                download: event.data.download,
                            },
                        }

                        state.gameData.resources.push(resource)
                    } else {
                        resource.progress = {
                            percentage: event.data.percentage,
                            label: event.data.label,
                            download: event.data.download,
                        }
                    }

                    state.gameData.progress = {
                        resource: event.data.resource,
                        percentage: event.data.percentage,
                        label: event.data.label,
                        download: event.data.download,
                    }

                    const download = event.data.download
                    if (event.data.resource === "char_assets" && download) {
                        const progress = {
                            title: t("titlebar.activeDownloads.characterAssets"),
                            details: download.current !== undefined && download.total !== undefined
                                ? `${download.current} / ${download.total}`
                                : undefined,
                            progress: download.percentage,
                        }

                        if (characterAssetsProgressId === null) {
                            characterAssetsProgressId = notificationStore.addProgress(progress)
                        } else {
                            notificationStore.updateProgress(characterAssetsProgressId, progress)
                        }
                    }

                    break
                }

                case "Updated": {
                    if (event.data.resource === "char_assets") {
                        removeCharacterAssetsProgress()
                    }

                    if (state.gameData?.status !== UpdateStatus.Updating) {
                        break
                    }

                    let resource = state.gameData.resources.find(
                        resource => resource.resource === event.data.resource
                    )

                    // In case Updated arrives without an Updating event first
                    if (!resource) {
                        resource = {
                            resource: event.data.resource,
                            progress: {
                                percentage: 100,
                                label: null,
                            },
                        }

                        state.gameData.resources.push(resource)
                    } else {
                        // [INFO] should we set 100 or let the backend send the event with 100%?
                        resource.progress.percentage = 100
                        resource.progress.label = event.data.label
                        resource.progress.download = undefined
                    }

                    if (state.gameData.progress.resource === event.data.resource) {
                        state.gameData.progress.percentage = 100
                        state.gameData.progress.label = event.data.label
                        state.gameData.progress.download = undefined
                    }

                    break
                }

                case "Finished":
                    if (state.gameData?.status === UpdateStatus.Updating) {
                        state.gameData = {
                            status: UpdateStatus.Updated,
                            resources: state.gameData.resources,
                        }
                    }

                    break
            }
        })

        try {
            const updated = await invoke<boolean>("update_game_data", { onEvent })
            if (!updated) return

            const previousCostumeIds = new Set(charactersStore.characters.map(costume => costume.costume_id))
            await charactersStore.loadCharacters()

            let newCostumes: string[] = []
            if (previousCostumeIds.size > 0) {
                newCostumes = charactersStore.characters
                    .filter(costume => !previousCostumeIds.has(costume.costume_id))
                    .map(costume => formatCharName(costume, lang.value))
            }

            let title
            if (characterListUpdated) {
                title = t("app.notifications.gameDataUpdate.updated.characterList")
            } else {
                title = t("app.notifications.gameDataUpdate.updated.characterImages")
            }

            let message
            if (newCostumes.length > 5) {
                message = t("app.notifications.gameDataUpdate.updated.newCostumesCount", { count: newCostumes.length })
            } else if (newCostumes.length > 0) {
                message = t("app.notifications.gameDataUpdate.updated.newCostumes", { names: newCostumes.join(", ") })
            }

            notificationStore.add({
                type: "success",
                persist: true,
                title,
                message,
                closable: true,
            })

        } catch (error) {
            const errorMessage = getErrorMessage(t, error)

            state.gameData = {
                status: UpdateStatus.Failed,
                error: errorMessage,
            }

            notificationStore.add({
                type: "error",
                title: t("app.notifications.gameDataUpdate.failed.title"),
                message: errorMessage,
                duration: 0,
                closable: true,
            })

            loggingStore.logError("Failed to update game data", error)
        } finally {
            removeCharacterAssetsProgress()
        }
    }

    return {
        appUpdate: readonly(appUpdate),
        modPreviewUpdate: readonly(modPreviewUpdate),
        gameDataUpdate: readonly(gameDataUpdate),
        checkForAppUpdate,
        downloadAppUpdate,
        installAppUpdate,
        checkForModPreviewUpdate,
        downloadAndInstallModPreview,
        updateGameData,
    }
}
