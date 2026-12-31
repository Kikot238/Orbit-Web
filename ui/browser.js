'use strict';
const $ = s => document.querySelector(s);
const node = (tag, text, cls) => {
  const el = document.createElement(tag);
  if (text !== undefined) el.textContent = text;
  if (cls) el.className = cls;
  return el;
};
const send = (action, value='', id=0, title='') => window.chrome.webview.postMessage({action,value,id,title});
const paths = {
  puzzle:'M4 4h5a3 3 0 1 1 6 0h5v5a3 3 0 1 1 0 6v5h-5a3 3 0 1 0-6 0H4v-5a3 3 0 1 0 0-6Z',
  lock:'M5 10h14v11H5z M8 10V7a4 4 0 0 1 8 0v3 M12 15v2',
  eye:'M2 12Q12 -3 22 12 12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0',
  shield:'M12 2 3 6v5q0 7 9 11 9-4 9-11V6z M8 12l3 3 5-6',
  key:'M14 13a6 6 0 1 0-3-3l-9 9v3h4v-3h3v-2z M17 7h.5',
  mail:'M3 5h18v14H3z M3 6l9 7 9-7',
  copy:'M8 8h13v13H8z M16 5V3H3v13h2',
  sound:'M3 9h4l5-5v16l-5-5H3z M16 8q4 4 0 8 M19 5q6 7 0 14',
  print:'M6 8V3h12v5 M6 17H2V8h20v9h-4 M6 14h12v7H6z',
  code:'M7 6l-5 6 5 6 M17 6l5 6-5 6 M14 3l-4 18',
  tasks:'M2 13h5l3-9 4 16 3-10 2 3h3',
  x:'M5 5l14 14M19 5L5 19', max:'M5 5h14v14H5z', min:'M4 12h16',
  plus:'M5 12h14M12 5v14', down:'M6 9l6 6 6-6',
  back:'M20 12H4m7-7-7 7 7 7', forward:'M4 12h16m-7-7 7 7-7 7',
  reload:'M20 10a8 8 0 1 0-.6 6M20 4v6h-6',
  home:'M3 10l9-8 9 8v10h-6v-6H9v6H3z',
  star:'M12 2l3 6.4 7 1-5 5 1.2 7-6.2-3.5-6.2 3.5L7 14.4l-5-5 7-1z',
  search:'M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0ZM15 15l6 6',
  history:'M3 11a9 9 0 1 1 2 7M3 5v6h5m4-4v6l4 2',
  bookmarks:'M6 3h12v18l-6-4-6 4Z',
  menu:'M12 5v.6M12 12v.6M12 19v.6',
  settings:'M3 7h4m4 0h10M3 17h10m4 0h4M11 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0m6 10a2 2 0 1 1-4 0 2 2 0 0 1 4 0',
  pencil:'M3 21l1-5L17 3a2 2 0 0 1 3 3L8 20zM15 5l4 4',
  globe:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M2 12h20m-10-10q-9 10 0 20 9-10 0-20',
  download:'M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5',
  trash:'M4 6h16M9 3h6M6 6l1 15h10l1-15M10 10v7m4-7v7',
  warning:'M12 3 2 20h20zM12 9v4m0 3v.4',
  check:'M4 12l5 5L20 6',
};
const logos = {
  orbit:'<g transform="rotate(-30 12 12)"><ellipse cx="12" cy="12" rx="11.4" ry="3.6" stroke="#4399fb" stroke-width="1.35"/><circle cx="12" cy="12" r="8.15" fill="#2664e9" stroke="none"/><path d="M3.9 12.6Q12 15.8 20 12.3A8 8 0 0 1 3.9 12.6" fill="#183ebb" stroke="none"/><path d="M.6 12a11.4 3.6 0 0 0 22.8 0" stroke="#67c8ff" stroke-width="1.45"/></g>',
  'www.youtube.com':'<rect x="0" y="4" width="24" height="16" rx="5" fill="#ff0033"/><path fill="white" d="M10 8v8l7-4z"/>',
  'github.com':'<path fill="currentColor" d="M12 0a12 12 0 0 0-4 23.3c.7.1.8-.3.8-.6v-2.2c-3.2.7-4-1.4-4-1.4-.6-1.4-1.5-1.8-1.5-1.8-1-.7.1-.7.1-.7 1.3.1 2 1.3 2 1.3 1.2 2 3 1.4 3.5 1 .1-.8.4-1.3.8-1.6-2.7-.3-5.6-1.4-5.6-6a5 5 0 0 1 1.3-3.4c-.3-.7-.5-2 .2-3.3 0 0 1-.3 3.4 1a12 12 0 0 1 6.1 0c2.4-1.3 3.4-1 3.4-1 .7 1.3.5 2.6.2 3.3a5 5 0 0 1 1.3 3.4c0 4.6-2.9 5.7-5.6 6 .5.4.9 1.1.9 2.2v3.2c0 .3.1.7.8.6A12 12 0 0 0 12 0"/>',
  'www.wikipedia.org':'<text x="0" y="20" font-family="Georgia" font-size="23" fill="currentColor">W</text>',
  'maps.google.com':'<path fill="#34a853" d="M12 24C10 18 3 15 3 9a9 9 0 0 1 18 0c0 6-7 10-9 15"/> <path fill="#fbbc04" d="M3 9a9 9 0 0 1 15-6L7 17Q3 13 3 9"/><path fill="#4285f4" d="M5 3.4A9 9 0 0 0 4.2 13L12 5z"/><path fill="#e94235" d="M5 3.4Q11-3 18 3l-6 7z"/><circle cx="12" cy="9" r="3.6" fill="white"/>',
  'www.reddit.com':'<circle cx="12" cy="12" r="12" fill="#ff4b08"/><ellipse cx="12" cy="14" rx="8" ry="5.5" fill="white"/><path d="m12 9 1.4-5 4 1" stroke="white"/><circle cx="18" cy="5" r="1.6" fill="white"/><g fill="#ff4b08"><circle cx="9" cy="13" r="1.3"/><circle cx="15" cy="13" r="1.3"/></g><path d="M9 16q3 2 6 0" stroke="#ff4b08"/>',
};
function icon(key) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
  svg.setAttribute('viewBox','0 0 24 24');
  svg.setAttribute('fill','none');
  svg.setAttribute('aria-hidden','true');
  // Only constant SVG fragments go into innerHTML. Web titles and URLs use textContent.
  if (Object.hasOwn(logos,key)) svg.innerHTML=logos[key];
  else {
    svg.setAttribute('stroke','currentColor');
    svg.setAttribute('stroke-width',key==='menu'?'3.3':'1.9');
    svg.setAttribute('stroke-linecap','round');
    svg.setAttribute('stroke-linejoin','round');
    svg.innerHTML='<path d="'+paths[key]+'"/>';
  }
  return svg;
}
function btn(title, symbol, fn) {
  const b=node('button');
  b.type='button';
  b.title=title;
  b.setAttribute('aria-label',title);
  if(symbol) b.append(icon(symbol));
  b.onclick=fn;
  return b;
}
let profile, state, active, timer, editing, taskRows, filter='', lastTabs='', lastLinks='';
const dialog=$('dialog'), address=$('#address'), panel=$('#panel');
const control = action => document.querySelector('[data-action="'+action+'"]');
for (const el of document.querySelectorAll('[data-icon]')) {
  el.append(icon(el.dataset.icon));
  if(el.title) el.setAttribute('aria-label',el.title);
}
for (const el of document.querySelectorAll('[data-action]')) el.onclick=()=>send(el.dataset.action);
$('#reload').onclick=()=>send(active.loading?'stop':'reload');
$('#tabs').onwheel=e=>{$('#tabs').scrollLeft+=e.deltaY};
address.onfocus=()=>address.select();
address.onblur=()=>{if(active) address.value=active.url};
for(const form of [$('#omnibox'),$('#search')]) form.onsubmit=e=>{
  e.preventDefault();
  const input=form.querySelector('input'), value=input.value.trim();
  if(!value) return;
  input.blur();
  if(input!==address) input.value='';
  send('go',value);
};
document.onkeydown=e=>{
  if(e.key!=='Escape'||dialog.open) return;
  if(state.panel) send('dismiss');
  else if(document.activeElement===address) address.blur();
  else if(active.loading) send('stop');
};
function openEditor(i) {
  editing=i;
  const link=profile.shortcuts[i];
  $('#edit strong').textContent=link?'Edit shortcut':'Add shortcut';
  $('#name').value=link?.title||'';
  $('#url').value=link?.url||'';
  $('#remove').hidden=!link;
  $('#error').textContent='';
  dialog.showModal();
  $('#name').focus();
}
$('#cancel').onclick=()=>dialog.close();
$('#remove').onclick=()=>send('remove','',editing);
$('#edit').onsubmit=e=>{
  e.preventDefault();
  send('shortcut',$('#url').value,editing,$('#name').value);
};
function updateProfile(data) {
  profile=data;
  document.body.dataset.theme=data.theme;
  address.placeholder=$('#search input').placeholder='Search '+data.engine+' or type a URL';
  const links=JSON.stringify(data.shortcuts);
  if(links===lastLinks) return;
  lastLinks=links;
  const list=$('#shortcuts');
  list.replaceChildren();
  for(let i=0;i<Math.min(10,data.shortcuts.length+1);i++){
    const item=data.shortcuts[i], wrap=node('div',undefined,'shortcut');
    const b=btn(item?.title||'Add shortcut',null,()=>item?send('go',item.url):openEditor(i));
    const circle=node('span');
    if(item) {
      const host=new URL(item.url).hostname;
      if(Object.hasOwn(logos,host)) circle.append(icon(host));
      else circle.textContent=item.title[0]?.toUpperCase();
    } else circle.append(icon('plus'));
    b.append(circle,node('small',b.title));
    wrap.append(b);
    if(item) wrap.append(btn('Edit shortcut','menu',()=>openEditor(i)));
    list.append(wrap);
  }
}
const hasWarning = tab => !!tab.page?.Warning;
function drawTabs() {
  const key=JSON.stringify([state.active,state.tabs.map(t=>[t.title,t.id,t.url,t.muted,hasWarning(t)])]);
  if(lastTabs===key) return;
  lastTabs=key;
  const strip=$('#tabs');
  strip.replaceChildren();
  for (const tab of state.tabs) {
    const el=node('div',undefined,'tab');
    el.role='tab';
    el.tabIndex=0;
    el.title=tab.title;
    el.setAttribute('aria-selected',tab===active);
    el.classList.toggle('caution',hasWarning(tab));
    el.append(icon(hasWarning(tab)?'warning':tab.discarded?'tasks':tab.muted?'sound':tab.url?'globe':'orbit'),node('span',tab.discarded?'Sleeping · '+tab.title:tab.muted?'Muted · '+tab.title:tab.title),
      btn('Close tab','x',e=>{e.stopPropagation(); send('close','',tab.id)}));
    el.onclick=()=>send('select','',tab.id);
    el.onkeydown=e=>{if(e.target===el && e.key==='Enter') el.click()};
    el.onauxclick=e=>{if(e.button===1) send('close','',tab.id)};
    strip.append(el);
  }
  $('.tab[aria-selected=true]').scrollIntoView({inline:'nearest'});
}
function row(title, symbol, action, key='') {
  const el=btn(title,symbol,()=>send(action));
  el.className='row';
  el.append(node('span',title),node('small',key));
  panel.append(el);
  return el;
}
function setting(name, action, options) {
  const group=node('div',undefined,'setting'), label=node('span',name);
  label.id='setting-'+action;
  const dropdown=node('details',undefined,'settingChoices'), summary=node('summary');
  dropdown.dataset.setting=action;
  summary.append(node('span',profile[action]),icon('down'));
  summary.setAttribute('aria-label',name+', '+profile[action]);
  const choices=node('div',undefined,'settingOptions');
  choices.setAttribute('role','group');
  choices.setAttribute('aria-labelledby',label.id);
  for(const value of options) {
    const choice=btn(value,null,()=>{
      dropdown.open=false;
      summary.focus();
      send(action,value);
    });
    choice.textContent=value;
    choice.setAttribute('aria-pressed',String(value===profile[action]));
    choices.append(choice);
  }
  dropdown.append(summary,choices);
  dropdown.addEventListener('toggle',()=>{
    if(dropdown.open) {
      for(const other of panel.querySelectorAll('.settingChoices'))if(other!==dropdown)other.open=false;
      dropdown.scrollIntoView({block:'nearest'});
    }
  });
  dropdown.onkeydown=e=>{
    if(e.key==='Escape' && dropdown.open){e.preventDefault();e.stopPropagation();dropdown.open=false;summary.focus();}
    if(['ArrowDown','ArrowUp','Home','End'].includes(e.key)){
      e.preventDefault();dropdown.open=true;
      const items=[...choices.children], current=items.indexOf(document.activeElement);
      const index=e.key==='Home'?0:e.key==='End'?items.length-1:e.key==='ArrowDown'?(current+1)%items.length:(current-1+items.length)%items.length;
      items[index].focus();
    }
  };
  group.append(label,dropdown);
  panel.append(group);
}
function drawPanel(changed) {
  const type=state.panel;
  $('aside').hidden=!type;
  if(type!=='mail') {mailPage=null; mailItem=null;}
  if(!type) {panel.replaceChildren();return;}
  if(changed) {filter='';panel.scrollTop=0;}
  const scroll=panel.scrollTop;
  const openSetting=changed?null:panel.querySelector('.settingChoices[open]')?.dataset.setting;
  const focusedSetting=changed?null:document.activeElement?.closest('.settingChoices')?.dataset.setting;
  const focusedChoice=document.activeElement?.getAttribute('aria-label');
  const typing=document.activeElement===$('#filter');
  const cursor=$('#filter')?.selectionStart;
  const titles={tasks:'Browser task manager',menu:'Orbit',history:'History',bookmarks:'Bookmarks',tabs:'Open tabs',settings:'Customize Orbit',privacy:'Privacy and security',vault:'Password manager',extensions:'Extensions',transfer:'Google and import',mail:'Gmail archive'};
  $('.heading strong').textContent=titles[type];
  panel.replaceChildren();
  if(type==='tasks'){
    row('Refresh','reload','tasksRefresh');
    row('Manage tabs and free memory','down','tabs');
    const summary=node('p','Loading processes…');summary.id='taskSummary';
    const list=node('div');list.id='taskList';
    panel.append(summary,list);
    note('Refreshes every 5 seconds while open. Includes this Orbit window and WebView2 processes sharing this profile. Renderers can serve multiple tabs.');
    note('Private memory is committed memory. Resident memory includes shared pages. These values differ from Windows Task Manager. Crash reporting and other Orbit windows are excluded.');
    if(taskRows)drawTasks(taskRows);
  } else if(type==='menu'){
    row('New tab','plus','new','Ctrl+T');
    row('New Incognito window','shield','incognito','Ctrl+Shift+N');
    row('Duplicate tab','copy','duplicate');
    row('Reopen closed tab','reload','reopen','Ctrl+Shift+T').disabled=!state.canReopen;
    panel.append(node('hr'));
    row('Bookmarks','bookmarks','bookmarks','Ctrl+Shift+O');
    row('History','history','history','Ctrl+H');
    row('Downloads','download','downloads','Ctrl+J').disabled=!active.url;
    if(!state.private) row('Google and import','mail','transfer');
    row('Extensions','puzzle','extensions','Ctrl+Shift+X');
    row('Password manager','key','vault','Ctrl+Shift+P');
    row('Privacy and security','shield','privacy');
    const zoom=node('div',undefined,'zoom');
    const reset=btn('Reset zoom',null,()=>send('zoomReset'));
    reset.textContent=active.zoom+'%';
    zoom.append(node('span','Zoom'),btn('Zoom out','min',()=>send('zoomOut')),reset,btn('Zoom in','plus',()=>send('zoomIn')));
    for(const b of zoom.querySelectorAll('button')) b.disabled=!active.url;
    panel.append(node('hr'),zoom,node('hr'));
    row(active.muted?'Unmute tab':'Mute tab','sound','mute').disabled=!active.url;
    row('Print','print','print').disabled=!active.url;
    row('Browser task manager','tasks','tasks','Shift+Esc');
    row('Developer tools','code','inspect').disabled=!active.url;
    row('Customize Orbit','settings','settings');
  } else if(type==='settings'){
    setting('Color theme','theme',['Sky','Mint','Lilac','Midnight']);
    setting('Search engine','engine',['Google','DuckDuckGo','Bing']);
    toggle('Memory saver','saver');
    note('Lower memory use and pause eligible silent background tabs after a minute. Open All tabs to unload a page manually.');
    row('Browser task manager','tasks','tasks','Shift+Esc');
    row('Privacy and security','shield','privacy');
    if(!state.private) row('Google and import','mail','transfer');
    else note('Changes in Incognito last only for this window.');
  } else if(type==='privacy'){
    row('New Incognito window','shield','incognito','Ctrl+Shift+N');
    setting('Tracking prevention','tracking',['Basic','Balanced','Strict']);
    note('Strict blocks more trackers and may affect sign-in or video playback.');
    toggle('Keep recent visits in Orbit','remember',state.private);
    note(state.private?'This is an Incognito window. Downloads will stay on your device.':'Turning this off stops additions to Orbit history and recently closed tabs. Use Incognito for separate site data.');
    row('Password manager','key','vault');
    heading('Clear browsing data');
    clearButton('Browsing history','history');
    clearButton('Cookies and site storage','sites');
    clearButton('Cached files','cache');
    note('Clearing cookies can sign you out. These actions apply to this browser profile.');
  } else if(type==='vault'){
    if(state.private) note('The password vault and autofill are unavailable in Incognito.');
    else send('vaultState');
  } else if(type==='extensions'){
    if(state.private) note('Extensions are disabled in Incognito.');
    else {note('Checking extensions…');send('extList');}
  } else if(type==='transfer'){
    heading('Chrome bookmarks');
    note('In Chrome, open Bookmark Manager and choose Export bookmarks from its menu. Select the HTML file here to add unique website links.');
    row('Import bookmarks','bookmarks','').onclick=()=>$('#bookmarkFile').click();
    heading('Google services');
    row('Gmail in Orbit','mail','').onclick=()=>send('new','https://mail.google.com/');
    note('Google may block sign-in inside Orbit. These links use your default browser and its existing Google account.');
    for(const [name,key] of [['Open Gmail','gmail'],['Manage Google account','account'],['Export with Google Takeout','takeout']]){
      row(name,'forward','').onclick=()=>send('google',key);
    }
    heading('Read Gmail offline');
    note('Export Mail in Google Takeout, unzip it and choose the .mbox file. Orbit reads text previews locally. It does not sync messages or open attachments.');
    row('Open mailbox file','mail','openMail');
  } else if(type==='mail'){
    drawMail();
  } else {
    const input=node('input'), list=node('div');
    input.id='filter';
    input.placeholder='Search '+titles[type].toLowerCase();
    input.value=filter;
    panel.append(input,list);
    const renderList=()=>{
      filter=input.value;
      list.replaceChildren();
      const items=type==='tabs'?state.tabs:profile[type];
      let shown=0;
      for(const item of items){
        if(!(item.title+' '+item.url).toLowerCase().includes(filter.toLowerCase())) continue;
        if(++shown>250 && type==='bookmarks'){list.append(node('p','Showing the first 250 matches. Search to narrow the list.'));break;}
        const wrap=node('div',undefined,'entry');
        const b=btn(item.url||item.title,item===active?'check':'globe',()=>{
          if(type==='tabs'){send('select','',item.id);send('dismiss')}
          else send('go',item.url);
        });
        b.className='pair';
        const label=node('div');
        label.append(node('span',item.discarded?'Sleeping · '+item.title:item.title),node('small',item.url));
        b.append(label);wrap.append(b);
        if(type==='bookmarks') wrap.append(btn('Remove bookmark','x',()=>send('unstar',item.url)));
        if(type==='tabs'){
          if(item!==active && item.url && !item.loading && !item.discarded){
            const unload=btn('Unload tab to release memory','tasks',()=>{
              const confirm=btn('Unload this tab',null,()=>send('discard','',item.id));
              confirm.className='row confirm';
              confirm.textContent='Unload this tab';
              const cancel=btn('Cancel','x',renderList);
              const actions=node('div',undefined,'entry');
              actions.append(confirm,cancel);
              wrap.replaceWith(node('p','Unload '+item.title+'? Unsaved input and page history will be lost. Selecting it reloads the address.'),actions);
            });
            wrap.append(unload);
          }
          wrap.append(btn('Close tab','x',()=>send('close','',item.id)));
        }
        list.append(wrap);
      }
      if(!list.children.length) list.append(node('p',filter?'No matches.':type==='history'?'Pages you visit will appear here.':'Select the star in the address bar to save a page.'));
    };
    input.oninput=renderList;
    renderList();
    if(typing||changed){input.focus();if(typing)input.setSelectionRange(cursor,cursor)}
    if(type==='history' && profile.history.length){
      const clear=clearButton('Browsing history','history');
      panel.insertBefore(clear,list);
    }
  }
  if(openSetting)panel.querySelector('[data-setting="'+openSetting+'"]')?.setAttribute('open','');
  if(focusedSetting){
    const group=panel.querySelector('[data-setting="'+focusedSetting+'"]');
    const choice=[...(group?.querySelectorAll('button')||[])].find(b=>b.getAttribute('aria-label')===focusedChoice);
    (choice||group?.querySelector('summary'))?.focus({preventScroll:true});
  }
  panel.scrollTop=scroll;
}
const certReasons={
  Invalid:['CERTIFICATE_IS_INVALID','The site’s certificate failed validation. It may come from an issuer your device doesn’t trust. If this is a private network, ask its administrator to check the certificate.'],
  NameMismatch:['CERTIFICATE_COMMON_NAME_IS_INCORRECT','The certificate belongs to a different address. Check the spelling of the site before trying again.'],
  Expired:['CERTIFICATE_EXPIRED','The certificate has expired. Check your device’s date and time. If they’re correct, the site owner may need to renew the certificate.'],
  Revoked:['CERTIFICATE_REVOKED','The issuer has revoked this certificate. Leave the site and contact its owner through a trusted channel.']
};
function drawWarning(previous) {
  const warning=active.page?.Warning;
  $('#certificate').hidden=!warning;
  const details=$('#certDetails');
  if(!warning) {
    details.open=false;
    $('#certHost').textContent='';
    return;
  }
  $('#certBackLabel').textContent=active.back?'Go back':'Back to new tab';
  if(previous?.id===active.id && previous.page?.Warning?.navigation===warning.navigation)return;
  details.open=false;
  $('main').scrollTop=0;
  $('#certHost').textContent=warning.host;
  const [code,reason]=certReasons[warning.reason];
  $('#certReason').textContent=reason;
  $('#certCode').textContent=code;
  if(!state.panel && document.activeElement!==address) $('#certLeave').focus({preventScroll:true});
}
for(const action of ['certLeave','certRetry']) {
  $('#'+action).onclick=()=>{
    const warning=active.page?.Warning;
    if(warning)send(action,warning.navigation,active.id);
  };
}
$('#certDetails').ontoggle=e=>{
  if(e.target.open)e.target.scrollIntoView({block:'nearest'});
};
function update(data) {
  const changed=state?.panel!==data.panel, previous=active;
  state=data;
  document.body.classList.toggle('private',data.private);
  $('#privateBadge').hidden=!data.private;
  $('#brand').textContent=data.private?'Incognito':'Orbit';
  active=state.tabs.find(t=>t.id===state.active);
  if(previous?.id!==active.id || document.activeElement!==address) address.value=active.url;
  if(active.id!==previous?.id && dialog.open) dialog.close();
  $('#start').hidden=$('#custom').hidden=!!active.url;
  drawWarning(previous);
  $('#privateInfo').hidden=!data.private;
  $('#line').hidden=!active.loading;
  control('back').disabled=!active.back;
  control('forward').disabled=!active.forward;
  control('star').disabled=!active.url;
  control('star').classList.toggle('saved',state.saved);
  control('star').title=state.saved?'Remove bookmark (Ctrl+D)':'Bookmark this tab (Ctrl+D)';
  $('#reload').replaceChildren(icon(active.loading?'x':'reload'));
  $('#reload').title=active.loading?'Stop loading':'Reload (Ctrl+R)';
  $('#site').classList.toggle('caution',hasWarning(active));
  $('#site').title=hasWarning(active)?'Certificate error':'';
  $('#site').replaceChildren(icon(!active.url?'search':hasWarning(active)||active.url.startsWith('http:')?'warning':'globe'));
  $('#zoom').hidden=active.zoom===100||!active.url;
  $('#zoom').textContent=active.zoom+'%';
  for(const key of ['menu','history','bookmarks','tabs','privacy','extensions']) control(key).classList.toggle('selected',state.panel===key);
  drawTabs();
  if(!changed && ['vault','extensions'].includes(state.panel))return;
  if(changed) clearLoginFields();
  drawPanel(changed);
}
window.chrome.webview.addEventListener('message',({data})=>{
  if(state?.panel==='tasks' && data.tasks)drawTasks(data.tasks);
  if(state?.panel==='tasks' && data.taskError){
    taskRows=undefined;
    $('#taskSummary').textContent=data.taskError;
    $('#taskList').replaceChildren();
  }
  if(state?.panel==='vault' && !state.private){
    if(data.vault)drawVault(data.vault);
    if(data.login)editLogin(data.login);
    if(data.vaultError)showVaultError(data.vaultError);
  }
  if(state?.panel==='extensions' && !state.private && (data.extensions || data.extensionError))
    drawExtensions(data.extensions,data.extensionError);
  if(data.mailPage){mailPage=data.mailPage;mailItem=null; if(state.panel==='mail')drawPanel(true);}
  if(data.mailItem && state.panel==='mail'){mailItem=data.mailItem;drawPanel(true);}
  if(data.profile) updateProfile(data.profile);
  if(data.tabs) update(data);
  if(data.focus) {address.focus();address.select();}
  if(data.focusWarning && active?.page?.Warning) $('#certLeave').focus();
  if(data.closeEditor) dialog.close();
  if(data.notice) {
    if(dialog.open){$('#error').textContent=data.notice;return;}
    $('#notice').textContent=data.notice;
    $('#notice').hidden=false;
    clearTimeout(timer);
    timer=setTimeout(()=>$('#notice').hidden=true,3200);
  }
});

