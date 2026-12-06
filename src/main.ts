import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import './lib/state/theme.svelte';
import { isMac, isWindows } from './lib/platform';

document.documentElement.dataset.platform = isMac ? 'mac' : isWindows ? 'windows' : 'linux';

export default mount(App, { target: document.getElementById('app')! });
