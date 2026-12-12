import { defineStore } from "pinia";
import { readonly, ref, watch } from "vue";
import { useSettingsStore } from "./settings";
import { Channel, invoke } from "@tauri-apps/api/core";
import { useLoggingStore } from "./logging";
import { useNotificationStore } from "./notification";
import { i18n } from "../i18n"
import { useSupporterStore } from "./supporter";
import router from "../router"
import { getErrorMessage } from "../utils/errors"
import { useConfirm } from "../plugins/ConfirmService"

// #[derive(Serialize)]
// #[serde(tag = "type", content = "reason")]
// pub enum CanRemove {
//     Yes,
//     No(String),
// }

type CanRemove = { type: "Yes" } | { type: "No"; reason: string }

interface VersionInfo {
    status: "Installed" | "InstalledButOutdated" | "NotInstalled",
    version: string,
    canRemove: CanRemove,
    canConfigure: boolean
}

type BrownDustXDownloadEvent =
    | { event: "Started", data: { totalSize: number | null } }
    | { event: "Progress", data: { chunkLength: number } }

export const useGameStore = defineStore("game", () => {
    const notificationStore = useNotificationStore()

    const loggingStore = useLoggingStore()
    const settingsStore = useSettingsStore()
    const supporterStore = useSupporterStore()
    const { confirm } = useConfirm()

    const gameVersion = ref<string | null>(null)
    const gameService = ref<string | null>(null)
    const bepinexVersion = ref<VersionInfo | null>(null)
    const browndustxVersion = ref<VersionInfo | null>(null)
    const configurationManagerVersion = ref<VersionInfo | null>(null)

    const isGameRunning = ref<boolean>(false)

    const t = i18n.global.t

    const browndustxUpdateVersion = ref<string | null>(null)
    const isInstallingBrowndustx = ref(false)
    const isCheckingBrowndustx = ref(false)

    let browndustxNotificationId: number | null = null
    let notificationContext = ""
    let notificationCheck = 0

    async function updateBrowndustxNotification(bdx: VersionInfo | null) {
        const status = bdx?.status ?? null
        const isProblem = status === "NotInstalled" || status === "InstalledButOutdated"
        const isSupporter = supporterStore.isSupporter

        const check = ++notificationCheck
        const context = JSON.stringify([settingsStore.settings.gameDirectory, gameVersion.value, status, bdx?.version, isSupporter])
        if (notificationContext !== context) {
            if (browndustxNotificationId !== null) notificationStore.remove(browndustxNotificationId)
            browndustxNotificationId = null
            browndustxUpdateVersion.value = null
            notificationContext = context
        }

        if (!status || (!isProblem && !isSupporter)) return

        let updateVersion: string | null = null
        if (isSupporter) {
            try {
                updateVersion = await invoke<string | null>("check_for_browndustx_update")
            } catch (error) {
                loggingStore.logError("Failed to check for a BrownDustX update:", error)
            }
        }

        if (check !== notificationCheck) return
        if (browndustxNotificationId !== null) {
            if (browndustxUpdateVersion.value === updateVersion) return
            notificationStore.remove(browndustxNotificationId)
            browndustxNotificationId = null
        }

        browndustxUpdateVersion.value = updateVersion
        if (!isProblem && !updateVersion) return

        let action
        if (updateVersion) {
            action = {
                label: t('modLoaderTab.actions.installVersion', { version: updateVersion }),
                onClick: () => installBrowndustxUpdate()
            }
        } else {
            action = {
                label: t('app.notifications.openModLoader'),
                onClick: () => router.push({ name: 'mod-loader' })
            }
        }

        if (status === "Installed") {
            browndustxNotificationId = notificationStore.add({
                type: "info",
                persist: true,
                title: t('app.notifications.brownDustXCheck.available', { version: updateVersion }),
                action,
            })
        } else if (status === "NotInstalled") {
            browndustxNotificationId = notificationStore.add({
                type: "warn",
                title: t('app.notifications.brownDustXNotInstalled.title'),
                message: t('app.notifications.brownDustXNotInstalled.message'),
                action,
            })
        } else {
            browndustxNotificationId = notificationStore.add({
                type: "warn",
                title: t('app.notifications.brownDustXOutdated.title'),
                message: t('app.notifications.brownDustXOutdated.message'),
                action,
            })
        }
    }

    async function checkBrowndustxUpdate() {
        if (isCheckingBrowndustx.value) return

        isCheckingBrowndustx.value = true
        try {
            const version = await invoke<string | null>("check_for_browndustx_update")
            browndustxUpdateVersion.value = version

            if (!version) {
                notificationStore.add({
                    type: "info",
                    title: t('app.notifications.brownDustXCheck.noUpdate'),
                })
            }
        } catch (error) {
            loggingStore.logError("Failed to check for a BrownDustX update:", error)
            notificationStore.add({
                type: "error",
                persist: false,
                title: t('app.notifications.brownDustXCheck.error'),
                message: getErrorMessage(t, error),
            })
        } finally {
            isCheckingBrowndustx.value = false
        }
    }

    async function installBrowndustxUpdate() {
        const version = browndustxUpdateVersion.value
        if (!version || isInstallingBrowndustx.value) return

        const installedVersion = browndustxVersion.value?.version
        if (installedVersion) {
            const result = await confirm({
                title: t('modLoaderTab.confirmations.replaceBrownDustX.title'),
                message: t('modLoaderTab.confirmations.replaceBrownDustX.message', {
                    current: installedVersion,
                    version,
                    game: gameVersion.value,
                }),
                acceptButton: { label: t('modLoaderTab.confirmations.replaceBrownDustX.actions.confirm') },
                rejectButton: { label: t('common.actions.cancel') },
            })
            if (!result.confirmed || isInstallingBrowndustx.value) return
        }

        isInstallingBrowndustx.value = true
        const progressId = notificationStore.addProgress({
            title: t('app.notifications.brownDustXInstall.progress', { version }),
            progress: null,
        })

        let total = 0
        let downloaded = 0
        const onEvent = new Channel<BrownDustXDownloadEvent>((event) => {
            if (event.event === "Started") {
                total = event.data.totalSize ?? 0
                downloaded = 0
            } else if (event.event === "Progress") {
                downloaded += event.data.chunkLength
            }

            if (total > 0) {
                notificationStore.updateProgress(progressId, { progress: downloaded / total * 100 })
            }
        })

        try {
            const installedVersion = await invoke<string | null>("install_browndustx_update", { version, onEvent })
            if (installedVersion) {
                notificationStore.add({
                    type: "success",
                    persist: true,
                    title: t('app.notifications.brownDustXInstall.success', { version: installedVersion }),
                })
            }
        } catch (error) {
            loggingStore.logError("Failed to install BrownDustX:", error)
            notificationStore.add({
                type: "error",
                title: t('app.notifications.brownDustXInstall.error'),
                message: getErrorMessage(t, error),
            })
        } finally {
            notificationStore.removeProgress(progressId)
            isInstallingBrowndustx.value = false
        }

        await refresh()
    }

    async function launchGame() {}

    async function refresh() {
        if (!settingsStore.settings.gameDirectory) {
            gameVersion.value = null
            gameService.value = null
            bepinexVersion.value = null
            browndustxVersion.value = null
            configurationManagerVersion.value = null
            updateBrowndustxNotification(null)
            return
        }

        const [game, service, bepinex, bdx, configManager] = await Promise.all([
            invoke<string | null>('get_game_version'),
            invoke<string | null>('get_game_service'),
            invoke<VersionInfo | null>('get_bepinex_version'),
            invoke<VersionInfo | null>('get_browndustx_version'),
            invoke<VersionInfo | null>('get_configmanager_version'),
        ])

        loggingStore.logDebug("Game:", game)
        loggingStore.logDebug("Game service:", service)
        loggingStore.logDebug("BepInEx:", JSON.stringify(bepinex))
        loggingStore.logDebug("BrowndustX:", JSON.stringify(bdx))
        loggingStore.logDebug("Configuration Manager:", JSON.stringify(configManager))

        gameVersion.value = game
        gameService.value = service
        bepinexVersion.value = bepinex
        browndustxVersion.value = bdx
        configurationManagerVersion.value = configManager
        updateBrowndustxNotification(bdx)
    }

    watch(
        () => settingsStore.settings.gameDirectory,
        (gameDirectory, _, onCleanup) => {
            isGameRunning.value = false
            if (!gameDirectory) return

            let cancelled = false
            let checking = false
            async function checkGameRunning() {
                if (checking) return
                checking = true
                try {
                    const running = await invoke<boolean>('is_game_running')
                    if (!cancelled) isGameRunning.value = running
                } catch (error) {
                    if (!cancelled) loggingStore.logError('Failed to check if the game is running:', error)
                } finally {
                    checking = false
                }
            }

            void checkGameRunning()
            const timer = window.setInterval(checkGameRunning, 3000)
            onCleanup(() => {
                cancelled = true
                window.clearInterval(timer)
            })
        },
        { immediate: true }
    )

    watch(
        () => settingsStore.settings.gameDirectory,
        () => {
            // always refresh when game directory changes, even if it's null
            refresh()
        }
    )

    watch(() => supporterStore.isSupporter, () => updateBrowndustxNotification(browndustxVersion.value))

    return {
        gameVersion: readonly(gameVersion),
        gameService: readonly(gameService),
        bepinexVersion: readonly(bepinexVersion),
        browndustxVersion: readonly(browndustxVersion),
        configurationManagerVersion: readonly(configurationManagerVersion),
        isGameRunning: readonly(isGameRunning),
        browndustxUpdateVersion: readonly(browndustxUpdateVersion),
        isCheckingBrowndustx: readonly(isCheckingBrowndustx),
        checkBrowndustxUpdate,
        isInstallingBrowndustx: readonly(isInstallingBrowndustx),
        launchGame,
        refresh,
        installBrowndustxUpdate
    }
})
