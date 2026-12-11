<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Eye, TriangleAlert } from '@lucide/vue';

import { BD2ModExtended } from '../../../stores/mods';
import type { Thumbnail } from '../../../thumbnails/modThumbnail';

import ModThumbnail from '../../../thumbnails/ModThumbnail.vue';
import Tooltip from '../../../components/common/Tooltip.vue';
import ModActionsMenu from '../ModActionsMenu.vue';

const props = defineProps<{
    mod: BD2ModExtended;
    layout?: 'rows' | 'cards';
    toggleDisabled: boolean;
    previewDisabled: boolean;
}>();

const emit = defineEmits<{
    toggle: [];
    preview: [];
    openImage: [frames: Thumbnail[], frame: 1 | 2];
    showInList: [];
    openFolder: [];
    rename: [];
    editAuthor: [];
    deleteMod: [];
}>();

const { t } = useI18n();
const compact = computed(() => props.layout === 'rows');

const frames = ref<Thumbnail[]>([]);
const frame = ref<1 | 2>(1);

watch(() => props.mod.name, () => {
    frames.value = [];
    frame.value = 1;
});

function nextFrame() {
    frame.value = frame.value === 1 ? 2 : 1;
}

const conflictText = computed(() => {
    const names = props.mod.conflictingMods.map(other => other.name).join(', ');
    return t('charactersTab.characterModal.conflictTooltip', { mods: names });
});
</script>

<template>
    <article class="relative min-w-0 overflow-hidden rounded-lg border bg-surface-card"
        :class="[mod.enabled ? 'border-accent' : 'border-border-default', compact
            ? 'grid grid-cols-[84px_minmax(0,1fr)] grid-rows-[1fr_auto] min-h-26'
            : layout === 'cards' ? 'flex flex-col w-full' : 'flex flex-col w-40 h-[325px]']">
        <div class="relative shrink-0 overflow-hidden bg-surface-input" :class="compact
            ? 'row-span-2' : layout === 'cards' ? 'h-37' : 'h-[214px]'">
            <button type="button" class="block size-full cursor-zoom-in disabled:cursor-default focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent"
                :class="{ 'opacity-50': !mod.enabled }"
                :disabled="frames.length === 0"
                :title="$t('charactersTab.characterModal.viewImage')"
                :aria-label="$t('charactersTab.characterModal.viewImage')"
                @click="emit('openImage', frames, frame)">
                <ModThumbnail :name="mod.name" :alt="mod.name" :frame="frame" fill-cutscenes
                    @frames="loaded => frames = loaded" />
            </button>
            <button v-if="frames.length > 1" type="button"
                class="absolute right-1.5 bottom-1.5 h-6 px-[7px] rounded border border-border-default bg-surface-input text-text-primary text-[11px] font-medium tabular-nums cursor-pointer hover:bg-state-hover"
                :title="$t('charactersTab.characterModal.switchThumbnail')"
                @click="nextFrame">
                {{ frame }}/{{ frames.length }}
            </button>
        </div>

        <ModActionsMenu :mod-name="mod.name" :disabled="toggleDisabled"
            @show-in-list="emit('showInList')" @open-folder="emit('openFolder')" @rename="emit('rename')"
            @edit-author="emit('editAuthor')" @delete-mod="emit('deleteMod')" />

        <div class="shrink-0 px-2.5 pt-2 pb-[9px]" :class="{ 'h-[71px]': !layout }">
            <h3 class="h-9 text-[13px] leading-[18px] font-semibold line-clamp-2 wrap-anywhere"
                :class="mod.enabled ? 'text-text-primary' : 'text-text-secondary'"
                :title="mod.name">
                <span v-if="mod.isNew"
                    class="mr-1.5 text-mod-new font-extrabold text-[12.5px] tracking-[0.3px] [text-shadow:0_0_6px_var(--color-mod-new-glow)]">
                    {{ $t('modsTab.modlist.newTag') }}
                </span>
                {{ mod.name }}
            </h3>
            <p v-if="mod.author" class="mt-0.5 text-xs leading-4 truncate text-text-secondary" :title="mod.author">
                {{ mod.author }}
            </p>
            <p v-else class="mt-0.5 text-xs leading-4 truncate text-text-secondary italic">
                {{ $t('charactersTab.characterModal.unknownAuthor') }}
            </p>
        </div>

        <div class="flex items-center shrink-0" :class="compact ? 'h-8' : 'h-[38px] border-t border-border-default'">
            <button type="button" role="switch" :aria-checked="mod.enabled"
                class="relative ml-2.5 w-8 h-[18px] shrink-0 rounded-full border cursor-pointer disabled:opacity-50 disabled:cursor-default"
                :class="mod.enabled ? 'bg-accent border-transparent hover:bg-accent-hover' : 'bg-surface-input border-border-strong hover:border-text-secondary'"
                :disabled="toggleDisabled"
                :title="mod.enabled ? $t('charactersTab.characterModal.disableMod') : $t('charactersTab.characterModal.enableMod')"
                :aria-label="mod.enabled ? $t('charactersTab.characterModal.disableMod') : $t('charactersTab.characterModal.enableMod')"
                @click="emit('toggle')">
                <span class="absolute top-0.5 left-0.5 size-3 rounded-full transition-transform"
                    :class="mod.enabled ? 'translate-x-3.5 bg-white' : 'bg-text-secondary'" />
            </button>

            <Tooltip v-if="mod.conflictingMods.length > 0" :text="conflictText" class="mx-auto">
                <span tabindex="0"
                    class="inline-flex items-center gap-[3px] h-7 px-0.5 rounded text-[10.5px] text-[color-mix(in_srgb,var(--color-text-secondary)_68%,var(--color-warning))] hover:bg-state-hover cursor-default">
                    <TriangleAlert class="size-[11px]" />
                    {{ $t('charactersTab.characterModal.conflict') }}
                </span>
            </Tooltip>

            <button type="button"
                class="grid place-items-center size-7 mr-[5px] rounded text-text-secondary cursor-pointer hover:bg-state-hover hover:text-text-primary disabled:opacity-50 disabled:cursor-default"
                :class="mod.conflictingMods.length > 0 ? 'ml-0' : 'ml-auto'"
                :disabled="previewDisabled"
                :title="$t('charactersTab.characterModal.previewMod')"
                :aria-label="$t('charactersTab.characterModal.previewMod')"
                @click="emit('preview')">
                <Eye class="size-4" />
            </button>
        </div>
    </article>
</template>
