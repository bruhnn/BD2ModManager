import { computed, type Ref } from 'vue'

import type { Character } from '../../stores/characters'
import { type BD2ModExtended, useModsStore } from '../../stores/mods'

export function characterModType(mod: BD2ModExtended) {
    const type = mod.modType?.type
    return type === 'NPC' ? 'Standing' : type
}

export function useCharacterMods(costume: Readonly<Ref<Character | null>>) {
    const modsStore = useModsStore()

    const costumeIds = computed((): string[] => {
        const id = costume.value?.id
        return Array.isArray(id) ? [...id] : id ? [id as string] : []
    })

    const installedMods = computed(() => {
        if (!costume.value) return []

        return modsStore.extendedMods.filter(mod => {
            if (!mod.modType) return false

            const { type } = mod.modType

            if (['Cutscene', 'Standing'].includes(type)) {
                return 'id' in mod.modType && costumeIds.value.includes(mod.modType.id)
            }

            if (type === 'NPC') {
                if (!mod.character) return false

                const modCharIds = Array.isArray(mod.character.id) ? [...mod.character.id] : [mod.character.id]
                return modCharIds.some(id => costumeIds.value.includes(id))
            }

            if (type === 'Dating') {
                return 'id' in mod.modType && mod.modType.id === costume.value?.dating_id
            }

            return false
        })
    })

    const modsByType = computed(() => {
        const grouped = {
            Standing: [] as BD2ModExtended[],
            Cutscene: [] as BD2ModExtended[],
            Dating: [] as BD2ModExtended[]
        }

        installedMods.value.forEach(mod => {
            const type = characterModType(mod)

            if (type && type in grouped) {
                grouped[type as keyof typeof grouped].push(mod)
            }
        })

        return grouped
    })

    const enabledModsCount = computed(() =>
        installedMods.value.filter(mod => mod.enabled).length
    )

    return { costumeIds, installedMods, modsByType, enabledModsCount }
}
