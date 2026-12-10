<script setup lang="ts">
import { Ellipsis, Eye, TriangleAlert } from '@lucide/vue'

import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { Menu, MenuButton, MenuItem, MenuItems } from '@headlessui/vue'

import type { BD2ModExtended } from '../../stores/mods'

import { characterModType } from './useCharacterMods'

import Tooltip from '../../components/common/Tooltip.vue'

const props = defineProps<{
    mod: BD2ModExtended
    toggleDisabled: boolean
    frame: 1 | 2
    frameCount: number
}>()

const emit = defineEmits<{
    toggle: []
    preview: []
    openImage: []
    switchFrame: []
    showInList: []
    openFolder: []
    rename: []
    editAuthor: []
    deleteMod: []
}>()

const { t } = useI18n()

const menuItems = [
    { label: 'showInList', action: () => emit('showInList') },
    { label: 'openModFolder', action: () => emit('openFolder') },
    { label: 'renameMod', action: () => emit('rename') },
    { label: 'changeModAuthor', action: () => emit('editAuthor') },
    { label: 'deleteMod', action: () => emit('deleteMod') },
]

const author = computed(() => props.mod.author?.trim())
const type = computed(() => characterModType(props.mod))

const conflictText = computed(() => {
    const names = props.mod.conflictingMods.map(other => other.name).join(', ')
    return t('charactersTab.characterModal.conflictTooltip', { mods: names })
})
</script>

<template>
    <article class="relative flex min-w-0 flex-col overflow-hidden rounded-lg border bg-surface-card"
        :class="mod.enabled ? 'border-accent' : 'border-border-default'">
        <div class="relative aspect-[6/5] shrink-0 overflow-hidden bg-surface-input">
            <button type="button" class="block size-full cursor-zoom-in focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent"
                :class="{ 'opacity-50': !mod.enabled }"
                :title="$t('charactersTab.characterModal.viewImage')" :aria-label="$t('charactersTab.characterModal.viewImage')"
                @click="emit('openImage')">
                <slot />
            </button>
            <button v-if="frameCount > 1" type="button"
                class="absolute right-1.5 bottom-1.5 h-6 px-[7px] rounded border border-border-default bg-surface-input text-text-primary text-[11px] font-medium tabular-nums cursor-pointer hover:bg-state-hover"
                :title="$t('charactersTab.characterModal.switchThumbnail')"
                @click="emit('switchFrame')">
                {{ frame }}/{{ frameCount }}
            </button>
        </div>

        <Menu>
            <MenuButton type="button" :disabled="toggleDisabled"
                :aria-label="t('charactersTab.characterPage.modActions', { name: mod.name })"
                :title="t('charactersTab.characterPage.modActions', { name: mod.name })"
                class="absolute top-1 right-1 grid size-7 cursor-pointer place-items-center rounded bg-transparent text-text-primary focus-visible:outline-2 focus-visible:outline-accent disabled:opacity-50">
                <Ellipsis class="size-4" />
            </MenuButton>
            <MenuItems class="absolute top-9 right-1 z-10 max-h-[calc(100%_-_2.5rem)] overflow-y-auto w-max max-w-[calc(100%-0.5rem)] rounded-md border border-border-default bg-surface-popover p-1 shadow-md focus:outline-none">
                <MenuItem v-for="item in menuItems" :key="item.label" v-slot="{ active }">
                    <button type="button" class="block w-full cursor-pointer rounded px-2 py-1.5 text-left text-xs"
                        :class="{ 'bg-state-hover': active, 'text-error': item.label === 'deleteMod' }" @click="item.action">
                        {{ t('modsTab.modlist.contextMenu.' + item.label) }}
                    </button>
                </MenuItem>
            </MenuItems>
        </Menu>

        <div class="shrink-0 px-2.5 pt-2 pb-[9px]">
            <h3 class="h-9 text-[13px] leading-[18px] font-semibold line-clamp-2 wrap-anywhere"
                :class="mod.enabled ? 'text-text-primary' : 'text-text-secondary'"
                :title="mod.name">
                <span v-if="mod.isNew"
                    class="mr-1.5 text-mod-new font-extrabold text-[12.5px] tracking-[0.3px] [text-shadow:0_0_6px_var(--color-mod-new-glow)]">
                    {{ t('modsTab.modlist.newTag') }}
                </span>
                {{ mod.name }}
            </h3>
            <p class="mt-0.5 flex items-baseline gap-2 text-xs leading-4 text-text-secondary">
                <span class="min-w-0 flex-1 truncate" :title="author || t('charactersTab.characterModal.unknownAuthor')">
                    {{ author || '-' }}
                </span>
                <span v-if="type" class="shrink-0">
                    {{ t('charactersTab.modTypes.' + type.toLowerCase()) }}
                </span>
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
                    class="inline-flex items-center gap-[3px] h-7 px-2 rounded text-[10.5px] text-[color-mix(in_srgb,var(--color-text-secondary)_68%,var(--color-warning))] hover:bg-state-hover cursor-default">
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
