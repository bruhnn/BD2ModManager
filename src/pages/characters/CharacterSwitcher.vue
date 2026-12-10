<script setup lang="ts">
import { ChevronLeft, ChevronRight } from '@lucide/vue'

import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { Character } from '../../stores/characters'

import Button from '../../components/common/Button.vue'
import Image from '../../components/common/Image.vue'

export interface CharacterChoice {
    character: Character
    name: string
    head: string
    current: boolean
}

const props = defineProps<{
    choices: CharacterChoice[]
    showHeads: boolean
    showNames: boolean
}>()

const emit = defineEmits<{
    select: [character: Character]
}>()

const { t } = useI18n()

const currentIndex = computed(() => props.choices.findIndex(choice => choice.current))

const previous = computed(() => currentIndex.value > 0 ? props.choices[currentIndex.value - 1] : undefined)
const next = computed(() => currentIndex.value >= 0 ? props.choices[currentIndex.value + 1] : undefined)

const previousLabel = computed(() => {
    const label = t('charactersTab.characterPage.previous')
    return previous.value ? `${label} (${previous.value.name})` : label
})

const nextLabel = computed(() => {
    const label = t('charactersTab.characterPage.next')
    return next.value ? `${label} (${next.value.name})` : label
})
</script>

<template>
    <nav class="flex items-center gap-1" :aria-label="t('charactersTab.title')">
        <Button :icon="ChevronLeft" variant="text" class="size-8 justify-center px-0!"
            :disabled="!previous" :tooltip="previousLabel" :aria-label="previousLabel"
            @click="previous && emit('select', previous.character)" />

        <template v-if="showHeads">
            <button v-for="choice in choices" :key="choice.character.character" type="button"
                :aria-current="choice.current ? 'page' : undefined" :title="choice.name"
                class="flex h-[34px] items-center gap-1.5 rounded-md border border-transparent text-xs text-text-secondary cursor-pointer hover:bg-state-hover hover:text-text-primary focus-visible:outline-2 focus-visible:outline-accent aria-[current=page]:border-accent aria-[current=page]:font-semibold aria-[current=page]:text-text-primary"
                :class="showNames ? 'max-w-34 pr-2 pl-0.5' : 'w-[34px] justify-center'"
                @click="emit('select', choice.character)">
                <Image :src="choice.head" alt="" error-src="/characters/heads/050001.png"
                    class="size-7 shrink-0 object-contain scale-120" />
                <span v-if="showNames" class="truncate">{{ choice.name }}</span>
            </button>
        </template>

        <Button :icon="ChevronRight" variant="text" class="size-8 justify-center px-0!"
            :disabled="!next" :tooltip="nextLabel" :aria-label="nextLabel"
            @click="next && emit('select', next.character)" />
    </nav>
</template>
