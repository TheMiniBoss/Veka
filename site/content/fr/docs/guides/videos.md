---
title: Vidéos
summary: VideoPlayer lit une vidéo avec ses commandes, à plat ou en VR, et VideoView montre son image seule.
order: 118
---
`VideoPlayer` lit un fichier ou une adresse web avec ses commandes, et `VideoView` montre l'image seule. C'est le système qui lit : Media Foundation sous Windows, AVFoundation sur macOS.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Dive", || {
            component(|| {
                // Gardée entre deux évaluations de la vue.
                let video = State::new_with(|| Video::new("dive_360_TB.mp4")).get();
                VideoPlayer(&video)
            })
        })
        .run()
        .unwrap();
}
```

```vk tab
view Dive {
    VideoPlayer(url: "dive_360_TB.mp4")
}
```

```c tab
#include "veka.h"

static VekaElement *body(VekaContext *cx, void *video) {
    (void)cx;
    return veka_video_player(video);
}

int main(void) {
    VekaVideo *video = veka_video_new("dive_360_TB.mp4");
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Dive", 960, 540, NULL, body, video);
    int result = veka_app_run(app);
    veka_video_free(video);
    return result;
}
```

La vidéo s'ouvre quand sa vue s'affiche, en pause sur sa première image. En `.vk`, un chemin part du dossier du fichier.

## Les commandes

Elles se cachent pendant la lecture, et reviennent quand la souris bouge. Une fois le lecteur sélectionné, ou en plein écran :

| Touche | Ce qu'elle fait |
| --- | --- |
| Espace ou K | Lecture ou pause |
| ← et → | 5 secondes en arrière ou en avant |
| ↑ et ↓ | Volume |
| M | Couper le son |
| F, ou un double clic | Plein écran (Échap le quitte) |
| Maj et les flèches | Regarder autour |
| + et − | Zoom |
| 0 | Recentrer |

Les sous-titres sont les fichiers `.srt` et `.vtt` à côté de la vidéo qui commencent par son nom : `film.srt`, `film.fr.vtt`. `video.add_subtitles(nom, texte)` en ajoute d'autres.

## VR

Glisser regarde autour, et la molette ou un pincement zoome. Sur une vidéo à plat, la molette zoome aussi, et glisser déplace l'image agrandie. Un écran montre l'œil gauche.

Le nom du fichier dit comment la vidéo est faite, avec les étiquettes communes aux lecteurs VR :

| Dans le nom | L'image |
| --- | --- |
| `_180`, `_360` | La moitié d'une sphère, ou la sphère entière |
| `_fisheye`, `_fisheye190`, `_rf52`, `_mkx200`, `_vrca220` | Un objectif rond |
| `_SBS`, `_LR` | Une image par œil, côte à côte |
| `_TB`, `_OU` | Une image par œil, l'une au-dessus de l'autre |

Les options du lecteur le corrigent. Le code aussi : `video.set_projection(Some(VideoProjection::Vr180))` et `video.set_stereo(Some(VideoStereo::SideBySide))`, en `.vk` `VideoPlayer(url: "talk.mp4", projection: .vr180, stereo: .sideBySide)`, en C `veka_video_set_mode`.

## Son propre lecteur

Une `Video` se lit, se met en pause et se déplace depuis le code, et une vue qui la lit la suit :

```rust tab
use veka::prelude::*;

fn player() -> impl View {
    component(|| {
        let video = State::new_with(|| Video::new("film.mp4")).get();
        let button = video.clone();
        VStack![
            VideoView(&video),
            Button(if video.is_playing() { "Pause" } else { "Play" }, move || button.toggle()),
            Text(format!("{:.0} s", video.time())),
        ]
    })
}
```

```vk tab
view Player {
    @State var playing = false
    @State var time = 0.0
    @State var duration = 0.0

    VStack {
        VideoView(url: "film.mp4", isPlaying: $playing, time: $time, duration: $duration) {
            time = 0
        }
        Button(playing ? "Pause" : "Play") { playing = !playing }
        Slider(value: $time, in: 0...max(duration, 1))
    }
}
```

Les accolades après `VideoView` s'exécutent à la fin de la vidéo. `autoplay`, `loops` et `muted` règlent son départ. Une vidéo qui part toute seule doit être muette ([Veka Guidelines](https://github.com/TheMiniBoss/Veka/blob/main/Docs/guidelines/components.md), VG-VIDEO-01).

## Formats

Ce sont ceux du système. Le MP4 en H.264 passe partout.

- Windows : HEVC et AV1 peuvent demander une extension du Microsoft Store. MKV et WebM passent.
- macOS : HEVC passe. AV1 demande une puce M3 ou plus récente. MKV et WebM ne passent pas.

Quand une vidéo ne peut pas être lue, le lecteur dit pourquoi et propose de réessayer ; `video.status()` le dit au code. Les vidéos protégées, les pages des sites de streaming et les vidéos dans Unreal ou Unity ne sont pas prises en charge.
