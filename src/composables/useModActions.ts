import { invoke } from "@tauri-apps/api/core"
import { openPath } from "../utils/opener"
import { useI18n } from "vue-i18n"
import { useLoggingStore } from "../stores/logging"
import { BD2Mod, useModsStore } from "../stores/mods"
import { useNotificationStore } from "../stores/notification"
import { getErrorMessage } from "../utils/errors"

export function useModActions() {
    const { t } = useI18n()
    const loggingStore = useLoggingStore()
    const notificationStore = useNotificationStore()

    const modsStore = useModsStore()

    // [TODO] debounced sync should be in the store or in here????

    // moving the mod folders (game folder as staging) can fail, so show the error instead of dropping it
    async function changeModsState(mods: BD2Mod | BD2Mod[], enable: boolean): Promise<BD2Mod[]> {
        const names = mods instanceof Array ? mods.map(mod => mod.name) : [mods.name]

        try {
            return enable ? await modsStore.enableMods(names) : await modsStore.disableMods(names)
        } catch (error) {
            notificationStore.add({
                type: "error",
                closable: true,
                title: t("modsTab.notifications.toggleMods.error.title"),
                message: getErrorMessage(t, error),
                duration: 5000
            })

            loggingStore.logError(`Error ${enable ? "enabling" : "disabling"} mods ${names.join(", ")}: ${JSON.stringify(error)}`)
            return []
        }
    }

    function enableMods(mods: BD2Mod | BD2Mod[]): Promise<BD2Mod[]> {
        return changeModsState(mods, true)
    }

    function disableMods(mods: BD2Mod | BD2Mod[]): Promise<BD2Mod[]> {
        return changeModsState(mods, false)
    }

    function toggleMods(mods: BD2Mod | BD2Mod[]) {
        const modsArray = mods instanceof Array ? mods : [mods]
        const modsToEnable = modsArray.filter(mod => !mod.enabled)
        const modsToDisable = modsArray.filter(mod => mod.enabled)
        if (modsToEnable.length > 0) {
            enableMods(modsToEnable)
        }
        if (modsToDisable.length > 0) {
            disableMods(modsToDisable)
        }
    }

    function setModAuthor(mods: BD2Mod | BD2Mod[], author: string | null): Promise<BD2Mod[]> {
        const modsArray = mods instanceof Array ? mods : [mods]
        return modsStore.setModAuthor(modsArray.map(mod => mod.name), author)
    }

    async function renameMod(mod: BD2Mod, newName: string): Promise<BD2Mod | undefined> {
        loggingStore.logDebug(`Renaming mod "${mod.name}" to "${newName}"`)

        try {
            const renamedMod = await modsStore.renameMod(mod.name, newName)

            notificationStore.add({
                type: "success",
                closable: true,
                title: t("modsTab.notifications.renameMod.success.title"),
                message: t("modsTab.notifications.renameMod.success.message", {
                    oldName: mod.name,
                    newName: renamedMod.name
                }),
                duration: 3000
            })

            loggingStore.logDebug(`Mod "${mod.name}" renamed successfully to "${renamedMod.name}"`)
            return renamedMod
        } catch (error) {
            const errorMsg = getErrorMessage(t, error)

            notificationStore.add({
                type: "error",
                closable: true,
                title: t("modsTab.notifications.renameMod.error.title"),
                message: errorMsg,
                duration: 5000
            })

            loggingStore.logError(`Error renaming mod "${mod.name}" to "${newName}": ${error}`)
        }
    }

    async function openModFolder(mod: BD2Mod) {
        loggingStore.logDebug('Opening mod folder:', mod.name)

        const folderExists = await invoke('path_exists', { path: mod.path }).catch((error) => {
            loggingStore.logError(`An error occurred while checking if mod folder exists for "${mod.name}":`, error)
            return false
        })

        if (!folderExists) {
            notificationStore.add({
                type: 'error',
                persist: false,
                closable: true,
                title: t('modsTab.notifications.openModFolder.error.notFound.title'),
                message: t('modsTab.notifications.openModFolder.error.notFound.message', { modName: mod.name }),
                duration: 5000,
            })
            return
        }

        const isFolder = await invoke('is_folder', { path: mod.path }).catch((error) => {
            loggingStore.logError(`An error occurred while checking if mod path is a folder for "${mod.name}":`, error)
            return false
        })

        if (!isFolder) {
            notificationStore.add({
                type: 'error',
                persist: false,
                closable: true,
                title: t('modsTab.notifications.openModFolder.error.notDirectory.title'),
                message: t('modsTab.notifications.openModFolder.error.notDirectory.message', { modName: mod.name }),
                duration: 5000,
            })
            return
        }

        await openPath(mod.path)
    }

    const MAX_PREVIEW_MODS = 12

    function previewMods(mods: BD2Mod | BD2Mod[]) {
        const modsArray = mods instanceof Array ? mods : [mods]

        if (modsArray.length === 0) {
            loggingStore.logDebug("No mods to preview")
            return
        }

        if (modsArray.length > MAX_PREVIEW_MODS) {
            notificationStore.add({
                type: "warn",
                persist: false,
                closable: true,
                title: t("modsTab.notifications.previewMod.tooMany.title"),
                message: t("modsTab.notifications.previewMod.tooMany.message", { max: MAX_PREVIEW_MODS }),
                duration: 5000
            })
            loggingStore.logDebug(`Too many mods to preview: ${modsArray.length} (max ${MAX_PREVIEW_MODS})`)
            return
        }

        const modNames = modsArray.map(mod => mod.name)

        loggingStore.logDebug(`Previewing mods: ${modNames.join(', ')}`);

        modsStore.previewMods(modNames).then(() => {
            loggingStore.logDebug(`Mods previewed successfully: ${modNames.join(', ')}`);
        }).catch((error) => {
            // errors that can happen: just some errors like no permission to open the file, or the file doesn't exist anymore, or the file is not a valid mod file
            // no custom errors here
            let errorMsg = getErrorMessage(t, error);

            notificationStore.add({
                type: "error",
                closable: true,
                title: t("modsTab.notifications.previewMod.error.title"),
                message: errorMsg,
                duration: 5000
            })

            loggingStore.logError(`An error occured while previewing the mods ${modNames.join(', ')}: ${JSON.stringify(error)}`);
        })
    }

    return {
        enableMods,
        disableMods,
        toggleMods,
        renameMod,
        setModAuthor,
        previewMods,
        openModFolder
    }
}
