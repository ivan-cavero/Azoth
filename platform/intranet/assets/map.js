// The /map page: fetches the function sweep and the named entries, then draws every
// cell on one canvas per area panel. Never one DOM node per function: a panel's cells
// are pixels of an off-screen ImageData, blitted up to its on-screen canvas, so hover
// and keyboard focus are plain arithmetic on the mouse or key, not a hit test against
// hundreds of thousands of elements.
;(() => {
'use strict'

const root = document.getElementById('map-root')
if (!root) return

const config = {
  functionsAvailable: root.dataset.functionsAvailable === 'true',
  functionsUrl: root.dataset.functionsUrl,
  metaUrl: root.dataset.metaUrl,
  entriesUrl: root.dataset.entriesUrl,
}

const RECORD_BYTES = 13
const MAX_CELL = 40
const GRID_FROM = 5 // from this cell size on, a line parts the cells

// --- Shared state -----------------------------------------------------------

const state = {
  mode: 'functions',
  area: '',
  stateFilter: '',
  confirmed: false,
  named: false,
  q: '',
  sel: '',
}

const shortcuts = [
  { label: 'Login', area: 'gateway-login' },
  { label: 'World entry / starting zone', area: 'world-entry' },
  { label: 'Create or delete a character', area: 'character-select' },
  { label: 'Tutorial / prologue', area: 'tutorial' },
  { label: 'Quests (objectives)', area: 'objectives' },
]

// Colour says only how well a thing is known. A state has a CSS class (map.css) so that
// the legend and the canvas can never differ.
let palette = null
function readPalette() {
  const probe = document.createElement('i')
  probe.className = 'map-swatch'
  root.append(probe)
  const dot = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  palette = Object.create(null)
  for (const name of ['candidate', 'partial', 'complete', 'known', 'unseen', 'read', 'checked', 'proven']) {
    probe.dataset.state = name
    dot.clearRect(0, 0, 1, 1)
    dot.fillStyle = getComputedStyle(probe).backgroundColor
    dot.fillRect(0, 0, 1, 1)
    palette[name] = dot.getImageData(0, 0, 1, 1).data
  }
  probe.remove()
}

// --- URL state ----------------------------------------------------------------

function readUrl() {
  const params = new URLSearchParams(location.search)
  state.mode = params.get('mode') === 'entries' ? 'entries' : 'functions'
  state.area = params.get('area') || ''
  state.stateFilter = params.get('state') || ''
  state.confirmed = params.get('confirmed') === '1'
  state.named = params.get('named') === '1'
  state.q = params.get('q') || ''
  state.sel = params.get('sel') || ''
}

function writeUrl() {
  const params = new URLSearchParams()
  if (state.mode !== 'functions') params.set('mode', state.mode)
  if (state.area) params.set('area', state.area)
  if (state.stateFilter) params.set('state', state.stateFilter)
  if (state.confirmed) params.set('confirmed', '1')
  if (state.named) params.set('named', '1')
  if (state.q) params.set('q', state.q)
  if (state.sel) params.set('sel', state.sel)
  const query = params.toString()
  history.replaceState(null, '', query ? ('?' + query) : location.pathname)
}

// --- Loading --------------------------------------------------------------

let meta = null
let functionsData = null // { count, view, known }
let entriesData = null // array of entry rows

async function loadMeta() {
  const response = await fetch(config.metaUrl)
  meta = await response.json()
}

async function loadFunctions() {
  if (functionsData || !meta.functions || !meta.functions.available) return
  const response = await fetch(config.functionsUrl)
  const buffer = await response.arrayBuffer()
  const view = new DataView(buffer)
  const count = Math.floor(buffer.byteLength / RECORD_BYTES)
  const known = new Map()
  for (const row of meta.functions.known) known.set(Number.parseInt(row.va, 16), row)
  functionsData = { count, view, known }
}

async function loadEntries() {
  if (entriesData) return
  const response = await fetch(config.entriesUrl)
  entriesData = await response.json()
}

// --- Reading one function record --------------------------------------------

function functionAt(index) {
  const base = index * RECORD_BYTES
  const view = functionsData.view
  const low = view.getUint32(base, true)
  const high = view.getUint32(base + 4, true)
  const va = high * 4294967296 + low
  const size = view.getUint16(base + 8, true)
  const area = view.getUint8(base + 10)
  const flags = view.getUint8(base + 11)
  const callers = view.getUint8(base + 12)
  return {
    va,
    size,
    area,
    pdata: (flags & 1) !== 0,
    body: (flags >> 1) & 3, // 0 other/unknown, 1 partial, 2 complete
    priority: (flags >> 3) & 7,
    callers,
  }
}

function vaHex(va) {
  return '0x' + va.toString(16)
}

function parseAddress(text) {
  const trimmed = text.trim()
  const digits = trimmed.replace(/^0x/i, '').replace(/^FUN_/i, '')
  if (!/^[0-9a-f]{7,15}$/i.test(digits)) return null
  return Number.parseInt(digits, 16)
}

function binarySearchVa(target) {
  let low = 0
  let high = functionsData.count - 1
  while (low <= high) {
    const mid = (low + high) >> 1
    const va = functionAt(mid).va
    if (va === target) return mid
    if (va < target) low = mid + 1
    else high = mid - 1
  }
  return -1
}

// --- Building the panel models ------------------------------------------------

// One row per area: its true count, and the indices (into the loaded data) of the
// cells a current filter keeps, in the same order the data already has them (by
// address for functions, by id for entries), which is also the grid's fill order.
function buildPanels() {
  if (state.mode === 'functions') return buildFunctionPanels()
  return buildEntryPanels()
}

function functionPasses(record) {
  if (state.confirmed && !record.pdata) return false
  if (state.stateFilter === 'candidate' && record.pdata) return false
  if (state.stateFilter === 'partial' && (!record.pdata || record.body !== 1)) return false
  if (state.stateFilter === 'complete' && (!record.pdata || record.body !== 2)) return false
  if (state.named && !functionsData.known.has(record.va)) return false
  return true
}

function buildFunctionPanels() {
  const areas = meta.functions.areas
  const totals = new Array(areas.length).fill(0)
  const byArea = areas.map(() => [])
  for (let i = 0; i < functionsData.count; i++) {
    const record = functionAt(i)
    totals[record.area]++
    if (functionPasses(record)) byArea[record.area].push(i)
  }
  return areas
    .map((name, id) => ({ name: name, total: totals[id], shown: byArea[id], area: id }))
    .filter((panel) => !state.area || panel.name === state.area)
    .filter((panel) => panel.total > 0)
}

function entryPasses(entry) {
  if (state.stateFilter && entry.state !== state.stateFilter) return false
  return true
}

function buildEntryPanels() {
  const byArea = new Map()
  for (const entry of entriesData) {
    if (!byArea.has(entry.area)) byArea.set(entry.area, { total: 0, shown: [] })
    const bucket = byArea.get(entry.area)
    bucket.total++
    if (entryPasses(entry)) bucket.shown.push(entry)
  }
  return [...byArea.entries()]
    .map(([name, bucket]) => ({ name: name, total: bucket.total, shown: bucket.shown, area: name }))
    .filter((panel) => !state.area || panel.name === state.area)
    .sort((a, b) => b.total - a.total)
}

// --- Drawing one panel --------------------------------------------------------

function cellState(key) {
  if (state.mode !== 'functions') return palette[key.state] ? key.state : 'unseen'
  const record = functionAt(key)
  if (functionsData.known.has(record.va)) return 'known'
  if (!record.pdata) return 'candidate'
  return record.body === 2 ? 'complete' : 'partial'
}

// The cells at one pixel each. The panel draws this picture scaled, so moving and
// zooming never touch the cells again.
function paintOffscreen(shown, columns, rows) {
  const canvas = document.createElement('canvas')
  canvas.width = columns
  canvas.height = rows
  const ctx = canvas.getContext('2d')
  const image = ctx.createImageData(columns, rows)
  for (let i = 0; i < shown.length; i++) image.data.set(palette[cellState(shown[i])], i * 4)
  ctx.putImageData(image, 0, 0)
  return canvas
}

function areaTitle(name) {
  const text = name.replaceAll('-', ' ')
  return text[0].toUpperCase() + text.slice(1)
}

class Panel {
  constructor(model) {
    this.model = model
    this.columns = 1
    this.rows = 1
    this.fit = 1
    this.view = { cell: 1, x: 0, y: 0 } // cell size, and where the first cell stands
    this.focus = -1
    this.element = this.build()
  }

  build() {
    const element = document.createElement('section')
    element.className = 'map-panel'
    element.innerHTML = '<div class="map-panel-head"><button type="button"></button><small></small></div>' +
      '<div class="map-panel-body" tabindex="0" role="application"><canvas></canvas></div>'
    this.title = element.querySelector('button')
    this.countLabel = element.querySelector('small')
    this.body = element.querySelector('.map-panel-body')
    this.canvas = element.querySelector('canvas')
    this.title.addEventListener('click', () => showArea(state.area ? '' : this.model.name))
    this.body.addEventListener('pointerdown', (event) => this.onDown(event))
    this.body.addEventListener('pointermove', (event) => this.onMove(event))
    this.body.addEventListener('pointerup', (event) => this.onUp(event))
    this.body.addEventListener('pointercancel', () => { this.drag = null })
    this.body.addEventListener('pointerleave', () => hideTip())
    this.body.addEventListener('wheel', (event) => this.onWheel(event), { passive: false })
    this.body.addEventListener('keydown', (event) => this.onKey(event))
    this.body.addEventListener('focus', () => this.showFocus())
    return element
  }

  describe() {
    this.title.textContent = areaTitle(this.model.name)
    this.title.title = state.area ? 'Back to every area' : 'Open this area alone'
    const shown = this.model.shown.length
    this.countLabel.textContent =
      shown === this.model.total
        ? ('' + this.model.total.toLocaleString())
        : (shown.toLocaleString() + ' of ' + this.model.total.toLocaleString())
    this.body.setAttribute(
      'aria-label',
      this.model.name + ', ' + shown.toLocaleString() + ' cells. Arrow keys move, plus and minus zoom, Enter opens.'
    )
  }

  // Lays the cells out for the present size of the panel, and shows all of them.
  repaint() {
    this.width = this.body.clientWidth
    this.height = this.body.clientHeight
    const count = Math.max(1, this.model.shown.length)
    // The most columns that still fit all the rows, with square cells.
    this.fit = Math.min(MAX_CELL, Math.sqrt((this.width * this.height) / count))
    while (Math.floor(this.width / this.fit) * Math.floor(this.height / this.fit) < count) this.fit *= 0.995
    this.columns = Math.max(1, Math.floor(this.width / this.fit))
    this.rows = Math.ceil(count / this.columns)
    this.known = []
    this.model.shown.forEach((key, index) => {
      if (['known', 'proven'].includes(cellState(key))) this.known.push(index)
    })
    this.picture = paintOffscreen(this.model.shown, this.columns, this.rows)
    const dpr = window.devicePixelRatio || 1
    this.canvas.width = Math.round(this.width * dpr)
    this.canvas.height = Math.round(this.height * dpr)
    this.view = { cell: this.fit, x: 0, y: 0 }
    this.draw()
  }

  draw() {
    const { cell, x, y } = this.view
    const dpr = window.devicePixelRatio || 1
    const ctx = this.canvas.getContext('2d')
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    ctx.clearRect(0, 0, this.width, this.height)
    ctx.imageSmoothingEnabled = cell < 1
    ctx.drawImage(this.picture, x, y, this.columns * cell, this.rows * cell)
    if (cell >= GRID_FROM) this.drawGrid(ctx)
    this.drawKnown(ctx)
    if (this.focus >= 0) {
      const box = Math.max(cell, 6)
      const left = x + ((this.focus % this.columns) + 0.5) * cell - box / 2
      const top = y + (Math.floor(this.focus / this.columns) + 0.5) * cell - box / 2
      ctx.strokeStyle = getComputedStyle(root).getPropertyValue('--link')
      ctx.lineWidth = 2
      ctx.strokeRect(left - 1, top - 1, box + 2, box + 2)
    }
  }

  // A known cell among thousands would be smaller than a point, so it is never drawn below 4.
  drawKnown(ctx) {
    const { cell, x, y } = this.view
    if (cell >= 4) return
    ctx.fillStyle = 'rgb(' + palette.known.slice(0, 3).join(',') + ')'
    for (const index of this.known) {
      ctx.fillRect(x + ((index % this.columns) + 0.5) * cell - 2, y + (Math.floor(index / this.columns) + 0.5) * cell - 2, 4, 4)
    }
  }

  drawGrid(ctx) {
    const { cell, x, y } = this.view
    ctx.fillStyle = getComputedStyle(root).getPropertyValue('--page')
    const right = Math.min(this.width, x + this.columns * cell)
    const bottom = Math.min(this.height, y + this.rows * cell)
    for (let at = x + Math.max(0, Math.floor(-x / cell)) * cell; at <= right; at += cell) ctx.fillRect(at, y, 1, this.rows * cell)
    for (let at = y + Math.max(0, Math.floor(-y / cell)) * cell; at <= bottom; at += cell) ctx.fillRect(x, at, this.columns * cell, 1)
  }

  moveTo(cell, x, y) {
    const inside = (at, size, room) => Math.min(0, Math.max(Math.min(0, room - size), at))
    this.view = {
      cell: cell,
      x: inside(x, this.columns * cell, this.width),
      y: inside(y, this.rows * cell, this.height),
    }
    this.draw()
  }

  // Zooms around one point of the panel, which stays under the pointer.
  zoom(factor, x = this.width / 2, y = this.height / 2) {
    const cell = Math.min(Math.max(MAX_CELL, this.fit), Math.max(this.fit, this.view.cell * factor))
    const scale = cell / this.view.cell
    this.moveTo(cell, x - (x - this.view.x) * scale, y - (y - this.view.y) * scale)
  }

  // Brings a cell to the middle, near enough to see it.
  reveal(index) {
    this.focus = index
    const cell = Math.max(this.view.cell, Math.min(14, MAX_CELL))
    const column = index % this.columns
    const row = Math.floor(index / this.columns)
    this.moveTo(cell, this.width / 2 - (column + 0.5) * cell, this.height / 2 - (row + 0.5) * cell)
  }

  indexAt(event) {
    const box = this.canvas.getBoundingClientRect()
    const column = Math.floor((event.clientX - box.left - this.view.x) / this.view.cell)
    const row = Math.floor((event.clientY - box.top - this.view.y) / this.view.cell)
    if (column < 0 || column >= this.columns || row < 0) return -1
    const index = row * this.columns + column
    return index < this.model.shown.length ? index : -1
  }

  onDown(event) {
    if (event.button !== 0) return
    this.drag = { x: event.clientX, y: event.clientY, view: this.view, moved: false }
    this.body.setPointerCapture(event.pointerId)
  }

  onUp(event) {
    const drag = this.drag
    this.drag = null
    if (drag && !drag.moved) this.onActivate(this.indexAt(event))
  }

  onMove(event) {
    if (!this.drag) return this.onHover(event)
    const right = event.clientX - this.drag.x
    const down = event.clientY - this.drag.y
    if (Math.abs(right) + Math.abs(down) > 4) this.drag.moved = true
    if (!this.drag.moved) return
    hideTip()
    this.moveTo(this.view.cell, this.drag.view.x + right, this.drag.view.y + down)
  }

  // Alone on the page a panel zooms with the wheel. Among others it needs Ctrl, so that
  // the page can still scroll.
  onWheel(event) {
    if (!state.area && !event.ctrlKey) return
    event.preventDefault()
    const box = this.canvas.getBoundingClientRect()
    this.zoom(Math.exp(-event.deltaY / 400), event.clientX - box.left, event.clientY - box.top)
    this.onHover(event)
  }

  keyOf(index) {
    return this.model.shown[index]
  }

  onHover(event) {
    const index = this.indexAt(event)
    if (index < 0) return hideTip()
    showTip(event.clientX, event.clientY, this.describeCell(index))
  }

  describeCell(index) {
    const key = this.keyOf(index)
    if (state.mode === 'functions') {
      const record = functionAt(key)
      const known = functionsData.known.get(record.va)
      const stateWord = record.pdata ? 'confirmed' : 'candidate'
      const bodyWord = record.pdata ? (record.body === 2 ? ', complete' : ', partial') : ''
      return {
        title: (known && known.name) || vaHex(record.va),
        lines: [
          vaHex(record.va) + ' \u00b7 ' + record.size + ' bytes \u00b7 ' + this.model.name,
          stateWord + bodyWord + ' \u00b7 ' + record.callers + (record.callers === 255 ? '+' : '') + ' callers',
          known && known.note ? (known.note.length > 220 ? known.note.slice(0, 220) + '\u2026' : known.note) : '',
        ].filter(Boolean),
      }
    }
    const entry = key
    return {
      title: entry.name || entry.id,
      lines: [entry.kind + ' \u00b7 ' + entry.area + ' \u00b7 ' + entry.state, entry.summary].filter(Boolean),
    }
  }

  onActivate(index) {
    if (index < 0) return
    this.focus = index
    this.draw()
    openDetail(state.mode, this.keyOf(index))
  }

  showFocus() {
    if (!this.model.shown.length || this.focus < 0) return
    announce(this.describeCell(this.focus))
  }

  onKey(event) {
    if (!this.model.shown.length) return
    const columns = this.columns
    if (event.key === '+' || event.key === '-') return this.zoom(event.key === '+' ? 1.6 : 1 / 1.6)
    const last = this.model.shown.length - 1
    const from = Math.max(0, this.focus)
    let next = from
    if (event.key === 'ArrowRight') next = Math.min(last, this.focus + 1)
    else if (event.key === 'ArrowLeft') next = Math.max(0, from - 1)
    else if (event.key === 'ArrowDown') next = Math.min(last, from + columns)
    else if (event.key === 'ArrowUp') next = Math.max(0, from - columns)
    else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      return this.onActivate(this.focus)
    } else return
    event.preventDefault()
    this.focus = next
    const { cell, x, y } = this.view
    const left = x + (next % columns) * cell
    const top = y + Math.floor(next / columns) * cell
    if (left < 0 || top < 0 || left + cell > this.width || top + cell > this.height) this.reveal(next)
    else this.draw()
    announce(this.describeCell(next))
  }
}

let panels = []

function render() {
  const panelsBox = root.querySelector('.map-panels')
  const models = buildPanels().sort((a, b) => weight(b) - weight(a))
  root.classList.toggle('alone', Boolean(state.area))
  panelsBox.innerHTML = ''
  panels = models.map((model) => new Panel(model))
  for (const panel of panels) {
    panelsBox.append(panel.element)
    panel.describe()
  }
  sizePanels()
  readPalette()
  for (const panel of panels) panel.repaint()
  renderLegend()
  renderShortcuts()
  root.querySelector('.map-status').textContent = statusLine(models)
}

function showArea(area) {
  state.area = area
  root.querySelector('.map-area').value = area
  writeUrl()
  render()
}

function statusLine(models) {
  const shown = models.reduce((sum, model) => sum + model.shown.length, 0)
  const total = models.reduce((sum, model) => sum + model.total, 0)
  const verb = state.mode === 'functions' ? 'function candidates' : 'named entries'
  const filtered = shown === total ? '' : (' (' + shown.toLocaleString() + ' shown by the current filter)')
  return total.toLocaleString() + ' ' + verb + ' in ' + models.length + ' ' +
    (models.length === 1 ? 'area' : 'areas') + filtered + '. Nearly all of it is not explained yet.'
}

// The areas nobody has sorted, and the code that is not the game's, come last and never
// larger than the rest, however many cells they hold. The count on the panel is the true one.
const LAST = ['unsorted', 'engine', 'library', 'shared-helper']
function weight(panel) {
  return LAST.includes(panel.name) ? -LAST.indexOf(panel.name) : Math.cbrt(panel.total)
}

// A comic page: every row fills the page, and the larger areas get the wider panels.
function sizePanels() {
  for (const panel of panels) {
    const model = panel.model
    const share = LAST.includes(model.name) ? 14 : Math.min(20, Math.max(5, Math.cbrt(model.total)))
    panel.element.style.flex = share.toFixed(1) + ' 1 ' + Math.round(share * 24) + 'px'
  }
}

function renderLegend() {
  const legend = root.querySelector('.map-legend')
  const items =
    state.mode === 'functions'
      ? [
          ['candidate', 'Candidate (not a confirmed start)'],
          ['partial', 'Confirmed, partly decompiled'],
          ['complete', 'Confirmed, fully decompiled'],
          ['known', 'Named or noted by this project'],
        ]
      : [
          ['unseen', 'Unseen'],
          ['read', 'Read'],
          ['checked', 'Checked'],
          ['proven', 'Proven'],
        ]
  legend.innerHTML = items
    .map(function (pair) {
      return '<span class="map-legend-item"><i class="map-swatch" data-state="' + pair[0] + '"></i>' + escapeHtml(pair[1]) + '</span>'
    })
    .join('')
}

function areaAvailable(area) {
  const list = state.mode === 'functions' ? (meta.functions && meta.functions.areas) : meta.entries.areas
  return Array.isArray(list) && list.includes(area)
}

function renderShortcuts() {
  const box = root.querySelector('.map-shortcuts')
  box.innerHTML = ''
  for (const shortcut of shortcuts) {
    const button = document.createElement('button')
    button.type = 'button'
    button.className = 'ef-quiet'
    button.textContent = shortcut.label
    const available = areaAvailable(shortcut.area)
    button.disabled = !available
    button.title = available ? ('Area: ' + shortcut.area) : 'No data in this mode yet'
    button.addEventListener('click', () => {
      showArea(shortcut.area)
    })
    box.append(button)
  }
}

function escapeHtml(text) {
  return text.replace(/[&<>"']/g, function (char) {
    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[char]
  })
}

// --- Hover tip ------------------------------------------------------------

let tip = null
function showTip(x, y, info) {
  if (!tip) {
    tip = document.createElement('div')
    tip.className = 'map-tip'
    document.body.append(tip)
  }
  tip.innerHTML = '<b>' + escapeHtml(info.title) + '</b>' +
    info.lines.map(function (line) { return '<div>' + escapeHtml(line) + '</div>' }).join('')
  tip.style.display = 'block'
  tip.style.left = Math.min(window.innerWidth - 340, x + 16) + 'px'
  tip.style.top = Math.min(window.innerHeight - 120, y + 16) + 'px'
}
function hideTip() {
  if (tip) tip.style.display = 'none'
}

function announce(info) {
  root.querySelector('.map-cell-announce').textContent = info.title + '. ' + info.lines.join('. ')
}

// --- Click detail -----------------------------------------------------------

async function openDetail(mode, key) {
  const detail = document.getElementById('map-detail')
  detail.hidden = false
  detail.innerHTML = '<p class="note">Loading…</p>'
  try {
    if (mode === 'functions') {
      const record = functionAt(key)
      state.sel = vaHex(record.va)
      const response = await fetch('/api/map/function.json?va=' + encodeURIComponent(vaHex(record.va)))
      renderFunctionDetail(detail, await response.json())
    } else {
      state.sel = key.id
      const response = await fetch('/api/map/entry.json?id=' + encodeURIComponent(key.id))
      renderEntryDetail(detail, await response.json())
    }
  } catch (error) {
    detail.innerHTML = '<p class="note">Could not load this cell.</p>'
  }
  writeUrl()
}

function closeButton() {
  return '<button type="button" class="ef-quiet close" aria-label="Close">\u00d7</button>'
}

function renderFunctionDetail(detail, info) {
  const rows = [
    ['Address', info.va],
    ['End', info.end],
    ['Size', info.size + ' bytes'],
    ['Area', info.area],
    ['State', (info.pdata ? 'confirmed start' : 'candidate') + (info.pdata ? (info.complete ? ', complete' : ', partial') : '')],
    ['Callers', info.callers + (info.callers === 255 ? '+' : '')],
    ['Why this area', info.reason],
    ['Name', info.name || '(none yet)'],
    ['Note', info.note || '(none yet)'],
  ]
  const neighbour = function (label, found) {
    return found ? ('<a href="#" data-jump="' + found.va + '">' + label + ': ' + found.va + '</a>') : ''
  }
  detail.innerHTML = closeButton() + '<h2>' + escapeHtml(info.name || info.va) + '</h2>' +
    '<dl>' + rows.map(function (row) {
      return '<div><dt>' + escapeHtml(row[0]) + '</dt><dd>' + escapeHtml(String(row[1])) + '</dd></div>'
    }).join('') + '</dl>' +
    '<p>' + neighbour('Previous', info.before) + ' ' + neighbour('Next', info.after) + '</p>' +
    '<p class="note">This is one of ' + meta.functions.total.toLocaleString() + ' sweep candidates; most are not explained.</p>'
  wireDetailLinks(detail)
}

function renderEntryDetail(detail, info) {
  const entry = info.entry || {}
  const note = info.note
  const known = note ? (note.known || []) : []
  const unknown = note ? (note.unknown || []) : []
  detail.innerHTML = closeButton() + '<h2>' + escapeHtml(entry.name || entry.id || '') + '</h2>' +
    '<dl>' +
    '<div><dt>Id</dt><dd>' + escapeHtml(entry.id || '') + '</dd></div>' +
    '<div><dt>Kind</dt><dd>' + escapeHtml(entry.kind || '') + '</dd></div>' +
    '<div><dt>Area</dt><dd>' + escapeHtml(entry.area || '') + '</dd></div>' +
    '<div><dt>State</dt><dd>' + (note ? escapeHtml(note.state || 'read') : 'unseen') + '</dd></div>' +
    '</dl>' +
    (note ? ('<p>' + escapeHtml(note.what || '') + '</p>') : '<p class="note">No note yet: nobody has explained this one.</p>') +
    (known.length ? ('<h3>Known</h3><ul>' + known.map(function (line) { return '<li>' + escapeHtml(line) + '</li>' }).join('') + '</ul>') : '') +
    (unknown.length ? ('<h3>Unknown</h3><ul>' + unknown.map(function (line) { return '<li>' + escapeHtml(line) + '</li>' }).join('') + '</ul>') : '')
}

function wireDetailLinks(detail) {
  for (const link of detail.querySelectorAll('[data-jump]')) {
    link.addEventListener('click', (event) => {
      event.preventDefault()
      const va = Number.parseInt(link.dataset.jump, 16)
      jumpToFunction(va)
    })
  }
}

// --- Search and jumping -------------------------------------------------------

function jumpTo(area, areaKey, key) {
  // A filter must not hide the very cell somebody asks for.
  state.stateFilter = ''
  state.confirmed = false
  state.named = false
  refreshFilterOptions()
  for (const flag of root.querySelectorAll('[data-flag]')) flag.checked = false
  if (state.area !== area || panels.length !== 1) {
    state.area = area
    root.querySelector('.map-area').value = area
  }
  render()
  const panel = panels.find((found) => found.model.area === areaKey)
  const index = panel ? panel.model.shown.indexOf(key) : -1
  if (index < 0) return
  panel.reveal(index)
  panel.body.focus({ preventScroll: true })
  openDetail(state.mode, key)
}

function jumpToFunction(va) {
  const index = binarySearchVa(va)
  if (index < 0) return say('No function starts at ' + vaHex(va) + '.')
  const area = functionAt(index).area
  jumpTo(meta.functions.areas[area], area, index)
}

function jumpToEntry(id) {
  const target = entriesData.find((entry) => entry.id === id)
  if (target) jumpTo(target.area, target.area, target)
}

function say(text) {
  root.querySelector('.map-status').textContent = text
}

async function runSearch(query) {
  state.q = query
  if (!query) return
  const needle = query.toLowerCase()
  if (state.mode === 'functions') {
    const va = parseAddress(query)
    if (va !== null) return jumpToFunction(va)
    const named = [...functionsData.known].find(([, row]) => (row.name || '').toLowerCase().includes(needle))
    if (named) return jumpToFunction(named[0])
    return say('No named function has "' + query + '". Try Named entries.')
  }
  const found = entriesData.find(
    (entry) => entry.id.toLowerCase().includes(needle) || (entry.name || '').toLowerCase().includes(needle)
  )
  if (found) jumpToEntry(found.id)
  else say('No entry has "' + query + '".')
}

function applySelection() {
  if (!state.sel) return
  if (state.mode === 'functions') {
    const va = parseAddress(state.sel)
    if (va !== null) jumpToFunction(va)
  } else if (entriesData) {
    jumpToEntry(state.sel)
  }
}

// --- Filters and toolbar ------------------------------------------------------

function fillSelect(select, options, value) {
  select.innerHTML = options.map(function (pair) {
    return '<option value="' + pair[0] + '">' + escapeHtml(pair[1]) + '</option>'
  }).join('')
  select.value = value
}

function refreshFilterOptions() {
  const areaSelect = root.querySelector('.map-area')
  const stateSelect = root.querySelector('.map-state')
  const areas =
    state.mode === 'functions' ? (meta.functions ? meta.functions.areas : []) : meta.entries.areas
  const areaOptions = [['', 'Every area']].concat([...areas].sort().map((area) => [area, area]))
  fillSelect(areaSelect, areaOptions, state.area)
  const stateOptions =
    state.mode === 'functions'
      ? [
          ['', 'Every state'],
          ['candidate', 'Candidate'],
          ['partial', 'Confirmed, partial'],
          ['complete', 'Confirmed, complete'],
        ]
      : [
          ['', 'Every state'],
          ['unseen', 'Unseen'],
          ['read', 'Read'],
          ['checked', 'Checked'],
          ['proven', 'Proven'],
        ]
  fillSelect(stateSelect, stateOptions, state.stateFilter)
  root.querySelector('[data-flag="confirmed"]').closest('label').style.display =
    state.mode === 'functions' ? '' : 'none'
  root.querySelector('[data-flag="named"]').closest('label').style.display =
    state.mode === 'functions' ? '' : 'none'
}

async function setMode(mode) {
  if (mode === state.mode) return
  state.mode = mode
  for (const button of root.querySelectorAll('.map-mode-button')) {
    button.setAttribute('aria-pressed', String(button.dataset.mode === mode))
  }
  state.area = ''
  state.stateFilter = ''
  await ensureData()
  refreshFilterOptions()
  writeUrl()
  render()
}

async function ensureData() {
  if (state.mode === 'functions') await loadFunctions()
  else await loadEntries()
}

function wireToolbar() {
  for (const button of root.querySelectorAll('.map-mode-button')) {
    button.addEventListener('click', () => setMode(button.dataset.mode))
  }
  const search = root.querySelector('.map-search')
  search.value = state.q
  search.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') runSearch(search.value.trim())
  })
  root.querySelector('.map-area').addEventListener('change', (event) => {
    state.area = event.target.value
    writeUrl()
    render()
  })
  root.querySelector('.map-state').addEventListener('change', (event) => {
    state.stateFilter = event.target.value
    writeUrl()
    render()
  })
  root.querySelector('[data-flag="confirmed"]').addEventListener('change', (event) => {
    state.confirmed = event.target.checked
    writeUrl()
    render()
  })
  root.querySelector('[data-flag="named"]').addEventListener('change', (event) => {
    state.named = event.target.checked
    writeUrl()
    render()
  })
  for (const button of root.querySelectorAll('.map-zoom button')) {
    button.addEventListener('click', () => {
      const factor = button.dataset.zoom === 'in' ? 1.6 : 1 / 1.6
      for (const panel of panels) panel.zoom(factor)
    })
  }
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      const detail = document.getElementById('map-detail')
      if (!detail.hidden) {
        detail.hidden = true
        state.sel = ''
        writeUrl()
      }
    }
  })
  document.addEventListener('click', (event) => {
    if (event.target.closest('.close')) {
      document.getElementById('map-detail').hidden = true
      state.sel = ''
      writeUrl()
    }
  })
  const repaint = () => {
    readPalette()
    for (const panel of panels) panel.repaint()
  }
  window.addEventListener('resize', debounce(repaint, 150))
  new MutationObserver(repaint).observe(document.documentElement, { attributeFilter: ['data-theme'] })
}

