<script setup lang="ts">
import { AlertOctagon, AlertTriangle, Bell, Check, Info, X } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { useNotificationStore, type Notification } from '../stores/notification'
import { formatDate, formatDateTime } from '../utils/formatDate'

import Popover from './common/Popover.vue'

const { t, locale } = useI18n()
const notificationStore = useNotificationStore()

const savedNotifications = computed(() => [...notificationStore.notifications].reverse())

const hasRunning = computed(() => notificationStore.progressNotifications.length > 0)

const runningProgress = computed(() => {
    const known = notificationStore.progressNotifications.filter(p => p.progress !== null)
    if (known.length === 0) return null

    let total = 0
    for (const item of known) {
        total += item.progress ?? 0
    }
    return total / known.length
})

const RING_LENGTH = 2 * Math.PI * 10

const ringOffset = computed(() => {
    const progress = runningProgress.value ?? 25
    return RING_LENGTH - RING_LENGTH * Math.min(progress, 100) / 100
})

function handleToggle(toggle: () => void, isOpen: boolean) {
    if (!isOpen) {
        notificationStore.markAllAsRead()
    }
    toggle()
}

function handleAction(notification: Notification) {
    notification.action?.onClick()
}

function formatTime(createdAt: number | undefined) {
    if (!createdAt) return ''
    return formatDate(new Date(createdAt), 'relative', locale.value)
}

function formatFullTime(createdAt: number | undefined) {
    if (!createdAt) return ''
    return formatDateTime(new Date(createdAt), locale.value)
}
</script>

