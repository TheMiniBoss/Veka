# Empty, loading and error states

### VG-STATE-01 (must) Distinguish an empty collection from a failed request.

An empty list alone cannot explain what happened. Choose the message only after identifying the state.

| State | Message | Useful action |
| --- | --- | --- |
| First use | No projects yet | Create project |
| Completed work | All uploads finished | View files |
| Filter excludes all rows | No uploads match this filter | Clear filter |
| Still waiting | Looking for updates… | Cancel if the request can stop |
| No matching release | No installer is available for this system | Choose another system |
| Request failed | Couldn’t load the release list. | Retry |

Show these states with `ContentUnavailableView`: a large symbol, the message as its title, a description of what to do and the useful action as its button. `ContentUnavailableView(search: query)` gives the standard “No Results” for a search, in the app’s language: the framework has the French texts, so no entry is needed in your catalog. It centers itself in the place of the missing content, so keep the toolbar and the filter that caused it visible.

```swift
ContentUnavailableView(title: "No projects yet", systemImage: "folder", description: "Projects you create appear here.") {
    Button("Create project", role: .primary) { create() }
}
```

### VG-LOADING-01 (should) Show progress at the scope of the work.

Use an indeterminate `ProgressView` while discovering the total. Show a fraction, count or measured percentage when the total is known. A row downloading a file needs a row-level indicator. Keep the rest of the window usable.

When refreshing, leave existing results in place if they are still useful and identify them as previous results. Stop the indicator on completion, failure or cancellation. If Cancel takes time, show “Stopping…” until the work actually stops.

When the work belongs to one Abstract Waves surface, such as a card being rendered, mark the surface instead of adding a spinner beside it: `.working(isRendering)` makes its waves flow and take their color until the work ends. Keep a label such as “Rendering, 64 %” on the surface.

### VG-LAUNCH-01 (should) Open the window at once, and load inside it.

Do not put a splash screen in a window of its own: it hides other apps, and it can stay behind. Show the app's window at its final size on the first frame, with the name of what is opening, a progress bar and the step in progress, such as “Loading plugins…”. Fade to the content as soon as it is drawn. Never hold the content back to let an animation finish.

In Rust, `App::while_launching(step)` runs the work that must stay on the main thread between two frames, once the loading screen is visible. Until its first frame, a window has the color of the theme; one that opens on a scene of another color gives it with `Window::first_color`. Only the front door of a product, such as Veka's own hub, may play a short opening over its window. Keep it under two seconds with the content ready behind it, let a click or Escape skip it, and leave it out when the person opens a file, follows a link, has to read an error or reduces motion.

### VG-ERROR-01 (must) Explain what happened and preserve a path to recovery.

Identify the failed operation, say what was preserved and provide a next action. “Couldn’t upload 2 files. The other 8 are online.” pairs naturally with “Retry 2 files”. A retry should leave the eight completed uploads alone.

Keep a blocking error visible until it can be addressed. Place a field error by its field, a collection error in the collection and a whole-window error only where the entire task is blocked.
