import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { defineStore } from 'pinia';
import { computed, readonly, ref } from 'vue';
import { Character, useCharactersStore } from './characters';
import { useLoggingStore } from './logging';
import { useDebounceFn } from '@vueuse/core';
import { useSettingsStore } from './settings';
import { useProfilesStore } from './profiles';
import { useNotificationStore } from './notification';
import { getErrorMessage } from '../utils/errors';
import { useI18n } from 'vue-i18n';
import { SyncResult } from '../composables/useModSyncEvents';
import { useSyncStateStore } from './syncState';
import { isInstallingAppUpdate } from '../composables/useUpdater';
import { globalModals } from '../composables/useGlobalModals';

export type BD2ModType =
    | { type: 'Standing'; id: string }
    | { type: 'Cutscene'; id: string }
    | { type: 'Scene'; id: string }
    | { type: 'NPC'; id: string }
    | { type: 'Dating'; id: string; real_id: string }
    | { type: 'Minigame' };

export interface BD2Mod {
    path: string,
    name: string,
    displayName: string,
    modType: BD2ModType,
    errors: readonly string[],
    conflictsWith: readonly string[],
    enabled: boolean,
    author?: string,
    addedAt?: number,
    isNew: boolean,
}

export interface BD2ModExtended extends BD2Mod {
    character?: Character
    conflictingMods: readonly BD2Mod[]
}

export interface ModDeleteError {
    type: "ModNotFound" | "PathNotFound" | "Io"
    details: {
        mod_name?: string
        path?: string
        kind?: string
    } | null
    message: string
}

export interface DeleteModsProgress {
    current: number,
    total: number,
    modName: string,
}

export interface DeleteModsResult {
    mods: BD2Mod[],
    deleted: readonly string[],
    failed: Record<string, ModDeleteError>,
}

export interface RestoreModsResult {
    enabled: number,
    skipped: number,
}

export type ExistingModAction = 'overwrite' | 'merge' | 'keepBoth'

export interface ModVersionInfo {
    fileCount: number,
    size: number,
    modified: number | null,
    spineVersion: string | null,
}

// details of the ModAlreadyExists install error
export interface ModComparison {
    installed: ModVersionInfo,
    incoming: ModVersionInfo,
}

export interface InstallModResult {
    mod: BD2Mod,
    // null when no installed mod had the same name
    appliedAction: ExistingModAction | null,
    backupPath: string | null,
}

export interface OldSpineMod {
    modName: string,
    displayName: string,
    files: string[],
}

export interface OldSpineModsInfo {
    mods: OldSpineMod[],
    defaultBackupDirectory: string,
}

export interface ConvertSpineProgress {
    phase: 'backup' | 'convert',
    done: number,
    total: number,
}

export interface ConvertSpineResult {
    converted: string[],
    failed: { modName: string, file: string, error: string }[],
    backupPath: string | null,
    backupError: string | null,
}

// export function isError

