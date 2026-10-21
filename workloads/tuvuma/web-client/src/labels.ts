import {html} from '@arrow-js/core';
import type {TranslationKey} from './i18n';
export const genders=['man','woman','non-binary','self-described'];
export const orientations=['straight','gay','lesbian','bisexual','pansexual','queer','asexual','questioning','self-described'];
export type Labels={genders?:string[],orientations?:string[],lookingFor?:string[],genderText?:string,orientationText?:string};
type Translate=(key:TranslationKey)=>string;
export const labelKey=(value:string)=>(`label_${value}`) as TranslationKey;
export function choices(t:Translate,name:string,values:string[],selected:string[]=[]){return html`<div class="label-choices">${values.map(value=>html`<label class="check-row"><input type="checkbox" name="${name}" value="${value}" checked="${selected.includes(value)}"><span>${()=>t(labelKey(value))}</span></label>`)}</div>`;}
export function labelFields(t:Translate,p:Labels){return html`<p class="inline-note">${()=>t('publicLabelsHint')}</p><fieldset><legend>${()=>t('gender')}</legend>${choices(t,'genders',genders,p.genders)}<label class="field"><span>${()=>t('selfDescription')}</span><input name="genderText" maxlength="40" value="${p.genderText||''}"></label></fieldset><fieldset><legend>${()=>t('orientation')}</legend>${choices(t,'orientations',orientations,p.orientations)}<label class="field"><span>${()=>t('selfDescription')}</span><input name="orientationText" maxlength="40" value="${p.orientationText||''}"></label></fieldset><fieldset><legend>${()=>t('lookingFor')}</legend>${choices(t,'lookingFor',genders,p.lookingFor)}</fieldset>`;}
export function labelSummary(t:Translate,p:Labels){return html`<dl class="profile-labels">${(['genders','orientations','lookingFor'] as const).map((field,index)=>p[field]?.length?html`<dt>${()=>t((['gender','orientation','lookingFor'] as const)[index])}</dt><dd>${()=>p[field]!.map(value=>value==='self-described'?(field==='genders'?p.genderText:field==='orientations'?p.orientationText:'')||t(labelKey(value)):t(labelKey(value))).join(', ')}</dd>`:'')}</dl>`;}
export function labelMatch(values:string[]|undefined,selected:string[],undisclosed:boolean){
  if(!selected.length&&!undisclosed)return true;
  return values?.length?values.some(value=>selected.includes(value)):undisclosed;
}
