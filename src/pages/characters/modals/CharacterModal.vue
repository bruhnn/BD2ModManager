<script setup lang="ts">
import { X, Calendar, Tag, Columns3 } from '@lucide/vue';

import { computed, toRef, ref, useTemplateRef } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { Tab, TabGroup, TabList, TabPanels, TabPanel } from '@headlessui/vue';

import { standingPortraitUrl } from '../../../utils/characterPortrait';

import { Character } from '../../../stores/characters';
import { BD2Mod, useModsStore } from '../../../stores/mods';
import { useNotificationStore } from '../../../stores/notification.ts';
import { useLoggingStore } from '../../../stores/logging';

import { getErrorMessage } from '../../../utils/errors';
import { useModActions } from '../../../composables/useModActions';
import { useModDelete } from '../../../composables/useModDelete';
import { getCharName, useLang } from '../../../utils/formatCharName.ts';

import Modal from '../../../components/common/Modal.vue';
import Image from '../../../components/common/Image.vue';
import CharacterImageViewer from '../CharacterImageViewer.vue';
import { useCharacterMods } from '../useCharacterMods';
import Button from '../../../components/common/Button.vue';
import CharacterModCard from './CharacterModCard.vue';
import RenameModModal from '../../mods/modals/RenameModModal.vue';
import UpdateAuthorModal from '../../mods/modals/UpdateAuthorModal.vue';

const loggingStore = useLoggingStore();
const notificationStore = useNotificationStore();
const { t } = useI18n();

const show = defineModel('show', {
    type: Boolean,
    required: true,
});

const props = defineProps<{
    selectedCostume: Character | null;
    toggleMod: (mod: BD2Mod) => void;
}>();

const modsStore = useModsStore();
const isOpeningPreview = ref(false);

const router = useRouter()
const { setModAuthor, openModFolder } = useModActions()
const { deleteMods } = useModDelete()

const renameModal = useTemplateRef('renameModal')
const authorModal = useTemplateRef('authorModal')

function showInList(mod: BD2Mod) {
    show.value = false
    router.push({ name: 'mods', query: { showMod: mod.name } })
}

function editAuthor(mod: BD2Mod) {
    authorModal.value?.open({
        mods: [{ name: mod.name, author: mod.author || '' }],
        onSave: value => setModAuthor(mod, value.trim() || null),
    })
}

const { costumeIds, installedMods, modsByType, enabledModsCount } = useCharacterMods(toRef(props, 'selectedCostume'));

async function openPreviewMod(mod: BD2Mod | BD2Mod[]) {
    if (isOpeningPreview.value) return;
    isOpeningPreview.value = true;
    try {
        await modsStore.previewMods(Array.isArray(mod) ? mod.map(entry => entry.name) : [mod.name]);
        loggingStore.logDebug("Mod preview opened successfully");
    } catch (error) {
        const errorMsg = getErrorMessage(t, error);
        notificationStore.add({
            type: "error",
            closable: true,
            title: t("modsTab.notifications.previewMod.error.title"),
            message: errorMsg,
            duration: 5000
        });
        loggingStore.logError("Error previewing mod:", error);
    } finally {
        isOpeningPreview.value = false;
    }
}

const imageUrl = computed(() => {
    if (!props.selectedCostume) return "#"
    return standingPortraitUrl(props.selectedCostume.id)
})

const lang = useLang()

const imageViewer = ref<InstanceType<typeof CharacterImageViewer>>();

const charName = computed(() => {   
    if (!props.selectedCostume) return
    return getCharName(props.selectedCostume, lang.value)
})
</script>

