let bluetooth = { phase: 'idle', revision: 0, devices: [] }
const bleLabel = {
  idle: '未连接',
  starting: '等待授权',
  scanning: '搜索中',
  connecting: '连接中',
  inspecting: '检查服务',
  connected: '蓝牙已连接',
  disconnecting: '断开中',
  failed: '连接不可用',
}
function deviceBadge() {
  const { phase, active, live } = bluetooth
  const connected = phase === 'connected'
  const detail = connected && live?.battery != null ? ` · ${num(live.battery)}%` : ''
  return `<div class="row"><i class="pip ${connected ? 'lime' : phase === 'failed' ? 'orange' : 'muted'}"></i><strong class="ellipsis">${esc(active?.name || state.feed?.watch?.model || '连接手表')}</strong></div><small>${bleLabel[phase]}${detail}</small>`
}
const bleWatch = `<svg class="ble-watch" aria-hidden="true" viewBox="0 0 200 176" fill="none">
  <g stroke="currentColor" opacity=".14">
    <circle cx="100" cy="88" r="80" stroke-dasharray="1 5" stroke-width="4"/>
    <circle class="wave" cx="100" cy="88" r="70"/>
    <path d="M6 88h19m150 0h19M100 5v10m0 146v10"/>
  </g>
  <g stroke="#535d60" fill="#242b2e">
    <path d="M69 56l7-51h48l7 51M69 120l7 51h48l7-51"/>
    <path d="M85 6l-4 28m34-28 4 28M85 170l-4-28m34 28 4-28"/>
    <rect x="151" y="62" width="9" height="18" rx="3" stroke="currentColor"/>
    <rect x="151" y="102" width="8" height="12" rx="3"/>
    <circle cx="100" cy="88" r="57" stroke-width="2"/>
  </g>
  <circle cx="100" cy="88" r="52" fill="#0d1215" stroke="#394347" stroke-width="2"/>
  <circle cx="100" cy="88" r="46" stroke="#697177" stroke-width="4" stroke-dasharray="1 3.817"/>
  <path d="M100 39v7m0 84v7M51 88h7m84 0h7" stroke="currentColor" stroke-width="3"/>
  <path d="M86 73l28 29-14 13V61l14 13-28 29" stroke="currentColor" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>
</svg>`
function liveCard() {
  const { phase, message, devices, active, live } = bluetooth
  const connected = phase === 'connected'
  const searching = phase === 'starting' || phase === 'scanning'
  const tone = connected ? 'lime' : phase === 'failed' ? 'orange' : 'water'
  const action = connected
    ? btn('bleRefresh', icon('refresh') + ' 读取手表', 'primary') + btn('bleDisconnect', '断开连接')
    : searching
      ? btn('bleStop', '停止搜索')
      : phase === 'disconnecting'
        ? ''
        : active
          ? btn('bleDisconnect', '取消连接')
          : btn('bleScan', devices.length ? '重新搜索' : '搜索手表', 'primary')
  const rows =
    active || phase === 'starting'
      ? ''
      : devices
          .map(
            (d) =>
              `<div class="row ble-peer">${icon('gear')}<div class="fill ellipsis"><strong>${esc(d.name)}</strong><small>　${esc(d.id.slice(-4))} · ${d.service ? '高驰服务' : '设备广播'}</small></div><small>${d.rssi != null ? `${num(d.rssi)} dBm` : '信号未知'}</small>${btn('bleConnect', '连接', 'primary', d.id)}</div>`,
          )
          .join('')
  let hint = connected
    ? '仅显示手表开放读取的字段，未获取的值显示为「—」。'
    : '唤醒手表并靠近 Mac。若搜不到，打开手表配对界面，或先断开手机和 C-LINK 的蓝牙连接。'
  if (live?.partial) hint = '部分字段未能读取，请检查手表上的配对提示，再点「读取手表」。'
  if (connected && !live.hasBattery && !live.hasInfo) hint = '手表未提供可读的标准电量或设备信息。'
  const stats = connected
    ? `<div class="ble-stats">
 ${field('信号强度', num(live.rssi), live.rssi == null ? '' : 'dBm')}
 ${field('电量', num(live.battery), live.battery == null ? '' : '%')}
 ${field('设备型号', live.model || '—')}${field('固件版本', live.firmware || '—')}</div>`
    : ''
  return `<div class="ble-hero ${tone} ${searching ? 'searching' : ''}">${bleWatch}
 <div class="stack"><div class="row"><i class="pip"></i><b>${bleLabel[phase]}</b><span class="mono">BLUETOOTH LE</span></div>
 <h2 class="ellipsis">${esc(active?.name || '连接高驰手表')}</h2>
 <p role="status">${esc(message || '首次搜索时，请允许 OrbitDesk 使用 Mac 的蓝牙。')}</p>
 </div><div class="line">${action}</div></div>
 ${rows}${stats}<small>${esc(hint)} 账号绑定、训练同步和表盘安装仍需使用原客户端。</small>`
}
window.orbitBluetooth = (snapshot) => {
  if (!snapshot || snapshot.revision <= bluetooth.revision) return
  bluetooth = snapshot
  if ($('#blePanel')) $('#blePanel').innerHTML = liveCard()
  if ($('.device')) $('.device').innerHTML = deviceBadge()
}
async function bleCommand(action, id) {
  window.orbitBluetooth(await api('ble.' + action, id ? { id } : {}))
}
for (const action of ['Scan', 'Stop', 'Disconnect', 'Refresh', 'Connect']) {
  on('ble' + action, (id) => bleCommand(action.toLowerCase(), id))
}
function gear() {
  const w = state.feed.watch
  page.innerHTML = `<div class="stack">
 <section id="blePanel" class="card stack">${liveCard()}</section>
 <section class="card stack"><div class="between"><h2>${esc(w?.model || '暂无手表快照')}</h2><span class="badge">C-LINK · 历史快照</span></div>
 ${
   w
     ? `<div class="gridstat">${field('上次电量', num(w.battery?.percent), w.battery?.percent == null ? '' : '%')}${field('固件', w.firmware || '—')}${field('已用空间', w.storage?.totalBytes ? num(w.storage.usedBytes / 1e9, 2) : '—', 'GB')}</div>
 ${w.storage?.totalBytes ? bar((w.storage.usedBytes * 100) / w.storage.totalBytes) : ''}
 <small>上次同步　${esc(w.readAt || '暂无时间')}　${esc(w.via)}</small>`
     : ''
 }</section>
 <section class="card stack"><h2>本地数据</h2><p>右上角「刷新」重新读取 C-LINK 的本地记录，不会从手表同步。</p>
 <div class="gridstat">${field('运动记录', state.feed.activities.length)}${field('健康记录', state.feed.health.length)}${field('工作室工程', state.faces.filter((f) => f.source === 'studio').length)}</div>
 ${state.feed.skipped ? `<p>已跳过 ${state.feed.skipped} 条格式不兼容的记录。</p>` : ''}
 <div class="line">${btn('nav', '打开表盘工作室', 'primary', 'studio')}${btn('nav', '音乐传输', '', 'music')}</div></section></div>`
  return bleCommand('status')
}
