let labsLoaded = false;
let labsData = null;
let labsHistory = [];
let labsUnitSystem = 'si';
let labsExpandedCode = null;
let labsShowChecklist = false;

const SUPPLEMENT_META = {
  creatine: { label: 'Creatine', unit: 'g/d', placeholder: '5' },
  whey_protein: { label: 'Whey / High Protein', unit: 'g/d', placeholder: '50' },
  magnesium: { label: 'Magnesium', unit: 'mg/d', placeholder: '300' },
  vitamin_d: { label: 'Vitamin D', unit: 'IU/d', placeholder: '2000' },
  biotin_b_complex: { label: 'Biotin / B-Complex', unit: 'mg/d', placeholder: '5' },
  vitamin_c: { label: 'Vitamin C', unit: 'g/d', placeholder: '1' },
  iron: { label: 'Iron', unit: 'mg/d', placeholder: '25' },
  zinc: { label: 'Zinc', unit: 'mg/d', placeholder: '15' },
  omega3: { label: 'Omega-3 (EPA/DHA)', unit: 'g/d', placeholder: '1' },
};

function ensureLabsLoaded() {
  if (!labsLoaded) {
    labsLoaded = true;
    loadLabsDashboard();
  }
}

async function loadLabsDashboard() {
  try {
    const [dashRes, histRes] = await Promise.all([
      fetch('/api/labs'),
      fetch('/api/labs/observations'),
    ]);
    if (!dashRes.ok) return;
    labsData = await dashRes.json();
    labsHistory = histRes.ok ? await histRes.json() : [];
    renderOverviewLabsBanner();
    if (document.getElementById('labsTab')) {
      renderLabsTab();
    }
  } catch (err) {
    console.error('Failed to load labs:', err);
  }
}

function renderOverviewLabsBanner() {
  const el = document.getElementById('overviewLabsBanner');
  if (!el || !labsData) return;

  const parts = [];
  if (labsData.critical_banner) {
    parts.push(`
      <div style="background:rgba(239,68,68,0.14);border:1px solid #ef4444;border-radius:12px;padding:12px 16px;margin-bottom:12px;color:#fecaca;">
        <div style="font-weight:700;margin-bottom:4px;">Clinical Safety Notice</div>
        <div style="font-size:0.9rem;">${escHtml(labsData.critical_banner)}</div>
      </div>
    `);
  }

  const topInsights = (labsData.insights || []).filter(i => i.tier === 1 && i.severity !== 'info').slice(0, 3);
  if (topInsights.length > 0) {
    parts.push(`
      <div style="background:var(--card);border:1px solid var(--border);border-radius:12px;padding:12px 16px;margin-bottom:14px;">
        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
          <strong style="font-size:0.92rem;">Blood Lab &amp; Supplement Insights</strong>
          <button type="button" onclick="switchTab('labs')" style="font-size:0.8rem;padding:4px 10px;">Open Blood Labs →</button>
        </div>
        <div style="display:grid;gap:8px;">
          ${topInsights.map(renderInsightCardHtml).join('')}
        </div>
      </div>
    `);
  }

  el.innerHTML = parts.join('');
}

function renderInsightCardHtml(ins) {
  const colors = {
    critical: { bg: 'rgba(239,68,68,0.12)', border: '#ef4444', badge: '#ef4444' },
    warning: { bg: 'rgba(245,158,11,0.12)', border: '#f59e0b', badge: '#f59e0b' },
    context: { bg: 'rgba(59,130,246,0.12)', border: '#3b82f6', badge: '#3b82f6' },
    info: { bg: 'rgba(148,163,184,0.10)', border: '#64748b', badge: '#64748b' },
  };
  const c = colors[ins.severity] || colors.info;
  return `
    <div style="background:${c.bg};border:1px solid ${c.border};border-radius:10px;padding:10px 12px;">
      <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:4px;">
        <strong style="font-size:0.88rem;">${escHtml(ins.title)}</strong>
        <span style="font-size:0.72rem;padding:2px 7px;border-radius:999px;background:${c.badge};color:#fff;text-transform:uppercase;">${escHtml(ins.severity)}</span>
      </div>
      <div style="font-size:0.84rem;color:var(--text);margin-bottom:4px;">${escHtml(ins.summary)}</div>
      <div style="font-size:0.78rem;color:var(--muted);margin-bottom:4px;">${(ins.evidence_points || []).map(escHtml).join(' · ')}</div>
      <div style="font-size:0.8rem;font-weight:600;">Next step: ${escHtml(ins.action)}</div>
    </div>
  `;
}

