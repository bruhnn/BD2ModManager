<script setup lang="ts">
import { Grid3X3, List, Contact, RefreshCcw, FolderPlus, PanelLeftClose, PanelLeftOpen, X } from '@lucide/vue';

import { computed, defineComponent, h, nextTick, onActivated, onDeactivated, onMounted, reactive, ref, watch } from 'vue';
import { useLocalStorage } from '@vueuse/core';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';

import { Character, useCharactersStore } from '../../stores/characters';
import { useModsStore } from '../../stores/mods';

import { useHeader } from '../../composables/useHeader';

import CharacterList from './CharacterList.vue';
import CharacterGrid from './CharacterGrid.vue';

import Button from '../../components/common/Button.vue';
import Input from '../../components/common/Input.vue';
import CharacterModal from './modals/CharacterModal.vue';
import Select from '../../components/common/Select.vue';
import Checkbox from '../../components/common/Checkbox.vue';
import Popover from '../../components/common/Popover.vue';
import { Language } from '../../stores/settings.ts';
import { useModActions } from '../../composables/useModActions.ts';
import { useModInstall } from '../../composables/useModInstall.ts';

const { t } = useI18n()
const route = useRoute()
const router = useRouter()

const charactersStore = useCharactersStore()
const modsStore = useModsStore()
const {
    toggleMods
} = useModActions()
const {
    installFromFolder,
    installFromZip
} = useModInstall()

const totalModsCount = computed(() => modsStore.extendedMods.length)
const enabledModsCount = computed(() => modsStore.extendedMods.filter(mod => mod.enabled && mod.errors.every(e => e === 'SpineVersion41')).length)

const viewModes = [
    { value: 'grid', icon: Grid3X3, label: 'common.actions.gridView' },
    { value: 'list', icon: List, label: 'common.actions.listView' },
    { value: 'page', icon: Contact, label: 'charactersTab.characterPage.pageView' },
] as const
const viewMode = useLocalStorage('characters-view-mode', 'grid')
const filtersHidden = useLocalStorage('characters-filters-hidden', false)

const defaultFilters = {
    sortBy: 'a-z',
    cutscene: 'any',
    standing: 'any',
    dating: 'any',
    hideCollabCharacters: false,
    onlyCollabCharacters: false,
    hideMenCharacters: false,
    hideWomenCharacters: false,
    releasePeriod: 'all',
    onlyCharactersWithMods: false,
    onlyCharactersWithoutMods: false
}

// sort order and filters are remembered between sessions, the search text is not
const savedFilters = useLocalStorage('characters-filters', { ...defaultFilters }, { mergeDefaults: true })
const filterKeys = Object.keys(defaultFilters) as (keyof typeof defaultFilters)[]

const userFilters = reactive({
    ...Object.fromEntries(filterKeys.map(key => [key,
        typeof savedFilters.value?.[key] === typeof defaultFilters[key]
            ? savedFilters.value[key] : defaultFilters[key]
    ])) as typeof defaultFilters,
    searchQuery: ''
})

watch(() => filterKeys.map(key => userFilters[key]), () => {
    savedFilters.value = Object.fromEntries(filterKeys.map(key => [key, userFilters[key]])) as typeof defaultFilters
})


const addModMenuItems = computed(() => [
    { label: t('charactersTab.actions.installFromZip'), clicked: installFromZip },
    { label: t('charactersTab.actions.installFromFolder'), clicked: installFromFolder }
])

const sortOptions = computed(() => [
    { label: t('charactersTab.filters.sortBy.options.nameAsc'), value: 'a-z' },
    { label: t('charactersTab.filters.sortBy.options.nameDesc'), value: 'z-a' },
    { label: t('charactersTab.filters.sortBy.options.releaseDesc'), value: 'oldest' },
    { label: t('charactersTab.filters.sortBy.options.releaseAsc'), value: 'newest' },
    { label: t('charactersTab.filters.sortBy.options.modsDesc'), value: 'mods-desc' },
    { label: t('charactersTab.filters.sortBy.options.modsAsc'), value: 'mods-asc' },
]);

