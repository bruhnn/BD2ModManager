<script setup lang="ts">
import { Ellipsis } from '@lucide/vue'

import { useI18n } from 'vue-i18n'
import { Menu, MenuButton, MenuItem, MenuItems } from '@headlessui/vue'

defineProps<{
    modName: string
    disabled: boolean
}>()

const emit = defineEmits<{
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
</script>

<template>
    <Menu>
        <MenuButton type="button" :disabled="disabled"
            :aria-label="t('charactersTab.characterPage.modActions', { name: modName })"
            :title="t('charactersTab.characterPage.modActions', { name: modName })"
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
</template>
