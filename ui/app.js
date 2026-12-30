'use strict'
const $ = (x) => document.querySelector(x),
  $$ = (x) => [...document.querySelectorAll(x)]
const page = $('#page'),
  modal = $('#modal')
let state = {},
  section = 'home',
  focusDay = '',
  edit = null,
  generation = 0,
  notifyTimer = 0,
  media = [],
  selectedMedia = new Set()
const esc = (s) =>
  String(s ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  )
const pathIcons = {
  home: 'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
  calendar: 'M3 5h18v16H3z M3 10h18M8 3v4m8-4v4M8 14h2m4 0h2m-8 3h2',
  activity: 'M2 13h5l3-9 4 16 3-10 2 3h3',
  health: 'M12 21C8 17 2 14 2 8A5 5 0 0 1 12 7 5 5 0 0 1 22 8C22 14 16 17 12 21Z',
  routes: 'M3 5l6-2 6 2 6-2v16l-6 2-6-2-6 2z M9 3v16m6-14v16',
  music: 'M9 18V5l12-2v12M9 18a3 3 0 1 1-6 0 3 3 0 1 1 6 0M21 15a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  studio: 'M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20 M12 6v6l4 2M4 12h1m14 0h1M12 20v-1',
  gear: 'M7 6l1-4h8l1 4M7 18l1 4h8l1-4M8 5h8a4 4 0 0 1 4 4v6a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V9a4 4 0 0 1 4-4Z',
  plus: 'M4 12h16M12 4v16',
  next: 'M9 5l7 7-7 7',
  prev: 'M15 5l-7 7 7 7',
  refresh: 'M4 12a8 8 0 1 0 2-5L3 10M3 4v6h6',
  star: 'M12 2l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1Z',
  close: 'M5 5l14 14M19 5L5 19',
  down: 'M12 3v13m-5-5 5 5 5-5M4 16v5h16v-5',
  target: 'M12 2a10 10 0 1 0 10 10M12 7a5 5 0 1 0 5 5 M12 12L22 2m-5 0v5h5',
}
const icon = (k) =>
  `<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${pathIcons[k]}"/></svg>`
const brand = `<svg viewBox="0 0 36 36" height="34" width="34" fill="none" stroke="currentColor" stroke-width="3.1"><circle cx="18" cy="18" r="12.5"/><ellipse cx="18" cy="18" rx="19" ry="6.3" transform="rotate(-39 18 18)"/><circle cx="27.5" cy="10" r="3" fill="currentColor" stroke="none"/></svg>OrbitDesk`
const labels = {
  home: '训练总览',
  calendar: '训练日历',
  activity: '活动记录',
  health: '健康趋势',
  studio: '表盘工作室',
  routes: '路线库',
  music: '音乐传输',
  gear: '我的手表',
}
const num = (v, n = 0) =>
  v != null && Number.isFinite(+v) ? (+v).toLocaleString('zh-CN', { maximumFractionDigits: n }) : '—'
const km = (v) => (v == null ? '—' : num(v / 1000, 2))
const pad = (n) => String(n).padStart(2, '0')
const duration = (v) =>
  v == null
    ? '—'
    : `${Math.floor(v / 3600) ? Math.floor(v / 3600) + ' 时 ' : ''}${Math.floor((v % 3600) / 60)} 分`
const dayStr = (t) => `${t.getFullYear()}-${pad(t.getMonth() + 1)}-${pad(t.getDate())}`
const getDay = (d) => new Date(d + 'T12:00:00')
const when = (d) =>
  d ? getDay(d).toLocaleDateString('zh-CN', { month: 'long', day: 'numeric', weekday: 'short' }) : '—'
const empty = (s) => `<div class="empty">${esc(s)}</div>`
const toName = (f) =>
  String(f.name || '未命名')
    .replace(/^NOMAD\s*\/\/\s*/, '')
    .replace(/ MIP$/, '')
const btn = (a, s, c = '', d = '') =>
  `<button data-act="${a}" data-key="${esc(d)}" class="${c}">${s}</button>`