function formatFreshnessBadge(freshness, ageDays) {
  if (!freshness) return '<span style="color:var(--muted);font-size:0.75rem;">—</span>';
  const map = {
    fresh: { bg: 'rgba(34,197,94,0.16)', color: '#4ade80', label: `Fresh (${ageDays}d)` },
    aging: { bg: 'rgba(245,158,11,0.16)', color: '#fbbf24', label: `Aging (${ageDays}d)` },
    stale: { bg: 'rgba(148,163,184,0.16)', color: '#94a3b8', label: `Stale (${ageDays}d)` },
  };
  const s = map[freshness] || map.stale;
  return `<span style="background:${s.bg};color:${s.color};padding:2px 8px;border-radius:999px;font-size:0.74rem;font-weight:600;">${s.label}</span>`;
}

function formatRcvBadge(trend, pct) {
  if (trend === 'no_prior' || pct === null || pct === undefined) {
    return '<span style="color:var(--muted);font-size:0.75rem;">—</span>';
  }
  const sign = pct > 0 ? '+' : '';
  if (trend === 'increased_meaningful') {
    return `<span style="color:#f59e0b;font-size:0.76rem;font-weight:600;" title="Exceeds EFLM biological variation (RCV)">↑ ${sign}${pct}%</span>`;
  }
  if (trend === 'decreased_meaningful') {
    return `<span style="color:#38bdf8;font-size:0.76rem;font-weight:600;" title="Exceeds EFLM biological variation (RCV)">↓ ${sign}${pct}%</span>`;
  }
  return `<span style="color:var(--muted);font-size:0.75rem;" title="Within normal biological variation (RCV deadband)">≈ ${sign}${pct}% (stable)</span>`;
}

