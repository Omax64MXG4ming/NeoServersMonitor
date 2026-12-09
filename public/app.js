const REFRESH_MS = 30000;
const $ = id => document.getElementById(id);
const history = {};
let chart;
function visitorId(){let id=sessionStorage.getItem("neo_monitor_visitor");if(!id){id="v_"+Math.random().toString(36).slice(2)+Date.now().toString(36);sessionStorage.setItem("neo_monitor_visitor",id)}return id}
function deviceInfo(){
 const ua=navigator.userAgent;
 const mobile=/Android|iPhone|iPad|Mobile/i.test(ua);
 const browser=/Edg\//.test(ua)?"Edge":/Firefox\//.test(ua)?"Firefox":/Chrome\//.test(ua)?"Chrome":/Safari\//.test(ua)?"Safari":"Otro";
 const os=/Android/.test(ua)?"Android":/iPhone|iPad/.test(ua)?"iOS":/Windows/.test(ua)?"Windows":/Mac OS/.test(ua)?"macOS":/Linux/.test(ua)?"Linux":"Otro";
 return {id:visitorId(),device:mobile?"Móvil":"PC / Tablet",browser,os,language:navigator.language||"",timezone:Intl.DateTimeFormat().resolvedOptions().timeZone||""};
}
async function api(action,extra={}){const q=new URLSearchParams({action,...extra});const r=await fetch("/api?"+q,{cache:"no-store"});if(!r.ok)throw new Error("HTTP "+r.status);return r.json()}
function drawServers(data){
 $("online").textContent=data.summary.online;$("offline").textContent=data.summary.offline;$("degraded").textContent=data.summary.degraded;
 $("updated").textContent="Última comprobación: "+new Date(data.checked_at*1000).toLocaleTimeString();
 $("servers").innerHTML=data.servers.map(s=>{
  if(s.latency_ms!=null){history[s.id]??=[];history[s.id].push({t:new Date(s.checked_at*1000).toLocaleTimeString(),v:s.latency_ms});history[s.id]=history[s.id].slice(-20)}
  return `<tr><td><b>${escapeHtml(s.name)}</b></td><td class="url">${escapeHtml(s.url)}</td><td><span class="pill ${s.status}">${s.status}</span></td><td>${s.latency_ms==null?"—":s.latency_ms+" ms"}</td><td>${s.http_status??"—"}</td></tr>`
 }).join("");
 drawChart();
}
function drawChart(){
 const labels=Object.values(history)[0]?.map(x=>x.t)||[];
 const datasets=Object.entries(history).map(([id,arr])=>({label:id,data:arr.map(x=>x.v),borderWidth:2,tension:.3,spanGaps:true}));
 if(chart)chart.destroy();
 chart=new Chart($("latency"),{type:"line",data:{labels,datasets},options:{responsive:true,plugins:{legend:{labels:{color:"#cbd8ed"}}},scales:{x:{ticks:{color:"#91a2bd"},grid:{color:"#24334c"}},y:{beginAtZero:true,ticks:{color:"#91a2bd"},grid:{color:"#24334c"}}}}});
}
function escapeHtml(s){return String(s).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]))}
async function heartbeat(){try{await api("heartbeat",deviceInfo())}catch(e){console.warn("heartbeat:",e)}}
async function visitors(){try{const d=await api("visitors");$("visitors").textContent=d.active;$("visitor-total").textContent=d.active;$("visitor-list").innerHTML=d.visitors.length?d.visitors.map(v=>`<div class="visitor"><b>${escapeHtml(v.device)} · ${escapeHtml(v.browser)}</b><br>${escapeHtml(v.os)} · ${escapeHtml(v.timezone||"Zona horaria no disponible")}</div>`).join(""):"No hay visitantes activos en esta instancia."}catch(e){$("visitor-list").textContent="No se pudo consultar la actividad."}}
async function refresh(){ $("refresh").disabled=true;try{const data=await api("status");drawServers(data)}catch(e){$("servers").innerHTML='<tr><td colspan="5">No se pudo consultar la API.</td></tr>'}await visitors();$("refresh").disabled=false}
$("refresh").addEventListener("click",refresh);
heartbeat();refresh();setInterval(()=>{heartbeat();refresh()},REFRESH_MS);
