import { convertFileSrc } from '@tauri-apps/api/core'

export function standingPortraitUrl(id: string | readonly string[]): string {
    const ids = typeof id === 'string' ? id : id.join(',')
    return convertFileSrc(`standing/${ids}`, 'bd2assets') + '?v=3'
}

export function fullPortraitUrl(id: string | readonly string[]): string {
    const costumeId = typeof id === 'string' ? id : id[0]
    return convertFileSrc(`portraits/${costumeId}`, 'bd2assets')
}
