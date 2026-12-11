import hljs from 'highlight.js/lib/core'
import bash from 'highlight.js/lib/languages/bash'
import c from 'highlight.js/lib/languages/c'
import cpp from 'highlight.js/lib/languages/cpp'
import csharp from 'highlight.js/lib/languages/csharp'
import css from 'highlight.js/lib/languages/css'
import go from 'highlight.js/lib/languages/go'
import ini from 'highlight.js/lib/languages/ini'
import java from 'highlight.js/lib/languages/java'
import javascript from 'highlight.js/lib/languages/javascript'
import json from 'highlight.js/lib/languages/json'
import kotlin from 'highlight.js/lib/languages/kotlin'
import markdown from 'highlight.js/lib/languages/markdown'
import php from 'highlight.js/lib/languages/php'
import powershell from 'highlight.js/lib/languages/powershell'
import python from 'highlight.js/lib/languages/python'
import ruby from 'highlight.js/lib/languages/ruby'
import rust from 'highlight.js/lib/languages/rust'
import scss from 'highlight.js/lib/languages/scss'
import sql from 'highlight.js/lib/languages/sql'
import swift from 'highlight.js/lib/languages/swift'
import typescript from 'highlight.js/lib/languages/typescript'
import xml from 'highlight.js/lib/languages/xml'
import yaml from 'highlight.js/lib/languages/yaml'

hljs.registerLanguage('xml', xml)
hljs.registerLanguage('html', xml)
hljs.registerLanguage('rust', rust)
hljs.registerLanguage('javascript', javascript)
hljs.registerLanguage('typescript', typescript)
hljs.registerLanguage('java', java)
hljs.registerLanguage('python', python)
hljs.registerLanguage('css', css)
hljs.registerLanguage('scss', scss)
hljs.registerLanguage('json', json)
hljs.registerLanguage('sql', sql)
hljs.registerLanguage('bash', bash)
hljs.registerLanguage('powershell', powershell)
hljs.registerLanguage('go', go)
hljs.registerLanguage('c', c)
hljs.registerLanguage('cpp', cpp)
hljs.registerLanguage('csharp', csharp)
hljs.registerLanguage('yaml', yaml)
hljs.registerLanguage('ini', ini)
hljs.registerLanguage('markdown', markdown)
hljs.registerLanguage('php', php)
hljs.registerLanguage('ruby', ruby)
hljs.registerLanguage('kotlin', kotlin)
hljs.registerLanguage('swift', swift)

export interface LangInfo {
  hljsLang: string | null
  label: string
}

const EXT_MAP: Record<string, LangInfo> = {
  html: { hljsLang: 'html', label: 'HTML' },
  htm: { hljsLang: 'html', label: 'HTML' },
  xml: { hljsLang: 'xml', label: 'XML' },
  svg: { hljsLang: 'xml', label: 'SVG' },
  vue: { hljsLang: 'html', label: 'Vue' },
  svelte: { hljsLang: 'html', label: 'Svelte' },
  rs: { hljsLang: 'rust', label: 'Rust' },
  js: { hljsLang: 'javascript', label: 'JavaScript' },
  mjs: { hljsLang: 'javascript', label: 'JavaScript' },
  cjs: { hljsLang: 'javascript', label: 'JavaScript' },
  jsx: { hljsLang: 'javascript', label: 'React JSX' },
  ts: { hljsLang: 'typescript', label: 'TypeScript' },
  tsx: { hljsLang: 'typescript', label: 'React TSX' },
  java: { hljsLang: 'java', label: 'Java' },
  py: { hljsLang: 'python', label: 'Python' },
  css: { hljsLang: 'css', label: 'CSS' },
  scss: { hljsLang: 'scss', label: 'SCSS' },
  json: { hljsLang: 'json', label: 'JSON' },
  sql: { hljsLang: 'sql', label: 'SQL' },
  sh: { hljsLang: 'bash', label: 'Bash' },
  bash: { hljsLang: 'bash', label: 'Bash' },
  ps1: { hljsLang: 'powershell', label: 'PowerShell' },
  go: { hljsLang: 'go', label: 'Go' },
  c: { hljsLang: 'c', label: 'C' },
  h: { hljsLang: 'c', label: 'C/H' },
  cpp: { hljsLang: 'cpp', label: 'C++' },
  cc: { hljsLang: 'cpp', label: 'C++' },
  hpp: { hljsLang: 'cpp', label: 'C++' },
  cs: { hljsLang: 'csharp', label: 'C#' },
  yml: { hljsLang: 'yaml', label: 'YAML' },
  yaml: { hljsLang: 'yaml', label: 'YAML' },
  toml: { hljsLang: 'ini', label: 'TOML' },
  ini: { hljsLang: 'ini', label: 'INI' },
  md: { hljsLang: 'markdown', label: 'Markdown' },
  php: { hljsLang: 'php', label: 'PHP' },
  rb: { hljsLang: 'ruby', label: 'Ruby' },
  kt: { hljsLang: 'kotlin', label: 'Kotlin' },
  swift: { hljsLang: 'swift', label: 'Swift' },
}

export function detectLanguage(filePath: string): LangInfo {
  const clean = filePath.split('/').pop()?.split('\\').pop() ?? ''
  const ext = clean.includes('.') ? clean.split('.').pop()?.toLowerCase() ?? '' : ''
  return EXT_MAP[ext] ?? { hljsLang: null, label: ext ? ext.toUpperCase() : 'Text' }
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
}

export function highlightCodeLine(code: string, hljsLang: string | null): string {
  if (!code) return '&nbsp;'
  if (!hljsLang) return escapeHtml(code)
  try {
    return hljs.highlight(code, { language: hljsLang, ignoreIllegals: true }).value
  } catch {
    return escapeHtml(code)
  }
}