<template>
    <Modal v-model:show="show" size="lg"
        :close-on-escape="!imageViewer?.isOpen" @close="show = false">
        <template #footer>
            <div class="flex p-3 justify-end items-center w-full border-t border-border-default">
                <Button variant="default" :label="$t('common.actions.close')" @click="show = false" />
            </div>
        </template>
        <template #header></template>

        <div v-if="selectedCostume" class="flex flex-col min-h-0 text-text-primary overflow-hidden">
            <div class="flex items-stretch border-b border-border-default shrink-0">
                <!-- [TODO] when clicked it shows full image -->
                <Image :src="imageUrl"
                    class="w-40 h-40 object-cover shrink-0 border-r border-border-default aspect-square"
                    skeleton
                    error-src="characters/standing/placeholder_character.png"
                    error-class="bg-text-primary" />

                <div class="flex-1 px-4 py-3 flex flex-col">
                    <div class="flex items-start justify-between gap-2">
                        <div>
                            <div class="flex items-baseline gap-2">
                                <h3 class="font-semibold text-base text-text-primary">{{ charName?.character }}</h3>
                                <span class="text-sm text-text-secondary">{{ charName?.costume }}</span>
                            </div>
                            <div class="flex flex-col tems-center gap-3 mt-1 text-xs text-text-secondary">
                                <span class="flex items-center gap-1">
                                    <Tag class="w-4 h-4"/>
                                    {{ Array.isArray(selectedCostume.id) ? selectedCostume.id.join(', ') : selectedCostume.id }}
                                </span>
                                <span v-if="selectedCostume.release_date" class="flex items-center gap-1">
                                    <Calendar class="w-4 h-4" />
                                    {{ new Date(selectedCostume.release_date).toLocaleDateString() }}
                                </span>
                                <!-- <span v-if="selectedCostume.is_collab"
                                    class="flex items-center gap-1 px-1.5 py-0.5 bg-accent-muted text-accent rounded text-xs font-medium">
                                    <Gem class="w-4 h-4" /> {{ $t('charactersTab.tags.collab') }}
                                </span> -->
                            </div>
                        </div>

                        <button @click="show = false"
                            class="shrink-0 text-text-primary hover:text-accent cursor-pointer"
                            :aria-label="$t('common.actions.close')">
                            <X class="size-5" />
                        </button>
                    </div>

                    <div class="flex gap-5 mt-3 flex-1 items-center">
                        <div>
                            <p class="text-base font-semibold leading-none">{{ enabledModsCount }}</p>
                            <p class="text-xs text-text-secondary mt-0.5">{{ $t('charactersTab.characterModal.enabledMods') }}</p>
                        </div>
                        <div>
                            <p class="text-base font-semibold leading-none">{{ installedMods.length }}</p>
                            <p class="text-xs text-text-secondary mt-0.5">{{ $t('charactersTab.characterModal.totalMods') }}</p>
                        </div>
                    </div>
                </div>
            </div>

            <div class="flex flex-col min-h-0 flex-1">
                <TabGroup :key="costumeIds.join(',')">
                    <TabList class="flex flex-wrap shrink-0 items-center gap-1 px-3 py-2 border-b border-border-default" as="div">
                        <Tab v-for="(mods, type) in modsByType" :key="type" v-slot="{ selected }" as="template">
                            <button class="flex items-center gap-2 px-3 py-2 text-sm rounded-sm transition-colors cursor-pointer hover:bg-state-hover"
                                :class="selected ? 'bg-accent! text-text-on-accent font-medium' : 'text-text-secondary hover:text-text-primary'">
                                {{ $t(`charactersTab.modTypes.${type.toLowerCase()}`) }}
                                <span class="text-xs opacity-80">{{ mods.length }}</span>
                            </button>
                        </Tab>
                    </TabList>

                    <TabPanels as="div" class="flex flex-col min-h-0">
                        <TabPanel v-for="(mods, type) in modsByType" :key="type" class="flex flex-col h-105 min-h-0">
                            <div class="flex items-center justify-between gap-3 px-4 py-2 border-b border-border-default shrink-0">
                                <span class="text-sm text-text-secondary font-semibold">
                                    {{ $t('charactersTab.characterModal.enabledMods') }}: {{ mods.filter(m => m.enabled).length }}/{{ mods.length }}
                                </span>
                                <Button :icon="Columns3" :label="$t('charactersTab.characterModal.compareAll')"
                                    :disabled="isOpeningPreview || mods.length === 0" @click="openPreviewMod(mods)" variant="text" />
                            </div>
                            <div class="overflow-y-auto min-h-0 flex-1">
                                <div v-if="mods.length === 0" class="text-center py-12 px-4 text-text-secondary">
                                    <p class="text-sm font-medium mb-1">{{ $t('charactersTab.characterModal.noModsFound.title') }}</p>
                                    <p class="text-xs text-text-secondary">{{ $t('charactersTab.characterModal.noModsFound.description') }}</p>
                                </div>
                                <div v-else class="grid grid-cols-[repeat(auto-fill,160px)] gap-3 p-4">
                                    <CharacterModCard v-for="mod in mods" :key="mod.name" :mod="mod"
                                        :toggle-disabled="modsStore.isSyncing"
                                        :preview-disabled="isOpeningPreview"
                                        @toggle="toggleMod(mod)"
                                        @preview="openPreviewMod(mod)"
                                        @open-image="(frames, frame) => imageViewer?.open(mod.name, frames, frame)"
                                        @show-in-list="showInList(mod)" @open-folder="openModFolder(mod)"
                                        @rename="renameModal?.open(mod)" @edit-author="editAuthor(mod)"
                                        @delete-mod="deleteMods(mod)" />
                                </div>
                            </div>
                        </TabPanel>
                    </TabPanels>
                </TabGroup>
            </div>

            <CharacterImageViewer ref="imageViewer" />
            <RenameModModal ref="renameModal" />
            <UpdateAuthorModal ref="authorModal" />
        </div>
    </Modal>
</template>
