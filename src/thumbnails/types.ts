export type SpineSource = {
    kind: 'spine'
    skeleton: string
    atlas: string
    pages: Record<string, string>
    version: '4.1' | '4.2'
    revision: string
}

export type ImageSource = {
    kind: 'image'
    path: string
    revision: string
}

export type Source = ImageSource | SpineSource

export type Cutscene = {
    id: string
    asset: string
    parts: Record<string, SpineSource>
    timeline: number | null
    // how many thumbnail frames the Preview has for this cutscene
    frames: number
    backgrounds?: boolean
}

export type Plan = {
    key: string
    // the game asset the mod replaces, from its .modfile
    asset: string | null
    source: Source
    cutscene: Cutscene | null
    dating: string | null
    preview: string
}

export type ThumbnailSlot = 1 | 2

export type RenderJob = {
    id: string
    key: string
    plan: Plan
    slot: ThumbnailSlot
}

export type RenderResult = {
    id: string
    key: string
    path?: string
    error?: string
}

export const RENDERER_LABEL = 'thumbnail-renderer'
export const RENDER_EVENT = 'thumbnail:render'
export const CANCEL_EVENT = 'thumbnail:cancel'
export const RESULT_EVENT = 'thumbnail:result'
export const PING_EVENT = 'thumbnail:ping'
export const READY_EVENT = 'thumbnail:renderer-ready'