const field = (a, b, c = '', mark = '') =>
  `<div class="stat"><label>${mark ? icon(mark) : ''}${a}</label><div class="big">${esc(b)}<span>${esc(c)}</span></div></div>`
const bar = (n) =>
  `<div class="progress"><b style="width:${Math.min(100, Math.max(0, +n || 0))}%"></b></div>`
function notice(s) {
  let n = $('#toast')
  n.textContent = s
  n.hidden = false
  clearTimeout(notifyTimer)
  notifyTimer = setTimeout(() => (n.hidden = true), 2800)
}
async function api(op, request = {}) {
  const raw = await window.webkit.messageHandlers.orbit.postMessage(JSON.stringify({ op, request }))
  const { code, msg, data } = JSON.parse(raw)
  if (code === 499) return null
  if (code !== 200) throw Error(msg || '处理失败')
  return data
}
async function run(fn) {
  try {
    return await fn()
  } catch (e) {
    notice(e.message || '操作失败')
  }
}
const handlers = {}
function on(action, fn) {
  handlers[action] = fn
}
document.addEventListener('click', (ev) => {
  const b = ev.target.closest('button[data-act]')
  if (!b || b.disabled) return
  const fn = handlers[b.dataset.act]
  if (fn) run(() => fn(b.dataset.key, b))
})
function side() {
  let w = state.feed.watch
  $('#rail').innerHTML =
    `<div class="logo">${brand}</div>` +
    Object.entries(labels)
      .map(
        ([id, s]) =>
          `${id === 'home' ? '<div class="navcap">训练</div>' : id === 'studio' ? '<div class="navcap">工作室与设备</div>' : ''}${btn('nav', icon(id) + s, 'nav ' + (section === id ? 'sel' : ''), id)}`,
      )
      .join('') +
    `<div class="fill"></div>` +
    btn(
      'nav',
      `<div class="row"><i class="pip ${w ? 'lime' : ''}"></i><strong class="ellipsis">${esc(w?.model || '本地模式')}</strong></div><small>${w ? `快照电量 ${num(w.battery?.percent)}%` : '尚未读取手表快照'}</small>`,
      'device',
      'gear',
    )
}
function top(s, tools = '') {
  $('#top').innerHTML =
    `<h1>${esc(s)}</h1><div class="fill"></div>${state.demo ? '<span class="badge">演示数据</span>' : ''}${tools}${btn('refresh', icon('refresh') + ' 刷新', 'clear')}`
}
function openDialog(title, body) {
  modal.innerHTML = `<div class="stack"><div class="between"><h2>${esc(title)}</h2>${btn('close', icon('close'), 'clear')}</div>${body}</div>`
  if (!modal.open) modal.showModal()
}
on('close', () => modal.close())
async function reload() {
  const data = await api('home')
  state = data
  focusDay = focusDay || state.today
}
function view(key) {
  generation++
  section = key
  edit = null
  side()
  top(labels[key])
  page.scrollTop = 0
  return { home, activity, health, calendar, gear, music, routes, studio }[key]()
}
function leave(callback) {
  if (!edit?.modified) return callback()
  openDialog(
    '离开前保存副本？',
    `<p>当前修改还未保存，原工程不会受到影响。</p><div class="line">${btn('keep', '保存副本并离开', 'primary')}${btn('drop', '放弃本次修改')}${btn('close', '取消', 'clear')}</div>`,
  )
  on('keep', async () => {
    modal.close()
    await saveEdit()
    await callback()
  })
  on('drop', async () => {
    modal.close()
    await callback()
  })
}
on('nav', (key) => leave(() => view(key)))
on('refresh', () =>
  leave(async () => {
    await reload()
    view(section)
    notice('已重新读取本机数据')
  }),
)
function actList(rows) {
  return (
    rows
      .map((a) =>
        btn(
          'detail',
          `<span class="sym">${icon('activity')}</span><span class="fill"><strong class="ellipsis">${esc(a.name || a.sport)}</strong><small>${esc(a.day)}　${esc(a.time)} · ${esc(a.sport)}</small></span><span class="value">${km(a.distanceMeters)} km<small>${duration(a.durationSeconds)}</small></span>${icon('next')}`,
          'act',
          a.id,
        ),
      )
      .join('') || empty('没有符合条件的活动')
  )
}
function home() {
  const { week, totals, activities, health: h } = state.feed
  const [m, seconds, load, calories, n] = totals,
    max = Math.max(...week.map((t) => t.meters), 1)
  const recent = h[0],
    f =
      state.faces.find((f) => state.favorites.includes(f.id)) ||
      state.faces.find((f) => f.source === 'local') ||
      state.faces.find((f) => String(f.name).includes('竹林小憩')) ||
      state.faces[0]
  top(
    '训练总览',
    `<span class="muted">${when(state.today)}</span>` +
      btn('plan', '＋ 新建计划', 'primary', state.today),
  )
  page.innerHTML = `<div class="stack">${!state.feed.source && !state.demo ? '<div class="card"><p>没有检测到 C-LINK 本地数据库。仍可创建训练计划、导入 GPX 或设计表盘。</p></div>' : ''}<div class="g split">
 <article class="card stack"><div class="between"><h2>本周里程</h2>${btn('goal', icon('target') + ' 周目标 ' + num(state.goal) + ' km', 'tiny')}</div>
 <div class="between"><div class="num">${km(m)}<span>km</span></div><span class="lime">${num(m / (state.goal * 10))}% 已完成</span></div>
 <div class="bars">${week.map((d, i) => `<div class="daybar ${d.day === state.today ? 'today' : ''}"><small>${d.meters ? km(d.meters) : '·'}</small><i style="height:${Math.max(3, (100 * d.meters) / max)}px"></i><small>周${'一二三四五六日'[i]}</small></div>`).join('')}</div>
 <hr><div class="gridstat">${[
   ['训练次数', num(n) + ' 次'],
   ['运动时长', duration(seconds)],
   ['训练负荷', num(load)],
 ]
   .map(([k, v]) => `<div><small>${k}</small><div class="score">${v}</div></div>`)
   .join('')}</div></article>
 <article class="card promo"><div class="between"><h2>表盘工作室</h2><span class="mono">NOMAD</span></div><div class="fill"></div><canvas class="faceart" id="hero" width="800" height="800"></canvas><div class="fill"></div><div class="between"><strong class="ellipsis">${esc(toName(f))}</strong><small>动态预览</small></div>${btn('open', '编辑表盘 ' + icon('next'), '', f.id)}</article></div>
 <div class="g split"><div class="card"><div class="between"><h2>最近活动</h2>${btn('nav', '全部 ' + icon('next'), 'clear', 'activity')}</div>${actList(activities.slice(0, 4))}</div>
 <div class="stack"><div class="card stack"><div class="between"><h2>最近健康记录</h2><small>${esc(recent?.day || '')}</small></div>${recent ? `<div class="two g">${field('步数', num(recent.steps))}${field('睡眠', recent.sleepMinutes ? num(recent.sleepMinutes / 60, 1) : '—', '小时')}</div>` : empty('暂无健康记录')}${btn('nav', '查看趋势', '', 'health')}</div><div class="card stack"><h2>今日计划</h2>${planRows(state.today)}</div></div></div></div>`
  const g = generation
  api('face.get', { id: f.id })
    .then(async (p) => {
      const im = await loadDial(p.design)
      if (g === generation) animate('#hero', p.design, im, g)
    })
    .catch(() => {
      if (g === generation) $('#hero').replaceWith(document.createTextNode('暂不支持此工程'))
    })
}
function form(title, fields, done) {
  openDialog(
    title,
    `<form class="stack">${fields}<button class="primary" type="submit">保存</button></form>`,
  )
  $('#modal form').onsubmit = (e) => {
    e.preventDefault()
    const obj = Object.fromEntries(new FormData(e.target))
    run(async () => {
      await done(obj)
      modal.close()
    })
  }
}
async function change(op, data) {
  Object.assign(state, await api(op, data))
}
on('goal', () =>
  form(
    '每周距离目标',
    `<label>公里<input name="value" required type="number" min="1" max="2000" value="${state.goal}"></label>`,
    async (v) => {
      await change('goal', { value: +v.value })
      view('home')
    },
  ),
)
function planRows(day) {
  let p = state.plans.filter((t) => t.day === day)
  return p.length
    ? p
        .map(
          (t) =>
            `<div class="row"><button data-act="toggle" data-key="${esc(t.id)}" class="${t.done ? 'primary' : 'clear'}" aria-label="标记完成">${t.done ? '✓' : '○'}</button><div class="fill"><strong>${esc(t.name)}</strong><p>${t.minutes} 分钟　${esc(t.note)}</p></div>${btn('editPlan', '编辑', 'tiny', t.id)}${btn('delPlan', icon('close'), 'clear danger', t.id)}</div>`,
        )
        .join('')
    : btn('plan', '添加训练计划', '', day)
}
function plan(day, t = {}) {
  form(
    t.id ? '编辑计划' : '新建训练计划',
    `<label>训练名称<input name="name" maxlength="90" required placeholder="如 周末长距离" value="${esc(t.name)}"></label><div class="g two"><label>日期<input name="day" type="date" required value="${day}"></label><label>分钟<input name="minutes" type="number" required min="1" max="1440" value="${t.minutes || 45}"></label></div><label>训练说明<textarea maxlength="2000" name="note" placeholder="热身、主训练、放松">${esc(t.note)}</textarea></label>`,
    async (data) => {
      await change('plan.save', { ...data, id: t.id, minutes: +data.minutes })
      focusDay = data.day
      view('calendar')
    },
  )
}
on('plan', (d) => plan(d || state.today))
on('editPlan', (id) => {
  let t = state.plans.find((q) => q.id === id)
  plan(t.day, t)
})
on('toggle', async (id) => {
  await change('plan.toggle', { id })
  view(section)
})
on('delPlan', (id) => {
  openDialog('删除这条计划？', btn('surePlan', '确认删除', 'danger', id))
})
on('surePlan', async (id) => {
  await change('plan.delete', { id })
  modal.close()
  view(section)
})
function calendar() {
  const t = getDay(focusDay),
    y = t.getFullYear(),
    m = t.getMonth()
  const offset = (new Date(y, m, 1).getDay() + 6) % 7,
    count = new Date(y, m + 1, 0).getDate()
  top('训练日历', btn('plan', '＋ 添加训练', 'primary', focusDay))
  let cells = Array.from({ length: count }, (_, i) => {
    let d = dayStr(new Date(y, m, i + 1))
    return btn(
      'day',
      `<strong>${i + 1}</strong>` +
        state.plans
          .filter((t) => t.day === d)
          .map((t) => `<small>${t.done ? '✓ ' : ''}${esc(t.name)}</small>`)
          .join('') +
        state.feed.activities
          .filter((a) => a.day === d)
          .map((a) => `<small class="log">${km(a.distanceMeters)} km</small>`)
          .join(''),
      'day ' + (d === focusDay ? 'sel ' : '') + (d === state.today ? 'today' : ''),
      d,
    )
  }).join('')
  page.innerHTML = `<div class="stack"><div class="between"><h2>${y} 年 ${m + 1} 月</h2><div class="row">${btn('month', icon('prev'), 'tiny', '-1')}${btn('day', '今天', 'tiny', state.today)}${btn('month', icon('next'), 'tiny', '1')}</div></div>
 <div class="calendar">${[...'一二三四五六日'].map((n) => `<span>周${n}</span>`).join('')}${'<div></div>'.repeat(offset)}${cells}</div><div class="card stack"><h2>${when(focusDay)}</h2>${planRows(focusDay)}${actList(state.feed.activities.filter((a) => a.day === focusDay)).replace(empty('没有符合条件的活动'), '')}</div></div>`
}
on('day', (d) => {
  focusDay = d
  calendar()
})
on('month', (n) => {
  let t = getDay(focusDay)
  focusDay = dayStr(new Date(t.getFullYear(), t.getMonth() + Number(n), 1))
  calendar()
})
function activity() {
  top('活动记录', btn('csv', icon('down') + ' 导出全部 CSV'))
  page.innerHTML = `<div class="stack"><div class="row"><input type="search" class="search" id="query" placeholder="查找运动名称或日期"><select id="sport"><option value="">所有运动</option>${[...new Set(state.feed.activities.map((a) => a.sport).filter(Boolean))].map((s) => `<option>${esc(s)}</option>`).join('')}</select><div class="fill"></div><small id="hits"></small></div><div class="card" id="acts"></div></div>`
  function list() {
    const rows = state.feed.activities.filter(
      (a) =>
        (!$('#sport').value || a.sport === $('#sport').value) &&
        [a.name, a.sport, a.day].join(' ').toLowerCase().includes($('#query').value.toLowerCase()),
    )
    $('#acts').innerHTML = actList(rows)
    $('#hits').textContent = rows.length + ' 条记录'
  }
  $('#query').oninput = $('#sport').onchange = list
  list()
}
on('csv', async () => {
  if (await api('activities.csv')) notice('已导出活动记录')
})

