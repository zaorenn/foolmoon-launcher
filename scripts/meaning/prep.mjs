import fs from 'fs';const out=[];const low=s=>s.toLocaleLowerCase('tr');
for(const l of (fs.readFileSync('bank.txt','utf8').trim()+'\n'+fs.readFileSync('bank2.txt','utf8')).trim().split('\n')){const i=l.indexOf(':');for(const s of l.slice(i+1).split('|'))out.push({t:s.trim(),y:l.slice(0,i),src:'own'})}
const M={alarm_remove:'cancel_timer',alarm_query:'list_timers',audio_volume_up:'volume_up',audio_volume_down:'volume_down',play_music:'play_music',weather_query:'weather',datetime_query:'time',music_query:'now_playing'};
const skip=new Set(['audio_volume_mute','audio_volume_other','music_settings','music_likeness','music_dislikeness','play_radio','lists_createoradd','lists_query','lists_remove','qa_factoid','calendar_set','alarm_set','datetime_convert','play_game','play_podcasts','play_audiobook','iot_hue_lightoff','iot_hue_lightdim']);
const test=[];
for(const lg of ['tr-TR','en-US'])for(const l of fs.readFileSync(`1.1/data/${lg}.jsonl`,'utf8').trim().split('\n')){const x=JSON.parse(l);let y=M[x.intent];const t=x.utt;
 const dur=lg=='tr-TR'?/(dakika|saniye|saat|dk)\S* (sonra|sonrasına|içinde)/.test(t):/in \S+( \S+)? (minute|hour|second)s?/.test(t);
 if(x.intent=='alarm_set')y=dur?'timer':/\d|bir|iki|üç|dört|beş|altı|yedi|sekiz|dokuz|on|am|pm|o'clock/.test(t)?'alarm':null;
 else if(x.intent=='calendar_set'&&/hatırlat|haber ver|uyar|remind/.test(t)&&dur)y='timer';
 else if(x.intent=='lists_createoradd'&&/ekle|add/.test(t))y='todo';
 else if(!y&&!skip.has(x.intent))y='chat';
 if(!y)continue;(x.partition=='test'?test:out).push({t,y,src:'m'+(lg=='tr-TR'?'tr':'en')})}
// at most 700 of a kind from the public set, spread evenly
const n={};for(const o of out)if(o.src!='own')(n[o.y+o.src]??=[]).push(o);const keep=out.filter(o=>o.src=='own');for(const k in n){const c=k.startsWith('chat')?2500:350;const a=n[k];const st=Math.max(1,a.length/c);for(let i=0;i<a.length;i+=st)keep.push(a[Math.floor(i)])}
fs.writeFileSync('train.json',JSON.stringify(keep));fs.writeFileSync('mtest.json',JSON.stringify(test.filter(t=>t.src=='mtr')));
const c={};keep.forEach(k=>c[k.y]=(c[k.y]||0)+1);console.log(keep.length,test.length,c);
const t2=[];for(const l of fs.readFileSync('test2.txt','utf8').trim().split('\n')){const i=l.indexOf(':');for(const s of l.slice(i+1).split('|'))t2.push([s.trim(),l.slice(0,i)])}
const have=new Set(out.filter(o=>o.src=='own').map(o=>low(o.t)));for(const [s] of t2)if(have.has(low(s)))console.log('in both:',s);
fs.writeFileSync('test2.json',JSON.stringify(t2));console.log('own',have.size,'test2',t2.length);
