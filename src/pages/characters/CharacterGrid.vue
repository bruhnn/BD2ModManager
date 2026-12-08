<script setup lang="ts">
import { computed, ref } from 'vue';
import { useVirtualizer } from '@tanstack/vue-virtual';
import { useResizeObserver } from '@vueuse/core';
import { Character } from '../../stores/characters';
import CharacterGridItem from './CharacterGridItem.vue';
import { useSaveScroll } from '../../composables/useSaveScroll';

export interface CostumeWithMods extends Character {
    hasCutscene?: boolean;
    hasStanding?: boolean;
    hasDating?: boolean;
    modsCount: number;
}

const props = defineProps<{ items: CostumeWithMods[]; fullPortrait: boolean }>();
defineEmits<{ 'open-mod-details': [costume: Character] }>();

const parentRef = ref<HTMLElement | null>(null);
const columnCount = ref(4);

function getColumnCount(width: number) {
    if (width >= 940) return 5;
    if (width >= 740) return 4;
    if (width >= 480) return 3;
    if (width >= 440) return 2;
    return 1;
}

useResizeObserver(parentRef, ([entry]) => {
    if (entry.contentRect.width <= 0) return
    columnCount.value = getColumnCount(entry.contentRect.width);
});

const rows = computed(() => {
    const result: CostumeWithMods[][] = [];
    for (let i = 0; i < props.items.length; i += columnCount.value) {
        result.push(props.items.slice(i, i + columnCount.value));
    }
    return result;
});

let rowHeight = 340
let rowColumns = columnCount.value

const rowVirtualizer = useVirtualizer({
    get count() { return rows.value.length; },
    getScrollElement: () => parentRef.value,
    estimateSize: () => rowHeight,
    overscan: 4,
});

const renderedRows = ref<HTMLElement | null>(null)

useResizeObserver(renderedRows, () => {
    const row = renderedRows.value?.firstElementChild
    const scrollElement = parentRef.value
    if (!row || !scrollElement) return

    const height = row.getBoundingClientRect().height
    if (height <= 0) return
    if (height === rowHeight && columnCount.value === rowColumns) return

    const charactersAbove = scrollElement.scrollTop / rowHeight * rowColumns

    rowHeight = height
    rowColumns = columnCount.value
    rowVirtualizer.value.measure()
    rowVirtualizer.value.scrollToOffset(charactersAbove / rowColumns * rowHeight)
})

const virtualRows = computed(() => rowVirtualizer.value.getVirtualItems());
const totalSize = computed(() => rowVirtualizer.value.getTotalSize());

useSaveScroll(rowVirtualizer)
</script>

<template>
    <div v-if="items.length === 0" class="text-center py-12 text-text-secondary">
        <p class="text-lg">{{ $t('charactersTab.charactersNotFound') }}</p>
    </div>

    <div v-else ref="parentRef" class="h-full overflow-y-auto bg-surface-app" style="contain: strict">
        <div :style="{ height: `${totalSize}px`, width: '100%', position: 'relative' }">
            <div ref="renderedRows" :style="{
                position: 'absolute',
                top: 0,
                left: 0,
                width: '100%',
                transform: `translateY(${virtualRows[0]?.start ?? 0}px)`,
            }">
                <div
                    v-for="virtualRow in virtualRows"
                    :key="String(virtualRow.key)"
                    class="grid gap-4 pb-4"
                    :style="{ gridTemplateColumns: `repeat(${columnCount}, minmax(0, 1fr))` }"
                >
                    <CharacterGridItem
                        v-for="costume in rows[virtualRow.index]"
                        :key="Array.isArray(costume.id) ? costume.id.join('-') : costume.id as string"
                        :costume="costume"
                        :full-portrait="fullPortrait"
                        @open-mod-details="$emit('open-mod-details', costume)"
                    />
                </div>
            </div>
        </div>
    </div>
</template>