const releasePeriodOptions = computed(() => [
    { label: t('charactersTab.filters.releasePeriod.options.all'), value: 'all' },
    { label: t('charactersTab.filters.releasePeriod.options.lastWeek'), value: 'lastWeek' },
    { label: t('charactersTab.filters.releasePeriod.options.lastTwoWeeks'), value: 'lastTwoWeeks' },
    { label: t('charactersTab.filters.releasePeriod.options.lastMonth'), value: 'lastMonth' },
    { label: t('charactersTab.filters.releasePeriod.options.lastThreeMonths'), value: 'lastThreeMonths' },
    { label: t('charactersTab.filters.releasePeriod.options.lastSixMonths'), value: 'lastSixMonths' },
    { label: t('charactersTab.filters.releasePeriod.options.lastYear'), value: 'lastYear' }
]);

const modStatusOptions = computed(() => [
    { label: t('charactersTab.filters.modStatus.options.any'), value: 'any' },
    { label: t('charactersTab.filters.modStatus.options.enabled'), value: 'enabled' },
    { label: t('charactersTab.filters.modStatus.options.disabled'), value: 'disabled' }
]);

// reset remembered values that no longer exist (for example after an update)
if (!viewModes.some(mode => mode.value === viewMode.value)) viewMode.value = 'grid'
if (!sortOptions.value.some(option => option.value === userFilters.sortBy)) {
    userFilters.sortBy = defaultFilters.sortBy
}
if (!releasePeriodOptions.value.some(option => option.value === userFilters.releasePeriod)) {
    userFilters.releasePeriod = defaultFilters.releasePeriod
}
for (const key of ['cutscene', 'standing', 'dating'] as const) {
    if (!modStatusOptions.value.some(option => option.value === userFilters[key])) {
        userFilters[key] = defaultFilters[key]
    }
}

type FilterKey = keyof typeof defaultFilters | 'searchQuery'

// the sort order is not a filter, it is not listed here
const activeFilters = computed(() => {
    const active: { key: FilterKey, label: string }[] = []
    const optionLabel = (options: { label: string, value: string }[], value: string) =>
        options.find(option => option.value === value)?.label ?? value

    if (userFilters.searchQuery) {
        active.push({
            key: 'searchQuery',
            label: t('charactersTab.filters.activeSearch', { query: userFilters.searchQuery })
        })
    }

    for (const [key, label] of [['cutscene', 'hasCutscene'], ['standing', 'hasStanding'], ['dating', 'hasDating']] as const) {
        if (userFilters[key] !== defaultFilters[key]) {
            active.push({
                key,
                label: `${t('charactersTab.filters.modStatus.' + label)}: ${optionLabel(modStatusOptions.value, userFilters[key])}`
            })
        }
    }

    for (const key of ['hideMenCharacters', 'hideWomenCharacters', 'onlyCharactersWithMods', 'onlyCharactersWithoutMods', 'onlyCollabCharacters'] as const) {
        if (userFilters[key]) {
            active.push({ key, label: t('charactersTab.filters.extraFilters.' + key) })
        }
    }

    if (userFilters.releasePeriod !== defaultFilters.releasePeriod) {
        active.push({
            key: 'releasePeriod',
            label: `${t('charactersTab.filters.releasePeriod.title')}: ${optionLabel(releasePeriodOptions.value, userFilters.releasePeriod)}`
        })
    }

    return active
})

function removeFilter(key: FilterKey) {
    if (key === 'searchQuery') {
        userFilters.searchQuery = ''
    } else {
        Object.assign(userFilters, { [key]: defaultFilters[key] })
    }
}

// clears the search and all filters, keeps the sort order
function clearFilters() {
    Object.assign(userFilters, defaultFilters, { sortBy: userFilters.sortBy, searchQuery: '' })
}

const showCostumeModal = ref(false);
const selectedCostume = ref<Character | null>(null);

const scrollTop = ref(0);
const scrollContainer = ref<HTMLElement | null>(null);

