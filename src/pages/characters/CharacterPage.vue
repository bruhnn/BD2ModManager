<script setup lang="ts">
import { Columns3 } from '@lucide/vue'

import { computed, h, ref, useTemplateRef, watch } from 'vue'
import { useElementSize, useLocalStorage } from '@vueuse/core'
import { useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'

import { convertFileSrc } from '@tauri-apps/api/core'

import { type Character, useCharactersStore } from '../../stores/characters'
import { type BD2Mod, useModsStore } from '../../stores/mods'

import { useHeader } from '../../composables/useHeader'
import { useModActions } from '../../composables/useModActions'
import { useModDelete } from '../../composables/useModDelete'
import { getCharName, useLang } from '../../utils/formatCharName'
import { useCharacterMods } from './useCharacterMods'

import Button from '../../components/common/Button.vue'
import Image from '../../components/common/Image.vue'
import Slider from '../../components/common/Slider.vue'
import Modal from '../../components/common/Modal.vue'
import Tooltip from '../../components/common/Tooltip.vue'
import RenameModModal from '../mods/modals/RenameModModal.vue'
import UpdateAuthorModal from '../mods/modals/UpdateAuthorModal.vue'
import CharacterPageModCard from './CharacterPageModCard.vue'
import ModThumbnail from '../../thumbnails/ModThumbnail.vue'
import type { Thumbnail } from '../../thumbnails/modThumbnail'
import CharacterImageViewer from './CharacterImageViewer.vue'
import CharacterSwitcher, { type CharacterChoice } from './CharacterSwitcher.vue'

const props = defineProps<{ characterId: string }>()

const { t } = useI18n()
const router = useRouter()
const lang = useLang()

const charactersStore = useCharactersStore()
const modsStore = useModsStore()

const { toggleMods, previewMods, setModAuthor, openModFolder } = useModActions()
const { deleteMods } = useModDelete()

const elementColors = { dark: '#9481a7', fire: '#9c3f42', water: '#379fff', wind: '#5d8e6a', light: '#aa9c6e' }
const types = ['All', 'Standing', 'Cutscene', 'Dating'] as const

const renameModal = useTemplateRef('renameModal')
const authorModal = useTemplateRef('authorModal')
const costumeNav = useTemplateRef('costumeNav')
const imageViewer = useTemplateRef('imageViewer')
const page = useTemplateRef('page')

const cardWidth = useLocalStorage('character-page-card-width', 176)
const filter = ref<typeof types[number]>('All')
const showArtwork = ref(false)
const thumbnailFrames = ref<Record<string, Thumbnail[]>>({})
const shownFrame = ref<Record<string, 1 | 2>>({})

function switchThumbnailFrame(modName: string) {
    shownFrame.value[modName] = shownFrame.value[modName] === 2 ? 1 : 2
}

function openModImage(modName: string) {
    const frames = thumbnailFrames.value[modName]

    if (frames?.length) {
        imageViewer.value?.open(modName, frames, shownFrame.value[modName] ?? 1)
    } else {
        showArtwork.value = true
    }
}

const visitedCostumes = new Map<string, string>()

const costume = computed(() => charactersStore.getCharacterById(props.characterId))
const { costumeIds, installedMods, modsByType, enabledModsCount } = useCharacterMods(costume)

const names = computed(() => costume.value && getCharName(costume.value, lang.value))

const element = computed(() => {
    const key = costume.value?.element
    return key && Object.prototype.hasOwnProperty.call(elementColors, key) ? key : undefined
})

const standingPortrait = computed(() => convertFileSrc('standing/' + costumeIds.value.join(','), 'bd2assets'))
const artworkLabel = computed(() => [names.value?.character, names.value?.costume].filter(Boolean).join(' / '))

const costumeChoices = computed(() => {
    if (!costume.value) return []

    return charactersStore.groupedCharacters[costume.value.character].map(outfit => ({
        id: typeof outfit.id === 'string' ? outfit.id : outfit.id[0],
        label: getCharName(outfit, lang.value).costume,
        head: convertFileSrc(`heads/${outfit.id}`, 'bd2assets'),
    }))
})

const browseOrder = computed(() => {
    if (charactersStore.browseCostumeIds.length) {
        return charactersStore.browseCostumeIds.map(id => charactersStore.getCharacterById(id)).filter(c => c !== null)
    }

    return Object.values(charactersStore.groupedCharacters).map(([first]) => first)
        .sort((a, b) => a.character.localeCompare(b.character))
})

const browseIndex = computed(() => browseOrder.value.findIndex(c => c.character === costume.value?.character))

const filtered = computed(() => filter.value === 'All' ? installedMods.value : modsByType.value[filter.value])

function editAuthor(mod: BD2Mod) {
    authorModal.value?.open({
        mods: [{ name: mod.name, author: mod.author || '' }],
        onSave: value => setModAuthor(mod, value.trim() || null),
    })
}

const { width: pageWidth } = useElementSize(page)

const charactersPerSide = computed(() => {
    if (pageWidth.value >= 1000) return 2
    if (pageWidth.value >= 640) return 1
    if (pageWidth.value >= 420) return 2
    return 1
})

const showCharacterNames = computed(() => pageWidth.value >= 640)
const showCharacterHeads = computed(() => pageWidth.value >= 300)

const characterChoices = computed(() => {
    if (!costume.value || browseIndex.value < 0) return []

    const choices: CharacterChoice[] = []
    const first = Math.max(0, browseIndex.value - charactersPerSide.value)
    const last = Math.min(browseOrder.value.length - 1, browseIndex.value + charactersPerSide.value)

    for (let i = first; i <= last; i++) {
        const character = i === browseIndex.value ? costume.value : browseOrder.value[i]

        choices.push({
            character,
            name: getCharName(character, lang.value).character,
            head: convertFileSrc(`heads/${character.id}`, 'bd2assets'),
            current: i === browseIndex.value,
        })
    }

    return choices
})

function openCharacter(target: Character) {
    if (!costume.value || target.character === costume.value.character) return

    visitedCostumes.set(costume.value.character, props.characterId)

    const id = visitedCostumes.get(target.character) ?? (typeof target.id === 'string' ? target.id : target.id[0])
    router.replace({ name: 'character-page', params: { characterId: id } })
}

useHeader({
    title: computed(() => t('charactersTab.characterPage.title')),
    buttons: [{ render: () => h(CharacterSwitcher, { choices: characterChoices.value, showHeads: showCharacterHeads.value, showNames: showCharacterNames.value, onSelect: openCharacter }) }],
    backButton: {
        get label() { return t('charactersTab.characterPage.back') },
        action: () => router.back(),
    },
})

watch([costumeNav, costume], ([nav]) => {
    const active = nav?.querySelector<HTMLElement>('[aria-current="page"]')
    if (!nav || !active) return

    const top = active.getBoundingClientRect().top - nav.getBoundingClientRect().top + nav.scrollTop

    if (top < nav.scrollTop) {
        nav.scrollTop = top
    } else if (top + active.offsetHeight > nav.scrollTop + nav.clientHeight) {
        nav.scrollTop = top + active.offsetHeight - nav.clientHeight
    }
}, { flush: 'post' })

watch(() => props.characterId, () => {
    filter.value = 'All'
})
</script>

<template>
    <main ref="page" class="@container h-full overflow-y-auto bg-surface-app text-text-primary">
        <template v-if="costume">
            <header class="relative isolate flex min-h-48 items-center overflow-hidden bg-[#19181e] p-6 text-white @5xl:min-h-64 @5xl:p-10"
                :class="element && 'bg-linear-to-r from-transparent from-10% via-(--element-color)/30 to-transparent to-95%'"
                :style="element && { '--element-color': elementColors[element] }">
                <Image :src="standingPortrait" alt=""
                    error-src="/characters/standing/placeholder_character.png"
                    class="pointer-events-none absolute inset-0 -z-10 size-full object-contain object-bottom" />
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
                <nav v-if="costumeChoices.length > 1" ref="costumeNav"
                    class="absolute top-1/2 right-3.5 flex max-h-[calc(100%-1rem)] -translate-y-1/2 flex-col gap-1 overflow-y-auto p-1 [scrollbar-width:thin]"
                    :aria-label="t('charactersTab.characterPage.costumes')">
                    <Tooltip v-for="choice in costumeChoices" :key="choice.id" :text="choice.label" placement="left" class="shrink-0">
                        <RouterLink replace
                            :to="{ name: 'character-page', params: { characterId: choice.id } }"
                            :aria-current="costumeIds.includes(choice.id) ? 'page' : undefined"
                            :aria-label="choice.label"
                            class="size-8 shrink-0 overflow-hidden rounded border border-border-default bg-surface-card hover:bg-state-hover focus-visible:outline-2 focus-visible:outline-accent aria-[current=page]:border-accent aria-[current=page]:ring-1 aria-[current=page]:ring-accent">
                            <Image :src="choice.head" alt="" error-src="/characters/heads/050001.png" class="size-full object-contain" />
                        </RouterLink>
                    </Tooltip>
                </nav>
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
                                <Slider v-model="cardWidth" :min="144" :max="376" :step="8" suffix="px"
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
                        :toggle-disabled="modsStore.isSyncing"
                        :frame="shownFrame[mod.name] ?? 1" :frame-count="thumbnailFrames[mod.name]?.length ?? 0"
                        @switch-frame="switchThumbnailFrame(mod.name)"
                        @toggle="toggleMods(mod)" @preview="previewMods(mod)"
                        @show-in-list="router.push({ name: 'mods', query: { showMod: mod.name } })"
                        @open-folder="openModFolder(mod)" @rename="renameModal?.open(mod)"
                        @open-image="openModImage(mod.name)" @edit-author="editAuthor(mod)" @delete-mod="deleteMods(mod)">
                        <ModThumbnail :name="mod.name" :alt="mod.name" :frame="shownFrame[mod.name] ?? 1" fill-cutscenes
                            @frames="frames => thumbnailFrames[mod.name] = frames">
                            <Image :src="standingPortrait" :alt="artworkLabel"
                                error-src="/characters/standing/placeholder_character.png"
                                class="size-full object-cover" />
                        </ModThumbnail>
                    </CharacterPageModCard>
                </div>
            </section>
            <RenameModModal ref="renameModal" />
            <UpdateAuthorModal ref="authorModal" />
            <CharacterImageViewer ref="imageViewer" />
            <Modal v-model:show="showArtwork" :title="artworkLabel" @close="showArtwork = false">
                <Image :src="standingPortrait" :alt="artworkLabel"
                    error-src="/characters/standing/placeholder_character.png"
                    class="w-full max-h-[72vh] object-contain" />
            </Modal>
        </template>
        <p v-else class="p-5 text-text-secondary">{{ t('charactersTab.charactersNotFound') }}</p>
    </main>
</template>
