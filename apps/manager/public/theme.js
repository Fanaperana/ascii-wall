// Before first paint, so a dark theme never flashes white (a file: the CSP forbids inline scripts).
const t = localStorage.getItem('theme');
if (t === 'dark' || (t !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches)) document.documentElement.classList.add('dark');