const modIndex = computed(() => {
    type Mod = typeof modsStore.extendedMods[number];
    const index = new Map<string, { enabledTypes: Set<string>; mods: Mod[] }>();

    for (const mod of modsStore.extendedMods) {
        if (!mod.modType || !('id' in mod.modType)) continue;
        if (!['Cutscene', 'Standing', 'Dating', 'NPC'].includes(mod.modType.type)) continue;

        let id = mod.modType.id;
        if (mod.modType.type === 'Dating') {
            const characterId = charactersStore.getCharacterIdByDatingId(id);
            if (!characterId) continue;
            id = characterId;
        } else if (mod.modType.type === 'NPC') {
            if (!mod.character) continue
            const ids = Array.isArray(mod.character.id) ? mod.character.id : [mod.character.id]
            for (const charId of ids) {
                let entry = index.get(charId)
                if (!entry) { entry = { enabledTypes: new Set(), mods: [] }; index.set(charId, entry) }
                entry.mods.push(mod)
                if (mod.enabled) entry.enabledTypes.add('Standing')
            }
            continue
        }

        let entry = index.get(id);
        if (!entry) {
            entry = { enabledTypes: new Set(), mods: [] };
            index.set(id, entry);
        }
        // some mods are made using NPC id, it changesthe standing and NPC too

        entry.mods.push(mod);

        if (mod.enabled) {
            entry.enabledTypes.add(mod.modType.type);
        }
    }

    console.log(index)

    return index;
});

function hasCutsceneInstalled(id: string | readonly string[]) {
    const ids = Array.isArray(id) ? id : [id];
    return ids.some(i => modIndex.value.get(i)?.enabledTypes.has('Cutscene'));
}

function hasStandingInstalled(id: string | readonly string[]) {
    const ids = Array.isArray(id) ? id : [id];

    return ids.some(i => modIndex.value.get(i)?.enabledTypes.has('Standing'));
}

function hasDatingInstalled(id: string | readonly string[]) {
    const ids = Array.isArray(id) ? id : [id];
    return ids.some(i => modIndex.value.get(i)?.enabledTypes.has('Dating'));
}

function getInstalledMods(id: string | readonly string[]) {
    const ids = Array.isArray(id) ? id : [id];
    return ids.flatMap(i => modIndex.value.get(i)?.mods ?? []);
}

function getInstalledModsCount(id: string | readonly string[]) {
    const ids = Array.isArray(id) ? id : [id];
    return ids.reduce((sum, i) => sum + (modIndex.value.get(i)?.mods.length ?? 0), 0);
}

const filteredCharacters = computed(() => {
    const search = userFilters.searchQuery.toLowerCase();

    return charactersStore.characters.filter((char) => {
    if (search) {
        const matchesSearch = Object.keys(char.character_name).some((locale) => {
            const l = locale as Language;
            return (
                char.character_name[l].toLowerCase().includes(search) ||
                char.costume_name[l].toLowerCase().includes(search)
            );
        });
        if (!matchesSearch) return false;
    }

        const cutsceneEnabled = hasCutsceneInstalled(char.id);
        const standingEnabled = hasStandingInstalled(char.id);
        const datingEnabled = hasDatingInstalled(char.id);

        if (userFilters.cutscene === 'enabled' && !cutsceneEnabled) return false;
        if (userFilters.cutscene === 'disabled' && cutsceneEnabled) return false;

        if (userFilters.standing === 'enabled' && !standingEnabled) return false;
        if (userFilters.standing === 'disabled' && standingEnabled) return false;

        // if filtering by dating, also exclude characters that don't have dating at all. we can check dating_id
        if (userFilters.dating !== 'any' && !char.dating_id) return false;
        if (userFilters.dating === 'enabled' && !datingEnabled) return false;
        if (userFilters.dating === 'disabled' && datingEnabled) return false;

        if (userFilters.hideMenCharacters && char?.gender === 'male') return false;
        if (userFilters.hideWomenCharacters && char?.gender === 'female') return false;

        if (userFilters.onlyCollabCharacters && !char.is_collab) return false;

        if (userFilters.onlyCharactersWithMods && getInstalledModsCount(char.id) === 0) return false;
        if (userFilters.onlyCharactersWithoutMods && getInstalledModsCount(char.id) > 0) return false;

        switch (userFilters.releasePeriod) {
            case 'lastWeek':
                if (!char.release_date || new Date(char.release_date) < new Date(Date.now() - 7 * 86400000)) return false;
                break;
            case 'lastTwoWeeks':
                if (!char.release_date || new Date(char.release_date) < new Date(Date.now() - 14 * 86400000)) return false;
                break;
            case 'lastMonth':
                if (!char.release_date || new Date(char.release_date) < new Date(Date.now() - 30 * 86400000)) return false;
                break;
            case 'lastThreeMonths':
                if (!char.release_date || new Date(char.release_date) < new Date(Date.now() - 90 * 86400000)) return false;
                break;
            case 'lastSixMonths':
                if (!char.release_date || new Date(char.release_date) < new Date(Date.now() - 180 * 86400000)) return false;
                break;
            case 'lastYear':
                if (!char.release_date || new Date(char.release_date) < new Date(Date.now() - 365 * 86400000)) return false;
                break;
        }

        return true;
    });
});

