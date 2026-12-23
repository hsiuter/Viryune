import { createApp } from 'vue'
import App from './App.vue'
import Studio from './Studio.vue'
import './style.css'

createApp(window.__TAURI__ || location.hash.startsWith('#studio=') ? Studio : App).mount('#app')