export const useModsStore = defineStore('mods', () => {
    const { t } = useI18n()
    const settingsStore = useSettingsStore()
    const charactersStore = useCharactersStore()
    const loggingStore = useLoggingStore()
    const notificationStore = useNotificationStore()

    const modsCache = ref<Map<string, BD2Mod>>(new Map())
    // true once the mods folder was scanned, so the list has every installed mod
    const modsDiscovered = ref(false)

    const autoSyncMs = computed(() => settingsStore.settings.autoSyncModsDelay)

    // is syncing or unsycing too
    const isSyncing = ref(false);
    const isSyncNeeded = ref(false);
    const isSyncBlocked = computed(() => {
        return settingsStore.settings.useGameFolderAsStaging && settingsStore.settings.gameDirectory !== null

        // if (!settingsStore.settings.gameDirectory) return true
        // if (!settingsStore.settings.stagingDirectory) return true

        // let gameMods = `${settingsStore.settings.gameDirectory}/BepInEx/plugins/BrownDustX/mods`
        // let staging = settingsStore.settings.stagingDirectory
        
        // const normalizePath = (path: string) => {
        
        // const normalized = path.replace(/\\/g, '/').replace(/\/+$/, '');
        // return /^[a-z]:/i.test(normalized) ? normalized.toLowerCase() : normalized;
        // };

        // const stagingPath = normalizePath(staging);
        // const gameModsPath = normalizePath(gameMods);

        // if (
        //     stagingPath === gameModsPath ||
        //     stagingPath.startsWith(`${gameModsPath}/`) ||
        //     gameModsPath.startsWith(`${stagingPath}/`)
        // ) {
        //     return true
        // }
    })

    const debouncedSync = useDebounceFn(async () => {
        if (!settingsStore.settings.autoSyncMods || settingsStore.settings.useGameFolderAsStaging) return;

        loggingStore.logDebug("Auto-syncing mods.");

        if (isSyncing.value) {
            loggingStore.logDebug("Sync in progress, skipping auto-sync.");
            return;
        }

        try {
            await syncMods();
        } catch (error) {
            loggingStore.logError(`An error occurred while auto-syncing mods: ${JSON.stringify(error)}`);

            notificationStore.add({
                type: "error",
                title: t("modsTab.notifications.autoSync.error.title"),
                message: getErrorMessage(t, error)
            });
        }
    }, autoSyncMs)

    const mods = computed<BD2Mod[]>(() => {
        return getMods()
    })

    const extendedMods = computed<BD2ModExtended[]>(() => {
        return getMods().map((mod) => {
            let character: Character | undefined = undefined;

            if (mod.modType && (mod.modType.type == "Cutscene" || mod.modType.type == "Standing")) {
                character = charactersStore.getCharacterById(mod.modType.id) ?? undefined
            } else if (mod.modType && mod.modType.type == "Dating") {
                character = charactersStore.getCharacterByDatingId(mod.modType.id) ?? undefined
            } else if (mod.modType && mod.modType.type == "NPC") {
                character = charactersStore.getCharacterByNpcId(mod.modType.id) ?? undefined
            }

            let conflictingMods: BD2Mod[] = []

            if (mod.enabled && mod.conflictsWith.length > 0) {
                mod.conflictsWith.forEach((modName) => {
                    let conflictingMod = getModByName(modName)
                    if (conflictingMod && conflictingMod.enabled) {
                        conflictingMods.push(conflictingMod)
                    }
                })
            }

            return { ...mod, character, conflictingMods }
        })
    })

    function getMods(): BD2Mod[] {
        return Array.from(modsCache.value.values());
    }

    function setMods(newMods: BD2Mod[]) {
        modsCache.value = new Map(newMods.map(m => [m.name, m]))
    }

    function updateMods(mods: BD2Mod[]) {
        mods.forEach((mod) => {
            modsCache.value.set(mod.name, mod)
        })
    }

    function getModByName(name: string): BD2Mod | undefined {
        return modsCache.value.get(name);
    }

    function setModsState(modNames: string[], state: boolean) {
        for (let modName of modNames) {
            let mod = getModByName(modName)
            if (mod) {
                mod.enabled = state
            }
        }
    }

    async function discoverMods(options: { clearNewTags?: boolean } = {}): Promise<BD2Mod[]> {
        const mods = await invoke<BD2Mod[]>("discover_mods", { clearNewTags: options.clearNewTags ?? false })
        setMods(mods)
        modsDiscovered.value = true
        await checkIsSyncNeeded()
        return mods
    }

    async function enableMods(modNames: string[]): Promise<BD2Mod[]> {
        const previousStates = modNames.map(name => ({
            name,
            enabled: getModByName(name)?.enabled
        }))

        setModsState(modNames, true)

        try {
            const mods = await invoke<BD2Mod[]>("enable_mods", { modNames })
            updateMods(mods)
            debouncedSync()
            checkIsSyncNeeded()
            return mods
        } catch (error) {
            for (const mod of previousStates) {
                if (mod.enabled !== undefined) {
                    setModsState([mod.name], mod.enabled)
                }
            }

            // with the game folder as staging some mods may have been moved before the error
            if (settingsStore.settings.useGameFolderAsStaging) {
                await discoverMods().catch(e => loggingStore.logError('Failed to refresh mods after a failed toggle:', e))
            }

            throw error
        }
    }

    async function restoreEnabledModsFromGame(): Promise<RestoreModsResult> {
        const result = await invoke<RestoreModsResult>("restore_enabled_mods_from_game")
        try {
            await discoverMods()
            await useProfilesStore().loadProfiles()
        } catch (error) {
            loggingStore.logError('Failed to refresh mods after restoring enabled mods:', error)
        }
        return result
    }

    async function disableMods(modNames: string[]): Promise<BD2Mod[]> {
        const previousStates = modNames.map(name => ({
            name,
            enabled: getModByName(name)?.enabled
        }))

        setModsState(modNames, false)

        try {
            const mods = await invoke<BD2Mod[]>("disable_mods", { modNames })
            updateMods(mods)
            debouncedSync()
            checkIsSyncNeeded()
            return mods
        } catch (error) {
            for (const mod of previousStates) {
                if (mod.enabled !== undefined) {
                    setModsState([mod.name], mod.enabled)
                }
            }

            // with the game folder as staging some mods may have been moved before the error
            if (settingsStore.settings.useGameFolderAsStaging) {
                await discoverMods().catch(e => loggingStore.logError('Failed to refresh mods after a failed toggle:', e))
            }

            throw error
        }
    }
    async function previewMods(modNames: string[]): Promise<void> {
        return invoke("preview_mods", { modNames })
    }

    // without an action it fails with ModAlreadyExists when a mod with the same name is installed
    async function installMod(path: string, action: ExistingModAction | null = null, backup = true): Promise<InstallModResult> {
        const result = await invoke<InstallModResult>("install_mod", { path, action, backup })
        updateMods([result.mod])
        return result
    }

    async function restoreModBackup(modName: string, backupPath: string): Promise<BD2Mod> {
        const mod = await invoke<BD2Mod>("restore_mod_backup", { modName, backupPath })
        updateMods([mod])
        return mod
    }

    async function deleteMods(modNames: string[], onProgress?: (progress: DeleteModsProgress) => void): Promise<DeleteModsResult> {
        const channel = new Channel<DeleteModsProgress>()
        if (onProgress) channel.onmessage = onProgress
        const result = await invoke<DeleteModsResult>("delete_mods", { modNames, onProgress: channel })
        console.log("DeleteModsResult:", result)
        if (result.deleted.length > 0) {
            // only updates the mods list if at least one mod was deleted, otherwise it will be the same as before
            setMods(result.mods)
            debouncedSync()
            checkIsSyncNeeded()
        }
        return result
    }

    async function renameMod(modName: string, newName: string): Promise<BD2Mod> {
        const mod = await invoke<BD2Mod>("rename_mod", { modName, newName })
        if (mod) {
            // add the new mod
            updateMods([mod])
            // remove the old mod
            modsCache.value.delete(modName)
        }
        await useProfilesStore().loadProfiles()
        debouncedSync()
        checkIsSyncNeeded()
        return mod
    }

    async function syncMods(removeUnmanagedMods: boolean = false): Promise<SyncResult | undefined> {
        if (isInstallingAppUpdate.value) return
        if (isSyncing.value) {
            // add to queue or just log?
            // raise an error?
            // let the backend handle it? raise an error etc
            loggingStore.logDebug("Sync in progress, skipping sync.");
            return
        }

        if (isSyncBlocked.value) {
            loggingStore.logDebug("Sync is blocked due to settings, skipping sync. Probably you enabled 'Use game folder as staging' and the game directory is set, which blocks sync.");
            return
        }

        debouncedSync.cancel()

        isSyncing.value = true;
        try {
            await useSyncStateStore().ready
            let result = await invoke<SyncResult>("sync_mods", { removeUnmanagedMods })
            
            return result
        } finally {
            if (removeUnmanagedMods) {
                try {
                    await discoverMods()
                } catch (error) {
                    loggingStore.logError('Failed to refresh mods after sync:', error)
                }
            }
            try {
                await checkIsSyncNeeded()
            } catch (error) {
                loggingStore.logError('Failed to check if sync is needed:', error)
            }
            isSyncing.value = false;
        }
    }

    async function checkOldSpineMods(options: { onlyMods?: string[], manual?: boolean } = {}) {
        let info: OldSpineModsInfo
        try {
            info = await invoke<OldSpineModsInfo>("get_old_spine_mods")
        } catch (error) {
            loggingStore.logError('Failed to look for Spine 4.1 mods:', JSON.stringify(error))
            if (options.manual) {
                notificationStore.add({
                    type: 'error',
                    closable: true,
                    title: t('modsTab.modals.oldSpineMods.title'),
                    message: getErrorMessage(t, error),
                })
            }
            return
        }
        const mods = options.onlyMods
            ? info.mods.filter((mod) => options.onlyMods!.includes(mod.modName))
            : info.mods

        if (!mods.length) {
            if (options.manual) {
                notificationStore.add({
                    type: 'success',
                    closable: true,
                    title: t('modsTab.modals.oldSpineMods.title'),
                    message: t('modsTab.modals.oldSpineMods.nothing'),
                })
            }
            return
        }

        globalModals.oldSpineMods.showModal({ mods, defaultBackupDirectory: info.defaultBackupDirectory })
    }

    async function convertOldSpineMods(
        modNames: string[],
        backupDirectory: string | null,
        onProgress?: (progress: ConvertSpineProgress) => void,
    ): Promise<ConvertSpineResult> {
        const channel = new Channel<ConvertSpineProgress>()
        if (onProgress) channel.onmessage = onProgress
        const result = await invoke<ConvertSpineResult>("convert_old_spine_mods", { modNames, backupDirectory, onProgress: channel })
        if (result.converted.length) {
            await discoverMods()
            debouncedSync()
            checkIsSyncNeeded()
        }
        return result
    }

    async function unsyncMods(removeUnmanagedMods: boolean = false): Promise<SyncResult | undefined> {
        if (isInstallingAppUpdate.value) return
        if (isSyncing.value) {
            loggingStore.logDebug("Sync in progress, skipping unsync.");
            return;
        }

        debouncedSync.cancel()

        isSyncing.value = true;
        try {
            await useSyncStateStore().ready
            let result = await invoke<SyncResult>("unsync_mods", { removeUnmanagedMods })
            
            return result
        } finally {
            if (removeUnmanagedMods) {
                try {
                    await discoverMods()
                } catch (error) {
                    loggingStore.logError('Failed to refresh mods after unsync:', error)
                }
            }
            try {
                await checkIsSyncNeeded()
            } catch (error) {
                loggingStore.logError('Failed to check if sync is needed:', error)
            }
            isSyncing.value = false;
        }
    }

    async function checkIsSyncNeeded(): Promise<boolean> {
        let result = await invoke<boolean>("is_sync_needed")
        isSyncNeeded.value = result
        return result
    }

    async function setModAuthor(modNames: string | string[], author: string | null): Promise<BD2Mod[]> {
        const names = Array.isArray(modNames) ? modNames : [modNames]
        const mods = await invoke<BD2Mod[]>("set_mod_author", { modNames: names, author })
        updateMods(mods)
        return mods
    }

    function applyPreviewModChanges(mods: BD2Mod[]) {
        updateMods(mods)
        debouncedSync()
        checkIsSyncNeeded().catch(error => loggingStore.logError("Failed to check if sync is needed:", error))
    }

    // events
    listen<BD2Mod[]>("mods-changed", async () => {
        loggingStore.logDebug("Mods changed, reloading the mod list.")

        await discoverMods()
    })

    return {
        mods: readonly(mods),
        extendedMods: readonly(extendedMods),
        isSyncing: readonly(isSyncing),
        isSyncNeeded: readonly(isSyncNeeded),
        isSyncBlocked: readonly(isSyncBlocked),
        discoverMods,
        modsDiscovered,
        applyPreviewModChanges,
        enableMods,
        disableMods,
        restoreEnabledModsFromGame,
        previewMods,
        installMod,
        restoreModBackup,
        syncMods,
        unsyncMods,
        setModAuthor,
        checkIsSyncNeeded,
        deleteMods,
        renameMod,
        checkOldSpineMods,
        convertOldSpineMods
    }
})
