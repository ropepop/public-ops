import {reactive} from '@arrow-js/core';
import type {Labels} from './labels';
import type {Language,TranslationKey} from './i18n';

export type Profile = Labels & { id: string; name: string; age: number; bio: string; interests: string[]; language: Language; lat: number; lng: number; locationSet: boolean; locationSource?: '' | 'device' | 'city' | 'map'; locationUpdatedAt?: number; lastSeen: number; photos: string[]; account: boolean };
export type Conversation = { id: string; profile: Profile; unread: number; lastMessage: string; lastAt: number; photoConsent: boolean; myPhotoConsent: boolean };
export type Message = { id: string; sender: string; recipient: string; text: string; mediaId?: string; lat?: number; lng?: number; createdAt: number;removed?:boolean };
export type Place = { id: string; owner: string; title: string; description: string; lat: number; lng: number };
export type Gathering = Place & { startsAt: number; joined: boolean; memberCount: number };
export type Report = { id: string; target: string; reason: string; createdAt: number; resolved?: boolean };
export type OwnMedia = { id: string; private: boolean; pending: boolean; approved: boolean };
export type Snapshot = { me: Profile | null; profiles: Profile[]; conversations: Conversation[]; messages: Message[]; conversationProfile: Profile | null; photoConsent: boolean; myPhotoConsent: boolean; places: Place[]; gatherings: Gathering[]; favorites: string[]; blocked: (Profile | string)[]; reports: Report[]; suspendedProfiles: { id: string; name: string }[]; ownMedia: OwnMedia[]; pendingMedia: { id: string; owner: string; createdAt: number }[]; admin: boolean };
export type Pane = '' | 'profile' | 'edit' | 'chats' | 'chat' | 'filters' | 'location' | 'places' | 'gatherings' | 'newPlace' | 'newGathering' | 'settings' | 'more' | 'report' | 'moderation' | 'activity';
export const empty: Snapshot = { me: null, profiles: [], conversations: [], messages: [], conversationProfile: null, photoConsent: false, myPhotoConsent: false, places: [], gatherings: [], favorites: [], blocked: [], reports: [], suspendedProfiles: [], ownMedia: [], pendingMedia: [], admin: false };
export function createState(){
const savedLanguage = localStorage.getItem('tuvuma-language');
return reactive({ lang: (['lv', 'en', 'ru'].includes(savedLanguage || '') ? savedLanguage : 'lv') as Language, ready: false, authenticated: false, authEnabled: false, busy: false, locating: false, connected: true, error: '' as '' | TranslationKey, notice: '', pane: '' as Pane, selected: '', snap: empty, filter: 'everyone', photosOnly: false, minAge: 18, maxAge: 99, interests: '', compact: false, mapError: false, uploading: false, historyExhausted: false, restricted:false, genderFilters:[] as string[],orientationFilters:[] as string[],genderUndisclosed:false,orientationUndisclosed:false });
}
export type State=ReturnType<typeof createState>;
export type Lifecycle={sequence:number};
export type Action=(type:string,payload?:object,success?:TranslationKey)=>Promise<boolean>;
export type Api=<T>(path:string,body?:unknown,raw?:boolean)=>Promise<T>;
