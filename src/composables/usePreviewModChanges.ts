import { onMounted, onUnmounted } from "vue"
import { listen, type UnlistenFn } from "@tauri-apps/api/event"
import { type BD2Mod, useModsStore } from "../stores/mods"

export function usePreviewModChanges() {
    const modsStore = useModsStore()
    let unlisten: UnlistenFn | undefined
    let disposed = false

    onMounted(async () => {
        unlisten = await listen<BD2Mod[]>("preview-mods-changed", ({ payload }) => {
            modsStore.applyPreviewModChanges(payload)
        })
        if (disposed) unlisten()
    })

    onUnmounted(() => {
        disposed = true
        unlisten?.()
    })
}