const sortedCharacters = computed(() => {
    const arr = [...filteredCharacters.value];

    arr.sort((a, b) => {
        switch (userFilters.sortBy) {
            case 'a-z':
                return a.character.localeCompare(b.character) || a.costume.localeCompare(b.costume);

            case 'z-a':
                return b.character.localeCompare(a.character) || b.costume.localeCompare(a.costume);

            case 'newest':
                return new Date(b.release_date || 0).getTime() - new Date(a.release_date || 0).getTime();

            case 'oldest':
                return new Date(a.release_date || 0).getTime() - new Date(b.release_date || 0).getTime();

            case 'mods-desc':
                return getInstalledModsCount(b.id) - getInstalledModsCount(a.id);

            case 'mods-asc':
                return getInstalledModsCount(a.id) - getInstalledModsCount(b.id);

            default:
                return 0;
        }
    });

    return arr;
});

const charactersGrid = computed(() =>
    sortedCharacters.value.map((costume) => ({
        ...costume,
        hasCutscene: hasCutsceneInstalled(costume.id),
        hasStanding: hasStandingInstalled(costume.id),
        hasDating: hasDatingInstalled(costume.id),
        modsCount: getInstalledModsCount(costume.id)
    }))
);

const charactersList = computed(() => {
    const groups = new Map<string, Character[]>();

    for (const char of sortedCharacters.value) {
        if (!groups.has(char.character)) {
            groups.set(char.character, []);
        }
        groups.get(char.character)!.push(char);
    }

    return Array.from(groups.entries()).map(([name, costumes]) => ({
        name,
        costumes: costumes.map(costume => ({
            ...costume,
            hasCutscene: hasCutsceneInstalled(costume.id),
            hasStanding: hasStandingInstalled(costume.id),
            hasDating: hasDatingInstalled(costume.id),
            modsCount: getInstalledModsCount(costume.id)
        }))
    }));
});

function refreshData() {
    charactersStore.loadCharacters()
    modsStore.discoverMods()
}

const openCostumeDetails = (costume: Character) => {
    if (viewMode.value === 'page') {
        const id = typeof costume.id === 'string' ? costume.id : costume.id[0];
        router.push({ name: 'character-page', params: { characterId: id } });
        return;
    }
    selectedCostume.value = costume;
    showCostumeModal.value = true;
};

const AddModMenu = defineComponent({
    setup() {
        return () =>
            h(Popover, {}, {
                trigger: ({ toggle }: any) =>
                    h(Button, {
                        label: t('charactersTab.actions.addMod'),
                        icon: FolderPlus,
                        variant: 'text',
                        onClick: toggle
                    }),
                default: ({ close }: any) =>
                    h('ul', { class: 'bg-surface-popover border-border-default border rounded-md' }, addModMenuItems.value.map(item =>
                        h('li', { key: item.label },
                            h('button', {
                                class: 'w-full cursor-pointer text-left px-4 py-2 hover:bg-state-hover  text-sm font-medium',
                                onClick: () => { item.clicked(); close() }
                            }, item.label)
                        )
                    ))
            })
    }
})

