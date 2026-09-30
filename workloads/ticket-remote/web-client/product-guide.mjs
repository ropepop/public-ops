import { html } from '@arrow-js/core';
import { locale, setLanguage } from './viewer-language.mjs';
import { mountInstallGuide } from './install-guide.mjs';

const COPY = {
  en: {
    about: 'About Ticket', install: 'Install Ticket', title: 'Your live ticket, right on your phone.',
    pitch: 'Ticket shows a live ViVi ticket from a connected phone and lets you activate it and request control codes. Open it straight from your invitation. For quick access and a dedicated full-screen experience, add Ticket to your Home Screen.',
    categories: 'In this guide', back: 'Back to categories', close: 'Close guide', language: 'Guide language', installation: 'See installation instructions',
    sections: [
      ['What Ticket is', 'Ticket is a live view of ViVi running on a connected phone. The picture updates as that phone changes, and the controls let you perform the available ticket actions remotely. It is not a saved screenshot. You need an internet connection to view and use it.'],
      ['How to use Ticket', 'Wait for the live ticket picture to appear. Swipe up on the picture to reach the controls below it. To find an unused ticket, choose “Open the latest unregistered ticket”. When the activation slider is available, drag it to the right to activate the displayed ticket. Activating a ticket is different from registering a Ticket account.', 'To request a control code, use the control-code button, enter the requested number, and submit. You can also open that entry by tapping the top-left area of the ticket. Wait for the result before continuing. If a control is unavailable, read the message beside it; opening the page or this guide does not activate a ticket.'],
      ['Why install it', 'Add Ticket to your Home Screen for quick access from its own icon and a dedicated view without the browser address bar. Open that icon to use the installed view. System bars, such as the clock and navigation buttons, depend on your phone and installation method.', 'Installation changes how you open and view Ticket. It does not change the ticket, grant account access, or make the live view available offline.'],
      ['How to install it', 'Choose the instructions for your device. The installation guide covers iPhone and iPad, Android browsers, and the Android full-screen viewer. You may need to sign in again or reopen your invitation in the installed app.'],
      ['Invitations and access', 'An invitation lets you try Ticket without an account. Your trial panel shows the remaining viewing time, activations, and control codes. Only active viewing uses viewing time; reading this guide or the installation instructions pauses viewing. Time in the background does not use viewing minutes. The invitation’s expiry still applies.', 'Use Register to verify your email and continue with Ticket. Creating an account and activating a ticket are separate actions. If the trial is already open on another device, confirm “Continue here” to move viewing to this one.']
    ]
  },
  lv: {
    about: 'Par Ticket', install: 'Instalēt Ticket', title: 'Tava biļete tiešraidē — tavā tālrunī.',
    pitch: 'Ticket rāda ViVi biļeti tiešraidē no savienota tālruņa un ļauj to aktivizēt un pieprasīt kontroles kodus. Atver to uzreiz no uzaicinājuma. Ātrai piekļuvei un atsevišķam pilnekrāna skatam pievieno Ticket sākuma ekrānam.',
    categories: 'Šajā pamācībā', back: 'Atpakaļ pie sadaļām', close: 'Aizvērt pamācību', language: 'Pamācības valoda', installation: 'Skatīt instalēšanas norādes',
    sections: [
      ['Kas ir Ticket', 'Ticket rāda ViVi lietotni tiešraidē no savienota tālruņa. Attēls atjaunojas līdz ar izmaiņām tajā tālrunī, un vadīklas ļauj attālināti veikt pieejamās darbības ar biļeti. Tas nav saglabāts ekrānuzņēmums. Skatīšanai un lietošanai vajadzīgs interneta savienojums.'],
      ['Kā lietot Ticket', 'Sagaidi biļetes tiešraides attēlu. Pavelc attēlu uz augšu, lai sasniegtu vadīklas zem tā. Lai atrastu neizmantotu biļeti, izvēlies “Atvērt jaunāko nereģistrēto biļeti”. Kad aktivizācijas slīdnis ir pieejams, velc to pa labi, lai aktivizētu atvērto biļeti. Biļetes aktivizēšana un Ticket konta reģistrēšana ir dažādas darbības.', 'Lai pieprasītu kontroles kodu, izmanto kontroles koda pogu, ievadi prasīto skaitli un apstiprini. Ievades logu vari atvērt arī ar pieskārienu biļetes augšējam kreisajam stūrim. Pirms turpini, sagaidi rezultātu. Ja vadīkla nav pieejama, izlasi paskaidrojumu blakus tai; lapas vai šīs pamācības atvēršana biļeti neaktivizē.'],
      ['Kāpēc instalēt', 'Pievieno Ticket sākuma ekrānam, lai to ātri atvērtu no atsevišķas ikonas un skatītu bez pārlūka adreses joslas. Instalēto skatu atver no šīs ikonas. Sistēmas joslu, piemēram, pulksteņa un navigācijas pogu, redzamība ir atkarīga no tālruņa un instalēšanas veida.', 'Instalēšana maina Ticket atvēršanu un attēlojumu. Tā nemaina biļeti, nepiešķir piekļuvi kontam un nepadara tiešraidi pieejamu bez interneta.'],
      ['Kā instalēt', 'Izvēlies savai ierīcei piemērotās norādes. Instalēšanas pamācībā ir iPhone un iPad, Android pārlūki un Android pilnekrāna skatītājs. Instalētajā lietotnē var būt jāpierakstās vēlreiz vai atkārtoti jāatver uzaicinājums.'],
      ['Uzaicinājumi un piekļuve', 'Uzaicinājums ļauj izmēģināt Ticket bez konta. Izmēģinājuma panelī redzams atlikušais skatīšanās laiks, aktivizācijas un kontroles kodi. Skatīšanās laiks tiek izmantots tikai aktīvas skatīšanās laikā; šīs pamācības vai instalēšanas norāžu lasīšana aptur skatīšanos. Laiks fonā skatīšanās minūtes netērē. Uzaicinājuma derīguma termiņš joprojām ir spēkā.', 'Izvēlies “Reģistrēties”, lai apstiprinātu e-pastu un turpinātu lietot Ticket. Konta izveide un biļetes aktivizēšana ir atsevišķas darbības. Ja izmēģinājums jau ir atvērts citā ierīcē, apstiprini “Turpināt šeit”, lai pārceltu skatīšanos uz šo ierīci.']
    ]
  },
  ru: {
    about: 'О Ticket', install: 'Установить Ticket', title: 'Ваш билет в реальном времени — на вашем телефоне.',
    pitch: 'Ticket показывает билет ViVi с подключённого телефона в реальном времени и позволяет активировать его и запрашивать контрольные коды. Откройте Ticket прямо из приглашения. Добавьте его на главный экран для быстрого доступа и отдельного полноэкранного просмотра.',
    categories: 'В этом руководстве', back: 'К списку разделов', close: 'Закрыть руководство', language: 'Язык руководства', installation: 'Инструкция по установке',
    sections: [
      ['Что такое Ticket', 'Ticket показывает приложение ViVi на подключённом телефоне в реальном времени. Изображение обновляется вместе с изменениями на том телефоне, а элементы управления позволяют удалённо выполнять доступные действия с билетом. Это не сохранённый снимок экрана. Для просмотра и работы нужен интернет.'],
      ['Как пользоваться Ticket', 'Дождитесь появления изображения билета. Проведите по нему вверх, чтобы перейти к элементам управления под ним. Чтобы найти неиспользованный билет, выберите открытие последнего незарегистрированного билета. Когда ползунок активации доступен, перетащите его вправо, чтобы активировать открытый билет. Активация билета и регистрация аккаунта Ticket — разные действия.', 'Чтобы запросить контрольный код, нажмите соответствующую кнопку, введите запрошенное число и подтвердите. Открыть поле ввода также можно касанием верхней левой области билета. Дождитесь результата, прежде чем продолжать. Если действие недоступно, прочитайте пояснение рядом с ним; открытие страницы или этого руководства не активирует билет.'],
      ['Зачем устанавливать', 'Добавьте Ticket на главный экран, чтобы быстро открывать его отдельным значком и просматривать без адресной строки браузера. Для установленного режима открывайте этот значок. Отображение системных панелей, например часов и кнопок навигации, зависит от телефона и способа установки.', 'Установка меняет способ открытия и отображения Ticket. Она не меняет билет, не предоставляет доступ к аккаунту и не позволяет смотреть трансляцию без интернета.'],
      ['Как установить', 'Выберите инструкцию для своего устройства. Руководство охватывает iPhone и iPad, браузеры Android и полноэкранный просмотрщик для Android. В установленном приложении может потребоваться снова войти или открыть приглашение.'],
      ['Приглашения и доступ', 'Приглашение позволяет попробовать Ticket без аккаунта. В панели пробного доступа указаны оставшееся время просмотра, активации и контрольные коды. Время расходуется только при активном просмотре; чтение этого руководства или инструкции по установке приостанавливает просмотр. Время в фоне не расходует минуты просмотра. Срок действия приглашения при этом сохраняется.', 'Нажмите «Зарегистрироваться», чтобы подтвердить почту и продолжить пользоваться Ticket. Создание аккаунта и активация билета — отдельные действия. Если пробный доступ уже открыт на другом устройстве, подтвердите «Продолжить здесь», чтобы перенести просмотр на это устройство.']
    ]
  }
};

