import { createApp } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import './styles.css'
import App from './App.vue'

createApp(App).mount('#app')

// Safety net: the window starts hidden so the first painted frame already has
// the correct theme. If startup fails before App reveals it, show it anyway.
setTimeout(() => {
  try {
    void getCurrentWindow().show()
  } catch {
    // Not running inside Tauri.
  }
}, 3000)
