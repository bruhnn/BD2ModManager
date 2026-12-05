<script setup lang="ts">
import { onUnmounted, ref } from 'vue';
import { ExternalLink, X } from '@lucide/vue';

import PreviewEmbed from './PreviewEmbed.vue';

const WIDTH_KEY = 'previewPanelWidth';
const MIN_WIDTH = 360;

defineEmits<{ close: []; openInWindow: [] }>();

function loadWidth() {
    try {
        return Number(localStorage.getItem(WIDTH_KEY)) || 520;
    } catch {
        return 520;
    }
}

const width = ref(loadWidth());
const resizing = ref(false);

function onPointerMove(event: PointerEvent) {
    const max = window.innerWidth - 400;
    width.value = Math.min(max, Math.max(MIN_WIDTH, window.innerWidth - event.clientX));
}

function stopResize() {
    resizing.value = false;
    window.removeEventListener('pointermove', onPointerMove);
    window.removeEventListener('pointerup', stopResize);
    try {
        localStorage.setItem(WIDTH_KEY, String(width.value));
    } catch {}
}

function startResize() {
    resizing.value = true;
    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', stopResize);
}

onUnmounted(stopResize);
</script>

<template>
    <aside data-preview-panel class="relative flex flex-col shrink-0 min-h-0 border-l border-border-default bg-surface-app" :style="{ width: `${width}px` }">
        <div class="absolute -left-1 top-0 bottom-0 w-2 cursor-col-resize z-10" @pointerdown.prevent="startResize" />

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
