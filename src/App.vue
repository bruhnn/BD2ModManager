<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted } from "vue"
import { useElementSize } from "@vueuse/core"
import { listen } from "@tauri-apps/api/event"
import { storeToRefs } from "pinia"
import { useI18n } from "vue-i18n"

import { getCurrentWindow } from "@tauri-apps/api/window"

import { useSettingsStore } from "./stores/settings"
import { useModsStore } from "./stores/mods"
import { useNotificationStore } from "./stores/notification"
import { usePreferencesStore } from "./stores/preferences"
import { generateMissingThumbnails } from "./thumbnails/modThumbnail"

import { useAppInitializer } from "./composables/useAppInit"
import { usePreviewModChanges } from "./composables/usePreviewModChanges"
import { provideHeader } from "./composables/useHeader"
import { useDev } from "./composables/useDev.ts"
import { useConfirm } from "./plugins/ConfirmService"

import Titlebar from "./components/Titlebar.vue"
import Header from "./components/Header.vue"
import Sidebar from "./components/sidebar/Sidebar.vue"
import PreviewPanel from "./components/preview/PreviewPanel.vue"
import { invoke } from "@tauri-apps/api/core"
import WelcomeModal from "./components/modals/WelcomeModal.vue"
import UpdateAvailableModal from "./components/modals/UpdateAvailableModal.vue"
import ToastContainer from "./components/toast/ToastContainer.vue"
import ModsDeleteFailedModal from "./components/modals/ModsDeleteFailedModal.vue"
import ConfirmationDialog from "./components/common/ConfirmationDialog.vue"
import SyncModal from "./components/modals/SyncModal.vue"
import LogsModal from "./components/modals/LogsModal.vue"
import WhatsNewModal from "./components/modals/WhatsNewModal.vue"
import { useThemesStore } from "./stores/themes.ts"
import { useLoggingStore } from "./stores/logging.ts"
import ConflictModal from "./components/modals/ConflictModal.vue"
import OldSpineModsModal from "./components/modals/OldSpineModsModal.vue"
import ModAlreadyExistsModal from "./components/modals/ModAlreadyExistsModal.vue"

const { t, locale } = useI18n()

const settingsStore = useSettingsStore()
const themesStore = useThemesStore()
const { settings } = storeToRefs(settingsStore)

const { initialize } = useAppInitializer()

const confirm = useConfirm()
const modsStore = useModsStore()

const { isDev } = useDev()

let unlistenClose: (() => void) | null = null
let unlistenPreviewShow: (() => void) | null = null

const preferences = usePreferencesStore()
const notifications = useNotificationStore()
const isPreviewOpen = ref(false)
const workspace = ref<HTMLElement>()
const { width: workspaceWidth } = useElementSize(workspace)

watch([() => preferences.cutsceneThumbnailsRegeneratedAt, isPreviewOpen], ([requestedAt, open], [previousRequest], onCleanup) => {
  if (!open || requestedAt === previousRequest) return

  const id = notifications.add({
    type: "info",
    message: t("settingsTab.interface.sections.thumbnails.queued"),
  })

  onCleanup(() => notifications.remove(id))
})

watch(
  [
    () => modsStore.mods,
    isPreviewOpen,
    () => preferences.cutsceneThumbnailBackgrounds,
    () => preferences.cutsceneThumbnailsRegeneratedAt,
  ],
  ([mods, previewOpen], _, onCleanup) => {
    if (previewOpen) return

    const controller = new AbortController()
    onCleanup(() => controller.abort())

    void generateMissingThumbnails(mods.map(mod => mod.name), controller.signal, modsStore.modsDiscovered)
  },
  { immediate: true },
)

function showPreview() {
  isPreviewOpen.value = true
}

async function openPreviewInWindow() {
  isPreviewOpen.value = false
  await invoke("open_previewer_window").catch(error => useLoggingStore().logError("Could not open the Preview window:", error))
}

