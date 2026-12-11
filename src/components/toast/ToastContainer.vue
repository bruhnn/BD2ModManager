<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useNotificationStore } from '../../stores/notification'
import Toast from './Toast.vue'

const notificationStore = useNotificationStore()

const { toasts } = storeToRefs(notificationStore)

const props = withDefaults(
    defineProps<{
        position?:
        | 'top-left'
        | 'top-right'
        | 'bottom-left'
        | 'bottom-right'
        | 'top-center'
        | 'bottom-center'
    }>(),
    {
        position: 'top-right',
    }
)

const config = computed(() => {
    switch (props.position) {
        case 'top-left':
            return {
                classes: 'top-4 left-4 items-start',
                alignment: 'items-start',
                transition: 'toast-left',
            }

        case 'top-right':
            return {
                classes: 'top-4 right-4 items-end',
                alignment: 'items-end',
                transition: 'toast-right',
            }

        case 'bottom-left':
            return {
                classes: 'bottom-4 left-4 items-start',
                alignment: 'items-start',
                transition: 'toast-left',
            }

        case 'bottom-right':
            return {
                classes: 'bottom-4 right-4 items-end',
                alignment: 'items-end',
                transition: 'toast-right',
            }

        case 'top-center':
            return {
                classes: 'top-4 left-1/2 -translate-x-1/2 items-center',
                alignment: 'items-center',
                transition: 'toast-top',
            }

        case 'bottom-center':
            return {
                classes: 'bottom-4 left-1/2 -translate-x-1/2 items-center',
                alignment: 'items-center',
                transition: 'toast-bottom',
            }

        default:
            return {
                classes: 'top-4 right-4 items-end',
                alignment: 'items-end',
                transition: 'toast-right',
            }
    }
})

function onLeave(el: Element) {
    const elem = el as HTMLElement
    elem.style.height = `${elem.offsetHeight}px`
    requestAnimationFrame(() => {
        elem.style.height = '0'
        elem.style.marginTop = '0'
    })
}

// [TODO] fix close/enter animation of others position but bottom-center
// fix order of toasts on top (newest on top instead of bottom)
</script>

<template>
    <Teleport to="body">
        <div :class="`fixed pointer-events-none z-60 ${config.classes}`">
            <TransitionGroup :name="config.transition" tag="div" :class="['relative flex flex-col', config.alignment]" @leave="onLeave">
                <Toast v-for="toast in toasts" :key="toast.id" :toast="toast"
                    class="mt-3 first:mt-0 pointer-events-auto" @close="notificationStore.closeToast" />
            </TransitionGroup>
        </div>
    </Teleport>
</template>

<style scoped>
.toast-left-move,
.toast-right-move,
.toast-top-move,
.toast-bottom-move {
    transition: transform 200ms ease-in-out;
}

.toast-left-enter-active,
.toast-right-enter-active,
.toast-top-enter-active,
.toast-bottom-enter-active {
    transition: opacity 200ms ease-in-out, transform 200ms ease-in-out;
}

.toast-left-leave-active,
.toast-right-leave-active,
.toast-top-leave-active,
.toast-bottom-leave-active {
    transition: opacity 200ms ease-in-out, transform 200ms ease-in-out, height 200ms ease-in-out, margin 200ms ease-in-out;
    overflow: hidden;
}

.toast-right-enter-from,
.toast-right-leave-to {
    opacity: 0;
    transform: translateY(100%);
}


.toast-left-enter-from,
.toast-left-leave-to {
    opacity: 0;
    transform: translateY(100%);
}

.toast-top-enter-from,
.toast-top-leave-to {
    opacity: 0;
    transform: translateY(-100%);
}

.toast-bottom-enter-from,
.toast-bottom-leave-to {
    opacity: 0;
    transform: translateY(100%);
}
</style>
