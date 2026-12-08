<script setup lang="ts">
import { ref, watch } from 'vue';
import { DownloadIcon, TriangleAlert } from '@lucide/vue';
import Modal from '../../../components/common/Modal.vue';
import Button from '../../../components/common/Button.vue';
import Checkbox from '../../../components/common/Checkbox.vue';
import { useLoggingStore } from '../../../stores/logging';

const loggingStore = useLoggingStore()

const showModal = defineModel('show', {
    type: Boolean,
    required: true
});

const emit = defineEmits<{
    close: []
    onVersionSelect: [downloadUrl: string]
}>()

const props = defineProps({
    releasesUrl: {
        type: String,
        required: true
    },
    recommendedVersion: {
        type: String,
        required: true
    },
    assetsFilterRegex: {
        type: RegExp,
        required: false
    }
})

interface GithubRelease {
    version: string;
    published_at: string;
    releases_url: string;
    assets: {
        name: string;
        size: number;
        download_url: string;
    }[];
}

const isLoading = ref(false)
const releases = ref([] as GithubRelease[])
const enableOtherVersions = ref(false)
// set when GitHub refuses the request because of the rate limit, holds the time it resets
const rateLimitResetTime = ref('')

// GitHub allows only 60 requests per hour without login, so keep the list for an hour
const CACHE_DURATION_MS = 60 * 60 * 1000

function getCacheKey() {
    return `GITHUB_RELEASES_${props.releasesUrl}`
}

function loadCachedReleases(): GithubRelease[] | null {
    try {
        const cached = localStorage.getItem(getCacheKey())
        if (!cached) return null

        const parsed = JSON.parse(cached)
        const age = Date.now() - parsed.savedAt
        if (age > CACHE_DURATION_MS) return null

        return parsed.releases
    } catch {
        return null
    }
}

function saveCachedReleases(releasesToSave: GithubRelease[]) {
    try {
        const data = { savedAt: Date.now(), releases: releasesToSave }
        localStorage.setItem(getCacheKey(), JSON.stringify(data))
    } catch {
        // the cache is optional, ignore storage errors
    }
}

function filterAssets(assets: any[]) {
    if (!props.assetsFilterRegex) return assets

    // browndust doesnt have a native linux they just use the bepinex windows version
    // const currentPlatform = platform()
    return assets.filter(asset => {
        return props.assetsFilterRegex?.test(asset.name) && asset.name.endsWith('.zip');
    });
}

function sortRecommendedFirst(list: GithubRelease[]) {
    list.sort((a, b) => {
        if (a.version === props.recommendedVersion) return -1
        if (b.version === props.recommendedVersion) return 1
        return 0
    })
}

async function getReleases() {
    rateLimitResetTime.value = ''

    const cachedReleases = loadCachedReleases()
    if (cachedReleases) {
        releases.value = cachedReleases
        sortRecommendedFirst(releases.value)
        return
    }

    isLoading.value = true

    try {
        const response = await fetch(props.releasesUrl)

        if (!response.ok) {
            const remaining = response.headers.get('x-ratelimit-remaining')
            const resetHeader = response.headers.get('x-ratelimit-reset')

            if (remaining === '0' && resetHeader) {
                const resetDate = new Date(Number(resetHeader) * 1000)
                rateLimitResetTime.value = resetDate.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
            }

            throw new Error(`GitHub returned ${response.status} ${response.statusText}`)
        }

        const data: any[] = await response.json()
        
        // sort by published date
        // data.sort((a, b) => new Date(b.published_at).getTime() - new Date(a.published_at).getTime())

        // filter out pre-releases and limit to 10, then map to our GithubRelease type, filtering the assets
        releases.value = data.filter((release: any) => !release.prerelease).slice(0, 10).map(release => ({
            version: release.tag_name,
            published_at: release.published_at,
            releases_url: release.html_url,
            assets: filterAssets(release.assets).map((asset: any) => ({
                name: asset.name,
                size: asset.size,
                download_url: asset.browser_download_url
            }))
        }))

        saveCachedReleases(releases.value)

        // put the recommended version on top
        sortRecommendedFirst(releases.value)
    } catch (error) {
        loggingStore.logError(`Error getting github releases from ${props.releasesUrl}:`, error)
    } finally {
        isLoading.value = false
    }
}

