<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted, watch } from 'vue'
import { NOTIFICATION_ICON_COLORS, NOTIFICATION_ICONS, type Notification } from '../../stores/notification'
import { X } from '@lucide/vue'

// w-fit max-w-[calc(100vw-2rem)] sm:max-w-3xl
// noti fixed? w-80 max-w-[calc(100vw-2rem)]

const props = defineProps<{
    toast: Notification
}>()

const emit = defineEmits<{
    close: [id: number]
}>()

const icon = computed(() => props.toast.icon ?? NOTIFICATION_ICONS[props.toast.type])

const progress = ref(100)
const isHovered = ref(false)

let animationFrame: number | null = null
let startedAt = 0
let remaining = 0

onMounted(() => {
    resetProgress()
})

onUnmounted(() => {
    cancelProgress()
})

watch(() => props.toast.duration, () => {
    resetProgress()
})

function close() {
    cancelProgress()
    emit('close', props.toast.id)
}

function handleAction() {
    props.toast.action?.onClick()
    close()
}

function startProgress() {
    const duration = props.toast.duration
    if (!duration || remaining <= 0 || animationFrame !== null) return
    const totalDuration = duration

    startedAt = performance.now()

    function animate(time: number) {
        const currentRemaining = Math.max(remaining - (time - startedAt), 0)
        progress.value = currentRemaining / totalDuration * 100

        if (currentRemaining > 0) {
            animationFrame = requestAnimationFrame(animate)
        } else {
            remaining = 0
            animationFrame = null
            progress.value = 0
            close()
        }
    }

    animationFrame = requestAnimationFrame(animate)
}

function pauseProgress() {
    if (animationFrame === null || !props.toast.duration) return

    remaining = Math.max(remaining - (performance.now() - startedAt), 0)
    progress.value = remaining / props.toast.duration * 100
    cancelProgress()
}

function cancelProgress() {
    if (animationFrame !== null) cancelAnimationFrame(animationFrame)
    animationFrame = null
}

function resetProgress() {
    cancelProgress()
    remaining = props.toast.duration ?? 0
    progress.value = 100

    if (!isHovered.value) startProgress()
}

function handleMouseEnter() {
    isHovered.value = true
    pauseProgress()
}

function handleMouseLeave() {
    isHovered.value = false
    startProgress()
}

</script>

<template>
    <div :class="[
        'w-fit max-w-[calc(100vw-2rem)] sm:max-w-3xl',
        'rounded-md border border-border-default bg-surface-popover shadow-lg text-sm overflow-hidden'
    ]" @mouseenter="handleMouseEnter" @mouseleave="handleMouseLeave">
        <div class="flex items-start gap-3 p-3">
            <span class="relative w-4 h-4 shrink-0 mt-0.5">
                <component :is="icon" class="absolute inset-0 text-text-secondary w-4 h-4" />
                <svg class="absolute inset-0 w-0 h-0 overflow-visible" aria-hidden="true">
                    <defs>
                        <clipPath :id="`clip-toast-${toast.id}`" clipPathUnits="objectBoundingBox">
                            <rect x="0" y="0" :width="Math.min(Math.max(progress / 100 + 0.08, 0), 1)" height="1" />
                        </clipPath>
                    </defs>
                </svg>
                <component :is="icon" class="absolute inset-0 w-4 h-4" :class="toast.iconClass ?? NOTIFICATION_ICON_COLORS[toast.type]"
                    :style="{ clipPath: `url(#clip-toast-${toast.id})` }" />
            </span>

            <div class="grow min-w-0 overflow-hidden">
                <p class="font-medium text-text-primary wrap-break-word">
                    {{ toast.title }}
                </p>

                <p v-if="toast.message" class="text-text-secondary text-xs mt-0.5 wrap-break-word">
                    {{ toast.message }}
                </p>

                <button v-if="toast.action" type="button"
                    class="mt-2 max-w-full text-xs font-medium text-accent wrap-break-word hover:text-accent-hover hover:underline cursor-pointer"
                    @click="handleAction">
                    {{ toast.action.label }}
                </button>
            </div>

            <button v-if="toast.closable !== false" @click="close"
                class="text-text-secondary self-center hover:text-text-primary transition-colors shrink-0 cursor-pointer">
                <X class="w-4 h-4" />
            </button>
        </div>

        <!-- <div v-if="toast.duration" class="h-1 bg-border-default">
            <div class="h-full bg-accent" :style="{ width: `${progress}%` }" />
        </div> -->
    </div>
</template>
