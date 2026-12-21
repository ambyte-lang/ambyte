const $=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
const toc=$('#toc'),menu=$('#menu'),nav=all('nav a'),sections=all('section');
function toggle(open){toc.classList.toggle('open',open);menu.setAttribute('aria-expanded',open)}
menu.onclick=()=>toggle(!toc.classList.contains('open'));
$('#close').onclick=()=>{toggle(false);menu.focus()};
document.addEventListener('click',e=>{if(e.target!==menu&&(!toc.contains(e.target)||e.target.closest('nav a')))toggle(false)});
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&toc.classList.contains('open'))$('#close').click()});
const root=document.documentElement;
try{root.classList.toggle('dark',localStorage.ambyteTheme==='dark')}catch{}
$('#theme').onclick=()=>{root.classList.toggle('dark');try{localStorage.ambyteTheme=root.classList.contains('dark')?'dark':'light'}catch{}};
let last=-1;
function update(){
 const progress=scrollY/Math.max(1,root.scrollHeight-innerHeight);
 $('#progress').style.width=Math.min(100,progress*100)+'%';
 let i=0;sections.forEach((s,k)=>{if(s.getBoundingClientRect().top<163)i=k});
 if(progress>.997)i=sections.length-1;
 if(i===last)return;last=i;
 nav.forEach((a,k)=>{a.classList.toggle('active',i===k);if(i===k)a.setAttribute('aria-current','location');else a.removeAttribute('aria-current')});
 const el=nav[i];if(el.offsetTop<toc.scrollTop||el.offsetTop+el.offsetHeight>toc.scrollTop+toc.clientHeight)toc.scrollTop=el.offsetTop-100;
}
addEventListener('scroll',update,{passive:true});addEventListener('resize',update);document.fonts.ready.then(update);update();
all('section p').filter(p=>p.textContent.startsWith('Topic shelf')).forEach(p=>p.classList.add('shelf'));
all('.copy').forEach(b=>b.onclick=async()=>{
 const code=b.closest('figure').querySelector('code');
 try{await navigator.clipboard.writeText(code.textContent);b.textContent='Copied'}
 catch{const r=document.createRange();r.selectNodeContents(code);getSelection().removeAllRanges();getSelection().addRange(r);b.textContent='Selected'}
 setTimeout(()=>b.textContent='Copy',1800);
});
