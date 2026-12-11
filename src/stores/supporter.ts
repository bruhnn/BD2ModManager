import { defineStore } from "pinia"
import { readonly, ref } from "vue"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { Heart } from "@lucide/vue"
import { i18n } from "../i18n"
import { useNotificationStore } from "./notification"

interface SupporterInfo {
    is_supporter: boolean,
    access_until: string | null,
}

export const useSupporterStore = defineStore("supporter", () => {
    const isSupporter = ref(false)

    function addThanksNotification() {
        useNotificationStore().add({
            type: "success",
            icon: Heart,
            iconClass: "text-accent",
            title: i18n.global.t("titlebar.supporterThanks"),
            showToast: false,
            unread: false,
        })
    }

    async function load() {
        const info = await invoke<SupporterInfo>("get_supporter_status")
        isSupporter.value = info.is_supporter

        if (info.is_supporter) {
            addThanksNotification()
        }

        await listen<SupporterInfo>("supporter-changed", (event) => {
            if (!isSupporter.value && event.payload.is_supporter) {
                addThanksNotification()
            }
            isSupporter.value = event.payload.is_supporter
        })
    }

    return {
        isSupporter: readonly(isSupporter),
        load,
    }
})
