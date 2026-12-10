<script setup lang="ts">
import { ImageOff } from '@lucide/vue'
import { useIntersectionObserver } from '@vueuse/core'

import { computed, ref, watch } from 'vue'

import { useModsStore } from '../stores/mods'
import { usePreferencesStore } from '../stores/preferences'
import { useThumbnailsStore } from '../stores/thumbnails'
import { getModThumbnail } from './modThumbnail'
import type { Thumbnail } from './modThumbnail'

const props = defineProps<{
    name: string
    alt: string
    frame?: 1 | 2
    fillCutscenes?: boolean
}>()

const emit = defineEmits<{
    frames: [frames: Thumbnail[]]
}>()

const modsStore = useModsStore()
const preferences = usePreferencesStore()
const thumbnailsStore = useThumbnailsStore()

const root = ref<HTMLElement>()

const visible = ref(false)
const hovered = ref(false)
const loading = ref(true)
const drawFailed = ref(false)

const thumbnail = ref<Thumbnail>()
const alternate = ref<Thumbnail>()

const progress = computed(() => thumbnailsStore.progressOf(props.name))

const current = computed(() => {
    const wantsSecond = props.frame ? props.frame === 2 : hovered.value

    if (wantsSecond && alternate.value) {
        return alternate.value
    }

    return thumbnail.value
})

const fillsBox = computed(() => !!current.value?.cutscene && !!props.fillCutscenes)
const showsBlurredBackground = computed(() => !!current.value?.cutscene && preferences.cutsceneThumbnailBackgrounds && !fillsBox.value)

useIntersectionObserver(root, ([entry]) => {
    visible.value = entry?.isIntersecting ?? false
})

// when a refresh fails, the old frames are dropped: their files may have been deleted by the cache cleanup
async function loadFrames(name: string, signal: AbortSignal) {
    let first: Thumbnail | undefined

    try {
        first = await getModThumbnail(name, signal)
    } catch (error) {
        if (!signal.aborted) {
            thumbnail.value = undefined
            alternate.value = undefined
            emit('frames', [])
        }
        throw error
    }

    if (signal.aborted) return

    thumbnail.value = first

    let second: Thumbnail | undefined

    try {
        second = first?.hasAlternate ? await getModThumbnail(name, signal, 2) : undefined
    } catch (error) {
        if (!signal.aborted) {
            alternate.value = undefined
            emit('frames', first ? [first] : [])
        }
        throw error
    }

    if (signal.aborted) return

    alternate.value = second

    const frames: Thumbnail[] = []

    if (first) {
        frames.push(first)
    }

    if (second) {
        frames.push(second)
    }

    emit('frames', frames)
}

watch(
    [
        () => props.name,
        visible,
        () => modsStore.mods,
        () => preferences.cutsceneThumbnailBackgrounds,
        () => preferences.cutsceneThumbnailsRegeneratedAt,
    ],
    async ([name, shown], [previousName], onCleanup) => {
        if (name !== previousName) {
            thumbnail.value = undefined
            alternate.value = undefined
            drawFailed.value = false
        }

        if (!shown) return

        loading.value = true

        const controller = new AbortController()
        onCleanup(() => controller.abort())

        try {
            await loadFrames(name, controller.signal)
        } catch (error) {
            if (!controller.signal.aborted) {
                console.debug('Thumbnail unavailable', name, error)
            }
        } finally {
            if (!controller.signal.aborted) {
                loading.value = false
            }
        }
    },
)

watch(current, () => {
    drawFailed.value = false
})
</script>

<template>
    <div
        ref="root"
        class="relative isolate overflow-hidden size-full min-w-0 min-h-0 flex items-center justify-center"
        @pointerenter="hovered = true"
        @pointerleave="hovered = false">
        <template v-if="current && !drawFailed">
            <img
                v-if="showsBlurredBackground"
                :src="current.url"
                alt=""
                aria-hidden="true"
                class="pointer-events-none absolute inset-0 block size-full scale-125 object-cover blur-md" />

            <img
                :src="current.url"
                :alt="alt"
                class="relative block"
                :class="[current.cutscene ? 'size-full' : 'size-[90%]', fillsBox ? 'object-cover' : 'object-contain']"
                @error="drawFailed = true" />
        </template>

        <div
            v-else-if="loading"
            aria-hidden="true"
            class="w-full h-full skeleton"
            :class="{ 'animate-sweep': progress !== 'waiting' }" />

        <slot v-else>
            <span
                role="img"
                :aria-label="$t('charactersTab.characterModal.noThumbnail')"
                :title="$t('charactersTab.characterModal.noThumbnail')"
                class="text-text-secondary">
                <ImageOff class="size-5" />
            </span>
        </slot>
    </div>
</template>