function graph(arr, color = 'var(--water)') {
  const pts = (arr || []).filter(Number.isFinite)
  if (pts.length < 2) return empty('记录不足，暂时无法显示曲线')
  const min = Math.min(...pts),
    max = Math.max(...pts)
  let path = pts
    .map(
      (p, i) =>
        `${i === 0 ? 'M' : 'L'}${(i / (pts.length - 1)) * 600} ${max === min ? 72 : 128 - (116 * (p - min)) / (max - min)}`,
    )
    .join(' ')
  return `<svg viewBox="0 0 600 148" preserveAspectRatio="none" class="chart"><path stroke="#363b40" stroke-dasharray="3 5" d="M0 12H600M0 70H600M0 128H600"/><path d="${path}L600 145H0Z" fill="${color}" opacity=".07"/><path d="${path}" fill="none" stroke="${color}" stroke-width="2.5" stroke-linejoin="round" vector-effect="non-scaling-stroke"/></svg><div class="between"><small>最低 ${num(min, 1)}</small><small>最高 ${num(max, 1)}</small></div>`
}
function trail(pts) {
  if (!pts || pts.length < 2) return empty('此活动没有 GPS 轨迹')
  let xmin = Infinity,
    xmax = -Infinity,
    ymin = Infinity,
    ymax = -Infinity
  const scale = Math.cos((pts[0][0] * Math.PI) / 180)
  for (const [y, lng] of pts) {
    let x = lng * scale
    xmin = Math.min(x, xmin)
    xmax = Math.max(x, xmax)
    ymin = Math.min(y, ymin)
    ymax = Math.max(y, ymax)
  }
  const k = Math.min(455 / Math.max(1e-8, xmax - xmin), 222 / Math.max(1e-8, ymax - ymin))
  const xy = ([y, x]) => [
    (250 + (x * scale - (xmin + xmax) / 2) * k).toFixed(2),
    (135 - (y - (ymin + ymax) / 2) * k).toFixed(2),
  ]
  const step = Math.ceil(pts.length / 3500),
    line = pts
      .filter((_, i) => i % step === 0 || i === pts.length - 1)
      .map((t) => xy(t).join(','))
      .join(' ')
  let [a, b] = xy(pts[0]),
    [c, d] = xy(pts.at(-1))
  return `<svg class="route" viewBox="0 0 500 270"><polyline points="${line}" stroke="#c2f25a" stroke-width="3" stroke-linejoin="round" fill="none"/><circle cx="${a}" cy="${b}" fill="#111" stroke="white" stroke-width="3" r="7"/><circle cx="${c}" cy="${d}" fill="#ff8855" r="5"/></svg>`
}
on('detail', async (id) => {
  const a = state.feed.activities.find((x) => x.id === id)
  const d = await api('activity', { id }).catch(() => ({}))
  openDialog(
    a.name || a.sport,
    `<p>${esc(a.day)}　${esc(a.time)}　${esc(a.sport)}</p>
 <div class="gridstat">${field('距离', km(a.distanceMeters), 'km')}${field('运动时长', duration(a.durationSeconds))}${field('平均心率', num(a.averageHR), 'bpm')}${field('热量', num(a.calories), 'kcal')}${field('累计爬升', num(a.elevationGain), 'm')}${field('训练负荷', num(a.trainingLoad))}</div>
 ${d.route?.length > 1 ? `<div class="between"><h3>GPS 轨迹</h3>${btn('actGpx', '导出 GPX', 'tiny', id)}</div>${trail(d.route)}` : ''}
 ${[
   ['hr', '心率', 'var(--rust)'],
   ['elevationM', '海拔', 'var(--lime)'],
   ['powerW', '功率', 'var(--water)'],
 ]
   .filter(([k]) => d[k]?.some(Number.isFinite))
   .map(([k, t, c]) => `<h3>${t}</h3>${graph(d[k], c)}`)
   .join('')}
 ${Array.isArray(d.laps) && d.laps.length ? `<table><thead><tr><th>分段</th><th>距离</th><th>用时</th><th>平均心率</th></tr></thead><tbody>${d.laps.map((l) => `<tr><td>${num(l.n)}</td><td>${km(l.distanceM)} km</td><td>${duration(l.durationS)}</td><td>${num(l.avgHr)}</td></tr>`).join('')}</tbody></table>` : ''}
 <h3>本地笔记</h3><textarea id="note" maxlength="2000" placeholder="记录体感与训练要点">${esc(state.notes[id])}</textarea>${btn('saveNote', '保存笔记', 'primary', id)}`,
  )
})
on('saveNote', async (id) => {
  await change('note', { id, note: $('#note').value })
  modal.close()
  notice('已保存本地笔记')
})
on('actGpx', async (id) => {
  if (await api('route.export', { activity: true, id })) notice('已导出轨迹')
})
function health() {
  const h = state.feed.health
  if (!h.length) {
    page.innerHTML = empty('未找到本地健康记录。请先通过 C-LINK 同步。')
    return
  }
  const stats = [
    ['steps', '步数', '步'],
    ['hrv', 'HRV', 'ms'],
    ['sleepMinutes', '睡眠', '小时'],
    ['sleepScore', '睡眠评分', '分'],
    ['restingHR', '静息心率', 'bpm'],
    ['exerciseMinutes', '运动', '分钟'],
    ['stress', '压力', ''],
    ['calories', '热量', 'kcal'],
  ]
  page.innerHTML = `<div class="stack"><div class="between"><p>${esc(h.at(-1).day)}　—　${esc(h[0].day)}</p><small>取最近 28 条有效日记录</small></div><div class="g two">${stats
    .map(([key, label, unit], i) => {
      const rows = h
        .filter((r) => Number.isFinite(r[key]))
        .slice(0, 28)
        .reverse()
      if (!rows.length) return ''
      let pts = rows.map((a) => (key === 'sleepMinutes' ? a[key] / 60 : a[key]))
      return `<div class="card stack"><div class="between">${field(label, num(pts.at(-1), 1), unit)}<small>${esc(rows.at(-1).day)}</small></div>${graph(pts, ['var(--lime)', 'var(--rust)', 'var(--water)'][i % 3])}</div>`
    })
    .join('')}</div></div>`
}
function gear() {
  let w = state.feed.watch
  page.innerHTML = `<div class="stack"><div class="card stack"><div class="between"><h2>${esc(w?.model || '尚未同步设备')}</h2><span class="badge">本地快照</span></div>${w ? `<div class="gridstat">${field('电量', num(w.battery?.percent), '%')}${field('固件', w.firmware || '—')}${field('已用空间', w.storage?.totalBytes ? num(w.storage.usedBytes / 1e9, 2) : '—', 'GB')}</div>${bar(w.storage?.totalBytes ? (w.storage.usedBytes * 100) / w.storage.totalBytes : 0)}<p>上次同步　${esc(w.readAt || '暂无时间')}　${esc(w.via)}</p>` : ''}</div><div class="card stack"><h2>本地数据</h2><p>训练和表盘读取自 C-LINK 本机目录。此处显示最近同步的记录，不代表手表正在连接。刷新后重新读取本地快照。</p><div class="gridstat">${field('运动记录', state.feed.activities.length)}${field('健康记录', state.feed.health.length)}${field('工作室工程', state.faces.filter((f) => f.source === 'studio').length)}</div>${state.feed.skipped ? `<p>已跳过 ${state.feed.skipped} 条格式不兼容的记录。</p>` : ''}<hr><p>本地草稿、计划和路线保存在 ~/Library/Application Support/OrbitDesk。需要蓝牙配对、云同步或安装表盘时，请在原客户端完成。</p><div class="line">${btn('nav', '打开表盘工作室', 'primary', 'studio')}${btn('nav', '音乐传输', '', 'music')}</div></div></div>`
}
function routes() {
  top('路线库', btn('importGPX', '＋ 导入 GPX', 'primary'))
  page.innerHTML = `<div class="g split"><section class="card stack" id="routeView"></section><div class="card"><h2>已导入 · ${state.routes.length}</h2>${state.routes.map((r) => btn('route', `<div class="fill ellipsis"><strong>${esc(r.name)}</strong><small>${km(r.distance)} km　·　${num(r.count)} 个点</small></div>${icon('next')}`, 'act', r.id)).join('') || empty('导入 GPX 文件保存到路线库')}</div></div>`
  if (state.routes.length) run(() => handlers.route(state.routes[0].id))
  else
    $('#routeView').innerHTML = empty(
      '导入轨迹后，可在此查看路线形状和水平距离。运动详情也支持导出 GPX。',
    )
}
on('route', async (id) => {
  let r = state.routes.find((t) => t.id === id),
    el = $('#routeView')
  el.dataset.id = id
  let pts = await api('route.get', { id })
  if (el.dataset.id !== id) return
  el.innerHTML = `<h2>${esc(r.name)}</h2><div class="row">${field('水平距离', km(r.distance), 'km')}<div class="fill"></div>${btn('gpx', '导出 GPX', '', id)}</div>${trail(pts)}<small>轨迹示意图 · 白色为起点，橙色为终点</small>`
})
on('importGPX', async () => {
  const r = await api('route.import')
  if (r) {
    state.routes.unshift(r)
    routes()
  }
})
on('gpx', async (id) => {
  if (await api('route.export', { id })) notice('已导出路线')
})
function music() {
  top('音乐传输', btn('scan', '选择本地文件夹', 'primary'))
  page.innerHTML = `<div class="stack"><div class="card stack"><h2>复制本地 MP3</h2><p>选择包含 MP3 的文件夹，勾选文件后再选择目标文件夹。若手表已挂载为磁盘，可选中设备的音乐目录。同名文件会自动跳过。</p></div>
 <div class="between"><div class="row">${btn('selectMedia', '全选 / 清除')}<span id="size"></span></div>${btn('copyMedia', '复制到文件夹…', 'primary')}</div>
 <div class="card">${media.map((t) => `<label class="act"><input type="checkbox" data-song="${esc(t.id)}" ${selectedMedia.has(t.id) ? 'checked' : ''}><span class="fill ellipsis">${esc(t.name)}</span><small>${num(t.bytes / 1e6, 2)} MB</small></label>`).join('') || empty('当前列表为空。请选择本地文件夹。')}</div></div>`
  const info = () => {
    $('#size').textContent = `已选 ${selectedMedia.size} / ${media.length} 首`
    $('[data-act="copyMedia"]').disabled = !selectedMedia.size
  }
  $$('[data-song]').forEach(
    (t) =>
      (t.onchange = () => {
        if (t.checked) selectedMedia.add(t.dataset.song)
        else selectedMedia.delete(t.dataset.song)
        info()
      }),
  )
  info()
}
on('scan', async () => {
  let list = await api('media.scan')
  if (list) {
    media = list
    selectedMedia.clear()
    music()
  }
})
on('selectMedia', () => {
  selectedMedia = selectedMedia.size === media.length ? new Set() : new Set(media.map((t) => t.id))
  music()
})
on('copyMedia', async (_, b) => {
  b.disabled = true
  try {
    const r = await api('media.copy', { ids: [...selectedMedia] })
    if (r) notice(`已复制 ${r.copied} 首，跳过 ${r.skipped} 首，失败 ${r.failed} 首`)
  } finally {
    b.disabled = false
  }
})
