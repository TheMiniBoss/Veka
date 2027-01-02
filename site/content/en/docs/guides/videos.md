---
title: Videos
summary: VideoPlayer plays a video with its controls, flat or VR, and VideoView shows its picture alone.
order: 119
---
`VideoPlayer` plays a file or a web address with its controls, and `VideoView` shows the picture alone. The system plays: Media Foundation on Windows, AVFoundation on macOS.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Dive", || {
            component(|| {
                // Kept between two evaluations of the view.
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

The video opens when its view shows, paused on its first picture. In `.vk`, a path starts from the folder of the file.

## The controls

They hide while the video plays, and come back when the pointer moves. Once the player has the focus, or in full screen:

| Key | What it does |
| --- | --- |
| Space or K | Play or pause |
| ← and → | 5 seconds back or further |
| ↑ and ↓ | Volume |
| M | Mute |
| F, or a double click | Full screen (Escape leaves it) |
| Shift and the arrows | Look around |
| + and − | Zoom |
| 0 | Recenter |

Subtitles are the `.srt` and `.vtt` files beside the video that start with its name: `film.srt`, `film.fr.vtt`. `video.add_subtitles(name, text)` adds others.

## VR

Dragging looks around, and the wheel or a pinch zooms. On a flat video, the wheel zooms too, and dragging moves the enlarged picture. A screen shows the left eye.

The name of the file tells how the video is made, with the tags VR players share:

| In the name | The picture |
| --- | --- |
| `_180`, `_360` | Half a sphere, or the whole one |
| `_fisheye`, `_fisheye190`, `_rf52`, `_mkx200`, `_vrca220` | A round lens |
| `_SBS`, `_LR` | One picture for each eye, side by side |
| `_TB`, `_OU` | One picture for each eye, one above the other |

The options of the player correct it. So does the code: `video.set_projection(Some(VideoProjection::Vr180))` and `video.set_stereo(Some(VideoStereo::SideBySide))`, in `.vk` `VideoPlayer(url: "talk.mp4", projection: .vr180, stereo: .sideBySide)`, in C `veka_video_set_mode`.

## Your own player

A `Video` plays, pauses and seeks from the code, and a view that reads it follows it:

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

The braces after `VideoView` run at the end of the video. `autoplay`, `loops` and `muted` set how it starts. A video that plays by itself should be muted ([Veka Guidelines](https://github.com/TheMiniBoss/Veka/blob/main/Docs/guidelines/components.md), VG-VIDEO-01).

## Formats

They are those of the system. MP4 with H.264 plays everywhere.

- Windows: HEVC and AV1 may need an extension from the Microsoft Store. MKV and WebM play.
- macOS: HEVC plays. AV1 needs an M3 or later. MKV and WebM do not play.

When a video cannot play, the player says why and offers to try again; `video.status()` tells the code. Protected videos, the pages of streaming sites, and videos inside Unreal or Unity are not supported.