function renderLabsTab() {
  const root = document.getElementById('labsTab');
  if (!root || !labsData) return;

  const supps = labsData.active_supplements || [];
  const groups = [];
  const groupMap = {};
  for (const row of labsData.effective_profile || []) {
    if (!groupMap[row.group]) {
      groupMap[row.group] = { key: row.group, label: row.group_label, rows: [] };
      groups.push(groupMap[row.group]);
    }
    groupMap[row.group].rows.push(row);
  }

  const derived = labsData.derived || {};
  const derivedChips = [
    derived.tg_hdl_ratio_si != null ? `TG/HDL (SI): <strong>${derived.tg_hdl_ratio_si}</strong>` : null,
    derived.tyg_index != null ? `TyG Index: <strong>${derived.tyg_index}</strong>` : null,
    derived.smm_vfa_ratio != null ? `SMM/VFA: <strong>${derived.smm_vfa_ratio}</strong>` : null,
  ].filter(Boolean);

  root.innerHTML = `
    <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:12px;margin-bottom:14px;">
      <div>
        <h2 style="margin:0;font-size:1.25rem;">Blood Labs &amp; Supplements</h2>
        <div style="font-size:0.82rem;color:var(--muted);">Latest Effective Profile · Partial retests &amp; EFLM RCV deadbands · Non-clinical</div>
      </div>
      <div style="display:flex;gap:8px;flex-wrap:wrap;">
        <button type="button" id="labsUnitToggleBtn">Units: ${labsUnitSystem === 'si' ? 'SI (VN)' : 'US'}</button>
        <button type="button" id="labsChecklistToggleBtn">Pre-Lab Checklist (${(labsData.pre_lab_checklist || []).length})</button>
        <button type="button" id="labsLogVisitBtn" style="background:#2563eb;color:#fff;border-color:#2563eb;">+ Log Lab Visit</button>
      </div>
    </div>

    ${labsData.critical_banner ? `
      <div style="background:rgba(239,68,68,0.14);border:1px solid #ef4444;border-radius:12px;padding:12px 16px;margin-bottom:14px;color:#fecaca;">
        <strong>Clinical Safety Notice:</strong> ${escHtml(labsData.critical_banner)}
      </div>
    ` : ''}

    ${labsShowChecklist ? `
      <div style="background:var(--card);border:1px solid var(--border);border-radius:12px;padding:14px;margin-bottom:14px;">
        <div style="font-weight:700;margin-bottom:8px;">Personalized Pre-Lab Checklist (Before Your Next Blood Draw)</div>
        <div style="display:grid;gap:8px;">
          ${(labsData.pre_lab_checklist || []).map(item => `
            <div style="padding:8px 10px;border-radius:8px;background:rgba(255,255,255,0.03);border:1px solid var(--border);">
              <div style="font-weight:600;font-size:0.86rem;">${escHtml(item.title)} <span style="font-size:0.74rem;color:var(--muted);">(${escHtml(item.triggered_by)})</span></div>
              <div style="font-size:0.8rem;color:var(--muted);">${escHtml(item.detail)}</div>
            </div>
          `).join('')}
        </div>
      </div>
    ` : ''}

    <div style="background:var(--card);border:1px solid var(--border);border-radius:12px;padding:14px;margin-bottom:14px;">
      <div style="font-weight:700;font-size:0.92rem;margin-bottom:8px;">Active Supplements (Current Stack)</div>
      <div style="display:flex;flex-wrap:wrap;gap:8px;">
        ${supps.map(s => {
          const meta = SUPPLEMENT_META[s.code] || { label: s.code, unit: '', placeholder: '' };
          return `
            <div style="display:flex;align-items:center;gap:6px;padding:6px 10px;border-radius:10px;border:1px solid ${s.is_active ? '#3b82f6' : 'var(--border)'};background:${s.is_active ? 'rgba(59,130,246,0.12)' : 'transparent'};">
              <label style="display:flex;align-items:center;gap:5px;cursor:pointer;font-size:0.82rem;">
                <input type="checkbox" class="supp-toggle" data-code="${s.code}" ${s.is_active ? 'checked' : ''} />
                <span>${escHtml(meta.label)}</span>
              </label>
              <input type="number" step="any" min="0" class="supp-dose" data-code="${s.code}" value="${s.daily_dose ?? ''}" placeholder="${meta.placeholder}" style="width:62px;padding:2px 6px;font-size:0.78rem;" />
              <span style="font-size:0.74rem;color:var(--muted);">${meta.unit}</span>
            </div>
          `;
        }).join('')}
      </div>
    </div>

    ${(labsData.insights || []).length > 0 ? `
      <div style="display:grid;gap:10px;margin-bottom:14px;">
        ${labsData.insights.map(renderInsightCardHtml).join('')}
      </div>
    ` : ''}

    ${derivedChips.length > 0 ? `
      <div style="display:flex;flex-wrap:wrap;gap:10px;margin-bottom:14px;">
        ${derivedChips.map(c => `<div style="background:var(--card);border:1px solid var(--border);border-radius:10px;padding:8px 12px;font-size:0.84rem;">${c}</div>`).join('')}
      </div>
    ` : ''}

    <div style="display:grid;gap:14px;">
      ${groups.map(g => `
        <div style="background:var(--card);border:1px solid var(--border);border-radius:12px;padding:14px;overflow-x:auto;">
          <h3 style="margin:0 0 10px 0;font-size:0.96rem;">${escHtml(g.label)}</h3>
          <table style="width:100%;border-collapse:collapse;font-size:0.84rem;">
            <thead>
              <tr style="text-align:left;color:var(--muted);border-bottom:1px solid var(--border);">
                <th style="padding:6px 8px;">Biomarker</th>
                <th style="padding:6px 8px;">Latest Value</th>
                <th style="padding:6px 8px;">Ref Range</th>
                <th style="padding:6px 8px;">Freshness</th>
                <th style="padding:6px 8px;">RCV Trend</th>
                <th style="padding:6px 8px;text-align:right;">Action</th>
              </tr>
            </thead>
            <tbody>
              ${g.rows.map(row => renderBiomarkerRowHtml(row)).join('')}
            </tbody>
          </table>
        </div>
      `).join('')}
    </div>
  `;

  document.getElementById('labsUnitToggleBtn')?.addEventListener('click', () => {
    labsUnitSystem = labsUnitSystem === 'si' ? 'us' : 'si';
    renderLabsTab();
  });
  document.getElementById('labsChecklistToggleBtn')?.addEventListener('click', () => {
    labsShowChecklist = !labsShowChecklist;
    renderLabsTab();
  });
  document.getElementById('labsLogVisitBtn')?.addEventListener('click', () => openLabModal(null));

  root.querySelectorAll('.supp-toggle').forEach(cb => {
    cb.addEventListener('change', async (e) => {
      const code = e.target.dataset.code;
      const doseInput = root.querySelector(`.supp-dose[data-code="${code}"]`);
      const doseVal = doseInput && doseInput.value !== '' ? Number(doseInput.value) : null;
      await saveSupplement(code, e.target.checked, doseVal);
    });
  });
  root.querySelectorAll('.supp-dose').forEach(inp => {
    inp.addEventListener('change', async (e) => {
      const code = e.target.dataset.code;
      const cb = root.querySelector(`.supp-toggle[data-code="${code}"]`);
      const doseVal = e.target.value !== '' ? Number(e.target.value) : null;
      await saveSupplement(code, cb ? cb.checked : true, doseVal);
    });
  });
  root.querySelectorAll('.lab-update-btn').forEach(btn => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openLabModal(btn.dataset.code);
    });
  });
  root.querySelectorAll('.lab-row-clickable').forEach(tr => {
    tr.addEventListener('click', () => {
      const code = tr.dataset.code;
      labsExpandedCode = labsExpandedCode === code ? null : code;
      renderLabsTab();
    });
  });
  root.querySelectorAll('.lab-delete-obs-btn').forEach(btn => {
    btn.addEventListener('click', async (e) => {
      e.stopPropagation();
      const id = btn.dataset.id;
      await fetch(`/api/labs/observations/${encodeURIComponent(id)}`, { method: 'DELETE' });
      await loadLabsDashboard();
    });
  });
}

