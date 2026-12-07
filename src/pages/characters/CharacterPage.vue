<script setup lang="ts">
import { Columns3 } from '@lucide/vue'

import { computed, ref, watch } from 'vue'
import { useLocalStorage } from '@vueuse/core'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'

import { convertFileSrc } from '@tauri-apps/api/core'

import { useCharactersStore } from '../../stores/characters'
import { useModsStore } from '../../stores/mods'

import { useHeader } from '../../composables/useHeader'
import { useModActions } from '../../composables/useModActions'
import { getCharName, useLang } from '../../utils/formatCharName'
import { useCharacterMods } from './useCharacterMods'

import Button from '../../components/common/Button.vue'
import Image from '../../components/common/Image.vue'
import Slider from '../../components/common/Slider.vue'
import Modal from '../../components/common/Modal.vue'
import CharacterPageModCard from './CharacterPageModCard.vue'

const props = defineProps<{ characterId: string }>()

const { t } = useI18n()
const router = useRouter()
const lang = useLang()

const charactersStore = useCharactersStore()
const modsStore = useModsStore()

const { toggleMods, previewMods } = useModActions()

const elementColors = { dark: '#9481a7', fire: '#9c3f42', water: '#379fff', wind: '#5d8e6a', light: '#aa9c6e' }
const types = ['All', 'Standing', 'Cutscene', 'Dating'] as const

const cardWidth = useLocalStorage('character-page-card-width', 176)
const filter = ref<typeof types[number]>('All')
const showArtwork = ref(false)

const costume = computed(() => charactersStore.getCharacterById(props.characterId))
const { costumeIds, installedMods, modsByType, enabledModsCount } = useCharacterMods(costume)

const names = computed(() => costume.value && getCharName(costume.value, lang.value))

const element = computed(() => {
    const key = costume.value?.element
    return key && Object.prototype.hasOwnProperty.call(elementColors, key) ? key : undefined
})

const standingPortrait = computed(() => convertFileSrc('standing/' + costumeIds.value.join(','), 'bd2assets'))
const artworkLabel = computed(() => [names.value?.character, names.value?.costume].filter(Boolean).join(' / '))

const filtered = computed(() => filter.value === 'All' ? installedMods.value : modsByType.value[filter.value])

useHeader({
    title: computed(() => t('charactersTab.characterPage.title')),
    backButton: {
        get label() { return t('charactersTab.characterPage.back') },
        action: () => router.back(),
    },
})

watch(() => props.characterId, () => {
    filter.value = 'All'
})
</script>

<template>
    <main class="@container h-full overflow-y-auto bg-surface-app text-text-primary">
        <template v-if="costume">
            <header class="relative isolate flex min-h-48 items-center overflow-hidden bg-[#19181e] p-6 text-white @5xl:min-h-64 @5xl:p-10"
                :class="element && 'bg-linear-to-r from-transparent from-10% via-(--element-color)/30 to-transparent to-95%'"
                :style="element && { '--element-color': elementColors[element] }">
                <Image :src="standingPortrait" alt=""
                    error-src="/characters/standing/placeholder_character.png"
                    class="pointer-events-none absolute bottom-0 left-1/2 -z-10 h-full w-[53%] -translate-x-1/2 object-contain object-bottom" />
                <div class="w-[54%] min-w-0 wrap-anywhere">
                    <div v-if="element" class="mb-2 flex items-center gap-2 text-[11px] font-semibold uppercase tracking-widest text-white/80">
                        <img :src="`/characters/elements/${element}-crystal.png`" alt="" width="18" height="18" />
                        {{ t('charactersTab.characterPage.elements.' + element) }}
                    </div>
                    <h1 class="text-4xl font-semibold leading-tight @3xl:text-5xl @5xl:text-6xl">{{ names?.character }}</h1>
                    <p class="mt-1 text-sm font-semibold text-white/90">{{ names?.costume }}</p>
                    <dl class="mt-4 flex flex-wrap gap-x-5 gap-y-2 text-xs">
                        <div>
                            <dt class="text-white/80">ID</dt>
                            <dd class="font-semibold tabular-nums">{{ costumeIds.join(', ') }}</dd>
                        </div>
                        <div>
                            <dt class="text-white/80">{{ t('charactersTab.characterModal.totalMods') }}</dt>
                            <dd class="font-semibold tabular-nums">{{ installedMods.length }}</dd>
                        </div>
                        <div>
                            <dt class="text-white/80">{{ t('charactersTab.modTypes.states.enabled') }}</dt>
                            <dd class="font-semibold tabular-nums">{{ enabledModsCount }}</dd>
                        </div>
                    </dl>
                </div>
            </header>
            <section class="p-4 @5xl:px-8">
                <header class="flex items-center justify-between flex-wrap gap-3 mb-4">
                    <div class="flex flex-wrap items-center gap-3">
                        <h2 class="text-lg font-semibold">{{ t('charactersTab.characterPage.installed') }}</h2>
                        <div class="flex flex-wrap items-center gap-1">
                            <button v-for="type in types" :key="type" type="button" :aria-pressed="filter === type"
                                class="flex items-center gap-2 rounded-full px-3 py-1 text-xs border cursor-pointer"
                                :class="type === filter ? 'bg-accent-muted text-accent border-accent' : 'border-border-default text-text-secondary hover:bg-state-hover'"
                                @click="filter = type">
                                {{ type === 'All' ? t('charactersTab.characterPage.all') : t('charactersTab.modTypes.' + type.toLowerCase()) }}
                                <span class="tabular-nums opacity-80">{{ type === 'All' ? installedMods.length : modsByType[type].length }}</span>
                            </button>
                        </div>
                    </div>
                    <div class="ml-auto flex items-center gap-3">
                        <div class="flex items-center gap-2 text-xs text-text-secondary">
                            {{ t('charactersTab.characterPage.cardSize') }}
                            <div class="w-24">
                                <Slider v-model="cardWidth" :min="144" :max="288" :step="8" suffix="px"
                                    :aria-label="t('charactersTab.characterPage.cardSize')" />
                            </div>
                        </div>
                        <Button :icon="Columns3" variant="text" :disabled="!filtered.length"
                            :tooltip="t('charactersTab.characterModal.compareAll')" :aria-label="t('charactersTab.characterModal.compareAll')"
                            @click="previewMods(filtered)" />
                    </div>
                </header>
                <p v-if="!filtered.length" class="rounded-md border border-border-default p-8 text-center text-text-secondary">
                    {{ t('charactersTab.characterModal.noModsFound.title') }}
                </p>
                <div v-else class="grid grid-cols-[repeat(auto-fill,min(100%,var(--card-width)))] gap-3"
                    :style="{ '--card-width': cardWidth + 'px' }">
                    <CharacterPageModCard v-for="mod in filtered" :key="mod.name" :mod="mod"
                        :toggle-disabled="modsStore.isSyncing" @toggle="toggleMods(mod)" @preview="previewMods(mod)"
                        @open-image="showArtwork = true">
                        <Image :src="standingPortrait" :alt="artworkLabel"
                            error-src="/characters/standing/placeholder_character.png"
                            class="size-full object-contain" />
                    </CharacterPageModCard>
                </div>
            </section>
            <Modal v-model:show="showArtwork" :title="artworkLabel" @close="showArtwork = false">
                <Image :src="standingPortrait" :alt="artworkLabel"
                    error-src="/characters/standing/placeholder_character.png"
                    class="w-full max-h-[72vh] object-contain" />
            </Modal>
        </template>
        <p v-else class="p-5 text-text-secondary">{{ t('charactersTab.charactersNotFound') }}</p>
    </main>
</template>
