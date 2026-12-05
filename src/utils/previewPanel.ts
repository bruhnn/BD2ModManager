type DropPosition = { x: number; y: number };

export function isOverPreviewPanel(position?: DropPosition): boolean {
    const panel = document.querySelector<HTMLElement>('[data-preview-panel]');
    if (!panel || !position || panel.offsetParent === null) return false;

    const bounds = panel.getBoundingClientRect();
    const x = position.x / window.devicePixelRatio;
    const y = position.y / window.devicePixelRatio;

    return x >= bounds.left && x <= bounds.right && y >= bounds.top && y <= bounds.bottom;
}
