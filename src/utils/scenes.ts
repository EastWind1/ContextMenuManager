import type { ItemDto, SceneDto, TabId } from '../types'

const tabColors: Record<TabId, string> = {
  general: '#4f6bed',
  type: '#2dd4bf',
  rules: '#f59e0b',
  about: '#a78bfa',
}

export interface MenuTypeCounts {
  modern: number
  legacy: number
}

export function categoryColor(value: TabId): string {
  return tabColors[value] ?? tabColors.general
}

export function groupTitle(sceneId: string): string {
  switch (sceneId) {
    case 'file':
      return '常用场景'
    case 'computer':
      return '系统位置'
    case 'new':
      return '快捷菜单'
    case 'lnkFile':
      return '文件类型'
    case 'dragDrop':
      return '工具'
    case 'settings':
      return '应用'
    default:
      return '其他'
  }
}

export function sceneTitle(scenes: SceneDto[], id: string): string {
  return scenes.find((scene) => scene.id === id)?.title ?? id
}

export function truncate(text: string, maxChars: number): string {
  let result = ''
  for (const [index, char] of Array.from(text).entries()) {
    if (index >= maxChars) {
      result += '…'
      break
    }
    result += char === '\n' || char === '\r' ? ' ' : char
  }
  return result
}

export function displayDetail(item: ItemDto, showFilePath: boolean): string {
  if (showFilePath && item.subtitle) {
    return item.subtitle.replaceAll('\n', ' ')
  }
  return item.sourceText
}