export function mountTicketGuides(mount, { invitation = false, onOpen, onClose, ...installationOptions } = {}) {
  if (!mount) return;
  const copy = () => COPY[locale.language] || COPY.en;
  let dialog, about;
  const closed = () => { if (!mount.querySelector('dialog[open]')) onClose?.(); };
  const jump = id => {
    const target = mount.querySelector(`#${id}`);
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: 'start' });
  };
  html`<div class="ticket-guide-buttons">
    <button id="aboutTicket" class="install-ticket-button" type="button" @click="${() => {
      onOpen?.(); dialog.showModal(); dialog.scrollTop = 0;
      dialog.querySelector('h2').focus({ preventScroll: true });
    }}">${() => copy().about} <span aria-hidden="true">↗</span></button>
    ${invitation ? html`<button id="trialInstallTicket" class="install-ticket-button" type="button">${() => copy().install} <span aria-hidden="true">↗</span></button>` : ''}
    <div id="ticketInstallationGuide"></div>
  </div>
  <dialog id="aboutTicketDialog" class="install-dialog product-guide" aria-labelledby="aboutTicketTitle" lang="${() => locale.language}" @close="${() => {
    closed(); if (!mount.querySelector('dialog[open]')) about.focus({ preventScroll: true });
  }}">
    <div class="install-header"><span>${() => copy().about}</span><select class="install-language" aria-label="${() => copy().language}" value="${() => locale.language}" @change="${event => setLanguage(event.target.value)}"><option value="lv" lang="lv">Latviski</option><option value="en" lang="en">English</option><option value="ru" lang="ru">Русский</option></select><button type="button" aria-label="${() => copy().close}" @click="${() => dialog.close()}">×</button></div>
    <h2 id="aboutTicketTitle" class="install-heading" tabindex="-1">${() => copy().title}</h2>
    <p>${() => copy().pitch}</p>
    <nav aria-labelledby="ticketGuideCategories"><h3 id="ticketGuideCategories" tabindex="-1">${() => copy().categories}</h3><ol>${[0, 1, 2, 3, 4].map(index => html`<li><button type="button" @click="${() => jump(`ticketGuideSection${index}`)}">${() => copy().sections[index][0]}</button></li>`)}</ol></nav>
    ${[0, 1, 2, 3, 4].map(index => html`<section><h3 id="${`ticketGuideSection${index}`}" tabindex="-1">${() => copy().sections[index][0]}</h3>
      <p>${() => copy().sections[index][1]}</p>${() => copy().sections[index][2] ? html`<p>${copy().sections[index][2]}</p>` : ''}
      ${index === 3 ? html`<button id="guideInstallTicket" type="button" @click="${() => {
        dialog.close(); mount.querySelector(invitation ? '#trialInstallTicket' : '#installTicket').click();
      }}">${() => copy().installation}</button>` : ''}
      <button class="product-guide-back" type="button" @click="${() => jump('ticketGuideCategories')}">${() => copy().back} ↑</button>
    </section>`)}
  </dialog>`(mount);
  dialog = mount.querySelector('#aboutTicketDialog');
  about = mount.querySelector('#aboutTicket');
  mountInstallGuide(mount.querySelector('#ticketInstallationGuide'), {
    ...installationOptions, invitation, opener: mount.querySelector('#trialInstallTicket'), onOpen, onClose: closed
  });
}
