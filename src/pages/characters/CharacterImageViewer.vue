<script setup lang="ts">
import { computed, nextTick, ref } from 'vue';
import { X } from '@lucide/vue';
import type { Thumbnail } from '../../thumbnails/modThumbnail';

const viewerDialog = ref<HTMLDialogElement>()
const viewer = ref<{ name: string, frames: Thumbnail[], frame: 1 | 2 }>()

async function open(name: string, frames: Thumbnail[], frame: 1 | 2) {
    viewer.value = { name, frames, frame }
    await nextTick()
    viewerDialog.value?.showModal()
}

function closeViewer() {
    viewerDialog.value?.close()
}

function nextViewerFrame() {
    if (!viewer.value) return
    viewer.value.frame = viewer.value.frame === 1 ? 2 : 1
}

defineExpose({ open, isOpen: computed(() => !!viewer.value) })
</script>

<template>
    <dialog ref="viewerDialog"
        class="m-auto p-0 overflow-hidden rounded-lg border border-border-strong bg-surface-input text-text-primary max-w-[calc(100vw-24px)] max-h-[calc(100dvh-24px)] backdrop:bg-[rgb(9_11_17/0.86)]"
        @click.self="closeViewer"
        @keydown.esc.stop
        @close="viewer = undefined">
        <template v-if="viewer">
            <div class="flex items-center justify-between gap-3 py-[5px] pr-[7px] pl-3 bg-surface-dialog border-b border-border-default">
                <span class="text-xs font-medium truncate">{{ viewer.name }}</span>
                <button type="button" class="grid place-items-center size-7 shrink-0 rounded text-text-secondary cursor-pointer hover:bg-state-hover hover:text-text-primary"
                    :title="$t('common.actions.close')" :aria-label="$t('common.actions.close')"
                    @click="closeViewer">
                    <X class="size-4" />
                </button>
            </div>
            <div class="relative grid place-items-center">
                <img :src="viewer.frames[viewer.frame - 1]?.url ?? viewer.frames[0]?.url" :alt="viewer.name"
                    class="block max-w-[calc(100vw-28px)] max-h-[calc(100dvh-74px)] object-contain" />
                <button v-if="viewer.frames.length > 1" type="button"
                    class="absolute right-2 bottom-2 h-6 px-[7px] rounded border border-border-default bg-surface-input text-text-primary text-[11px] font-medium tabular-nums cursor-pointer hover:bg-state-hover"
                    :title="$t('charactersTab.characterModal.switchThumbnail')"
                    @click="nextViewerFrame">
                    {{ viewer.frame }}/{{ viewer.frames.length }}
                </button>
            </div>
        </template>
    </dialog>
</template>
