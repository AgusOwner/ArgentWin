> Basé sur [Norbanner](https://github.com/NobodyNot543/Norbanner) et ses contributeurs. Licence MIT.
>
> Rejoignez notre [Discord](https://discord.gg/gsMxTZYufp).

<div align="center">

<img src="assets/brand/argentwin-readme.png" alt="Logo de ArgentWin" width="128">

### ArgentWin — un shell de bureau façon Caelestia pour Windows

  Un cadre autour de l'écran, une barre verticale et des panneaux qui sortent
  de ses bords, colorés avec Material You d'après votre fond d'écran.

  [English](README.md) · [Español](README.es.md) · [Français](README.fr.md)

</div>

![ArgentWin sous Windows : la barre à gauche et, sur son propre bureau, une horloge, les paroles en direct et un widget de musique](assets/screenshots/argentwin-desktop.jpg)

ArgentWin apporte l'allure et le comportement de
[Caelestia](https://github.com/caelestia-dots/shell), le shell Quickshell pour
Hyprland, à Windows 10 et 11. Il est écrit en Rust sur Direct3D,
Direct2D et DirectComposition ; il partage le design de Caelestia, pas son code.

## Fonctions

- **Une seule surface continue** : un cadre fin autour de chaque écran, la
  barre à gauche, et des panneaux qui fondent hors du cadre avec le mouvement
  expressif de Material 3. Les fenêtres maximisées restent dans le cadre.
- **Barre** : logo (ouvre le lanceur), bureaux virtuels avec indicateur animé
  et leurs applications, fenêtre active, icônes masquées, horloge verticale,
  état réseau/Bluetooth/batterie, bouton d'alimentation. La batterie ouvre
  un panneau avec le niveau, la charge et l'économiseur d'énergie.
- **Tableau de bord** (bord haut) : tout dans une seule vue — utilisateur,
  météo actuelle (le résumé ouvre les prévisions complètes d'un clic), grande
  horloge, calendrier, ressources et lecture en cours. La vue complète de la
  météo affiche les conditions animées, la température, le ressenti,
  l'humidité, le vent, la pluie, le lever/coucher du soleil, les prochaines
  heures et sept jours.
- **Lanceur** (touche Windows seule) : recherche floue des applications du
  menu Démarrer ; `>` pour les commandes (calculatrice, fonds d'écran,
  variantes de couleurs, clair/sombre, session).
- **Applications épinglées** dans la barre, et une **bulle** pour les
  applications en arrière-plan avec un menu contextuel.
- **Menu de session**, **curseurs de volume et luminosité** (DDC/CI).
- **Material You** à partir du fond d'écran, de la couleur d'accent ou d'une
  couleur choisie.
- **Paramètres** façon Nexus en huit langues ; `shell.json` modifiable à la main.

Fonctionnement et feuille de route : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Son propre bureau

ArgentWin peut remplacer le bureau de Windows par le sien, dessiné sur le GPU
juste devant le fond d'écran (Paramètres → Panneaux → *Bureau*).

- **Vos icônes, synchronisées** avec la disposition de Windows ; sélection
  multiple, glisser-déposer, cases qui s'illuminent sous le pointeur.
- **Menus modernes** qui gardent les commandes de Windows (Ouvrir avec,
  Propriétés…).
- **Catégories** : des boîtes qui trient les icônes par type, se déplacent et
  se redimensionnent par leur coin. Les grandes boîtes s'arrêtent à l'écran et
  font défiler leurs lignes à la molette ; leur menu permet de les verrouiller,
  de les replier jusqu'au titre avec ouverture au survol, ou de choisir leur
  surface (verre, liquide, dépoli, sombre, uni, aucun).
- **Verre et couleurs de l'écran.** Avec *Échantillonner l'écran pour les
  couleurs* activé (Réglages → Panneaux → Bureau), la lentille et les couleurs
  du thème suivent ce qui est réellement à l'écran, y compris Wallpaper
  Engine ; l'échantillonnage s'arrête devant une application plein écran.
- **Widgets** : horloge, musique (cinq styles), paroles, calendrier, notes,
  système et votre usage de Claude Code (lu localement).
- **Paroles Beautiful** façon Apple Music, chaque mot s'illuminant au
  moment où il est chanté, aussi dans l'îlot.
- **Un éditeur** avec inspecteur : style, couleur, fond (verre, verre
  liquide, uni, aucun), inclinaison 3D en direct, police (parmi toutes les
  familles installées, avec aperçu en direct dans les Réglages), taille
  d'origine.
- **Thèmes de bureau** : sept préréglages en un clic.
- **Réglages.** Une fenêtre moderne avec actions rapides et une recherche
  Ctrl+K qui mène directement à chaque option, des réglages du cadre néon
  (rythme, largeur, hauteur, expansion, luminosité) et une page Performances.

## Captures d'écran

<table>
<tr>
<td width="50%" valign="top"><img src="assets/screenshots/launcher.jpg" alt="Lanceur : applications épinglées et catégories"><br><sub>Lanceur : applications épinglées et catégories</sub></td>
<td width="50%" valign="top"><img src="assets/screenshots/dashboard.jpg" alt="Tableau de bord"><br><sub>Tableau de bord</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/screenshots/desktop-editor.jpg" alt="Éditeur du bureau et inspecteur"><br><sub>Éditeur du bureau et inspecteur</sub></td>
<td width="50%" valign="top"><img src="assets/screenshots/desktop-menu.jpg" alt="Menu du bureau avec les commandes de Windows"><br><sub>Menu du bureau avec les commandes de Windows</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/screenshots/settings-style.png" alt="Paramètres : fond et couleurs"><br><sub>Paramètres : fond et couleurs</sub></td>
<td width="50%" valign="top"><img src="assets/screenshots/settings-desktop.png" alt="Paramètres : le bureau"><br><sub>Paramètres : le bureau</sub></td>
</tr>
</table>

## Installer

**[Télécharger ArgentWin-Setup.exe](https://github.com/AgusOwner/ArgentWin/releases/latest/download/ArgentWin-Setup.exe)**
(Windows 10 1903 ou ultérieur, ou Windows 11 ; 64 bits).

## Compiler

```powershell
cargo run -p argentwin
cd apps\settings; pnpm install; pnpm tauri dev
```

## Crédits

ArgentWin a été construit à partir de deux projets open source :

- **[Muelle](https://github.com/crafter-station/Muelle)** de Crafter Station
  et contributeurs (MIT) : la base de code Windows dont ArgentWin est parti.
- **[Caelestia](https://github.com/caelestia-dots/shell)** de soramane et
  contributeurs : le design que suit ArgentWin.

## Licence

[MIT](LICENSE)