function renderBiomarkerRowHtml(row) {
  const isSi = labsUnitSystem === 'si';
  const unit = isSi ? row.si_unit : row.us_unit;
  const val = row.latest ? (isSi ? Number(row.latest.value_si).toFixed(2).replace(/\.00$/, '') : row.latest_us_value) : null;
  const refLow = isSi ? row.effective_ref_low_si : row.effective_ref_low_us;
  const refHigh = isSi ? row.effective_ref_high_si : row.effective_ref_high_us;

  const statusColor = row.ref_status === 'high' ? '#f87171' : row.ref_status === 'low' ? '#60a5fa' : '#4ade80';
  const valHtml = val !== null
    ? `<strong style="color:${statusColor};">${val}</strong> <span style="color:var(--muted);font-size:0.76rem;">${escHtml(unit)}</span> <span style="color:var(--muted);font-size:0.72rem;">(${escHtml(row.latest.collected_at)})</span>`
    : '<span style="color:var(--muted);">Not logged</span>';

  let historyHtml = '';
  if (labsExpandedCode === row.code) {
    const items = labsHistory.filter(h => h.biomarker === row.code);
    historyHtml = `
      <tr>
        <td colspan="6" style="padding:10px 12px;background:rgba(255,255,255,0.02);border-bottom:1px solid var(--border);">
          <div style="font-size:0.8rem;font-weight:600;margin-bottom:6px;">History for ${escHtml(row.name)} (${items.length})</div>
          ${items.length === 0 ? '<div style="font-size:0.78rem;color:var(--muted);">No entries yet.</div>' : `
            <div style="display:grid;gap:6px;">
              ${items.map(it => {
                const snaps = (it.supplements_snapshot || []).map(s => (SUPPLEMENT_META[s.code]?.label || s.code)).join(', ');
                return `
                  <div style="display:flex;justify-content:space-between;align-items:center;font-size:0.8rem;padding:4px 8px;border:1px solid var(--border);border-radius:6px;">
                    <div>
                      <strong>${escHtml(it.collected_at)}</strong>: ${Number(it.value_si).toFixed(2).replace(/\.00$/, '')} ${escHtml(row.si_unit)}
                      ${it.fasting === true ? ' · Fasting' : it.fasting === false ? ' · Non-fasting' : ''}
                      ${snaps ? ` · <span style="color:var(--muted);">Supps: ${escHtml(snaps)}</span>` : ''}
                    </div>
                    <button type="button" class="lab-delete-obs-btn" data-id="${escHtml(it.id)}" style="font-size:0.72rem;padding:2px 8px;color:#f87171;">Delete</button>
                  </div>
                `;
              }).join('')}
            </div>
          `}
        </td>
      </tr>
    `;
  }

  return `
    <tr class="lab-row-clickable" data-code="${row.code}" style="cursor:pointer;border-bottom:1px solid var(--border);">
      <td style="padding:8px;"><strong>${escHtml(row.name)}</strong> ${row.history_count > 1 ? `<span style="font-size:0.72rem;color:var(--muted);">(${row.history_count})</span>` : ''}</td>
      <td style="padding:8px;">${valHtml}</td>
      <td style="padding:8px;color:var(--muted);">${refLow}–${refHigh} ${escHtml(unit)}</td>
      <td style="padding:8px;">${formatFreshnessBadge(row.freshness, row.age_days)}</td>
      <td style="padding:8px;">${formatRcvBadge(row.rcv_trend, row.pct_change)}</td>
      <td style="padding:8px;text-align:right;">
        <button type="button" class="lab-update-btn" data-code="${row.code}" style="font-size:0.76rem;padding:3px 9px;">+ Update</button>
      </td>
    </tr>
    ${historyHtml}
  `;
}

