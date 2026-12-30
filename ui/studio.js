let filter = 'all',
  query = ''
const tabs = { all: '全部', studio: 'C-LINK', local: '我的副本', preset: '模板', favorite: '收藏' }
function studio() {
  top(
    '表盘工作室',
    btn('importFace', '导入 JSON') + btn('filter', icon('plus') + ' 新建表盘', 'primary', 'preset'),
  )
  page.innerHTML = `<div class="stack"><div class="between"><div class="seg">${Object.entries(tabs)
    .map(([k, t]) => btn('filter', t, k === filter ? 'sel' : '', k))
    .join(
      '',
    )}</div><input id="query" type="search" value="${esc(query)}" placeholder="搜索编号或名称" class="search" style="max-width:255px"></div><div class="between"><small id="count"></small><span class="muted">选择表盘进入编辑 · 原工程只读</span></div><div class="gallery" id="faces"></div></div>`
  $('#query').oninput = (e) => {
    query = e.target.value
    faceGrid()
  }
  faceGrid()
}
function faceGrid() {
  const list = state.faces.filter(
    (f) =>
      (filter === 'all' ||
        (filter === 'favorite' ? state.favorites.includes(f.id) : filter === f.source)) &&
      String(f.name).toLowerCase().includes(query.trim().toLowerCase()),
  )
  $('#count').textContent = `${list.length} 款表盘`
  $('#faces').innerHTML =
    list
      .map(
        (f) =>
          `<article class="tile">${btn('open', `${f.preview ? `<img class="faceart" width="260" height="260" loading="lazy" alt="" src="${esc(f.preview)}" style="height:auto">` : `<canvas class="faceart" width="800" height="800" data-thumb="${esc(f.id)}"></canvas>`}<strong class="ellipsis">${esc(toName(f))}</strong><small>${esc(tabs[f.source])}</small>`, 'openface', f.id)}${btn('star', icon('star'), 'star ' + (state.favorites.includes(f.id) ? 'sel' : ''), f.id)}</article>`,
      )
      .join('') || empty('没有匹配的表盘')
  for (let c of $$('[data-thumb]'))
    run(async () => {
      const p = await api('face.get', { id: c.dataset.thumb }),
        im = await loadDial(p.design)
      if (c.isConnected)
        renderDial(c.getContext('2d'), p.design, im, 100, new Date('2026-09-26T20:48:38'), metrics)
    })
}
on('filter', (k) => {
  filter = k
  query = ''
  view('studio')
})
on('star', async (id, b) => {
  await change('favorite', { id })
  if (filter === 'favorite') faceGrid()
  else b.classList.toggle('sel', state.favorites.includes(id))
})
on('importFace', async () => {
  let p = await api('face.import')
  if (p) await startEdit(p)
})
on('open', async (id) => {
  const g = generation
  let p = await api('face.get', { id })
  if (g === generation) await startEdit(p)
})
const range = (id, title, min, max, value, unit = '') =>
  `<label class="ctrl"><span>${title}</span><input type="range" id="${id}" min="${min}" max="${max}" value="${value}"><output id="${id}Out">${value}${unit}</output></label>`
const opts = (dict, id) =>
  Object.entries(dict)
    .map(
      ([key, label]) =>
        `<option value="${key}" ${String(id) === key ? 'selected' : ''}>${esc(label)}</option>`,
    )
    .join('')
