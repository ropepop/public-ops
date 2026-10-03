# Dark map redesign

[Image-generated reference](dark-reference.png), generated with the built-in
image generation tool on 2026-09-26. This is an implementation reference, not a
runtime image or invented user data. The user specified **dark mode only**.

## Direction

Visual thesis: a neutral charcoal map workspace, readable quiet surfaces and one
coral accent, with the map occupying most of the screen.

Content plan: compact brand/navigation, working map, small contextual nearby
list, and consistent detail sheets for profiles, chat, location and settings.
Secondary privacy explanations stay accessible in disclosures. No marketing
hero, decorative empty billboard or fake activity belongs in the signed-in app.

Interaction thesis: immediate map controls, simple list collapse, and a short
detail-sheet transition that respects reduced motion. Existing authentication,
location confirmation, cancellation, consent and data rules remain authoritative.

## Acceptance

- Native dark surfaces in every screen, including entry and form controls.
- Mobile 390x844 and 360x640: small header/navigation, empty nearby panel around
  110px, reachable controls, no sideways page scroll or overlapping controls.
- Desktop 1440x900: 56px header, no left navigation rail, 300px discovery panel
  sized to content, readable detail panels.
- Check a tablet width, long Russian labels, populated/empty lists, location,
  profile/edit, chats/composer, places/gatherings, settings and disclosures.
- Rebuild, inspect browser errors and layout measurements, then deploy only the
  app and verify the same public address. Preserve the existing tunnel.

## Browser verification

Checked the existing Brave profile against the local database before deployment.
Measurements are CSS pixels, with the user's saved browser zoom preserved.

| View | Previous layout | New layout |
| --- | --- | --- |
| Phone header | 72px | 48px |
| Phone empty nearby panel | 209px | 107px |
| Desktop header | 86px | 56px |
| Desktop empty nearby panel | 484px | 192px |
| Desktop navigation rail | 82px wide | Removed; navigation is in the header |

The map and panels fit 360x640, approximately 390x844, 768x1024 and 1440x900
viewports without horizontal page overflow. Signed-out entry also fits 320x640
with Latvian and longer Russian copy. Populated discovery, profile editing,
location selection, filters, conversations, places, gatherings and settings were
opened and exercised. A long unbroken profile name exposed an overflow, which
was corrected and retested. Shift+Tab stays inside the location dialog.

An unsent chat draft survived a reduction to a 420px-high viewport, with its
composer inside the visible panel. This checks constrained layout, not a physical
iPhone keyboard or Safari behavior. All synthetic records stayed in the local
database. No additional runtime dependency or mockup bitmap is shipped to users.

## Final generation prompt

Use case: ui-mockup. Edit this Tuvumā product design board into a DARK MODE ONLY app.
Keep its overall clean map-first composition and useful screen coverage, but
improve bloat further. Every app screen MUST be intentionally native DARK charcoal,
not cream, olive, beige or white. Palette: app canvas #111416, panels #1b1f22,
elevated fields #22282b, text #f4f5f5, secondary text #a2aaaf, fine borders #343b3f,
restrained coral accent #ed785e. Dark map with readable neutral gray roads,
charcoal land, subtle slate water, crisp light place labels. No atmosphericglow/
gradients/blur/fakeactivity. Board itself dark as well. Desktop topbar56px,
NOleft rail, existing horizontalnav. Desktop nearby empty panel MUST be short,
around180px tall, NOT a huge blank verticalcard; title+compacttabs+2linesonly,
no centeredemptyillustration. Mobile390x844 with48pxheader and60px bottomnav,
at least65% visibly usable map, compact~110px bottomnearbycard withheading/
filtericon and two short empty lines, NO extra category row in mobileemptycard.
Locationbutton44pxcircle right belowheader, notfloatingrandomlymiddle. Topbar
Tuvumā. smallwordmark withcoraldot, settingsicon. Profileedit compact readable44pxfields,
nohugephotos; location panel44pxprimary Use my location then2-columncitybuttons,
briefstate+disclosure. Chats andsettings follow same restraineddark tokens,
collapsedprivacydetails, noextraimaginarysettingsfeatures. Visiblelabels
primarilyLatvian Karte,Sarunas,Vietas,Satikšanās,Profils,Tuvumā,Filtri,Neviena šajā
apgabalā,Pārvieto karti vai maini filtrus,Mana atrašanās vieta. Noactualprofile
names/photos orfakeactivity, defaultnoownpinunlessconfirmed. Keep
fullboarddesktopmap+mobilemap+profile+location+chat+settings. Generate a precise
cohesive high-fidelity implementation reference. No OS/browser chrome,
nophysicalphoneframes.
