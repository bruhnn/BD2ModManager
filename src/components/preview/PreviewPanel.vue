<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useLocalStorage } from '@vueuse/core';
import { ExternalLink, X } from '@lucide/vue';

import PreviewEmbed from './PreviewEmbed.vue';

const MIN_PANEL_WIDTH = 280;
const DEFAULT_PANEL_WIDTH = 520;
const MIN_MOD_LIST_WIDTH = 220;
const props = defineProps<{ availableWidth: number }>();
defineEmits<{ close: []; openInWindow: [] }>();
const resizing = ref(false);

const savedWidth = useLocalStorage('previewPanelWidth', DEFAULT_PANEL_WIDTH);
const preferredWidth = ref(Number.isFinite(savedWidth.value) && savedWidth.value > 0
    ? savedWidth.value
    : DEFAULT_PANEL_WIDTH);

const width = computed(() => {
    const maxWidth = Math.max(0, props.availableWidth - MIN_MOD_LIST_WIDTH);
    return Math.min(maxWidth, Math.max(MIN_PANEL_WIDTH, preferredWidth.value));
});

watch(width, (pixels) => {
    if (pixels > 0) savedWidth.value = pixels;
}, { immediate: true });

function onPointerMove(event: PointerEvent) {
    const right = (event.currentTarget as HTMLElement).parentElement!.getBoundingClientRect().right;
    preferredWidth.value = right - event.clientX;
}

function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    resizing.value = true;
}
</script>

<template>
    <aside data-preview-panel class="relative flex flex-col shrink-0 min-h-0 border-l border-border-default bg-surface-app" :style="{ width: `${width}px` }">
        <div class="absolute -left-1 top-0 bottom-0 w-2 touch-none cursor-col-resize z-10"
            @pointerdown.prevent="startResize" @pointermove="resizing && onPointerMove($event)" @lostpointercapture="resizing = false; preferredWidth = width" />

        <div class="flex items-center gap-2 h-8.5 pl-2.5 pr-1.5 border-b border-border-subtle text-text-secondary">
            <button
                type="button"
                class="shrink-0 hover:text-accent cursor-pointer"
                :aria-label="$t('previewPanel.close')"
                :title="$t('previewPanel.close')"
                @click="$emit('close')"
            >
                <X class="size-4" />
            </button>
            <span class="flex-1 min-w-0 truncate text-[13px] font-medium">{{ $t('previewPanel.title') }}</span>
            <button
                type="button"
                class="shrink-0 inline-flex items-center gap-1.5 h-6 px-2 rounded-xs text-xs hover:bg-state-hover hover:text-text-primary cursor-pointer"
                @click="$emit('openInWindow')"
            >
                <ExternalLink class="size-3.5" />
                {{ $t('previewPanel.openInWindow') }}
            </button>
        </div>

        <PreviewEmbed class="flex-1 min-h-0" :class="{ 'pointer-events-none': resizing }" />
    </aside>
</template>
