import { defineStore } from "pinia";
import { AlertOctagon, AlertTriangle, Check, Info } from "@lucide/vue"
import { computed, markRaw, readonly, ref, shallowReadonly, type Component } from "vue";

export interface Notification {
    id: number,
    type: "info" | "success" | "error" | "warn" ,
    icon?: Component,
    iconClass?: string,
    title?: string,
    message?: string,
    duration?: number,
    closable?: boolean,
    action?: {
        label: string,
        onClick: () => void
    },
    persist?: boolean,
    showToast?: boolean,
    createdAt?: number,
    unread?: boolean,
}

export interface NotificationProgress {
    id: number,
    title?: string,
    message?: string,
    details?: string,
    progress: number | null, // null means indeterminate
    unread: boolean,
}

export const NOTIFICATION_ICONS = {
    success: Check,
    error: AlertOctagon,
    warn: AlertTriangle,
    info: Info,
}

export const NOTIFICATION_ICON_COLORS = {
    success: "text-success",
    error: "text-error",
    warn: "text-warning",
    info: "text-info",
}

const DEFAULT_DURATION = {
    error: 10000,
    warn: 8000,
    info: 5000,
    success: 5000,
}

const PERSIST_BY_DEFAULT = {
    error: true,
    warn: true,
    info: false,
    success: false,
}

export const useNotificationStore = defineStore("notification", () => {
    const progressNotifications = ref<NotificationProgress[]>([])
    const notifications = ref<Notification[]>([])
    const toasts = ref<Notification[]>([])
    let nextId = 0

    function add(notification: Omit<Notification, "id">) {
        const id = ++nextId
        const duration = notification.duration ?? DEFAULT_DURATION[notification.type]
        const showToast = notification.showToast ?? true
        const persist = !showToast || (notification.persist ?? PERSIST_BY_DEFAULT[notification.type])
        const createdAt = Date.now()
        const unread = notification.unread ?? true
        const icon = notification.icon ? markRaw(notification.icon) : undefined

        if (showToast) {
            toasts.value.push({ ...notification, id, icon, duration, persist, showToast, createdAt, unread })
        }

        if (persist) {
            notifications.value.push({ ...notification, id, icon, duration, persist, showToast, createdAt, unread })
        }

        return id
    }

    function closeToast(id: number) {
        toasts.value = toasts.value.filter(n => n.id !== id)
    }

    function remove(id: number) {
        notifications.value = notifications.value.filter(n => n.id !== id)
        toasts.value = toasts.value.filter(n => n.id !== id)
    }

    function clear() {
        notifications.value = [];
    }

    function addProgress(notification: Omit<NotificationProgress, "id" | "unread">) {
        const id = ++nextId
        progressNotifications.value.push({ ...notification, id, unread: true })
        return id
    }

    function updateProgress(id: number, progress: Partial<Omit<NotificationProgress, "id" | "unread">>) {
        const index = progressNotifications.value.findIndex(n => n.id === id)
        if (index !== -1) {
            progressNotifications.value[index] = { ...progressNotifications.value[index], ...progress }
        }
    }
    
    function removeProgress(id: number) {
        progressNotifications.value = progressNotifications.value.filter(n => n.id !== id);
    }

    function markAsRead(id: number) {
        const notification = notifications.value.find(n => n.id === id)
            ?? progressNotifications.value.find(n => n.id === id)
        if (notification) {
            notification.unread = false
        }
    }

    function markAllAsRead() {
        notifications.value.forEach(n => n.unread = false)
        progressNotifications.value.forEach(n => n.unread = false)
    }

    const unreadCount = computed(() =>
        notifications.value.filter(n => n.unread).length +
        progressNotifications.value.filter(n => n.unread).length
    )

    return {
        progressNotifications: readonly(progressNotifications),
        notifications: shallowReadonly(notifications),
        toasts: shallowReadonly(toasts),
        unreadCount,
        add,
        remove,
        clear,
        closeToast,
        markAsRead,
        markAllAsRead,

        addProgress,
        updateProgress,
        removeProgress
    }
})
