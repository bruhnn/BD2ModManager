<script setup lang="ts">
import { TriangleAlert, Upload, Trash2, Download, RefreshCw } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import Button from '../../components/common/Button.vue'
import Tooltip from '../../components/common/Tooltip.vue'
import { computed } from 'vue';
import { PluginState, Status } from './types';
import GithubIcon from '../../components/icons/GithubIcon.vue';
import DiscordIcon from '../../components/icons/DiscordIcon.vue';
import { openUrl } from '../../utils/opener';

const props = defineProps<{
    label: string
    description: string
    state: PluginState,
    disabled?: boolean
    gameRunning?: boolean
    showGithub?: boolean
    requiresBepInEx?: boolean
    bepInExInstalled?: boolean
    updateVersion?: string | null
    installingUpdate?: boolean
    canCheckUpdate?: boolean
    checkingUpdate?: boolean
    canUpdateFromFile?: boolean
}>()

const emit = defineEmits<{
    install: []
    installFromGithub: []
    installUpdate: []
    checkUpdate: []
    remove: []
}>()

const { t } = useI18n()

function getStatusMessage(status: Status) {
    switch (status) {
        case Status.Installed: return t("modLoaderTab.status.installed")
        case Status.InstalledButOutdated: return t("modLoaderTab.status.installedButOutdated")
        case Status.NotInstalled: return t("modLoaderTab.status.notInstalled")
        case Status.BepInExMissing: return t("modLoaderTab.status.bepinexMissing")
        default: return status
    }
}

function isInstalled(status: Status) {
    return status === Status.Installed || status === Status.InstalledButOutdated
}

const canInstall = computed(() =>
    props.state.status === Status.NotInstalled &&
    (!props.requiresBepInEx || props.bepInExInstalled)
)

const cantRemoveReason = computed(() =>
    props.state.canRemove?.type === 'No'
        ? t(`modLoaderTab.canRemoveReasons.${props.state.canRemove.reason}`, { name: props.label })
        : null
)
</script>

<template>
    <div
        class="col-span-full grid grid-cols-subgrid items-center py-2.5 border-t border-border-default">
        <div class="min-w-0">
            <div class="flex items-center gap-1.5">
                <TriangleAlert v-if="state.status === Status.BepInExMissing" class="w-4 h-4 text-warning" />
                <span class="text-sm text-text-primary">{{ label }}</span>
                <span v-if="state.version" class="inline @[44rem]:hidden text-sm text-text-secondary">
                    v{{ state.version }}
                </span>
            </div>
            <p class="text-xs text-text-secondary truncate" :title="description">{{ description }}</p>
        </div>

        <span class="hidden @[44rem]:inline text-sm" :class="state.version ? 'text-text-primary' : 'text-text-secondary'">
            {{ state.version ?? '-' }}
        </span>

        <div class="hidden @[44rem]:flex items-center gap-1">
            <span class="text-xs" :class="{
                'text-success': isInstalled(state.status),
                'text-warning': state.status === Status.BepInExMissing || state.status === Status.InstalledButOutdated,
                'text-text-secondary': state.status === Status.NotInstalled,
            }">{{ getStatusMessage(state.status) }}</span>
        </div>

        <div class="flex items-center justify-end gap-1 whitespace-nowrap">
            <template v-if="label == 'BrownDustX'">
                <Button variant="text" label="Discord" title="Discord" :icon="DiscordIcon" label-class="hidden @[60rem]:inline" @click="openUrl('https://discord.gg/B3Aqz6tDG2')"></Button>
            </template>
            <Button v-if="canCheckUpdate && !updateVersion" variant="text" :label="$t('modLoaderTab.actions.checkForUpdate')" :title="$t('modLoaderTab.actions.checkForUpdate')"
                :icon="RefreshCw" :icon-class="{ 'animate-spin': checkingUpdate }" label-class="hidden @[60rem]:inline"
                :disabled="disabled || checkingUpdate" @click="emit('checkUpdate')" />
            <Button v-if="updateVersion" variant="text"
                :label="$t('modLoaderTab.actions.installVersion', { version: updateVersion })" :title="$t('modLoaderTab.actions.installVersion', { version: updateVersion })" :icon="Download"
                label-class="hidden @[34rem]:inline" :disabled="disabled || gameRunning || installingUpdate" @click="emit('installUpdate')" />
            <template v-if="canInstall">
                <Button v-if="showGithub" variant="text" :label="$t('modLoaderTab.actions.installFromGithub')" :title="$t('modLoaderTab.actions.installFromGithub')"
                    :icon="GithubIcon" label-class="hidden @[34rem]:inline" :disabled="disabled || gameRunning"
                    @click="emit('installFromGithub')" />
                <Button variant="text" :label="$t('modLoaderTab.actions.selectFile')" :title="$t('modLoaderTab.actions.selectFile')" :icon="Upload"
                    :label-class="showGithub ? 'hidden @[60rem]:inline' : 'hidden @[34rem]:inline'" :disabled="disabled || gameRunning" @click="emit('install')" />
            </template>

            <template v-else-if="isInstalled(state.status)">
                <Button v-if="canUpdateFromFile" variant="text" :label="$t('modLoaderTab.actions.updateFromFile')" :title="$t('modLoaderTab.actions.updateFromFile')"
                    :icon="Upload" :label-class="updateVersion ? 'hidden @[60rem]:inline' : 'hidden @[34rem]:inline'" :disabled="disabled || gameRunning" @click="emit('install')" />
                <Tooltip v-if="cantRemoveReason" :text="cantRemoveReason">
                    <Button variant="text" :label="$t('modLoaderTab.actions.remove')" :title="$t('modLoaderTab.actions.remove')" :icon="Trash2"
                        label-class="hidden @[60rem]:inline" :disabled="disabled || gameRunning || state.canRemove?.type === 'No'"
                        @click="emit('remove')" />
                </Tooltip>
                <Button v-else variant="text" :label="$t('modLoaderTab.actions.remove')" :title="$t('modLoaderTab.actions.remove')" :icon="Trash2"
                    label-class="hidden @[60rem]:inline" :disabled="disabled || gameRunning" @click="emit('remove')" />
            </template>
        </div>
    </div>
</template>
