import { defineStore } from "pinia"
import { readonly, ref } from "vue"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

interface SupporterInfo {
    is_supporter: boolean,
    access_until: string | null,
}

export const useSupporterStore = defineStore("supporter", () => {
    const isSupporter = ref(false)

    async function load() {
        const info = await invoke<SupporterInfo>("get_supporter_status")
        isSupporter.value = info.is_supporter

        await listen<SupporterInfo>("supporter-changed", (event) => {
            isSupporter.value = event.payload.is_supporter
        })
    }

    return {
        isSupporter: readonly(isSupporter),
        load,
    }
})
