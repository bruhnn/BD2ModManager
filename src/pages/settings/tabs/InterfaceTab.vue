<script lang="ts" setup>
import { TabPanel } from '@headlessui/vue';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import Section from '../Section.vue';
import Select from '../../../components/common/Select.vue';
import Button from '../../../components/common/Button.vue';
import Checkbox from '../../../components/common/Checkbox.vue';
import { usePreferencesStore } from '../../../stores/preferences';
import { formatDate } from '../../../utils/formatDate';

const preferencesStore = usePreferencesStore()

const { t, locale } = useI18n()

function regenerateCutsceneThumbnails() {
    preferencesStore.cutsceneThumbnailsRegeneratedAt = Date.now()
}

const columnsOptions = computed(() => [
    // { label: t('settingsTab.interface.sections.columns.visibleColumns.options.status', 'Status'), value: 'status'},
    { label: t('settingsTab.interface.sections.columns.visibleColumns.options.modName'), value: 'name' },
    { label: t('settingsTab.interface.sections.columns.visibleColumns.options.character'), value: 'character' },
    { label: t('settingsTab.interface.sections.columns.visibleColumns.options.modType'), value: 'modType' },
    { label: t('settingsTab.interface.sections.columns.visibleColumns.options.author'), value: 'author' },
    { label: t('settingsTab.interface.sections.columns.visibleColumns.options.dateAdded'), value: 'addedAt' },
])

const modNameDisplayOptions = computed(() => [
    { label: t('settingsTab.interface.sections.modNameColumn.options.short'), value: 'short' },
    { label: t('settingsTab.interface.sections.modNameColumn.options.full'), value: 'full' },
])

const characterDisplayOptions = computed(() => [
    { label: t('settingsTab.interface.sections.characterColumn.options.full'), value: 'full' },
    { label: t('settingsTab.interface.sections.characterColumn.options.iconOnly'), value: 'iconOnly' },
    { label: t('settingsTab.interface.sections.characterColumn.options.nameOnly'), value: 'nameOnly' },
])

const gridImageOptions = computed(() => [
    { label: t('settingsTab.interface.sections.characters.cardImage.compact'), value: 'compact' },
    { label: t('settingsTab.interface.sections.characters.cardImage.full'), value: 'full' },
])

const dateFormatOptions = computed(() => {
    const today = new Date()
    const threeDaysAgo = new Date(today.getTime() - 3 * 24 * 60 * 60 * 1000)
    const T = 'settingsTab.interface.sections.dateAddedColumn.options'
    return [
        { label: t(`${T}.language`, { example: formatDate(today, 'language', locale.value) }), value: 'language' },
        { label: formatDate(today, 'ymd', locale.value), value: 'ymd' },
        { label: formatDate(today, 'dmy', locale.value), value: 'dmy' },
        { label: formatDate(today, 'mdy', locale.value), value: 'mdy' },
        { label: t(`${T}.relative`, { example: formatDate(threeDaysAgo, 'relative', locale.value) }), value: 'relative' },
    ]
})

const modTypeDisplayOptions = computed(() => [
    { label: t('settingsTab.interface.sections.modTypeColumn.options.full'), value: 'full' },
    { label: t('settingsTab.interface.sections.modTypeColumn.options.iconOnly'), value: 'iconOnly' },
    { label: t('settingsTab.interface.sections.modTypeColumn.options.labelOnly'), value: 'labelOnly' },
])
</script>