useHeader({
    title: t('charactersTab.title'),
    subtitle: computed(() =>
        t('charactersTab.subtitle', {
            enabledModsCount: enabledModsCount.value,
            totalModsCount: totalModsCount.value
        })
    ),
    buttons: [
        { render: () => h(Button, {
            variant: 'text',
            label: t(filtersHidden.value ? 'charactersTab.filters.show' : 'charactersTab.filters.hide'),
            icon: filtersHidden.value ? PanelLeftOpen : PanelLeftClose,
            'aria-controls': 'characters-filters',
            'aria-expanded': !filtersHidden.value,
            onClick: () => { filtersHidden.value = !filtersHidden.value }
        }) },
        { icon: RefreshCcw, label: t('common.actions.refreshMods'), action: refreshData },
        { render: () => h(AddModMenu) }
    ]
})

onDeactivated(() => {
    if (scrollContainer.value) scrollTop.value = scrollContainer.value.scrollTop;
});

onActivated(() => {
    if (scrollContainer.value) scrollContainer.value.scrollTop = scrollTop.value;
});

onMounted(() => {
    if (route.query.characterId) {
        console.log('Found characterId in query:', route.query.characterId);
        const costume = charactersStore.getCharacterById(route.query.characterId as string);
        if (costume) {
            selectedCostume.value = costume;
            showCostumeModal.value = true;
        }
    }

    console.log(modIndex)
})

watch(() => route.query.characterId, (newCharacterId) => {
    nextTick(() => {
        if (newCharacterId) {
            const costume = charactersStore.getCharacterById(newCharacterId as string);
            if (costume) {
                selectedCostume.value = costume;
                showCostumeModal.value = true;
            }
        } else {
            showCostumeModal.value = false;
            selectedCostume.value = null;
        }
    })
})
</script>

