<script setup lang="ts">
import { Eye, TriangleAlert } from '@lucide/vue'

import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { BD2ModExtended } from '../../stores/mods'

import Tooltip from '../../components/common/Tooltip.vue'

const props = defineProps<{
    mod: BD2ModExtended
    toggleDisabled: boolean
}>()

const emit = defineEmits<{
    toggle: []
    preview: []
    openImage: []
}>()

const { t } = useI18n()

const conflictText = computed(() => {
    const names = props.mod.conflictingMods.map(other => other.name).join(', ')
    return t('charactersTab.characterModal.conflictTooltip', { mods: names })
})
</script>

<template>
    <article class="flex min-w-0 flex-col overflow-hidden rounded-lg border bg-surface-card"
        :class="mod.enabled ? 'border-accent' : 'border-border-default'">
        <div class="relative aspect-[6/5] shrink-0 overflow-hidden bg-surface-input">
            <button type="button" class="block size-full cursor-zoom-in focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent"
                :class="{ 'opacity-50': !mod.enabled }"
                :title="$t('charactersTab.characterModal.viewImage')" :aria-label="$t('charactersTab.characterModal.viewImage')"
                @click="emit('openImage')">
                <slot />
            </button>
        </div>

        <div class="shrink-0 px-2.5 pt-2 pb-[9px]">
            <h3 class="h-9 text-[13px] leading-[18px] font-semibold line-clamp-2 wrap-anywhere"
                :class="mod.enabled ? 'text-text-primary' : 'text-text-secondary'"
                :title="mod.name">
                {{ mod.name }}
            </h3>
            <p v-if="mod.author" class="mt-0.5 text-xs leading-4 truncate text-text-secondary" :title="mod.author">
                {{ mod.author }}
            </p>
            <p v-else class="mt-0.5 text-xs leading-4 truncate text-text-secondary italic">
                {{ $t('charactersTab.characterModal.unknownAuthor') }}
            </p>
        </div>

        <div class="flex h-[38px] shrink-0 items-center border-t border-border-default">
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
                :title="$t('charactersTab.characterModal.previewMod')"
                :aria-label="$t('charactersTab.characterModal.previewMod')"
                @click="emit('preview')">
                <Eye class="size-4" />
            </button>
        </div>
    </article>
</template>