<template>
    <TabPanel>
        <div class="flex flex-col gap-4">
            <Section :title="$t('settingsTab.interface.sections.columns.title')">
                <div class="flex flex-col gap-4">
                    <div class="flex flex-col gap-1">
                        <label class="text-sm font-medium">
                            {{ $t('settingsTab.interface.sections.columns.visibleColumns.label') }}
                        </label>
                        <Select v-model="preferencesStore.visibleModListColumns" :options="columnsOptions"
                            option-label="label" option-value="value" class="w-full" multiple />
                        <p class="text-xs text-text-secondary">
                            {{ $t('settingsTab.interface.sections.columns.visibleColumns.description') }}
                        </p>
                    </div>

                    <div class="flex flex-col gap-4">
                        <div class="grid grid-cols-3">
                            <div class="flex flex-col">
                                <span class="text-sm font-medium">{{
                                    $t('settingsTab.interface.sections.modNameColumn.label') }}</span>
                                <p class="text-xs text-text-secondary">{{
                                    $t('settingsTab.interface.sections.modNameColumn.description') }}</p>
                            </div>
                            <Select :model-value="preferencesStore.modNameDisplay"
                                @update:model-value="preferencesStore.modNameDisplay = $event"
                                :options="modNameDisplayOptions" class="col-span-2" />
                        </div>
                    </div>

                    <div class="grid grid-cols-3">
                        <div class="flex flex-col">
                            <span class="text-sm font-medium">{{
                                $t('settingsTab.interface.sections.characterColumn.label')
                            }}</span>
                            <p class="text-xs text-text-secondary">{{
                                $t('settingsTab.interface.sections.characterColumn.description') }}
                            </p>
                        </div>
                        <Select :model-value="preferencesStore.characterDisplay"
                            @update:model-value="preferencesStore.characterDisplay = $event"
                            :options="characterDisplayOptions" class="col-span-2" />
                    </div>

                    <div class="flex flex-col gap-4">
                        <div class="grid grid-cols-3">
                            <div class="flex flex-col">
                                <span class="text-sm font-medium">{{
                                    $t('settingsTab.interface.sections.modTypeColumn.label')
                                    }}</span>
                                <p class="text-xs text-text-secondary">{{
                                    $t('settingsTab.interface.sections.modTypeColumn.description') }}
                                </p>
                            </div>
                            <Select :model-value="preferencesStore.modTypeDisplay"
                                @update:model-value="preferencesStore.modTypeDisplay = $event"
                                :options="modTypeDisplayOptions" class="col-span-2" />
                        </div>

                        <div class="flex items-start gap-3">
                            <Checkbox v-model="preferencesStore.enableModTypeColors"
                                :label="$t('settingsTab.interface.sections.modTypeColumn.enableColors.label')"
                                :description="$t('settingsTab.interface.sections.modTypeColumn.enableColors.description')" />
                        </div>
                    </div>

                    <div class="grid grid-cols-3">
                        <div class="flex flex-col">
                            <span class="text-sm font-medium">{{
                                $t('settingsTab.interface.sections.dateAddedColumn.label') }}</span>
                            <p class="text-xs text-text-secondary">{{
                                $t('settingsTab.interface.sections.dateAddedColumn.description') }}</p>
                        </div>
                        <Select :model-value="preferencesStore.dateFormat"
                            @update:model-value="preferencesStore.dateFormat = $event"
                            :options="dateFormatOptions" class="col-span-2" />
                    </div>
                </div>
            </Section>

            <Section :title="$t('charactersTab.title')">
                <div class="flex flex-col gap-4">
                    <div class="grid grid-cols-3">
                        <div class="flex flex-col">
                            <span class="text-sm font-medium">{{ $t('settingsTab.interface.sections.characters.cardImage.title') }}</span>
                            <p class="text-xs text-text-secondary">{{ $t('settingsTab.interface.sections.characters.cardImage.description') }}</p>
                        </div>
                        <Select v-model="preferencesStore.characterGridPortrait" :options="gridImageOptions" class="col-span-2" />
                    </div>
                    <Checkbox v-model="preferencesStore.openCharactersInModal"
                        :label="$t('settingsTab.interface.sections.characters.openInModal.label')"
                        :description="$t('settingsTab.interface.sections.characters.openInModal.description')" />
                </div>
            </Section>

            <Section :title="$t('settingsTab.interface.sections.thumbnails.title')">
                <Checkbox v-model="preferencesStore.cutsceneThumbnailBackgrounds"
                    :label="$t('settingsTab.interface.sections.thumbnails.backgrounds')"
                    :description="$t('settingsTab.interface.sections.thumbnails.description')" />
                <Button class="self-start" :label="$t('settingsTab.interface.sections.thumbnails.regenerate')"
                    @click="regenerateCutsceneThumbnails" />
            </Section>
        </div>
    </TabPanel>
</template>

<style scoped></style>