<template>
    <div class="flex flex-row w-full h-full p-4 py-2 gap-4 bg-surface-app overflow-hidden">
        <div class="flex-1 min-h-0 flex flex-col gap-2.5 overflow-hidden">
            <div
                class="flex flex-row flex-wrap items-center gap-1.5 min-h-7.5 px-2 py-1.5 bg-surface-panel rounded-md border border-border-default">
                <span v-if="!activeFilters.length" class="text-xs text-text-secondary">
                    {{ t('charactersTab.filters.noActiveFilters') }}
                </span>

                <span v-for="filter in activeFilters" :key="filter.key"
                    class="inline-flex items-center gap-1 pl-2 pr-0.75py-0.5 text-xs rounded bg-state-hover text-text-primary">
                    {{ filter.label }}
                    <button type="button"
                        class="flex items-center justify-center size-6 shrink-0 rounded-[3px] text-text-secondary hover:text-text-primary transition-colors cursor-pointer"
                        :aria-label="t('charactersTab.filters.removeFilter', { filter: filter.label })"
                        @click="removeFilter(filter.key)">
                        <X :size="14" aria-hidden="true" />
                    </button>
                </span>

                <button v-if="activeFilters.length" type="button"
                    class="ml-auto cursor-pointer text-xs text-text-secondary underline hover:text-text-primary transition-colors"
                    @click="clearFilters">
                    {{ t('charactersTab.filters.clearAll') }}
                </button>
            </div>

            <div class="flex-1 min-h-0 overflow-hidden">
                <CharacterList v-if="viewMode == 'list'" :items="charactersList" @openModDetails="openCostumeDetails" />
                <CharacterGrid v-else :items="charactersGrid" @openModDetails="openCostumeDetails" />
            </div>
        </div>

        <div v-if="!filtersHidden" id="characters-filters"
            class="flex overflow-y-auto flex-col gap-2.5 items-start justify-start w-full max-w-70 min-w-50 p-2 bg-surface-panel rounded-md border border-border-default">
            <h1 class="text-lg font-bold text-text-primary flex flex-row justify-between items-center w-full">
                {{ t('charactersTab.filters.title') }}
            </h1>
            <div class="grid w-full grid-cols-2 gap-1">
                <button v-for="mode in viewModes" :key="mode.value" type="button"
                    class="flex items-center gap-1.5 rounded px-2 py-1.5 text-left text-xs cursor-pointer hover:bg-state-hover"
                    :aria-pressed="viewMode === mode.value"
                    :class="viewMode === mode.value ? 'bg-accent-muted text-accent font-semibold' : 'text-text-secondary'"
                    @click="viewMode = mode.value">
                    <component :is="mode.icon" class="size-4 shrink-0" />{{ t(mode.label) }}
                </button>
            </div>

            <div class="flex flex-col gap-4 w-full">
                <div class="min-h-10 w-full">
                    <Input v-model="userFilters.searchQuery" :placeholder="t('charactersTab.filters.searchPlaceholder')"
                        class="w-64" />
                </div>

                <div class="flex flex-col gap-1.5">
                    <label class="text-sm font-semibold text-text-primary">{{ t('charactersTab.filters.sortBy.title')
                        }}</label>
                    <Select v-model="userFilters.sortBy" :options="sortOptions" />
                </div>

                <div class="flex flex-col gap-2">
                    <label class="text-sm font-semibold text-text-primary">{{ t('charactersTab.filters.modStatus.title')
                        }}</label>
                    <div class="flex flex-col gap-2">
                        <div class="flex flex-col gap-1">
                            <label for="cutscene" class="text-xs font-medium text-text-secondary">{{
                                t('charactersTab.filters.modStatus.hasCutscene') }}</label>
                            <Select id="cutscene" v-model="userFilters.cutscene" :options="modStatusOptions" />
                        </div>
                        <div class="flex flex-col gap-1">
                            <label for="standing" class="text-xs font-medium text-text-secondary">{{
                                t('charactersTab.filters.modStatus.hasStanding') }}</label>
                            <Select id="standing" v-model="userFilters.standing" :options="modStatusOptions" />
                        </div>
                        <div class="flex flex-col gap-1">
                            <label for="dating" class="text-xs font-medium text-text-secondary">{{
                                t('charactersTab.filters.modStatus.hasDating') }}</label>
                            <Select id="dating" v-model="userFilters.dating" :options="modStatusOptions" />
                        </div>
                    </div>
                </div>

                <div class="flex flex-col gap-2">
                    <label class="text-sm font-semibold text-text-primary">{{
                        t('charactersTab.filters.extraFilters.title') }}</label>
                    <div class="flex flex-col gap-1.5">
                        <Checkbox v-model="userFilters.hideMenCharacters"
                            :label="t('charactersTab.filters.extraFilters.hideMenCharacters')" />
                        <Checkbox v-model="userFilters.hideWomenCharacters"
                            :label="t('charactersTab.filters.extraFilters.hideWomenCharacters')" />
                        <Checkbox v-model="userFilters.onlyCharactersWithMods"
                            :label="t('charactersTab.filters.extraFilters.onlyCharactersWithMods')" />
                        <Checkbox v-model="userFilters.onlyCharactersWithoutMods"
                            :label="t('charactersTab.filters.extraFilters.onlyCharactersWithoutMods')" />
                        <Checkbox v-model="userFilters.onlyCollabCharacters"
                            :label="t('charactersTab.filters.extraFilters.onlyCollabCharacters')" />
                    </div>
                </div>

                <div class="flex flex-col gap-2">
                    <label class="text-sm font-semibold text-text-primary">{{
                        t('charactersTab.filters.releasePeriod.title') }}</label>
                    <Select v-model="userFilters.releasePeriod" :options="releasePeriodOptions" />
                </div>

                <Button class="w-full" :disabled="!activeFilters.length"
                    :label="activeFilters.length
                        ? t('charactersTab.filters.clearWithCount', { count: activeFilters.length })
                        : t('charactersTab.filters.clear')"
                    @click="clearFilters" />
            </div>
        </div>

        <CharacterModal v-model:show="showCostumeModal" :selectedCostume="selectedCostume"
            :getInstalledMods="getInstalledMods" :toggleMod="toggleMods" />
    </div>
</template>

<style scoped></style>