function snapshot() {
  const d = edit.p.design
  return JSON.stringify({
    name: edit.p.name,
    offsets: d.layoutOffsets,
    vis: d.layerVisibility,
    accent: d.accentColor,
    scales: Object.fromEntries(Object.keys(layers).map((k) => [k, d[fonts(k)]?.[k]?.scale ?? 1])),
    delay: d.animation?.delays,
  })
}
function history() {
  let prev = snapshot()
  if (prev !== edit.undo.at(-1)) edit.undo.push(prev)
  if (edit.undo.length > 50) edit.undo.shift()
  edit.modified = true
  $('#dirty').textContent = '有未保存修改'
  $('[data-act="undo"]').disabled = false
}
function styleFor(d, k) {
  const group = fonts(k)
  d[group] ??= {}
  d[group][k] ??= {}
  return d[group][k]
}
on('undo', () => {
  if (!edit?.undo.length) return
  let s = JSON.parse(edit.undo.pop()),
    d = edit.p.design
  d.layoutOffsets = s.offsets
  d.layerVisibility = s.vis
  d.accentColor = s.accent
  for (let k in s.scales) styleFor(d, k).scale = s.scales[k]
  if (d.animation && s.delay) d.animation.delays = s.delay
  if ($('#speed')) $('#speed').value = d.animation.delays[0]
  $('#title').value = edit.p.name = s.name
  if ($('#color')) $('#color').value = d.accentColor
  $('[data-act="undo"]').disabled = edit.undo.length === 0
  edit.modified = edit.undo.length > 0
  $('#dirty').textContent = edit.modified ? '有未保存修改' : '未修改'
  controls()
  edit.refresh()
})
function controls() {
  const d = edit.p.design,
    k = edit.layer,
    o = d.layoutOffsets[k] || {}
  $('#channel').value = k
  $('#show').checked = d.layerVisibility[k] !== false
  for (const [a, value] of [
    ['dx', o.dx || 0],
    ['dy', o.dy || 0],
    ['scale', Math.round((d[fonts(k)]?.[k]?.scale || 1) * 100)],
  ]) {
    $('#' + a).value = value
    $('#' + a + 'Out').textContent = value + (a === 'scale' ? '%' : '')
  }
}
async function startEdit(p) {
  if (!['260902', 'orbit-v1'].includes(String(p.sourceTemplateId)))
    throw Error('当前支持 NOMAD 260902 和内置模板')
  const d = p.design,
    g = ++generation
  const im = await loadDial(d)
  if (g !== generation) return
  section = 'studio'
  side()
  page.scrollTop = 0
  d.layerVisibility ??= {}
  d.layoutOffsets ??= {}
  edit = {
    p,
    im,
    stats: { ...metrics },
    mip: false,
    paused: null,
    undo: [],
    modified: false,
    layer: 'hours',
  }
  top(
    '表盘编辑',
    btn('nav', icon('prev') + ' 工作室', '', 'studio') +
      btn('undo', '撤销') +
      btn('exportFace', '导出 JSON') +
      btn('saveFace', '保存副本', 'primary'),
  )
  $('[data-act="undo"]').disabled = true
  page.innerHTML = `<div class="g edit">
 <div class="stack"><div class="between"><input id="title" aria-label="工程名称" class="fill" maxlength="90" value="${esc(p.name)}"><small id="dirty">未修改</small></div>
 <div class="work"><canvas width="800" height="800" id="watch" class="faceart"></canvas></div>
 <div class="line">${btn('pause', '暂停预览')}${btn('mip', '260 px 限色')}${btn('png', '导出 PNG')}${!state.demo && p.sourceTemplateId === '260902' ? btn('toStudio', '另存到 C-LINK') : ''}<div class="fill"></div><small>${d.animation?.frames?.length ? d.animation.frames.length + ' 帧' : d.orbit ? '矢量动效' : '实时读数'}</small></div>
 <small>拖动数字调整位置。数值为模拟数据，限色仅用于小屏可读性对比。JSON 保存设计参数，安装到手表仍需设备端支持。</small></div>
 <div class="stack"><article class="card stack"><div class="between"><h2>图层</h2><label class="row"><input id="show" type="checkbox">可见</label></div>
 <select id="channel" aria-label="选择图层">${opts(layers, 'hours')}</select>${range('dx', '水平偏移', -800, 800, 0)}${range('dy', '垂直偏移', -800, 800, 0)}${range('scale', '大小', 40, 200, 100, '%')}
 ${d.orbit ? `<label class="between">主题色<input id="color" type="color" value="${esc(d.accentColor)}"></label>` : ''}
 ${d.animation?.enabled ? `<label class="between">每帧时长<input id="speed" type="number" min="50" max="3000" value="${+d.animation.delays?.[0] || 200}" style="width:86px"> 毫秒</label>` : ''}
 </article>
 <article class="card stack compact"><h2>模拟手表数据</h2>
 ${range('pulse', '心率', 42, 210, 78)}${range('charge', '剩余电量', 0, 100, 86, '%')}${range('move', '运动目标', 0, 100, 61, '%')}${range('heat', '热量目标', 0, 100, 52, '%')}
 <div class="between"><select aria-label="模拟天气" id="weather">${opts({ 0: '晴天', 1: '多云', 14: '下雨', 17: '下雪', 2: '雾天', 37: '雷暴' }, 0)}</select><label class="row"><input type="checkbox" id="night">夜间天气</label></div><small>只影响预览，不写入表盘数据。</small></article>
 </div></div>`
  animate('#watch', d, im, g, edit)
  controls()
  $('#channel').onchange = (e) => {
    edit.layer = e.target.value
    controls()
  }
  $('#title').onfocus = () => {
    edit.before = snapshot()
  }
  $('#title').oninput = (e) => {
    if (edit.p.name !== e.target.value) {
      if (edit.before) {
        history()
        edit.before = null
      }
      edit.p.name = e.target.value
    }
  }
  $('#show').onchange = (e) => {
    history()
    d.layerVisibility[edit.layer] = e.target.checked
    edit.refresh()
  }
  for (let id of ['dx', 'dy', 'scale']) {
    let ctl = $('#' + id)
    let changing = false
    ctl.onchange = () => {
      changing = false
    }
    ctl.oninput = () => {
      if (!changing) history()
      changing = true
      const n = Number(ctl.value)
      if (id === 'scale') styleFor(d, edit.layer).scale = n / 100
      else {
        d.layoutOffsets[edit.layer] ??= { dx: 0, dy: 0 }
        d.layoutOffsets[edit.layer][id] = n
      }
      controls()
      edit.refresh()
    }
  }
  for (let id of ['move', 'pulse', 'charge', 'heat', 'weather', 'night']) {
    const e = $('#' + id)
    e.oninput = () => {
      edit.stats[id] = id === 'night' ? e.checked : Number(e.value)
      let o = $('#' + id + 'Out')
      if (o) o.textContent = e.value + (id === 'pulse' ? '' : '%')
      edit.refresh()
    }
  }
  if ($('#color'))
    $('#color').onchange = (e) => {
      history()
      d.accentColor = e.target.value
      edit.refresh()
    }
  if ($('#speed'))
    $('#speed').onchange = (e) => {
      history()
      const n = Math.min(3000, Math.max(50, Math.round(+e.target.value || 200)))
      e.target.value = n
      d.animation.delays = d.animation.frames.map(() => n)
      edit.refresh()
    }
  const canvas = $('#watch'),
    coords = (e) => {
      let r = canvas.getBoundingClientRect()
      return [((e.clientX - r.left) * 800) / r.width, ((e.clientY - r.top) * 800) / r.height]
    }
  let drag = null
  canvas.onpointerdown = (e) => {
    let [x, y] = coords(e),
      min = Infinity,
      layer = ''
    for (let k of Object.keys(layers)) {
      if (d.layerVisibility[k] === false) continue
      let [ax, ay] = center(d, k),
        dist = Math.hypot(x - ax, y - ay)
      if (dist < min && dist < (k === 'hours' || k === 'minutes' ? 152 : 71)) {
        min = dist
        layer = k
      }
    }
    if (!layer) return
    canvas.setPointerCapture(e.pointerId)
    edit.layer = layer
    controls()
    drag = [x, y, d.layoutOffsets[layer]?.dx || 0, d.layoutOffsets[layer]?.dy || 0, false]
  }
  canvas.onpointermove = (e) => {
    if (!drag) return
    let [x, y] = coords(e)
    if (!drag[4]) {
      history()
      drag[4] = true
    }
    const clamp = (n) => Math.round(Math.max(-800, Math.min(800, n)))
    d.layoutOffsets[edit.layer] = { dx: clamp(drag[2] + x - drag[0]), dy: clamp(drag[3] + y - drag[1]) }
    controls()
    edit.refresh()
  }
  canvas.onpointerup = canvas.onpointercancel = () => (drag = null)
}
function preview() {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 260
  const c = canvas.getContext('2d')
  c.imageSmoothingQuality = 'high'
  c.drawImage($('#watch'), 0, 0, 260, 260)
  return canvas.toDataURL()
}
async function saveEdit() {
  const session = edit,
    stamp = snapshot()
  const result = await api('face.save', { project: session.p, png: preview() })
  state.faces.unshift(result)
  if (session === edit && stamp === snapshot()) {
    edit.modified = false
    edit.undo = []
    $('#dirty').textContent = '副本已保存'
    $('[data-act="undo"]').disabled = true
  }
  notice('已保存到「我的副本」')
}
on('saveFace', async (_, b) => {
  b.disabled = true
  try {
    await saveEdit()
  } finally {
    b.disabled = false
  }
})
on('mip', (_, b) => {
  edit.mip = !edit.mip
  $('#watch').classList.toggle('mip', edit.mip)
  b.classList.toggle('primary', edit.mip)
  edit.refresh()
})
on('pause', (_, b) => {
  edit.paused = edit.paused ? null : Date.now()
  b.textContent = edit.paused ? '继续预览' : '暂停预览'
})
on('png', async () => {
  if (await api('face.png', { png: $('#watch').toDataURL() })) notice('已导出表盘图片')
})
on('exportFace', async () => {
  if (await api('face.export', { project: edit.p })) notice('已导出工程 JSON')
})

on('toStudio', () => {
  form(
    '在 C-LINK 另存新工程',
    `<p>将当前设计、预览和本机匹配的模板写入 C-LINK 工程库。原表盘保持不变，不会安装到手表。若列表未刷新，请重新进入工作室。</p><label>新名称<input name="name" value="${esc(edit.p.name + ' 副本')}" maxlength="90" required></label>`,
    async (data) => {
      const b = $('#modal [type="submit"]')
      b.disabled = true
      try {
        const row = await api('face.publish', { name: data.name, project: edit.p, png: preview() })
        state.faces.unshift(row)
        edit.modified = false
        $('#dirty').textContent = '已另存到 C-LINK'
        notice('已创建独立的工作室工程')
      } finally {
        b.disabled = false
      }
    },
  )
})