function debounce(fn, ms) {
  let handle
  return (...args) => {
    clearTimeout(handle)
    handle = setTimeout(() => fn.apply(null, args), ms)
  }
}

// --- Notes refresh without a restart ------------------------------------------

function watchNotes() {
  setInterval(async () => {
    try {
      const response = await fetch(config.metaUrl, { cache: 'no-store' })
      const fresh = await response.json()
      meta = fresh
      if (functionsData && fresh.functions) {
        functionsData.known.clear()
        for (const row of fresh.functions.known) functionsData.known.set(Number.parseInt(row.va, 16), row)
      }
      if (state.mode === 'entries') {
        entriesData = null
        await loadEntries()
        render()
      }
    } catch (error) {
      // The next tick tries again; one failed poll is not worth a message.
    }
  }, (meta && meta.notes_refresh_seconds ? meta.notes_refresh_seconds : 1200) * 1000)
}

// --- Start ----------------------------------------------------------------

async function start() {
  readUrl()
  await loadMeta()
  if (!meta.functions || !meta.functions.available) {
    root.querySelector('.map-missing').hidden = false
    if (state.mode === 'functions') state.mode = 'entries'
    for (const button of root.querySelectorAll('.map-mode-button')) {
      button.setAttribute('aria-pressed', String(button.dataset.mode === state.mode))
    }
  }
  wireToolbar()
  await ensureData()
  refreshFilterOptions()
  for (const button of root.querySelectorAll('.map-mode-button')) {
    button.setAttribute('aria-pressed', String(button.dataset.mode === state.mode))
  }
  for (const flag of root.querySelectorAll('[data-flag]')) flag.checked = state[flag.dataset.flag]
  render()
  applySelection()
  watchNotes()
}

start()
})()