async function saveSupplement(code, isActive, dailyDose) {
  await fetch('/api/supplements', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ code, is_active: isActive, daily_dose: dailyDose }),
  });
  await loadLabsDashboard();
}

function openLabModal(singleCode) {
  const dlg = document.getElementById('labEntryDialog');
  const body = document.getElementById('labEntryDialogBody');
  const title = document.getElementById('labEntryDialogTitle');
  if (!dlg || !body || !labsData) return;

  const today = new Date().toISOString().slice(0, 10);
  const rows = singleCode
    ? (labsData.effective_profile || []).filter(r => r.code === singleCode)
    : (labsData.effective_profile || []);

  title.textContent = singleCode && rows[0] ? `Update ${rows[0].name}` : 'Log Lab Visit (Leave Blank Any Untested)';

  const activeSupps = (labsData.active_supplements || []).filter(s => s.is_active);
  const isSi = labsUnitSystem === 'si';

  body.innerHTML = `
    <form id="labEntryForm" style="display:grid;gap:12px;">
      <div style="display:flex;flex-wrap:wrap;gap:12px;align-items:end;">
        <label style="display:grid;gap:4px;font-size:0.82rem;">
          <span>Collection Date</span>
          <input type="date" id="labDateInput" value="${today}" required />
        </label>
        <label style="display:grid;gap:4px;font-size:0.82rem;">
          <span>Fasting?</span>
          <select id="labFastingInput">
            <option value="true" selected>Yes (Fasting)</option>
            <option value="false">No (Non-fasting)</option>
            <option value="">Unknown</option>
          </select>
        </label>
        <label style="display:grid;gap:4px;font-size:0.82rem;">
          <span>Draw Time</span>
          <select id="labPeriodInput">
            <option value="morning" selected>Morning</option>
            <option value="afternoon">Afternoon</option>
            <option value="unknown">Unknown</option>
          </select>
        </label>
      </div>

      <div style="padding:10px;border:1px solid var(--border);border-radius:8px;">
        <div style="font-size:0.8rem;font-weight:600;margin-bottom:6px;">Supplements Active AT Draw Date (Uncheck for older labs before you started)</div>
        <div style="display:flex;flex-wrap:wrap;gap:8px;">
          ${Object.entries(SUPPLEMENT_META).map(([code, meta]) => {
            const matched = activeSupps.find(s => s.code === code);
            return `
              <label style="display:flex;align-items:center;gap:4px;font-size:0.8rem;cursor:pointer;">
                <input type="checkbox" class="lab-snap-supp" value="${code}" data-dose="${matched?.daily_dose ?? ''}" ${matched ? 'checked' : ''} />
                <span>${escHtml(meta.label)}</span>
              </label>
            `;
          }).join('')}
        </div>
      </div>

      <div style="display:grid;gap:8px;max-height:42vh;overflow-y:auto;padding-right:4px;">
        ${rows.map(r => {
          const unit = isSi ? r.si_unit : r.us_unit;
          const refLow = isSi ? r.effective_ref_low_si : r.effective_ref_low_us;
          const refHigh = isSi ? r.effective_ref_high_si : r.effective_ref_high_us;
          return `
            <div style="display:grid;grid-template-columns:1.4fr 1fr 0.8fr 0.8fr;gap:8px;align-items:center;font-size:0.82rem;">
              <div><strong>${escHtml(r.name)}</strong> <span style="color:var(--muted);">(${escHtml(unit)})</span></div>
              <input type="number" step="any" class="lab-val-input" data-code="${r.code}" placeholder="Value" ${singleCode ? 'autofocus' : ''} />
              <input type="number" step="any" class="lab-low-input" data-code="${r.code}" placeholder="Ref Low (${refLow})" />
              <input type="number" step="any" class="lab-high-input" data-code="${r.code}" placeholder="Ref High (${refHigh})" />
            </div>
          `;
        }).join('')}
      </div>

      <div id="labFormError" style="color:#f87171;font-size:0.82rem;display:none;"></div>
      <div style="display:flex;justify-content:flex-end;gap:8px;">
        <button type="button" id="cancelLabEntryBtn">Cancel</button>
        <button type="submit" style="background:#2563eb;color:#fff;border-color:#2563eb;">Save</button>
      </div>
    </form>
  `;

  document.getElementById('cancelLabEntryBtn')?.addEventListener('click', () => dlg.close());
  document.getElementById('labEntryForm')?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const errEl = document.getElementById('labFormError');
    const entries = [];
    body.querySelectorAll('.lab-val-input').forEach(inp => {
      if (inp.value !== '') {
        const code = inp.dataset.code;
        const lowEl = body.querySelector(`.lab-low-input[data-code="${code}"]`);
        const highEl = body.querySelector(`.lab-high-input[data-code="${code}"]`);
        entries.push({
          biomarker: code,
          value: Number(inp.value),
          ref_low: lowEl && lowEl.value !== '' ? Number(lowEl.value) : null,
          ref_high: highEl && highEl.value !== '' ? Number(highEl.value) : null,
        });
      }
    });
    if (entries.length === 0) {
      errEl.textContent = 'Enter at least one biomarker value.';
      errEl.style.display = 'block';
      return;
    }

    const fastingRaw = document.getElementById('labFastingInput').value;
    const fasting = fastingRaw === 'true' ? true : fastingRaw === 'false' ? false : null;
    const supplements_snapshot = [];
    body.querySelectorAll('.lab-snap-supp:checked').forEach(cb => {
      supplements_snapshot.push({
        code: cb.value,
        daily_dose: cb.dataset.dose !== '' ? Number(cb.dataset.dose) : null,
      });
    });

    const res = await fetch('/api/labs/observations', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        collected_at: document.getElementById('labDateInput').value,
        unit_system: labsUnitSystem,
        fasting,
        draw_period: document.getElementById('labPeriodInput').value,
        supplements_snapshot,
        entries,
      }),
    });

    if (!res.ok) {
      const data = await res.json().catch(() => ({ error: 'Save failed' }));
      errEl.textContent = data.error || 'Save failed';
      errEl.style.display = 'block';
      return;
    }
    dlg.close();
    await loadLabsDashboard();
  });

  dlg.showModal();
}

document.addEventListener('DOMContentLoaded', () => {
  document.getElementById('closeLabEntryDialog')?.addEventListener('click', () => {
    document.getElementById('labEntryDialog')?.close();
  });
  loadLabsDashboard();
});