usePreviewModChanges()
provideHeader()

watch(
  () => [settings.value.theme, themesStore.availableThemes] as const,
  ([theme]) => {
    const html = document.documentElement
    const valid = theme && themesStore.availableThemes.some(t => t.value === theme)
    html.setAttribute("data-theme", valid ? theme : "dark-3")

    // theme can be in the list but have no colors (not loaded, file removed, broken)
    // Check that its colors exist before to not fuck with app colors
    const styles = getComputedStyle(html)
    if (!styles.getPropertyValue("--surface-app").trim() || !styles.getPropertyValue("--text-primary").trim()) {
      useLoggingStore().logWarning(`Theme ${theme} has no colors, falling back to dark-3`)
      html.setAttribute("data-theme", "dark-3")
    }

    localStorage.setItem("PREVIEW_THEME", html.getAttribute("data-theme")!)
  },
  { immediate: true, deep: true, flush: "post" },
)

watch(
  () => settings.value.language,
  (newLanguage) => {
    locale.value = newLanguage || "en_US"
    localStorage.setItem("PREVIEW_LANGUAGE", locale.value)
  },
  { immediate: true }
)

onMounted(async () => {
  if (!isDev.value) {
    document.addEventListener("contextmenu", (event) => event.preventDefault())
  }

  unlistenPreviewShow = await listen("preview:show", showPreview)

  const currentWindow = getCurrentWindow()

  unlistenClose = await currentWindow.onCloseRequested(async (event) => {
    event.preventDefault()
    if (modsStore.isSyncing) return
    if (!modsStore.isSyncNeeded) {
      currentWindow.destroy()
      return
    }

    const result = await confirm.confirm({
      title: t('app.confirmations.exit.title'),
      message: t('app.confirmations.exit.message'),
      acceptButton: { label: t('app.confirmations.exit.actions.exit') },
      rejectButton: { label: t('common.actions.cancel') },
    })

    if (result.confirmed && !modsStore.isSyncing) currentWindow.destroy()
  })

  await initialize()
})

onUnmounted(() => {
  unlistenClose?.()
  unlistenPreviewShow?.()
})
</script>

<template>
  <main  class="w-full h-full overflow-hidden text-sm select-none flex flex-col bg-surface-app text-text-primary">
    <div class="absolute bg-[image:var(--bg-image-app)] inset-0 bg-cover bg-center opacity-25 pointer-events-none">
    </div>
    <Titlebar />
    

    <div class="flex-1 flex overflow-hidden min-h-0">
      <Sidebar />

      <div ref="workspace" class="flex flex-1 min-w-0">
        <div class="flex-1 min-w-0 flex flex-col overflow-hidden min-h-0">
          <Header />
          <div class="flex-1 overflow-hidden min-h-0">
            <router-view v-slot="{ Component }">
              <transition name="fade" mode="out-in">
                <keep-alive :include="['ModsTab', 'CharactersTab']">
                  <component :is="Component" class="h-full" />
                </keep-alive>
              </transition>
            </router-view>
          </div>
        </div>

        <PreviewPanel v-if="isPreviewOpen" :available-width="workspaceWidth" @close="isPreviewOpen = false" @open-in-window="openPreviewInWindow" />
      </div>
    </div>

    <ConfirmationDialog />
    <!-- <ToastContainer position="top-left" />
    <ToastContainer position="top-right" />
    <ToastContainer position="top-center"/>
    <ToastContainer position="bottom-left" />
    <ToastContainer position="bottom-right" /> -->
    <!-- <ToastContainer position="top-right" /> -->
    <ToastContainer position="bottom-center" />


    <!-- global modals -->
    <WelcomeModal />
    <UpdateAvailableModal />
    <SyncModal />
    <LogsModal />
    <WhatsNewModal />
    <ModsDeleteFailedModal />

    <ConflictModal />
    <OldSpineModsModal />
    <ModAlreadyExistsModal />
  </main>
</template>
<style></style>
