export type DateFormat = 'language' | 'ymd' | 'dmy' | 'mdy' | 'relative'

const DAY = 24 * 60 * 60 * 1000

function pad(value: number): string {
    return String(value).padStart(2, '0')
}

function formatRelative(date: Date, locale: string): string {
    const formatter = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
    const diff = date.getTime() - Date.now()
    const days = Math.round(diff / DAY)

    if (Math.abs(days) < 1) {
        const minutes = Math.round(diff / (60 * 1000))
        if (minutes === 0) return formatter.format(0, 'second')
        const hours = Math.round(diff / (60 * 60 * 1000))
        if (Math.abs(hours) < 1) return formatter.format(minutes, 'minute')
        return formatter.format(hours, 'hour')
    }
    if (Math.abs(days) < 30) return formatter.format(days, 'day')
    if (Math.abs(days) < 365) return formatter.format(Math.round(days / 30), 'month')
    return formatter.format(Math.round(days / 365), 'year')
}

// locale is the app locale, like "en_US"
export function formatDate(date: Date, format: DateFormat, locale: string): string {
    const dateLocale = locale.replace('_', '-')
    const year = date.getFullYear()
    const month = pad(date.getMonth() + 1)
    const day = pad(date.getDate())

    switch (format) {
        case 'ymd':
            return `${year}-${month}-${day}`
        case 'dmy':
            return `${day}/${month}/${year}`
        case 'mdy':
            return `${month}/${day}/${year}`
        case 'relative':
            return formatRelative(date, dateLocale)
        default:
            return date.toLocaleDateString(dateLocale)
    }
}

export function formatDateTime(date: Date, locale: string): string {
    return date.toLocaleString(locale.replace('_', '-'))
}