watch(() => showModal.value,
    async (newVal) => {
        if (newVal && releases.value.length === 0) {
            await getReleases();
        }
    }
);

function formatDate(dateString: string) {
    return new Date(dateString).toLocaleDateString()
}

function handleVersionSelected(downloadUrl: string) {
    showModal.value = false
    emit('onVersionSelect', downloadUrl)
}
</script>

<template>
    <Modal v-model:show="showModal" @close="showModal = false" size="lg"
        :title="$t('modLoaderTab.modals.installFromGithub.title')">
        <template #footer>
            <div class="flex justify-end gap-2 p-2">
                <Button label="Cancel" @click="$emit('close')" />
            </div>
        </template>

        <div class="p-4">
            <div v-if="isLoading" class="text-center py-8 text-text-secondary">
                {{ $t('modLoaderTab.modals.installFromGithub.loading') }}
            </div>

            <div v-else-if="releases.length > 0" class="space-y-4">
                <div v-if="enableOtherVersions">
                    <p class="text-sm text-warning flex gap-2">
                        <TriangleAlert class="w-4 h-4 shrink-0 text-warning" />
                        {{ $t('modLoaderTab.modals.installFromGithub.enableOtherVersionsWarning') }}
                    </p>
                </div>
                <div class="space-y-2 overflow-y-auto max-h-96">
                    <div v-for="release in releases" :key="release.version">
                        <div
                            class="w-full flex items-center gap-3 p-3 border border-border-default rounded transition-opacity"
                            :class="[
                                release.version === recommendedVersion || enableOtherVersions
                                    ? ''
                                    : 'opacity-40 cursor-not-allowed select-none'
                            ]"
                        >
                            <div class="flex flex-col flex-1 items-start justify-center">
                                <div class="flex items-center gap-2">
                                    <span class="text-primary font-semibold">BepInEx {{ release.version }}</span>
                                    <span
                                        v-if="release.version === recommendedVersion"
                                        class="text-xs px-2.5 py-1 rounded-full bg-success-bg font-bold text-success "
                                    >
                                        {{ $t('modLoaderTab.modals.installFromGithub.badges.recommended') }}
                                    </span>
                                </div>
                                <span class="text-sm font-mono text-text-secondary">
                                    {{ formatDate(release.published_at) }}
                                </span>
                            </div>
                            <Button
                                variant="default"
                                :icon="DownloadIcon"
                                :label="$t('modLoaderTab.modals.installFromGithub.actions.install')"
                                :disabled="release.version !== recommendedVersion && !enableOtherVersions"
                                @click="handleVersionSelected(release.assets[0].download_url)"
                            />
                        </div>
                    </div>
                </div>

                <div class="border-border-default space-y-2">
                    <Checkbox
                        v-model="enableOtherVersions"
                        :label="$t('modLoaderTab.modals.installFromGithub.options.enableOtherVersions')"
                    />
                </div>
            </div>

            <div v-else class="text-center py-8">
                <p class="text-text-secondary mb-2">{{ $t('modLoaderTab.modals.installFromGithub.failedToLoadVersions') }}</p>
                <p v-if="rateLimitResetTime" class="text-sm text-text-secondary mb-2">
                    {{ $t('modLoaderTab.modals.installFromGithub.rateLimited', { time: rateLimitResetTime }) }}
                </p>
                <Button variant="primary" :label="$t('modLoaderTab.modals.installFromGithub.actions.retry')" @click="getReleases" />
            </div>
        </div>
    </Modal>
</template>
