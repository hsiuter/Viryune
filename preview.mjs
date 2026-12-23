// Pack the production build for local use without a running development server.
import { readFileSync, writeFileSync } from 'node:fs'
const read = file => readFileSync('dist/' + file, 'utf8')
const page = read('index.html')
  .replace(/<script [^>]*src="\/(assets\/[^"]+\.js)"[^>]*><\/script>/, (_, file) =>
    '<script type="module">' + read(file).replaceAll('</script', '<\\/script') + '</script>')
  .replace(/<link [^>]*href="\/(assets\/[^"]+\.css)"[^>]*>/, (_, file) =>
    '<style>' + read(file) + '</style>')
if (!page.includes('<style>') || page.includes('="/assets/')) throw Error('Unexpected Vite output')
writeFileSync('dist/preview.html', page)