function drawTasks(rows) {
  taskRows=rows;
  if(state?.panel!=='tasks' || !$('#taskList'))return;
  const mb=bytes=>(bytes/1048576).toFixed(1)+' MiB';
  const available=rows.filter(p=>p.memory);
  $('#taskSummary').textContent=rows.length+' processes · '+mb(available.reduce((sum,p)=>sum+p.memory.private,0))+' private'+(available.length<rows.length?' (partial)':'');
  const list=$('#taskList');list.replaceChildren();
  for(const process of rows){
    const item=node('div',undefined,'taskProcess');
    const heading=node('div',undefined,'taskHeading');
    heading.append(node('b',process.name),node('small','PID '+process.pid));
    item.append(heading);
    item.append(node('p',process.memory
      ?mb(process.memory.private)+' private · '+mb(process.memory.resident)+' resident'
      :'Memory unavailable'));
    list.append(item);
  }
}
function note(text){panel.append(node('p',text))}
function heading(text){panel.append(node('h3',text))}
function toggle(label,key,locked=false){
  const wrap=node('label',label,'toggle'),input=node('input');
  input.type='checkbox';
  input.checked=profile[key];
  input.disabled=locked;
  input.onchange=()=>send(key,input.checked?'on':'off');
  wrap.append(input);
  panel.append(wrap);
}
function clearButton(label,kind){
  const button=row(label,'trash','');
  button.onclick=()=>{
    button.classList.add('confirm');
    button.querySelector('span').textContent='Confirm deletion';
    const warning=node('p','Permanently delete '+label.toLowerCase()+' from this profile?');
    const cancel=btn('Cancel','x',()=>drawPanel(false));
    warning.append(cancel);
    button.after(warning);
    button.onclick=()=>{send('clear',kind);drawPanel(false)};
  };
  return button;
}
$('#bookmarkFile').onchange=async e=>{
  const file=e.target.files[0];
  e.target.value='';
  if(!file)return;
  try{
    if(file.size>32*1024*1024)throw Error('Choose an HTML export under 32 MB.');
    // Detached template contents stay inert. Only names and web addresses are imported.
    const template=node('template');
    template.innerHTML=await file.text();
    const links=[];
    for(const anchor of template.content.querySelectorAll('a[href]')){
      const url=anchor.getAttribute('href').trim();
      if(!/^https?:\/\//i.test(url)||url.length>8192)continue;
      links.push({title:anchor.textContent.slice(0,180),url});
      if(links.length>20000)throw Error('Import up to 20,000 bookmarks at once.');
    }
    if(!links.length)throw Error('This file contains no web bookmarks.');
    window.chrome.webview.postMessage({action:'import',links});
  }catch(error){
    $('#notice').textContent=error.message;
    $('#notice').hidden=false;
    clearTimeout(timer);
    timer=setTimeout(()=>$('#notice').hidden=true,4500);
  }
};
let mailPage=null,mailItem=null;
function drawMail(){
  if(!mailPage)return;
  if(mailItem){
    row('Back to messages','back','').onclick=()=>{mailItem=null;drawPanel(true)};
    const item=mailPage.items[mailItem.id];
    panel.append(node('strong',item.subject,'mailSubject'));
    note(item.sender+(item.date?' · '+new Date(item.date).toLocaleString():''));
    panel.append(node('pre',mailItem.text,'mailText'));
    if(mailItem.limited)note('Preview truncated to limit memory use.');
    return;
  }
  const pager=node('div',undefined,'pager');
  const prev=btn('Previous messages','back',()=>send('mailPage','prev'));
  const next=btn('Next messages','forward',()=>send('mailPage','next'));
  prev.disabled=mailPage.number===1;
  next.disabled=!mailPage.more;
  pager.append(prev,node('span','Page '+mailPage.number),next);
  panel.append(pager);
  mailPage.items.forEach((item,id)=>{
    const button=btn(item.subject,'mail',()=>send('readMail','',id));
    button.className='pair';
    const label=node('div');
    label.append(node('span',item.subject),node('small',item.sender));
    button.append(label);
    panel.append(button);
  });
  row('Close mailbox','x','transfer');
}
let revealTimer, vaultError, lastTouch=0;
function clearLoginFields(){
  clearTimeout(revealTimer);
  for(const input of panel.querySelectorAll('.vaultForm input'))input.value='';
  vaultError=null;
}
function showVaultError(message){
  if(!vaultError || !vaultError.isConnected){
    vaultError=node('p',undefined,'vaultError');
    vaultError.role='alert';
    panel.prepend(vaultError);
  }
  vaultError.textContent=message;
  vaultError.scrollIntoView({block:'nearest'});
}
function textButton(text,fn,cls){
  const b=btn(text,null,fn);
  b.textContent=text;
  if(cls)b.className=cls;
  return b;
}
function field(form,label,type,value=''){
  const wrap=node('label',label), input=node('input');
  input.type=type;
  input.value=value;
  input.spellcheck=false;
  input.autocomplete=type==='password'?'new-password':'off';
  input.required=true;
  input.maxLength=type==='password'?4096:1024;
  wrap.append(input);
  form.append(wrap);
  return input;
}
function submitButton(text){
  const save=node('button',text,'primary');
  save.type='submit';
  return save;
}
function drawVault(vault){
  clearLoginFields();
  panel.replaceChildren();
  panel.scrollTop=0;
  if(vault.locked){
    heading(vault.exists?'Unlock Orbit vault':'Create an Orbit vault');
    note(vault.exists?'Use your master password to view and manage your logins.':
      'Your logins are encrypted on this device. Use a unique master password of at least 12 characters. It cannot be recovered.');
    const form=node('form',undefined,'vaultForm');
    form.autocomplete='off';
    const pass=field(form,'Master password','password');
    const repeat=vault.exists?null:field(form,'Confirm master password','password');
    const actions=node('div',undefined,'buttons');
    actions.append(submitButton(vault.exists?'Unlock vault':'Create vault'));
    form.append(actions);
    form.onsubmit=e=>{
      e.preventDefault();
      if(repeat && pass.value!==repeat.value){showVaultError('Passwords do not match.');return;}
      window.chrome.webview.postMessage({action:vault.exists?'vaultUnlock':'vaultCreate',secret:pass.value});
      pass.value='';
      if(repeat)repeat.value='';
    };
    panel.append(form);
    pass.focus();
    panel.append(node('hr'));
    heading('WebView2 autofill');
    note('These logins are separate from your Orbit vault. WebView2 offers to save and fill them but cannot list them here.');
    toggle('Offer to save in WebView2','passwords');
    clearButton('All WebView2 passwords','passwords');
    toggle('Save and fill form details','autofill');
    clearButton('Saved form details','forms');
    return;
  }
  const top=node('div',undefined,'pager');
  top.append(node('h3','Orbit vault'),textButton('Lock',()=>send('vaultLock'),'lockButton'));
  panel.append(top);
  row('Add login','plus','').onclick=()=>editLogin();
  const filterBox=node('input'),list=node('div');
  filterBox.type='search';
  filterBox.id='filter';
  filterBox.autocomplete='off';
  filterBox.placeholder='Find a site or username';
  filterBox.setAttribute('aria-label',filterBox.placeholder);
  list.id='vaultList';
  panel.append(filterBox,list);
  const render=()=>{
    list.replaceChildren();
    const term=filterBox.value.trim().toLowerCase();
    let count=0;
    for(const entry of vault.items){
      if(!(entry.site+' '+entry.user).toLowerCase().includes(term))continue;
      if(++count>80){list.append(node('p','Search to narrow the results.'));break;}
      const b=btn('View or edit '+entry.site,'key',()=>send('vaultGet','',entry.id));
      b.className='pair login';
      const name=node('div');
      name.append(node('span',entry.site),node('small',entry.user||'No username'));
      b.append(name); list.append(b);
    }
    if(!count)list.append(node('p',term?'No matching logins.':'Add your first login to manage it here.'));
  };
  filterBox.oninput=render;
  render();
  note('Locks after two minutes of inactivity or when you leave this panel. WebView2 autofill is managed separately.');
}
function editLogin(entry){
  clearLoginFields();
  panel.replaceChildren();
  panel.scrollTop=0;
  const id=entry?.id||0;
  row('Back to logins','back','vaultState');
  const form=node('form',undefined,'vaultForm');
  form.autocomplete='off';
  let origin='';
  try {origin=new URL(active.url).origin;}catch{}
  const site=field(form,'Website','text',entry?.site||origin);
  site.placeholder='https://example.com';
  const user=field(form,'Username or email','text',entry?.user||'');
  user.required=false;
  const pass=field(form,'Password','password',entry?.password||'');
  if(entry)entry.password='';
  const line=node('div',undefined,'entry');
  const label=pass.parentElement;
  label.after(line);
  pass.id='vaultPassword';
  label.htmlFor=pass.id;
  function hide(){
    pass.type='password';
    reveal.title='Show password';
    reveal.setAttribute('aria-label',reveal.title);
    reveal.classList.remove('selected');
  }
  const reveal=btn('Show password','eye',()=>{
    clearTimeout(revealTimer);
    if(pass.type==='text'){hide();return;}
    pass.type='text';
    reveal.title='Hide password';
    reveal.setAttribute('aria-label',reveal.title);
    reveal.classList.add('selected');
    revealTimer=setTimeout(hide,15000);
  });
  function copyLoginPassword(value) {
    if(!value){showVaultError('Enter a password first.');return;}
    clearTimeout(revealTimer);
    hide();
    window.chrome.webview.postMessage({action:'vaultCopy',secret:value});
  }
  const copy=btn('Copy password','copy',()=>copyLoginPassword(pass.value));
  pass.addEventListener('copy',event=>{
    event.preventDefault();
    const selected=pass.value.slice(pass.selectionStart,pass.selectionEnd);
    if(selected)copyLoginPassword(selected);
  });
  line.append(pass,reveal,copy);
  form.append(node('p','Copy keeps the password on the clipboard for about 30 seconds. Other apps may read it during that time.'));
  const generate=textButton('Generate password',()=>{
    const alphabet='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';
    pass.value=Array.from(crypto.getRandomValues(new Uint8Array(24)),b=>alphabet[b&63]).join('');
    hide(); reveal.click();
  },'generate');
  form.append(generate);
  const actions=node('div',undefined,'buttons');
  actions.append(submitButton(id?'Save changes':'Save login'));
  if(id){
    const del=textButton('Delete',()=>{
      const question=node('p','Delete this login from your Orbit vault? This cannot be undone.');
      const confirm=textButton('Confirm delete',()=>send('vaultDelete','',id),'confirm');
      const cancel=textButton('Cancel',()=>{question.remove();confirm.remove();cancel.replaceWith(del)});
      del.replaceWith(question,confirm,cancel);
    },'danger');
    actions.append(del);
  }
  form.append(actions);
  form.onsubmit=e=>{
    e.preventDefault();
    window.chrome.webview.postMessage({action:'vaultSave',value:site.value,title:user.value,id,secret:pass.value});
    hide();
  };
  panel.append(form);
  note('Changes apply to the local vault only. They do not change your password on the website.');
  row('Lock vault','lock','vaultLock');
  (site.value?user:site).focus();
}
function touchVault(){
  if(state?.panel==='vault' && !state.private && Date.now()-lastTouch>10000){
    lastTouch=Date.now();
    send('vaultTouch');
  }
}
panel.addEventListener('input',touchVault);
panel.addEventListener('pointerdown',touchVault);
function drawExtensions(items,error){
  panel.replaceChildren();
  const load=row('Load unpacked','plus','extInstall');
  load.classList.add('action');
  note('Choose a trusted Manifest V3 folder containing manifest.json. Keep the folder in place and reload affected tabs after changes.');
  if(error){
    panel.append(node('p',error,'vaultError'));
    row('Refresh','reload','extList');
    return;
  }
  heading('Installed extensions');
  if(!items.length)note('No extensions installed.');
  for(const item of items){
    const card=node('section',undefined,'extension');
    const title=node('b',item.name);
    title.dir='auto';
    const actions=node('div',undefined,'entry');
    const label=node('label',undefined,'toggle'),box=node('input');
    box.type='checkbox';
    box.checked=item.enabled;
    box.setAttribute('aria-label','Enable '+item.name);
    box.onchange=()=>{box.disabled=true;send(box.checked?'extEnable':'extDisable',item.id)};
    label.append(box,node('span',item.enabled?'Enabled':'Disabled'));
    const remove=btn('Remove '+item.name,'trash',()=>{
      const yes=textButton('Remove',()=>send('extRemove',item.id),'confirm');
      const no=btn('Cancel','x',()=>drawExtensions(items));
      actions.replaceChildren(node('span','Remove extension?'),yes,no);
    });
    actions.append(label,remove);
    card.append(title,node('small',item.id),actions);
    panel.append(card);
  }
  panel.append(node('hr'));
  note('Extensions run on regular web pages only. Chrome Web Store installation and toolbar popups are unavailable.');
}
send('ready');