<template>
    <Popover placement="bottom-end">
        <template #trigger="{ toggle, isOpen }">
            <button type="button"
                class="group flex items-center gap-1 md:gap-2 cursor-pointer hover:bg-accent-hover hover:text-text-on-accent rounded-sm px-2.5 py-1 transition-colors duration-200"
                :class="{ 'bg-state-active': isOpen }"
                :title="t('titlebar.notifications.title')" :aria-expanded="isOpen"
                @click="handleToggle(toggle, isOpen)">
                <span class="relative w-[1.25em] h-[1.25em]">
                    <Bell class="w-full h-full" />

                    <svg v-if="hasRunning" class="absolute -inset-[3px] w-[calc(100%+6px)] h-[calc(100%+6px)] -rotate-90"
                        :class="{ 'animate-spin': runningProgress === null }" viewBox="0 0 24 24" aria-hidden="true">
                        <circle cx="12" cy="12" r="10" fill="none" stroke-width="2" class="stroke-border-default" />
                        <circle cx="12" cy="12" r="10" fill="none" stroke-width="2" stroke-linecap="round"
                            class="stroke-accent group-hover:stroke-text-on-accent transition-[stroke-dashoffset] duration-150"
                            :stroke-dasharray="RING_LENGTH" :stroke-dashoffset="ringOffset" />
                    </svg>

                    <span v-if="notificationStore.unreadCount > 0"
                        class="absolute -top-0.5 -right-0.5 w-2 h-2 rounded-full bg-accent ring-2 group-hover:bg-text-on-accent group-hover:ring-accent-hover"
                        :class="isOpen ? 'ring-state-active' : 'ring-surface-app'" />
                </span>

                <span class="hidden min-[1152px]:inline font-semibold text-sm">
                    {{ t('titlebar.notifications.title') }}
                </span>
            </button>
        </template>

        <template #default="{ close }">
            <div
                class="w-96 max-w-[calc(100vw-1rem)] overflow-hidden rounded-md border border-border-default bg-surface-popover shadow-lg">
                <div class="flex items-center justify-between gap-3 border-b border-border-default px-3 py-2">
                    <h2 class="text-sm font-semibold text-text-primary">
                        {{ t('titlebar.notifications.title') }}
                    </h2>

                    <div class="flex items-center gap-2">
                        <button v-if="savedNotifications.length > 0" type="button"
                            class="rounded-sm px-1.5 py-0.5 text-xs text-text-secondary transition-colors hover:bg-state-hover hover:text-text-primary cursor-pointer"
                            @click="notificationStore.clear()">
                            {{ t('titlebar.notifications.clearAll') }}
                        </button>
                        <button type="button"
                            class="rounded-sm p-0.5 text-text-secondary transition-colors hover:bg-state-hover hover:text-text-primary cursor-pointer"
                            :aria-label="t('common.actions.close')" @click="close">
                            <X class="size-4" />
                        </button>
                    </div>
                </div>

                <div class="max-h-[min(32rem,calc(100vh-6rem))] overflow-y-auto">
                    <template v-if="hasRunning">
                        <p class="px-3 pt-2 pb-1 text-xs font-semibold text-text-secondary">
                            {{ t('titlebar.notifications.inProgress') }}
                        </p>

                        <div class="divide-y divide-border-subtle">
                            <div v-for="item in notificationStore.progressNotifications" :key="item.id" class="px-3 py-2.5">
                                <p class="truncate text-sm font-medium text-text-primary" :title="item.title">
                                    {{ item.title }}
                                </p>
                                <p v-if="item.message" class="mt-0.5 text-xs text-text-secondary">
                                    {{ item.message }}
                                </p>

                                <div class="mt-2 h-1.5 overflow-hidden rounded-full bg-border-default">
                                    <div v-if="item.progress === null" class="h-full w-full animate-pulse rounded-full bg-accent" />
                                    <div v-else class="h-full rounded-full bg-accent transition-[width] duration-150"
                                        :style="{ width: `${Math.min(item.progress, 100)}%` }" />
                                </div>

                                <div class="mt-1.5 flex items-center justify-between gap-3 text-xs text-text-secondary">
                                    <span class="truncate font-mono" :title="item.details">{{ item.details }}</span>
                                    <span v-if="item.progress !== null" class="shrink-0 font-mono tabular-nums">
                                        {{ Math.round(item.progress) }}%
                                    </span>
                                </div>
                            </div>
                        </div>

                        <div v-if="savedNotifications.length > 0" class="border-t border-border-default" />
                    </template>

                    <div v-if="savedNotifications.length > 0" class="divide-y divide-border-subtle">
                        <div v-for="notification in savedNotifications" :key="notification.id"
                            class="group/item flex items-start gap-3 px-3 py-2.5">
                            <AlertOctagon v-if="notification.type === 'error'" class="size-4 shrink-0 mt-0.5 text-error" />
                            <AlertTriangle v-else-if="notification.type === 'warn'" class="size-4 shrink-0 mt-0.5 text-warning" />
                            <Check v-else-if="notification.type === 'success'" class="size-4 shrink-0 mt-0.5 text-success" />
                            <Info v-else class="size-4 shrink-0 mt-0.5 text-info" />

                            <div class="grow min-w-0">
                                <p class="text-sm font-medium text-text-primary wrap-break-word">
                                    {{ notification.title }}
                                </p>
                                <p v-if="notification.message" class="mt-0.5 text-xs text-text-secondary wrap-break-word">
                                    {{ notification.message }}
                                </p>

                                <div class="mt-1.5 flex items-center gap-3">
                                    <button v-if="notification.action" type="button"
                                        class="text-xs font-medium text-accent hover:text-accent-hover hover:underline cursor-pointer"
                                        @click="handleAction(notification)">
                                        {{ notification.action.label }}
                                    </button>
                                    <span class="text-xs text-text-muted" :title="formatFullTime(notification.createdAt)">
                                        {{ formatTime(notification.createdAt) }}
                                    </span>
                                </div>
                            </div>

                            <button type="button"
                                class="shrink-0 rounded-sm p-0.5 text-text-secondary opacity-0 transition-opacity group-hover/item:opacity-100 hover:bg-state-hover hover:text-text-primary cursor-pointer"
                                :aria-label="t('common.actions.close')" @click="notificationStore.remove(notification.id)">
                                <X class="size-3.5" />
                            </button>
                        </div>
                    </div>

                    <p v-if="!hasRunning && savedNotifications.length === 0"
                        class="px-3 py-6 text-center text-sm text-text-secondary">
                        {{ t('titlebar.notifications.empty') }}
                    </p>
                </div>
            </div>
        </template>
    </Popover>
</template>
