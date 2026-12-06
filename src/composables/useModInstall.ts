import { open } from '@tauri-apps/plugin-dialog'
import { getErrorMessage } from '../utils/errors'
import { useI18n } from 'vue-i18n'
import { useLoggingStore } from '../stores/logging'
import { ExistingModAction, InstallModResult, ModComparison, useModsStore } from '../stores/mods'
import { useNotificationStore } from '../stores/notification'
import { globalModals } from './useGlobalModals'

const ARCHIVE_FORMATS = ['rar', 'zip', '7z']

export interface ModExistsChoice {
  action: ExistingModAction | 'cancel'
  backup: boolean
  applyToAll: boolean
}

function getModName(path: string): string {
  return path.replace(/[\\/]+$/, '').split(/[\\/]/).pop() ?? 'UNKNOWN'
}

interface ModAlreadyExistsDetails {
  mod_name: string
  comparison: ModComparison
}

// details of the ModAlreadyExists install error, null for any other error
function getModAlreadyExistsDetails(error: unknown): ModAlreadyExistsDetails | null {
  if (typeof error !== 'object' || error === null) return null

  const appError = error as { parent?: string, type?: string, details?: ModAlreadyExistsDetails }
  if (appError.parent !== 'ModInstallError' || appError.type !== 'ModAlreadyExists') return null
  if (!appError.details?.comparison) return null

  return appError.details
}

// composable because modstab and cahracters tab will both need to install mods, and we want to keep the logic in one place
export function useModInstall() {
  const modsStore = useModsStore()
  const loggingStore = useLoggingStore()
  const notificationStore = useNotificationStore()
  const { t } = useI18n()

  function askWhatToDo(modName: string, comparison: ModComparison, remaining: number): Promise<ModExistsChoice> {
    return new Promise((resolve) => {
      globalModals.modAlreadyExists.showModal({ modName, comparison, remaining, resolve })
    })
  }

  function notifyInstalled(result: InstallModResult) {
    const modName = result.mod.name
    const action = result.appliedAction

    if (action === 'overwrite' || action === 'merge') {
      const backupPath = result.backupPath

      notificationStore.add({
        type: 'success',
        closable: true,
        duration: backupPath ? 15000 : undefined,
        title: t('modsTab.notifications.installMod.updated.title'),
        message: action === 'overwrite'
          ? t('modsTab.notifications.installMod.updated.overwritten', { modName })
          : t('modsTab.notifications.installMod.updated.merged', { modName }),
        action: backupPath
          ? { label: t('modsTab.notifications.installMod.updated.undo'), onClick: () => undo(modName, backupPath) }
          : undefined,
      })
      return
    }

    notificationStore.add({
      type: 'success',
      closable: true,
      title: t('modsTab.notifications.installMod.success.title'),
      message: t('modsTab.notifications.installMod.success.message', { modName })
    })
  }

  function notifyError(modName: string, error: unknown) {
    loggingStore.logError("Error installing mod:", JSON.stringify(error))

    notificationStore.add({
      closable: true,
      title: t('modsTab.notifications.installMod.error.title', { modName }),
      message: getErrorMessage(t, error),
      type: 'error'
    })
  }

  async function undo(modName: string, backupPath: string) {
    try {
      await modsStore.restoreModBackup(modName, backupPath)
      notificationStore.add({
        type: 'success',
        closable: true,
        title: t('modsTab.notifications.installMod.restored.title'),
        message: t('modsTab.notifications.installMod.restored.message', { modName })
      })
    } catch (error) {
      loggingStore.logError("Error restoring mod backup:", JSON.stringify(error))
      notificationStore.add({
        type: 'error',
        closable: true,
        title: t('modsTab.notifications.installMod.restored.errorTitle', { modName }),
        message: getErrorMessage(t, error)
      })
    }
    checkSyncNeeded()
  }

  function checkSyncNeeded() {
    modsStore.checkIsSyncNeeded().catch(error => loggingStore.logError("Failed to check if sync is needed:", error))
  }

  async function installMods(paths: string[]) {
    // the choice made with "apply to all" is used for the rest of this batch
    let choiceForAll: ModExistsChoice | null = null
    const installedMods: string[] = []
    let updatedInstalledMod = false

    for (let index = 0; index < paths.length; index++) {
      const path = paths[index]
      const modName = getModName(path)
      loggingStore.logDebug("Installing mod:", path)

      // the action only matters when the name is taken, other mods install normally
      let action: ExistingModAction | null = null
      let backup = false
      if (choiceForAll && choiceForAll.action !== 'cancel') {
        action = choiceForAll.action
        backup = choiceForAll.backup
      }

      let result: InstallModResult
      try {
        result = await modsStore.installMod(path, action, backup)
      } catch (error) {
        const existing = getModAlreadyExistsDetails(error)
        if (!existing) {
          notifyError(modName, error)
          continue
        }

        // only reached without an action: no choice yet, or "cancel" for all
        let choice: ModExistsChoice | null = choiceForAll
        if (!choice) {
          choice = await askWhatToDo(existing.mod_name, existing.comparison, paths.length - index - 1)
          if (choice.applyToAll) {
            choiceForAll = choice
          }
        }

        if (choice.action === 'cancel') {
          loggingStore.logDebug("Skipped installing mod, it already exists:", modName)
          continue
        }

        try {
          result = await modsStore.installMod(path, choice.action, choice.backup)
        } catch (secondError) {
          notifyError(modName, secondError)
          continue
        }
      }

      notifyInstalled(result)

      installedMods.push(result.mod.name)
      if (result.appliedAction === 'overwrite' || result.appliedAction === 'merge') {
        updatedInstalledMod = true
      }
    }

    if (installedMods.length > 0) {
      modsStore.checkOldSpineMods({ onlyMods: installedMods })
    }
    if (updatedInstalledMod) {
      checkSyncNeeded()
    }
  }

  async function installMod(path: string) {
    await installMods([path])
  }

  async function installFromZip() {
    const selected = await open({
      multiple: true,
      filters: [{ name: 'Archive Files', extensions: ARCHIVE_FORMATS }]
    })

    loggingStore.logDebug("Selected files for mod installation from archive:", selected)
    if (!selected || selected.length === 0) return

    await installMods(selected)
  }

  async function installFromFolder() {
    const selected = await open({
      directory: true,
      multiple: true
    })

    loggingStore.logDebug("Selected folders for mod installation:", selected)
    if (!selected || selected.length === 0) {
      loggingStore.logWarning("Folder path is empty.")
      return
    }

    await installMods(selected)
  }

  return {
    installMod,
    installMods,
    installFromZip,
    installFromFolder
  }
}
