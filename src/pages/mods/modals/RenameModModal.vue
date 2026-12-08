<script setup lang="ts">
import { computed, ref } from 'vue';
import type { BD2Mod } from '../../../stores/mods';
import { useModActions } from '../../../composables/useModActions';
import Modal from '../../../components/common/Modal.vue';
import Button from '../../../components/common/Button.vue';
import Input from '../../../components/common/Input.vue';

const visible = ref(false)

const { renameMod } = useModActions()
const selectedMod = ref<BD2Mod | null>(null)
const newModName = ref('')
const modName = computed(() => selectedMod.value?.displayName ?? '')

defineExpose({
    open(mod: BD2Mod) {
        selectedMod.value = mod
        newModName.value = mod.displayName
        visible.value = true
    }
})

function saveChanges() {
    if (selectedMod.value && newModName.value !== modName.value) {
        renameMod(selectedMod.value, newModName.value)
    }
    visible.value = false
}

function cancel() {
    visible.value = false;
    newModName.value = '';
    selectedMod.value = null;
}

const isNameValid = computed(() => {
    // check for invalid characters in newModName (as folders in windows cannot have these characters in their name)
    const invalidChars = /[<>:"\/\\|?*]/;
    return newModName.value.trim().length > 0 && !invalidChars.test(newModName.value);
})
</script>
<template>
    <Modal v-model:show="visible" @close="visible = false" :title="$t('modsTab.modals.changeModName.title')" :subtitle="$t('modsTab.modals.changeModName.description', {modName: modName})">
        <template #footer>
            <div class="flex justify-end space-x-2 p-2">
                <Button variant="default" @click="cancel">{{ $t('common.actions.cancel') }}</Button>
                <Button variant="primary" @click="saveChanges" :disabled="!isNameValid">{{ $t('common.actions.save') }}</Button>
            </div>
        </template>

        <div class="p-4 flex flex-col gap-4">
            <div>
                <p class="text-md text-primary mb-1 font-bold">{{ $t('modsTab.modals.changeModName.labels.modName') }}</p>
                <!-- <p class="font-medium text-sm truncate text-primary">{{ modName }}</p> -->
                <!-- <input type="text" v-model="newModName" class="w-full mt-1 p-2 border rounded" /> -->
                 <div class="h-10">
                     <Input class="w-full h-full" :model-value="newModName" @update:model-value="val => newModName = val" :placeholder="modName" />
                 </div>
            </div>
        </div>
    </Modal>
</template>
