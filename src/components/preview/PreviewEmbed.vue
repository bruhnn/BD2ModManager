<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { onMounted, ref } from 'vue';

const src = ref('');

onMounted(async () => {
    src.value = await invoke<string>('get_preview_path');
});
</script>

<template>
    <iframe v-if="src" :src="src" allow="autoplay; fullscreen" class="w-full h-full border-0" />
</template>
