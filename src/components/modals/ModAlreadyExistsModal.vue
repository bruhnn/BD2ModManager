<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { globalModals } from '../../composables/useGlobalModals';
import { ExistingModAction, ModVersionInfo } from '../../stores/mods';
import Button from '../common/Button.vue';
import Checkbox from '../common/Checkbox.vue';
import Modal from '../common/Modal.vue';

const { t } = useI18n();

const { isOpen, params, closeModal } = globalModals.modAlreadyExists;

const backup = ref(false);
const applyToAll = ref(false);

watch(isOpen, (open) => {
    if (!open) return;
    backup.value = false;
    applyToAll.value = false;
});

const comparison = computed(() => params.value?.comparison);
const remaining = computed(() => params.value?.remaining ?? 0);

function formatSize(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

// "14 files, 3.4 MB, 01/12/2026, Spine 4.2"
function describeVersion(info: ModVersionInfo) {
    let text = t('modsTab.modals.modAlreadyExists.fileCount', { count: info.fileCount }, info.fileCount);
    text += ', ' + formatSize(info.size);
    if (info.modified !== null) {
        text += ', ' + new Date(info.modified).toLocaleDateString();
    }
    if (info.spineVersion) {
        text += ', Spine ' + info.spineVersion;
    }
    return text;
}

function choose(action: ExistingModAction | 'cancel') {
    params.value?.resolve({ action, backup: backup.value, applyToAll: applyToAll.value });
    closeModal();
}
</script>

<template>
    <Modal :show="isOpen" size="md" :title="t('modsTab.modals.modAlreadyExists.title')" @close="choose('cancel')">
        <div v-if="comparison" class="flex flex-col gap-3 bg-surface-dialog p-4 text-sm">
            <p class="text-text-primary">
                {{ t('modsTab.modals.modAlreadyExists.message', { modName: params?.modName }) }}
            </p>

            <div class="rounded-lg bg-surface-card overflow-hidden">
                <div class="flex justify-between gap-3 px-3 py-1.5">
                    <span class="text-text-primary">{{ t('modsTab.modals.modAlreadyExists.installed') }}</span>
                    <span class="text-text-secondary">{{ describeVersion(comparison.installed) }}</span>
                </div>
                <div class="flex justify-between gap-3 px-3 py-1.5">
                    <span class="text-text-primary">{{ t('modsTab.modals.modAlreadyExists.new') }}</span>
                    <span class="text-text-secondary">{{ describeVersion(comparison.incoming) }}</span>
                </div>
            </div>

            <div class="flex flex-col gap-2">
                <Checkbox v-model="backup" :label="t('modsTab.modals.modAlreadyExists.backup')" />
                <Checkbox v-if="remaining > 0" v-model="applyToAll"
                    :label="t('modsTab.modals.modAlreadyExists.applyToAll', { count: remaining }, remaining)" />
            </div>
        </div>

        <template #footer>
            <div class="flex justify-end gap-2 p-3">
                <Button variant="text" :label="t('common.actions.cancel')" @click="choose('cancel')" />
                <Button variant="default" :label="t('modsTab.modals.modAlreadyExists.keepBoth')"
                    :title="t('modsTab.modals.modAlreadyExists.keepBothHint', { modName: params?.modName })"
                    @click="choose('keepBoth')" />
                <Button variant="default" :label="t('modsTab.modals.modAlreadyExists.merge')"
                    :title="t('modsTab.modals.modAlreadyExists.mergeHint')" @click="choose('merge')" />
                <Button variant="primary" :label="t('modsTab.modals.modAlreadyExists.overwrite')"
                    :title="t('modsTab.modals.modAlreadyExists.overwriteHint')" @click="choose('overwrite')" />
            </div>
        </template>
    </Modal>
</template>
