<script setup lang="ts">
import { X } from '@lucide/vue';
import { confirmState } from '../../plugins/ConfirmService';
import { ref, watch } from 'vue';
import { TransitionChild, TransitionRoot } from '@headlessui/vue';
import Button from './Button.vue';
import Checkbox from './Checkbox.vue';

const state = confirmState;
const rememberChoice = ref(false);

watch(() => state.visible, (visible) => {
  if (visible) {
    rememberChoice.value = false;
  }
});

const accept = () => {
  state.resolve?.(true, rememberChoice.value);
  state.visible = false;
};

const reject = () => {
  state.resolve?.(false, rememberChoice.value);
  state.visible = false;
};
</script>

<template>
  <teleport to="body">
    <TransitionRoot appear :show="state.visible" as="template">
      <div class="relative text-text-primary z-50">
        <TransitionChild as="template" enter="duration-150 ease-out" enter-from="opacity-0" enter-to="opacity-100"
          leave="duration-150 ease-in" leave-from="opacity-100" leave-to="opacity-0">
          <div class="fixed inset-0 bg-black/25 backdrop-blur-xs" />
        </TransitionChild>

        <div class="inset-0 fixed flex justify-center items-center overflow-hidden p-4">
          <TransitionChild enter="ease-out duration-150" enter-from="opacity-0 scale-95"
            enter-to="opacity-100 scale-100" leave="ease-in duration-150" leave-from="opacity-100 scale-100"
            leave-to="opacity-0 scale-95" as="template">
            <div class="bg-surface-dialog rounded-xl border border-border-default shadow-lg flex min-h-0 w-[85vw] max-w-120 max-h-[85vh] flex-col overflow-hidden">
              <div class="flex min-h-0 flex-col gap-1.5 p-4">
                <div class="flex justify-between items-start gap-4 shrink-0" data-tauri-drag-region>
                  <div v-if="state.title" class="flex min-w-0 items-center gap-2">
                    <component v-if="state.icon" :is="state.icon" class="inline-block size-5 shrink-0" />
                    <h1 class="min-w-0 font-bold text-lg wrap-break-word [overflow-wrap:anywhere]">{{ state.title }}</h1>
                  </div>
                  <span v-else></span>
                  <X @click="reject"
                    class="text-text-primary size-5 shrink-0 hover:text-accent! cursor-pointer" />
                </div>

                <p class="min-h-0 overflow-auto overscroll-contain text-sm text-text-secondary whitespace-pre-wrap wrap-break-word [overflow-wrap:anywhere]">{{ state.message }}</p>
              </div>

              <div class="flex justify-between items-center gap-2 shrink-0 border-t border-border-default px-4 py-3">
                <Checkbox v-if="state.showRememberChoice" v-model="rememberChoice" input-id="remember-choice"
                  :label="$t('app.modals.confirmation.rememberChoice')" />


                <div class="flex flex-1 justify-end gap-2 overflow-hidden">
                  <Button @click="reject" variant="text">
                    {{ state.rejectButton?.label }}
                  </Button>
                  <Button @click="accept" :variant="state.acceptButton?.variant ?? 'primary'">
                    {{ state.acceptButton?.label }}
                  </Button>
                </div>
              </div>
            </div>
          </TransitionChild>
        </div>
      </div>
    </TransitionRoot>
  </teleport>
</template>
